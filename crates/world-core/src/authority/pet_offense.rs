//! Paid player offense against an independently addressed hostile pet.
//! Native caster/projectile records retain their historical owner placeholder;
//! a PET receipt is authoritative for impact and no owner callback is reused.
use super::*;
use crate::puppetmaster_effects::AttackKind;
use crate::{
    pets::{Owner, Recipient, Status, Target},
    spellbook::Spell,
    weapon_skills::Id,
};
pub(super) const PET_SPELL: u32 = u32::MAX - 1;
pub(super) const PET_PROJECTILE: u32 = u32::MAX - 2;
pub(super) const PET_DARK: u32 = u32::MAX - 3;

// Observes the immutable packet at the real native handoff. No production or
// persisted field exists, and the observer cannot alter resolution.
#[cfg(test)]
std::thread_local! {
    static TEST_LAST_PLAYER_PET_PACKET: std::cell::Cell<Option<crate::puppetmaster_damage::IncomingV2>> = const { std::cell::Cell::new(None) };
}
pub(super) fn selected(s: &State) -> Option<Recipient> {
    let (owner, generation) = s.selected_hostile_pet?;
    let p = s.pets.hostile();
    (p.alive()
        && p.placed()
        && p.owner() == Some(Owner::Hostile(owner))
        && p.generation() == generation
        && super::dragoon_actions::targetable(s, Recipient::HostilePet { owner, generation })
        && s.round_for_actor(owner).is_some_and(|r| r.active()))
    .then_some(Recipient::HostilePet { owner, generation })
}
pub(super) fn recipient_pet(s: &State, r: Recipient) -> Option<crate::pets::State> {
    let p = match r {
        Recipient::HostilePet { .. } => s.pets.hostile(),
        Recipient::PlayerPet { .. } => s.pets.player(),
        _ => return None,
    };
    (p.alive()
        && p.placed()
        && p.recipient() == Some(r)
        && match r {
            Recipient::HostilePet { owner, .. } => {
                s.round_for_actor(owner).is_some_and(|round| round.active())
            }
            _ => s.health.hp > 0,
        })
    .then_some(p)
}
fn reachable(s: &State, r: Recipient, range: f32) -> bool {
    if !super::dragoon_actions::targetable(s, r) {
        return false;
    }
    recipient_pet(s, r).is_some_and(|p| {
        p.scene() == s.area.as_ref().map_or(0, |a| a.binding().scene)
            && p.position().distance_squared(s.player.position) <= range * range
            && s.collision
                .segment_hit(s.player.position + Vec3::Y, p.position() + Vec3::Y)
                .is_none()
    })
}
fn owner_id(r: Recipient) -> u32 {
    match r {
        Recipient::HostilePet { owner, .. } => owner,
        _ => 0,
    }
}
/// Read-only native eligibility view. The clone only supplies the actual pet
/// position to legacy activity/range checks; no native source is ever published.
fn eligibility_view(s: &State, r: Recipient) -> Option<State> {
    let mut view = s.clone();
    let owner = owner_id(r);
    let p = recipient_pet(s, r)?;
    view.selected_hostile_pet = None;
    view.selected_target = Some(owner);
    view.practice = s.round_for_actor(owner);
    view.area_motion = Default::default();
    let npc = view.npcs.iter_mut().find(|n| n.id == owner)?;
    npc.position = p.position();
    Some(view)
}
fn activity(s: &State, r: Recipient, range: f32) -> Option<&'static str> {
    if !reachable(s, r, range) {
        Some("Approach the original pet within range and sight")
    } else if s
        .practice
        .is_some_and(|r| r.player_swing.is_some() || r.cooldown > 0)
    {
        Some("Finish the current attack and recovery")
    } else {
        None
    }
}
fn area_spell(spell: Spell) -> bool {
    spell.area_damage()
        || matches!(
            spell,
            Spell::Diaga | Spell::Poisonga | Spell::Sleepga | Spell::SleepgaII
        )
}
fn primary_effect(spell: Spell) -> Spell {
    match spell {
        Spell::Diaga => Spell::Dia,
        Spell::Poisonga => Spell::Poison,
        Spell::Sleepga => Spell::Sleep,
        Spell::SleepgaII => Spell::SleepII,
        _ => spell,
    }
}
fn spell_supported(spell: Spell) -> bool {
    if spell.friendly() {
        return false;
    }
    if area_spell(spell) {
        return true;
    }
    if !spell.control() && !crate::complete_magic::contains(spell) {
        return true;
    }
    matches!(
        spell,
        Spell::Sleep
            | Spell::SleepII
            | Spell::Repose
            | Spell::Bind
            | Spell::Gravity
            | Spell::Slow
            | Spell::SlowII
            | Spell::Paralyze
            | Spell::ParalyzeII
            | Spell::Blind
            | Spell::BlindII
            | Spell::Silence
            | Spell::Poison
            | Spell::PoisonII
            | Spell::Stun
            | Spell::Flash
            | Spell::Dia
            | Spell::DiaII
            | Spell::DiaIII
            | Spell::Bio
            | Spell::BioII
            | Spell::BioIII
            | Spell::Drain
            | Spell::Aspir
            | Spell::Dispel
            | Spell::Burn
            | Spell::Frost
            | Spell::Choke
            | Spell::Rasp
            | Spell::Shock
            | Spell::Drown
    ) || crate::complete_magic::ancient(spell)
}
impl State {
    pub(super) fn pet_weapon_skill_blocker(&self, id: Id) -> Option<&'static str> {
        if crate::ranged_weapon_skills::is_ranged(id) {
            return self.pet_projectile_blocker(Some(id));
        }
        let Some(r) = selected(self) else {
            return Some("Select a living hostile pet");
        };
        if let Some(reason) = activity(self, r, 2.5) {
            return Some(reason);
        }
        let Some(v) = eligibility_view(self, r) else {
            return Some("The pet owner is no longer loaded");
        };
        if let Some(row) = crate::legacy_weapon_skills::entry(id) {
            return match row.blocker {
                crate::legacy_weapon_skills::Blocker::FastBlade => v.fast_blade_blocker(),
                crate::legacy_weapon_skills::Blocker::HeavySwing => v.heavy_swing_blocker(),
                crate::legacy_weapon_skills::Blocker::WaspSting => v.wasp_sting_blocker(),
                crate::legacy_weapon_skills::Blocker::Combo => v.combo_blocker(),
            };
        }
        v.weapon_skill_blocker(id)
    }
    pub(super) fn pet_projectile_blocker(&self, id: Option<Id>) -> Option<&'static str> {
        let Some(r) = selected(self) else {
            return Some("Select a living hostile pet");
        };
        let shot = match crate::ranged_gear::shot(
            self.inventory.loadout.get(crate::loadout::Slot::Range),
            self.inventory.loadout.get(crate::loadout::Slot::Ammo),
            self.career,
        ) {
            Ok(s) => s,
            Err(_) => return Some("Equip an eligible launcher and ammunition"),
        };
        if let Some(reason) = activity(self, r, crate::ranged_combat::maximum_range(shot.class)) {
            return Some(reason);
        }
        eligibility_view(self, r).and_then(|v| {
            id.map_or_else(
                || v.fire_ranged_blocker(),
                |id| v.ranged_weapon_skill_blocker(id),
            )
        })
    }
    pub(super) fn pet_spell_blocker(&self, spell: Spell) -> Option<&'static str> {
        if spell == Spell::Dispel && !self.bard_enfeebling_available || !spell_supported(spell) {
            return Some("This spell has no supported hostile pet recipient");
        }
        let Some(r) = selected(self) else {
            return Some("Select a living hostile pet");
        };
        if !reachable(self, r, 20.) {
            return Some("Approach the original pet within 20m and sight");
        }
        eligibility_view(self, r).and_then(|v| v.real_spell_blocker(spell))
    }
    pub(super) fn pet_dark_spell_blocker(
        &self,
        spell: crate::dark_magic::Spell,
    ) -> Option<&'static str> {
        if !spell.hostile() {
            return Some("This dark spell targets its caster");
        }
        let Some(r) = selected(self) else {
            return Some("Select a living hostile pet");
        };
        if !reachable(self, r, 20.) {
            return Some("Approach the original pet within 20m and sight");
        }
        eligibility_view(self, r).and_then(|v| v.dark_magic_cast_blocker(spell))
    }
}
#[cfg(test)]
fn damage(s: &mut State, r: Recipient, requested: u16, magic: bool) -> Result<u16, String> {
    damage_with_action(s, r, requested, magic, 0, AttackKind::Unknown, false)
}
#[cfg(test)]
fn damage_with_action(
    s: &mut State,
    r: Recipient,
    requested: u16,
    magic: bool,
    action: u16,
    attack: AttackKind,
    area: bool,
) -> Result<u16, String> {
    damage_inner(s, r, requested, magic, true, action, attack, area)
}
#[allow(clippy::too_many_arguments)]
#[cfg(test)]
fn damage_inner(
    s: &mut State,
    r: Recipient,
    requested: u16,
    magic: bool,
    give_tp: bool,
    action: u16,
    attack: AttackKind,
    area: bool,
) -> Result<u16, String> {
    Ok(damage_outcome_inner(s, r, requested, magic, give_tp, action, attack, area)?.actual)
}
#[allow(clippy::too_many_arguments)]
#[cfg(test)]
fn damage_outcome_inner(
    s: &mut State,
    r: Recipient,
    requested: u16,
    magic: bool,
    give_tp: bool,
    action: u16,
    attack: AttackKind,
    area: bool,
) -> Result<crate::puppetmaster_feedback::DamageOutcome, String> {
    damage_outcome_inner_v2(
        s,
        r,
        requested,
        magic,
        give_tp,
        action,
        attack,
        area,
        crate::puppetmaster_damage::DamageFlavor::Unknown,
        crate::puppetmaster_damage::PacketRole::Primary,
    )
}
#[allow(clippy::too_many_arguments)]
fn damage_with_action_v2(
    s: &mut State,
    r: Recipient,
    requested: u16,
    magic: bool,
    action: u16,
    attack: AttackKind,
    area: bool,
    flavor: crate::puppetmaster_damage::DamageFlavor,
    role: crate::puppetmaster_damage::PacketRole,
) -> Result<u16, String> {
    damage_inner_v2(
        s, r, requested, magic, true, action, attack, area, flavor, role,
    )
}
#[allow(clippy::too_many_arguments)]
fn damage_inner_v2(
    s: &mut State,
    r: Recipient,
    requested: u16,
    magic: bool,
    give_tp: bool,
    action: u16,
    attack: AttackKind,
    area: bool,
    flavor: crate::puppetmaster_damage::DamageFlavor,
    role: crate::puppetmaster_damage::PacketRole,
) -> Result<u16, String> {
    Ok(damage_outcome_inner_v2(
        s, r, requested, magic, give_tp, action, attack, area, flavor, role,
    )?
    .actual)
}
#[allow(clippy::too_many_arguments)]
fn damage_outcome_inner_v2(
    s: &mut State,
    r: Recipient,
    requested: u16,
    magic: bool,
    give_tp: bool,
    action: u16,
    attack: AttackKind,
    area: bool,
    flavor: crate::puppetmaster_damage::DamageFlavor,
    role: crate::puppetmaster_damage::PacketRole,
) -> Result<crate::puppetmaster_feedback::DamageOutcome, String> {
    let Some(p) = recipient_pet(s, r) else {
        return Ok(crate::puppetmaster_feedback::DamageOutcome::default());
    };
    let amount = if magic {
        p.magical_damage(requested)
    } else {
        crate::skillchains::scale(requested, p.incoming_physical_percent())
    };
    let amount = puppetmaster_actions::incoming_damage(s, p, amount, magic);
    let packet = crate::puppetmaster_damage::IncomingV2 {
        flavor,
        role,
        base: crate::puppetmaster_effects::Incoming {
            attack,
            event: s.clock.ticks().saturating_add(1),
            source: Some(Target::Friendly(Recipient::Player)),
            action,
            kind: if magic {
                crate::puppetmaster_effects::DamageKind::Magical
            } else {
                crate::puppetmaster_effects::DamageKind::Physical
            },
            amount,
            area,
            retaliation: false,
        },
    };
    #[cfg(test)]
    TEST_LAST_PLAYER_PET_PACKET.with(|observer| observer.set(Some(packet)));
    let outcome = pet_actions::apply_pet_damage_outcome_v2(s, p, packet)?;
    let actual = outcome.actual;
    if actual > 0 {
        let threat = damage_hate(s, actual);
        let p = match r {
            Recipient::HostilePet { .. } => s.pets.hostile_mut(),
            _ => s.pets.player_mut(),
        };
        if p.alive() {
            p.enmity_recipient(
                Recipient::Player,
                threat.saturating_mul(2).min(10000),
                threat.saturating_mul(6).min(10000),
            )?;
        }
        if p.alive() && give_tp {
            p.grant_tp(60);
        }
        if give_tp && p.remaining(Status::Bind) > 0 && s.tactical.skills.roll(50) {
            p.clear_status(Status::Bind);
        }
        s.battle.push(
            s.clock.ticks(),
            crate::battle::Kind::PetHit {
                pet: r,
                target: crate::pets::Target::Friendly(Recipient::Player),
                outgoing: false,
                amount: actual,
            },
        );
    }
    Ok(outcome)
}
impl Authority {
    pub(super) fn use_pet_weapon_skill(&mut self, id: Id) -> Result<bool, String> {
        if crate::ranged_weapon_skills::is_ranged(id) {
            return self.begin_pet_projectile(Some(id), false);
        }
        if self.state.pet_weapon_skill_blocker(id).is_some() || self.movement != Vec2::ZERO {
            return Ok(false);
        }
        let mut s = self.state.clone();
        let r = selected(&s).ok_or("Pet WS lost its admitted target")?;
        let pet = recipient_pet(&s, r).unwrap();
        let attacker = crate::physical::player(&s);
        let defender = pet_actions::fighter_with_effects(&s, pet)?;
        let (attacker, defender) = puppetmaster_feedback_actions::modify_pair(
            &mut s,
            Target::Friendly(Recipient::Player),
            Target::Friendly(r),
            AttackKind::Melee,
            attacker,
            defender,
        )?;
        let (attacker, defender) =
            puppetmaster_auxiliary_actions::physical_pair(&s, id, attacker, defender);
        let feedback_keys =
            puppetmaster_feedback_shared::capture_master_target(&mut s, Target::Friendly(r))?;
        let current = s.tactical.amount();
        let payment = s
            .samurai
            .weapon_skill_payment(current)
            .ok_or("Pet WS lacks paid TP")?;
        if payment.mode > 0
            && !s
                .samurai
                .accept_weapon_skill(payment, id, owner_id(r), pet.scene(), false)
        {
            return Err("Pet WS Samurai payment disagrees".into());
        }
        s.tactical.clear();
        s.tactical.weapon_skill_return(current - payment.cost);
        puppetmaster_auxiliary_shared::commit_recovery(&mut s)?;
        let delta = (s.player.position - pet.position())
            .xz()
            .normalize_or_zero();
        let frontal = delta.dot(Vec2::new(pet.heading().sin(), pet.heading().cos())) >= 0.5;
        let mut landed = false;
        let mut feedback_contact = false;
        let mut feedback_actual = 0u16;
        let strike_delay = s.weapon_skill_tp_delay();
        for hit in 0..crate::weapon_skills::definition(id).hits {
            if recipient_pet(&s, r).is_none() {
                break;
            }
            let out = crate::weapon_skills::resolve_hit(
                id,
                hit,
                payment.effective_tp,
                attacker,
                defender,
                Default::default(),
                &mut s.tactical.skills,
            );
            let base = crate::merits::weapon_skill_base(s.career, s.merits, out.defense.damage);
            let base = crate::merits::weapon_skill_damage(s.career, &mut s.merits, base);
            let requested =
                crate::samurai::overwhelm(s.career, s.samurai_rewards.merits(), base, frontal);
            let outcome = pet_defense::player_physical_impact_outcome_with_action_area(
                &mut s,
                r,
                requested,
                false,
                0x1000 + id.id(),
                id == Id::PupSpinningAttack,
            )?;
            let actual = outcome.actual;
            feedback_contact |= out.landed
                && (out.defense.defense.is_none() || out.defense.damage > 0)
                && !outcome.intercepted;
            feedback_actual = feedback_actual.saturating_add(actual);
            landed |= actual > 0;
            if actual > 0 && s.pets.hostile().alive() {
                s.pets.hostile_mut().grant_tp(60);
            }
            if out.landed {
                samurai_ws_tp(
                    (store_tp_bonus(&s), &mut s.tactical),
                    s.samurai,
                    crate::weapon_skills::tp_return(hit, strike_delay),
                );
            }
        }
        puppetmaster_toolkit_master_actions::master_ws_effect(
            &mut s,
            id,
            Target::Friendly(r),
            payment.effective_tp,
            feedback_contact,
            feedback_actual,
        )?;
        puppetmaster_auxiliary_actions::physical_effect(
            &mut s,
            id,
            Target::Friendly(r),
            payment.effective_tp,
            feedback_contact,
            feedback_actual,
        )?;
        if id == Id::LegacyWaspSting
            && landed
            && s.pets.hostile().alive()
            && s.pet_effects
                .apply_wasp(s.pets.hostile(), payment.effective_tp)
        {
            s.pets.hostile_mut().clear_status(Status::Poison);
        }
        if id == Id::ShieldBreak && landed {
            let resistance = 1 + u16::from(defender.level.saturating_sub(attacker.level));
            if let Some(ticks) = crate::weapon_skills::resolve_effect(
                payment.effective_tp,
                defender.immune,
                resistance,
                &mut s.tactical.skills,
            ) {
                s.pet_effects.apply_shield_break(pet, ticks);
            }
        }
        puppetmaster_feedback_shared::landed_master(
            &mut s,
            feedback_keys,
            id,
            feedback_actual,
            feedback_contact,
        )?;
        if !s.puppetmaster_feedback.adopted()
            && landed
            && s.weapon_skills.enabled()
            && crate::legacy_weapon_skills::index(id).is_none()
        {
            if let Some(crate::skillchains::Closing::Closed { chain }) =
                s.pet_effects.closing(pet, s.career, id)
            {
                s.skillchains.note_discovery(chain);
                let window = s.session_rules.burst_ticks();
                s.pet_effects.set_burst_window(pet, window);
            }
        }
        super::master_completion::instant_weapon_skill(
            &mut s,
            id,
            Target::Friendly(r),
            payment.cost,
            payment.effective_tp,
        )?;
        pet_actions::settle_lifecycle(&mut s)?;
        self.state = s;
        Ok(true)
    }
    pub(super) fn begin_pet_spell(&mut self, spell: Spell) -> Result<bool, String> {
        if self.state.pet_spell_blocker(spell).is_some() || self.movement != Vec2::ZERO {
            return Ok(false);
        }
        let mut s = self.state.clone();
        if paralyzed_attempt(&mut s, 0, crate::friendly_afflictions::Action::Spell) {
            self.state = s;
            return Ok(true);
        }
        let r = selected(&s).ok_or("Pet spell lost its admitted recipient")?;
        let cost = s.conserve_mp_cost_percent();
        s.thf.break_hide();
        if !s.real_magic.begin_costed(
            spell,
            Some(crate::practice::Opponent::Area(owner_id(r))),
            s.career,
            &mut s.magic.mana,
            cost,
        )? {
            return Ok(false);
        }
        // A newly paid pet-targeted spell supersedes any previous Fire
        // presentation receipt; this does not manufacture a pet Fire receipt.
        s.fire_witness.retire();
        let tempo_base = u32::from(s.real_magic.definition(spell).recast_ticks);
        bard_tempo_actions::paid_spell(
            &mut s,
            crate::bard_tempo::Channel::PlayerSpell(spell),
            tempo_base,
            spell as u16,
        )?;
        s.dark_knight.mark_sealed_cast(spell as u16, owner_id(r));
        s.special.quicken_paid_cast(&mut s.real_magic)?;
        let cast = s
            .real_magic
            .cast()
            .ok_or("Paid pet spell lacks a native cast")?;
        s.pets.bind_cast(PET_SPELL, spell as u16, cast.elapsed, r)?;
        self.state = s;
        Ok(true)
    }
    pub(super) fn begin_pet_projectile(
        &mut self,
        ws: Option<Id>,
        eagle: bool,
    ) -> Result<bool, String> {
        if self.state.pet_projectile_blocker(ws).is_some() || self.movement != Vec2::ZERO {
            return Ok(false);
        }
        let mut s = self.state.clone();
        let r = selected(&s).ok_or("Pet projectile lost its admitted recipient")?;
        puppetmaster_feedback_shared::capture_master_target(&mut s, Target::Friendly(r))?;
        let target = owner_id(r);
        let shot = crate::ranged_gear::shot(
            s.inventory.loadout.get(crate::loadout::Slot::Range),
            s.inventory.loadout.get(crate::loadout::Slot::Ammo),
            s.career,
        )?;
        let merits = s.ranger_rewards.merits();
        let ranger_channel =
            crate::ranger::eligible(s.career, crate::ranger::Ability::Sharpshot, merits);
        if eagle {
            if ws.is_some()
                || eligibility_view(&s, r).is_none_or(|v| {
                    v.ranger_ability_blocker(crate::ranger::Ability::EagleEyeShot)
                        .is_some()
                })
            {
                return Ok(false);
            }
            let ctx = crate::ranger::UseContext {
                ready: true,
                enemy: Some(target),
                launcher: crate::ranger::launcher(shot),
                ammunition: shot.consume.is_some_and(|i| s.inventory.count(i) > 0),
                scavenge_space: true,
                shared_special_recast: s.shared_special_recast(),
            };
            if s.ranger
                .begin(s.career, crate::ranger::Ability::EagleEyeShot, ctx, merits)
                .is_none()
            {
                return Ok(false);
            }
            if paralyzed_attempt(&mut s, 0, crate::friendly_afflictions::Action::Special) {
                self.state = s;
                return Ok(true);
            }
        }
        let shots = s.ranger.shot_count(
            s.career,
            shot,
            ws.is_some(),
            eagle,
            shot.consume.map_or(1, |i| s.inventory.count(i)),
        );
        if shots == 0 {
            return Ok(false);
        }
        let rapid = s.gear_chance(crate::gear_mods::Mod::RapidShot);
        let rapid = !eagle && rapid > 0 && s.tactical.skills.roll(rapid);
        let aim = if eagle {
            1
        } else {
            s.ranger.aim(
                s.career,
                crate::ranged_combat::aim_ticks(shot),
                merits,
                rapid,
            )
        };
        let mut paid_mask: u8 = 0;
        if let Some(item) = shot.consume {
            let recycle = crate::ranger::recycle_chance(s.career, merits).saturating_add(
                s.merits
                    .job_points
                    .gift_bonus(crate::job_points::modifier::RECYCLE, s.career)
                    .min(100) as u8,
            );
            for index in 0..shots {
                if recycle == 0 || !s.tactical.skills.roll(recycle) {
                    paid_mask |= 1 << index;
                }
            }
            for _ in 0..paid_mask.count_ones() {
                s.inventory.pay_projectile(item)?;
            }
        }
        let scene = s.area.as_ref().unwrap().binding().scene;
        if let Some(id) = ws {
            let current = s.tactical.amount();
            let p = s
                .samurai
                .weapon_skill_payment(current)
                .ok_or("Pet ranged WS lacks paid TP")?;
            if !s.ranged_weapon_skill.begin(id, p.effective_tp, shot)? {
                return Ok(false);
            }
            if crate::samurai::native_level(s.career) > 0
                && !s.samurai.accept_weapon_skill(p, id, target, scene, true)
            {
                return Err("Pet ranged WS Samurai payment disagrees".into());
            }
            s.tactical.clear();
            s.tactical.weapon_skill_return(current - p.cost);
            puppetmaster_auxiliary_shared::commit_recovery(&mut s)?;
        }
        if ranger_channel
            && !s.ranger.begin_channel(
                s.career, scene, target, shot, ws, eagle, shots, paid_mask, aim, merits,
            )
        {
            return Ok(false);
        }
        if !s.projectile.begin_with_aim(
            scene,
            target,
            shot,
            s.player.position,
            s.player.heading,
            aim,
        )? {
            return Ok(false);
        }
        s.pets.bind_cast(PET_PROJECTILE, 1, 0, r)?;
        self.state = s;
        Ok(true)
    }
}
fn caster_binding(s: &State, caster: u32) -> Option<crate::pets::CasterBinding> {
    s.pets.cast_bindings().find(|b| b.caster == caster)
}
fn pet_threshold(s: &State, pet: crate::pets::State, spell: Spell) -> u8 {
    let base = crate::control_magic::resist_threshold(
        crate::melee_skills::career_level(s.career),
        pet.level(),
    );
    let base = crate::control_magic::player_resist_threshold(
        spell,
        base,
        s.group1_merits.enfeebling_resist_bonus(),
    );
    (i16::from(base)
        + pet.recipient().map_or(0, |r| {
            super::bard_enfeebling_actions::threshold_bonus(s, Target::Friendly(r), spell)
        })
        + s.pet_effects.magic_resistance_bonus(pet, spell)
        + i16::try_from(pet.stat_penalty(crate::dark_magic::Stat::Intelligence) / 2).unwrap_or(0)
        + s.dark_seal_resistance_adjustment(spell, owner(pet))
        + s.elemental_seal_accuracy(spell as u16) as i16)
        .clamp(0, 95) as u8
}
fn owner(pet: crate::pets::State) -> u32 {
    match pet.owner() {
        Some(Owner::Hostile(owner)) => owner,
        _ => 0,
    }
}
pub(super) fn undead(pet: crate::pets::State) -> bool {
    pet.native().is_some_and(|r| {
        matches!(
            r.id,
            31 | 80 | 81 | 82 | 91 | 92 | 97 | 98 | 105 | 117 | 118 | 119
        )
    })
}
fn apply_spell(
    s: &mut State,
    r: Recipient,
    spell: Spell,
    action: u16,
    area: bool,
) -> Result<bool, String> {
    let Some(pet) = recipient_pet(s, r) else {
        return Ok(false);
    };
    if !reachable(s, r, 20.) {
        return Ok(false);
    }
    let control = spell.control() && !crate::complete_magic::contains(spell);
    let immune = undead(pet)
        && matches!(
            spell,
            Spell::Drain | Spell::Aspir | Spell::Sleep | Spell::SleepII
        );
    let mut control_roll = 0;
    let divisor = if immune {
        0
    } else if control {
        let threshold = pet_threshold(s, pet, spell);
        let roll = s.tactical.skills.percentile();
        control_roll = u16::from(roll);
        crate::control_magic::resist_divisor(roll, threshold)
    } else {
        let adjustment =
            super::bard_enfeebling_actions::threshold_bonus(s, Target::Friendly(r), spell)
                + s.pet_effects.magic_resistance_bonus(pet, spell)
                + i16::try_from(pet.stat_penalty(crate::dark_magic::Stat::Intelligence) / 2)
                    .unwrap_or(0)
                + s.dark_seal_resistance_adjustment(spell, owner(pet))
                + s.elemental_seal_accuracy(spell as u16) as i16
                + pet.source_actor().map_or(0, |actor| {
                    crate::campaign_magic::elemental_resistance_adjustment(actor, spell)
                });
        crate::campaign_magic::resistance_divisor_with_adjustment(
            s.clock.ticks(),
            spell,
            owner(pet),
            crate::melee_skills::career_level(s.career),
            pet.level(),
            adjustment,
        )
    };
    // A full resist still completes its paid channel.
    if divisor == 0 {
        return Ok(true);
    }
    let ticks = if crate::complete_magic::contains(spell) {
        (crate::complete_magic::duration(spell) / u32::from(divisor)).min(u32::from(u16::MAX))
            as u16
    } else if spell.control() {
        crate::control_magic::duration(spell) / u16::from(divisor)
    } else {
        0
    };
    let status = match spell {
        Spell::Sleep | Spell::SleepII | Spell::Repose => Some((Status::Sleep, 1)),
        Spell::Bind => Some((Status::Bind, 1)),
        Spell::Slow | Spell::SlowII => Some((Status::Slow, 20)),
        Spell::Paralyze | Spell::ParalyzeII => Some((Status::Paralyze, 20)),
        Spell::Blind => Some((Status::Blind, 10)),
        Spell::BlindII => Some((Status::Blind, 30)),
        Spell::Flash => Some((Status::Blind, 50)),
        Spell::Silence => Some((Status::Silence, 1)),
        Spell::Stun => Some((Status::Stun, 1)),
        Spell::Poison | Spell::PoisonII => {
            Some((Status::Poison, crate::control_magic::entry(spell).potency))
        }
        _ => None,
    };
    if let Some((status, power)) = status {
        if status == Status::Sleep {
            return Ok(pet_actions::apply_sleep(s, r, spell, ticks, power));
        }
        if status == Status::Poison && !s.pet_effects.prepare_poison(pet, power) {
            return Ok(false);
        }
        return Ok(s.pets.hostile_mut().apply_status(status, ticks, power));
    }
    if spell == Spell::Gravity {
        return Ok(s.pets.hostile_mut().apply_gravity(ticks));
    }
    if matches!(
        spell,
        Spell::Burn | Spell::Frost | Spell::Choke | Spell::Rasp | Spell::Shock | Spell::Drown
    ) {
        return Ok(s
            .pet_effects
            .apply_elemental(pet, spell, u16::from(divisor)));
    }
    if matches!(
        spell,
        Spell::Dia | Spell::DiaII | Spell::DiaIII | Spell::Bio | Spell::BioII | Spell::BioIII
    ) {
        let first = match spell {
            Spell::Bio => 5,
            Spell::BioII => 10,
            Spell::BioIII => 15,
            _ => 1,
        };
        let first = puppetmaster_feedback_shared::spell_power(s, Target::Friendly(r), spell, first);
        let actual = damage_with_action_v2(
            s,
            r,
            first,
            true,
            action,
            AttackKind::Spell,
            area,
            crate::puppetmaster_damage_catalog::spell(spell),
            crate::puppetmaster_damage::PacketRole::Primary,
        )?;
        let applied = s.pets.hostile_mut().apply_dot(spell, u16::from(divisor));
        return Ok(applied || actual > 0);
    }
    if spell == Spell::Dispel {
        return Ok(s.bard_enfeebling_available
            && super::bard_enfeebling_actions::dispel_target(
                s,
                Target::Friendly(r),
                control_roll,
            ));
    }
    if spell == Spell::Aspir {
        let power = puppetmaster_feedback_shared::spell_power(s, Target::Friendly(r), spell, 30);
        let amount = (power / u16::from(divisor))
            .min(pet.mp())
            .min(s.resource_caps().mp.saturating_sub(s.magic.mana));
        if amount > 0 && s.pets.hostile_mut().spend_mp(amount) {
            s.magic.mana += amount;
            return Ok(true);
        }
        return Ok(false);
    }
    let foe = pet_actions::fighter_with_effects(s, pet)?.stats;
    let base = if spell == Spell::Drain {
        100
    } else if let Some(damage) =
        crate::spell_power::damage(spell as u16, s.player_attributes(), foe)
    {
        damage
    } else if crate::complete_magic::contains(spell) {
        crate::complete_magic::entry(spell).potency
    } else {
        crate::campaign_magic::entry(spell).potency
    };
    let base = s.spell_magic_atk_potency(spell, base);
    let base = puppetmaster_feedback_shared::burst(s, Target::Friendly(r), spell)
        .map_or(base, |(_, n)| crate::skillchains::scale(base, n));
    let actual = damage_with_action_v2(
        s,
        r,
        base / u16::from(divisor),
        true,
        action,
        AttackKind::Spell,
        area,
        crate::puppetmaster_damage_catalog::spell(spell),
        crate::puppetmaster_damage::PacketRole::Primary,
    )?;
    if spell == Spell::Drain && actual > 0 {
        let before = s.health.hp;
        s.health.heal_for_cap(actual, s.resource_caps().hp);
        player_healed(s, s.health.hp.saturating_sub(before))?;
        mirror_player_hp(s)?;
    }
    if actual > 0 {
        s.party_battle.player_hit(actual);
    }
    Ok(actual > 0)
}
pub(super) fn resolve_pending_pet_spell(
    s: &mut State,
    cast: crate::real_magic::Cast,
) -> Result<bool, String> {
    let Some(binding) = caster_binding(s, PET_SPELL) else {
        return Ok(false);
    };
    let valid = binding.spell == cast.spell as u16
        && cast.target == Some(crate::practice::Opponent::Area(owner_id(binding.recipient)))
        && binding.elapsed <= cast.elapsed
        && recipient_pet(s, binding.recipient).is_some();
    let hit = if valid {
        s.pets
            .hostile_mut()
            .enmity_recipient(Recipient::Player, 1, 0)?;
        let pet = recipient_pet(s, binding.recipient).unwrap();
        let hit = apply_spell(
            s,
            binding.recipient,
            primary_effect(cast.spell),
            0x2000 + cast.spell as u16,
            area_spell(cast.spell),
        )?;
        if area_spell(cast.spell) {
            apply_area_native(s, pet.position(), cast.spell)? || hit
        } else {
            hit
        }
    } else {
        false
    };
    let master = super::master_completion::pending(s);
    if s.real_magic.resolve(hit)? {
        if let Some(action) = master {
            super::wyvern_actions::master_completed(s, action)?;
        }
    }
    s.dark_knight.clear_sealed_cast();
    s.spend_elemental_seal(cast.spell as u16);
    s.tactical.abilities.clear_sealed_cast(0);
    s.pets.clear_cast(PET_SPELL);
    pet_actions::settle_lifecycle(s)?;
    Ok(true)
}
fn mirror_player_hp(s: &mut State) -> Result<(), String> {
    if let Some(r) = &mut s.practice {
        r.player_hp = s.health.hp;
    }
    for mut r in s.combat_rounds().into_iter().flatten() {
        r.player_hp = s.health.hp;
        store_control_round(s, r)?;
    }
    Ok(())
}
pub(super) fn normal_melee_magic_bonus(
    s: &mut State,
    r: Recipient,
    actual_physical: u16,
) -> Result<u16, String> {
    if actual_physical == 0 {
        return Ok(0);
    }
    let Some(pet) = recipient_pet(s, r) else {
        return Ok(0);
    };
    let mut actual = 0u16;
    let native = s.real_magic.effects.enspell_damage(0);
    let ward = s.summoner_wards.enspell_damage(0);
    let spell = if ward > native {
        Some(Spell::Enthunder)
    } else {
        s.real_magic.effects.enspell_spell(0)
    };
    if let Some(spell) = spell {
        let tier2 = crate::support_magic::is_enspell_ii(spell);
        let initial = s
            .practice
            .is_some_and(|round| round.player_swing.is_some_and(|elapsed| elapsed <= 15));
        if !tier2 || initial {
            let raw = native.max(ward);
            let div = crate::campaign_magic::resistance_divisor_with_adjustment(
                s.clock.ticks(),
                spell,
                owner(pet),
                crate::melee_skills::career_level(s.career),
                pet.level(),
                super::bard_enfeebling_actions::threshold_bonus(s, Target::Friendly(r), spell)
                    + s.pet_effects.magic_resistance_bonus(pet, spell)
                    + pet.source_actor().map_or(0, |actor| {
                        crate::campaign_magic::elemental_resistance_adjustment(actor, spell)
                    }),
            );
            if div > 0 {
                actual = actual.saturating_add(damage_inner_v2(
                    s,
                    r,
                    raw / u16::from(div),
                    true,
                    false,
                    0x4000 + spell as u16,
                    AttackKind::Unknown,
                    false,
                    crate::puppetmaster_damage_catalog::spell(spell),
                    crate::puppetmaster_damage::PacketRole::Additional,
                )?);
                if tier2 && recipient_pet(s, r).is_some() {
                    s.pet_effects.apply_enspell_weakness(pet, spell);
                }
            }
        }
    }
    if recipient_pet(s, r).is_some() {
        let raw = s
            .real_magic
            .complete_effects()
            .at(0, crate::complete_magic::slot(Spell::Auspice))
            .map_or(0, |e| e.strength);
        if raw > 0 {
            actual = actual.saturating_add(damage_inner_v2(
                s,
                r,
                raw,
                true,
                false,
                0x4000 + Spell::Auspice as u16,
                AttackKind::Unknown,
                false,
                crate::puppetmaster_damage_catalog::spell(Spell::Auspice),
                crate::puppetmaster_damage::PacketRole::Additional,
            )?);
        }
    }
    Ok(actual)
}
pub(super) fn tick_pet_projectile(s: &mut State) -> Result<bool, String> {
    let master = super::master_completion::pending(s);
    let Some(binding) = caster_binding(s, PET_PROJECTILE) else {
        return Ok(false);
    };
    if !s.projectile.aiming() || recipient_pet(s, binding.recipient).is_none() {
        cancel_channel(s, PET_PROJECTILE);
        return Ok(true);
    }
    let p = s
        .projectile
        .pending()
        .ok_or("Pet projectile receipt lacks paid projectile")?;
    if s.health.hp == 0
        || s.player_asleep()
        || s.moving
        || s.player.motion.airborne()
        || s.player.position.distance_squared(p.start) > 0.0001
        || !reachable(
            s,
            binding.recipient,
            crate::ranged_combat::maximum_range(p.shot.class),
        )
    {
        cancel_channel(s, PET_PROJECTILE);
        return Ok(true);
    }
    let ws = s.ranged_weapon_skill.pending();
    let released = s.projectile.tick();
    if released.is_none() {
        let elapsed = projectile_elapsed(s);
        s.pets.advance_cast(PET_PROJECTILE, 1, elapsed);
        return Ok(true);
    }
    let channel = s.ranger.channel();
    let pet = recipient_pet(s, binding.recipient).unwrap();
    let defender = pet_actions::fighter_with_effects(s, pet)?;
    let distance = pet.position().distance(s.player.position);
    let mut attacker = crate::ranged_combat::player(s, p.shot);
    if let Some(ch) = channel {
        attacker.attack = ch.ranged_attack(attacker.attack);
        attacker.accuracy = ch.accuracy(attacker.accuracy);
        s.projectile
            .set_aftershot(ch.aftershot(crate::ranged_combat::RETURN_TICKS))?;
    }
    let (attacker, defender) = puppetmaster_feedback_shared::master_ranged_pair(
        s,
        Target::Friendly(binding.recipient),
        attacker,
        defender,
    )?;
    let policy = crate::ranged_combat::Policy {
        ignore_distance_accuracy: channel.is_some_and(|ch| ch.sharp()),
        ignore_positive_level: channel.is_some_and(|ch| ch.flashy()),
        eagle_eye: channel.is_some_and(|ch| ch.eagle()),
        critical_damage: if ws.is_none() { s.dead_aim() } else { 0 },
        true_shot: s.true_shot(),
    };
    let feedback_keys = if ws.is_some() {
        puppetmaster_feedback_shared::capture_master_target(s, Target::Friendly(binding.recipient))?
    } else {
        None
    };
    let mut feedback_actual = 0u16;
    let mut feedback_contact = false;
    let mut attempted = 0u8;
    let mut successful_paid = None;
    concealment_actions::shed(
        s,
        // Whether Camouflage holds is rolled with the shot, below.
        if channel.is_some_and(|c| c.camouflage()) {
            concealment_actions::Shed::Quiet
        } else {
            concealment_actions::Shed::Detectable
        },
    );
    for index in 0..channel.map_or(1, |ch| ch.shots) {
        if recipient_pet(s, binding.recipient).is_none() {
            break;
        }
        attempted |= 1 << index;
        let mut out = if let Some((id, tp)) = ws {
            crate::ranged_weapon_skills::resolve_ranger(
                id,
                tp,
                attacker,
                defender,
                distance,
                Default::default(),
                policy,
                &mut s.tactical.skills,
            )
        } else {
            crate::ranged_combat::resolve_ranger(
                attacker,
                defender,
                distance,
                Default::default(),
                None,
                0,
                policy,
                &mut s.tactical.skills,
            )
        };
        if ws.is_some() {
            let base = crate::merits::weapon_skill_base(s.career, s.merits, out.damage);
            out.damage = crate::merits::weapon_skill_damage(s.career, &mut s.merits, base);
        }
        let feedback_outcome = damage_outcome_inner_v2(
            s,
            binding.recipient,
            out.damage,
            false,
            true,
            ws.map_or_else(
                || {
                    if channel.is_some_and(|ch| ch.eagle()) {
                        crate::native_recipient_packets::ACTION_PLAYER_EAGLE
                    } else {
                        2
                    }
                },
                |(id, _)| 0x1000 + id.id(),
            ),
            if ws.is_some() {
                AttackKind::Special
            } else {
                AttackKind::Ranged
            },
            false,
            crate::puppetmaster_damage_catalog::weapon_family(p.shot.skill),
            crate::puppetmaster_damage::PacketRole::Primary,
        )?;
        let actual = feedback_outcome.actual;
        feedback_actual = feedback_actual.saturating_add(actual);
        feedback_contact |=
            out.hit && (out.defense.is_none() || out.damage > 0) && !feedback_outcome.intercepted;
        if actual > 0 {
            s.party_battle.player_hit(actual);
        }
        if out.hit && successful_paid.is_none() {
            successful_paid = Some(channel.is_none_or(|ch| ch.paid_mask & (1 << index) != 0));
        }
        if let Some((_, _)) = ws {
            if out.hit {
                samurai_ws_tp(
                    (store_tp_bonus(s), &mut s.tactical),
                    s.samurai,
                    crate::ranged_weapon_skills::tp_return(p.shot),
                );
            }
        } else if !channel.is_some_and(|ch| ch.eagle()) {
            samurai_normal_tp(
                (store_tp_bonus(s), &mut s.tactical),
                s.samurai,
                true,
                actual,
                p.shot.delay(),
                0,
            );
        }
        if ws.is_none() && !channel.is_some_and(|ch| ch.eagle()) && actual > 0 {
            s.tactical.skills.train(s.career, p.shot.skill, pet.level());
        }
        if !out.hit {
            break;
        }
    }
    if let Some((id, _)) = ws {
        puppetmaster_feedback_shared::landed_master(
            s,
            feedback_keys,
            id,
            feedback_actual,
            feedback_contact,
        )?;
    }
    if !s.puppetmaster_feedback.adopted() && successful_paid.is_some() {
        if let Some((id, _)) = ws {
            if let Some(crate::skillchains::Closing::Closed { chain }) =
                s.pet_effects.closing(pet, s.career, id)
            {
                s.skillchains.note_discovery(chain);
                let window = s.session_rules.burst_ticks();
                s.pet_effects.set_burst_window(pet, window);
            }
        }
    }
    if let Some(ch) = channel {
        let camo_kept = !ch.camouflage() || s.tactical.skills.roll(50);
        if !camo_kept {
            concealment_actions::shed(s, concealment_actions::Shed::Detectable);
        }
        let refund = s.ranger.complete_channel(
            ch,
            successful_paid.is_some(),
            camo_kept,
            successful_paid.unwrap_or(false),
        );
        if let Some(item) = p.shot.consume {
            let spent = (ch.paid_mask & attempted).count_ones() as u8;
            s.ranger
                .remember_spent(s.career, item, spent.saturating_sub(refund));
            if refund > 0
                && !ranger_actions::restore_ranger_ammo(s, item)
                && !s.ranger.owe_ammo(item)
            {
                return Err("Pet projectile cannot retain paid Unlimited Shot refund".into());
            }
        }
    }
    if let Some(action) = master {
        super::wyvern_actions::master_completed(s, action)?;
    }
    s.ranged_weapon_skill.clear();
    s.samurai.clear_payment();
    s.pets.clear_cast(PET_PROJECTILE);
    pet_actions::settle_lifecycle(s)?;
    Ok(true)
}
fn projectile_elapsed(s: &State) -> u16 {
    let aim = s.ranger.channel().map_or_else(
        || {
            s.projectile
                .pending()
                .map_or(0, |p| crate::ranged_combat::aim_ticks(p.shot))
        },
        |ch| ch.aim,
    );
    aim.saturating_sub(s.projectile.remaining())
}
impl Authority {
    pub(super) fn begin_pet_dark_spell(
        &mut self,
        spell: crate::dark_magic::Spell,
    ) -> Result<bool, String> {
        if self.state.pet_dark_spell_blocker(spell).is_some() || self.movement != Vec2::ZERO {
            return Ok(false);
        }
        let mut s = self.state.clone();
        if paralyzed_attempt(&mut s, 0, crate::friendly_afflictions::Action::Spell) {
            self.state = s;
            return Ok(true);
        }
        let r = selected(&s).ok_or("Pet dark spell lost its admitted recipient")?;
        let Recipient::HostilePet { owner, generation } = r else {
            return Ok(false);
        };
        let scene = s.area.as_ref().unwrap().binding().scene;
        let sealed = s.dark_knight.consume_dark_seal(s.career, true);
        if !s.dark_magic.begin_pet(
            s.career,
            spell,
            crate::dark_magic::CastContext {
                ready: true,
                mana: s.magic.mana,
                scene,
                target: Some(owner),
                sealed,
            },
            owner,
            generation,
        ) {
            return Ok(false);
        }
        s.magic.mana -= spell.definition().mp;
        bard_tempo_actions::paid_spell(
            &mut s,
            crate::bard_tempo::Channel::Dark(spell),
            u32::from(spell.definition().recast_ticks),
            spell.definition().spell_id,
        )?;
        dark_magic_actions::hurry(&mut s, spell)?;
        if let Some(round) = &mut s.practice {
            round.player_swing = None;
        }
        s.pets.clear_cast(u32::MAX);
        s.pets.bind_cast(PET_DARK, spell as u16, 0, r)?;
        self.state = s;
        Ok(true)
    }
}
fn synchronize_transfers(s: &mut State) {
    let Some((scene, owner, generation)) = s.dark_magic.transfer_pet_source() else {
        s.pets.hostile_mut().clear_stat_absorbs();
        return;
    };
    let pet = s.pets.hostile();
    let valid = pet.alive()
        && pet.placed()
        && pet.owner() == Some(Owner::Hostile(owner))
        && pet.generation() == generation
        && pet.scene() == scene;
    if !valid {
        s.dark_magic.clear_transfers();
        s.pets.hostile_mut().clear_stat_absorbs();
        return;
    }
    s.pets.hostile_mut().clear_stat_absorbs();
    for stat in crate::dark_magic::Stat::EVERY {
        let amount = s.dark_magic.stat_bonus(stat);
        let ticks = s.dark_magic.stat_remaining(stat);
        if amount > 0 {
            s.pets.hostile_mut().apply_stat_absorb(stat, amount, ticks);
        }
    }
}
pub(super) fn tick_pet_dark_magic(s: &mut State, spell_clock: bool) -> Result<bool, String> {
    let master = super::master_completion::pending(s);
    let Some((owner, generation)) = s.dark_magic.cast_pet_target() else {
        return Ok(false);
    };
    let r = Recipient::HostilePet { owner, generation };
    let binding = caster_binding(s, PET_DARK);
    if binding.is_none_or(|b| b.recipient != r)
        || !reachable(s, r, 20.)
        || s.moving
        || s.player_asleep()
        || s.afflictions.silenced(0)
        || s.party_battle.traits_extra.petrified(0)
        || s.player.motion.airborne()
    {
        cancel_channel(s, PET_DARK);
    }
    let impact = s
        .dark_magic
        .tick_with_clock(s.career, s.health.hp > 0, s.paused, spell_clock);
    let Some(impact) = impact else {
        if let Some(cast) = s.dark_magic.cast() {
            s.pets.advance_cast(
                PET_DARK,
                cast.spell as u16,
                cast.spell
                    .definition()
                    .cast_ticks
                    .saturating_sub(cast.remaining),
            );
        }
        synchronize_transfers(s);
        return Ok(true);
    };
    let base_max_hp = s
        .resource_caps()
        .hp
        .saturating_sub(s.dark_magic.max_hp_bonus());
    let pet = recipient_pet(s, r);
    let valid = pet.is_some() && reachable(s, r, 20.) && s.health.hp > 0;
    let immune = pet.is_some_and(undead) && impact.spell == crate::dark_magic::Spell::DrainII;
    let threshold = (i16::from(
        pet.map_or(0, |p| {
            crate::control_magic::resist_threshold(
                crate::melee_skills::career_level(s.career),
                p.level(),
            )
        })
        .saturating_add(if impact.sealed {
            crate::dark_magic::DARK_SEAL_ACCURACY as u8
        } else {
            0
        }),
    ) + super::magic_skill_penalty(s, impact.spell.definition().spell_id)
        + super::bard_enfeebling_actions::dark_bonus(s, Target::Friendly(r), impact.spell))
    .clamp(0, 95) as u8;
    let divisor = if !valid || immune {
        0
    } else {
        crate::control_magic::resist_divisor(s.tactical.skills.percentile(), threshold)
    };
    let mut amount = 0;
    if divisor > 0 {
        let p = pet.unwrap();
        amount = if let Some(stat) = impact.spell.stat() {
            let f = pet_actions::fighter_with_effects(s, p)?;
            if stat == crate::dark_magic::Stat::Accuracy {
                f.accuracy
            } else {
                f.stats.0[stat as usize].saturating_sub(1)
            }
        } else if impact.spell == crate::dark_magic::Spell::AbsorbTp {
            p.tp()
                .min(crate::tactical::MAX_TP.saturating_sub(s.tactical.amount()))
                / u16::from(divisor)
        } else {
            damage_with_action_v2(
                s,
                r,
                puppetmaster_feedback_shared::spell_power(
                    s,
                    Target::Friendly(r),
                    Spell::Drain,
                    impact.spell.potency(s.career),
                ) / u16::from(divisor),
                true,
                0x3000 + impact.spell as u16,
                AttackKind::Spell,
                false,
                crate::puppetmaster_damage_catalog::spell(Spell::Drain),
                crate::puppetmaster_damage::PacketRole::Primary,
            )?
        };
    }
    let landing = s.dark_magic.resolve(
        impact,
        s.career,
        crate::dark_magic::Resolution {
            landed: divisor > 0,
            partial_resist: divisor > 1,
            amount,
            missing_hp: base_max_hp.saturating_sub(s.health.hp),
            base_max_hp,
        },
    );
    if valid && s.pets.hostile().alive() {
        s.pets
            .hostile_mut()
            .enmity_recipient(Recipient::Player, 1, 0)?;
    }
    if let Some(result) = landing {
        match impact.spell {
            crate::dark_magic::Spell::AbsorbTp => {
                if result.amount > 0 && s.pets.hostile_mut().spend_tp(result.amount) {
                    s.tactical.weapon_skill_return(result.amount);
                }
            }
            crate::dark_magic::Spell::DrainII if result.amount > 0 => {
                let before = s.health.hp;
                s.health.heal_for_cap(result.healing, s.resource_caps().hp);
                player_healed(s, s.health.hp.saturating_sub(before))?;
                s.party_battle.player_hit(result.amount);
                mirror_player_hp(s)?;
            }
            _ => {}
        }
    }
    if landing.is_some() {
        super::train_magic(s, impact.spell.definition().spell_id, None);
        if let Some(action) = master {
            super::wyvern_actions::master_completed(s, action)?;
        }
    }
    s.pets.clear_cast(PET_DARK);
    synchronize_transfers(s);
    pet_actions::settle_lifecycle(s)?;
    Ok(true)
}
pub(super) fn cancel_checkpoint_channel(cp: &mut Checkpoint, caster: u32) {
    match caster {
        PET_SPELL => {
            cp.real_magic.interrupt();
            cp.dark_knight.clear_sealed_cast();
            cp.tactical.abilities.clear_sealed_cast(0);
        }
        PET_PROJECTILE => {
            cp.projectile.cancel();
            cp.ranged_weapon_skill.clear();
            cp.ranger.clear_channel();
            cp.samurai.clear_payment();
        }
        PET_DARK => {
            cp.dark_magic.cancel();
        }
        _ => return,
    }
    cp.pets.clear_cast(caster);
}
pub(super) fn cancel_channel(s: &mut State, caster: u32) {
    match caster {
        PET_SPELL => {
            s.real_magic.interrupt();
            s.dark_knight.clear_sealed_cast();
            s.tactical.abilities.clear_sealed_cast(0);
        }
        PET_PROJECTILE => {
            s.projectile.cancel();
            s.ranged_weapon_skill.clear();
            s.ranger.clear_channel();
            s.samurai.clear_payment();
        }
        PET_DARK => {
            s.dark_magic.cancel();
        }
        _ => return,
    }
    s.pets.clear_cast(caster);
}
pub(super) fn reconcile(s: &mut State) {
    let bindings: Vec<_> = s
        .pets
        .cast_bindings()
        .filter(|b| matches!(b.caster, PET_SPELL | PET_PROJECTILE | PET_DARK))
        .collect();
    for b in bindings {
        let elapsed = match b.caster {
            PET_SPELL => s
                .real_magic
                .cast()
                .filter(|c| {
                    c.spell as u16 == b.spell
                        && c.target == Some(crate::practice::Opponent::Area(owner_id(b.recipient)))
                })
                .map(|c| c.elapsed),
            PET_PROJECTILE => s
                .projectile
                .pending()
                .filter(|p| {
                    s.projectile.aiming() && p.target == owner_id(b.recipient) && b.spell == 1
                })
                .map(|_| projectile_elapsed(s)),
            PET_DARK => s
                .dark_magic
                .cast()
                .filter(|c| {
                    c.spell as u16 == b.spell
                        && s.dark_magic.cast_pet_target()
                            == match b.recipient {
                                Recipient::HostilePet { owner, generation } => {
                                    Some((owner, generation))
                                }
                                _ => None,
                            }
                })
                .map(|c| c.spell.definition().cast_ticks.saturating_sub(c.remaining)),
            _ => None,
        };
        match elapsed {
            Some(elapsed) if s.health.hp != 0 && recipient_pet(s, b.recipient).is_some() => {
                s.pets.advance_cast(b.caster, b.spell, elapsed);
            }
            _ => cancel_channel(s, b.caster),
        }
    }
    if s.dark_magic.cast_pet_target().is_some() && caster_binding(s, PET_DARK).is_none() {
        s.dark_magic.cancel();
    }
    synchronize_transfers(s);
    s.pet_effects.reconcile(s.pets);
}
pub(super) fn validate_checkpoint(cp: &Checkpoint) -> Result<(), String> {
    let scene = cp.pets.hostile().scene();
    for b in cp
        .pets
        .cast_bindings()
        .filter(|b| matches!(b.caster, PET_SPELL | PET_PROJECTILE | PET_DARK))
    {
        let Recipient::HostilePet { owner, generation } = b.recipient else {
            return Err("Paid player pet offense lacks hostile pet identity".into());
        };
        let pet = cp.pets.hostile();
        if !pet.alive()
            || !pet.placed()
            || pet.owner() != Some(Owner::Hostile(owner))
            || pet.generation() != generation
            || pet.scene() != scene
            || cp.health.hp == 0
        {
            return Err("Paid pet offense source/recipient is stale".into());
        }
        match b.caster {
            PET_SPELL => {
                let cast = cp
                    .real_magic
                    .cast()
                    .ok_or("Pet spell receipt lacks native paid cast")?;
                if !spell_supported(cast.spell)
                    || cast.spell as u16 != b.spell
                    || cast.elapsed != b.elapsed
                    || cast.target != Some(crate::practice::Opponent::Area(owner))
                {
                    return Err("Pet spell receipt differs from paid cast".into());
                }
            }
            PET_PROJECTILE => {
                let p = cp
                    .projectile
                    .pending()
                    .ok_or("Pet ranged receipt lacks paid projectile")?;
                let aim = cp
                    .ranger
                    .channel()
                    .map_or_else(|| crate::ranged_combat::aim_ticks(p.shot), |c| c.aim);
                if !cp.projectile.aiming()
                    || p.scene != scene
                    || p.target != owner
                    || b.spell != 1
                    || b.elapsed != aim.saturating_sub(cp.projectile.remaining())
                {
                    return Err("Pet ranged receipt differs from paid projectile".into());
                }
            }
            PET_DARK => {
                let cast = cp
                    .dark_magic
                    .cast()
                    .ok_or("Pet dark receipt lacks paid cast")?;
                if cp.dark_magic.cast_pet_target() != Some((owner, generation))
                    || cast.spell as u16 != b.spell
                    || cast.scene != scene
                    || b.elapsed
                        != cast
                            .spell
                            .definition()
                            .cast_ticks
                            .saturating_sub(cast.remaining)
                {
                    return Err("Pet dark receipt differs from typed paid cast".into());
                }
            }
            _ => unreachable!(),
        }
    }
    if cp.dark_magic.cast_pet_target().is_some()
        && !cp.pets.cast_bindings().any(|b| b.caster == PET_DARK)
    {
        return Err("Typed pet dark cast lacks captured recipient receipt".into());
    }
    if crate::dark_magic::Stat::EVERY
        .into_iter()
        .any(|stat| cp.pets.player().stat_remaining(stat) > 0)
    {
        return Err("Player pet Absorb penalty lacks actual NPC transfer provenance".into());
    }
    let p = cp.pets.hostile();
    if let Some((source, owner, generation)) = cp.dark_magic.transfer_pet_source() {
        if source != scene
            || !p.alive()
            || p.owner() != Some(Owner::Hostile(owner))
            || p.generation() != generation
        {
            return Err("Dark transfer lost its actual pet source".into());
        }
        for stat in crate::dark_magic::Stat::EVERY {
            if p.stat_remaining(stat) != cp.dark_magic.stat_remaining(stat)
                || p.stat_penalty(stat) != cp.dark_magic.stat_bonus(stat)
            {
                return Err("Pet penalty differs from its paid Dark Magic transfer".into());
            }
        }
    } else if crate::dark_magic::Stat::EVERY
        .into_iter()
        .any(|stat| p.stat_remaining(stat) != 0)
    {
        return Err("Pet stat penalty lacks paid typed source".into());
    }
    cp.pet_effects
        .validate_career(cp.pets, cp.career, cp.weapon_skills.enabled())?;
    for id in cp.pet_effects.previous_weapon_skills() {
        validate_earned_predecessor(cp, id)?;
    }
    if cp.pet_effects.wasp_remaining(p) > 0 {
        validate_earned_predecessor(cp, Id::LegacyWaspSting)?;
    }
    Ok(())
}
/// Area spells use the actual admitted pet center. Native enemies inside that
/// authored radius are independent real recipients; the owner's position/HP is
/// never used as a substitute for the pet's position/HP.
fn apply_area_native(s: &mut State, center: Vec3, spell: Spell) -> Result<bool, String> {
    super::area_targets::gather(s, center, 10., 0)?;
    let mut handled = false;
    let effect = primary_effect(spell);
    for mut round in s.combat_rounds().into_iter().flatten() {
        if !round.active() {
            continue;
        }
        let id = round.opponent.npc_id();
        let Some(position) = control_position(s, id) else {
            continue;
        };
        if position.distance_squared(center) > 100.
            || s.collision
                .segment_hit(center + Vec3::Y, position + Vec3::Y)
                .is_some()
        {
            continue;
        }
        let merit = if effect.enfeebling_control() {
            i16::from(s.group1_merits.enfeebling_resist_bonus())
        } else {
            0
        };
        let bonus =
            merit + super::bard_enfeebling_actions::threshold_bonus(s, Target::Enemy(id), effect);
        let control = super::magic_landing(s, effect as u16, round, bonus, false);
        let div = if spell.area_damage() {
            let resistance = crate::complete_magic::resistance_adjustment(
                s.real_magic.complete_effects(),
                id,
                spell,
            );
            let bonus = super::weakened_accuracy(id, spell, resistance)
                + super::bard_enfeebling_actions::threshold_bonus(s, Target::Enemy(id), spell);
            let landing = super::magic_landing(s, spell as u16, round, bonus, false);
            super::nuke_divisor(s, spell as u16, id, landing)
        } else if crate::control_magic::undead(round)
            && matches!(effect, Spell::Sleep | Spell::SleepII)
        {
            0
        } else {
            super::magic_divisor(s, control)
        };
        let mut actual = 0;
        if div > 0 {
            if spell.area_damage() {
                let raw = s.spell_magic_atk_potency(spell, s.spell_damage_base(spell, round));
                let raw = s.magic_damage_on(spell as u16, id, raw, false);
                let raw = if s.maat_opponent(id) {
                    s.maat.magic_damage(raw)
                } else {
                    raw
                };
                let before = round.enemy_hp;
                round.elemental_spell(raw / u16::from(div));
                actual = before.saturating_sub(round.enemy_hp);
            } else {
                if effect == Spell::Dia {
                    actual = round.support_magic_damage(1);
                }
                if round.active() {
                    let target = Target::Enemy(id);
                    if !super::bard_sleep_actions::sleep_blocked(s, target, spell) {
                        let applied = control_ops!(s).apply(id, effect, u16::from(div));
                        super::bard_sleep_actions::sleep_landed(s, target, spell, applied);
                    }
                }
            }
        }
        store_control_round(s, round)?;
        if actual > 0 {
            hurt_control_target(s, id, true);
            enmity_damage(s, id, 0, actual);
            s.party_battle.player_hit(actual);
        }
        enmity_action(s, id, 0);
        award_control_secondary(s, round)?;
        handled = true;
    }
    Ok(handled)
}
fn damage_hate(s: &State, actual: u16) -> u16 {
    if !s.party_abilities.enabled() {
        return 0;
    }
    let hp = crate::job_traits::reduce(actual, super::player_subtle_blow(s));
    let hp = if s.real_magic.complete_effects().has(0, Spell::Auspice) {
        crate::job_traits::reduce(hp, 10)
    } else {
        hp
    };
    let hp = s.scale_enmity(hp);
    let hp = s
        .dark_knight
        .enmity(s.career, hp, s.dark_knight_rewards.merits());
    s.ranger.channel().map_or(hp, |ch| ch.enmity(hp))
}
fn validate_earned_predecessor(cp: &Checkpoint, id: Id) -> Result<(), String> {
    if crate::legacy_weapon_skills::index(id).is_some() {
        if cp.tactical.skills.enabled() {
            return if crate::melee_skills::active_cap(cp.career, id.family()) > 0
                && cp.tactical.skills.effective(cp.career, id.family())
                    >= crate::legacy_weapon_skills::REQUIRED_SKILL
            {
                Ok(())
            } else {
                Err("Pet legacy effect lacks its earned native combat skill".into())
            };
        }
        let learned = match id {
            Id::LegacyWaspSting => {
                cp.dagger_study.learned()
                    && crate::dagger_study::Study::supported(
                        cp.career,
                        Some(crate::inventory::Item::BronzeKnife),
                    )
            }
            Id::LegacyFastBlade => {
                cp.sword_study.learned()
                    && crate::sword_study::Study::supported(
                        cp.career,
                        Some(crate::inventory::Item::BronzeSword),
                    )
            }
            Id::LegacyHeavySwing => {
                cp.staff_study.learned()
                    && crate::staff_study::Study::supported(
                        cp.career,
                        Some(crate::inventory::Item::AshStaff),
                    )
            }
            Id::LegacyCombo => {
                cp.hand_study.learned() && crate::hand_study::Study::supported(cp.career, None)
            }
            _ => false,
        };
        return if learned {
            Ok(())
        } else {
            Err("Pet legacy effect lacks its learned study receipt".into())
        };
    }
    let rules = crate::job_content::rules_for(cp.career)?;
    let permitted = cp
        .career
        .main()
        .is_some_and(|j| crate::weapon_skills::job_permitted(id, j))
        || !crate::weapon_skills::main_only(id)
            && cp
                .career
                .support_level_for_selected(rules)?
                .is_some_and(|(j, _)| crate::weapon_skills::job_permitted(id, j));
    if !cp.weapon_skills.enabled()
        || !cp.tactical.skills.enabled()
        || !cp.tactical.skills.extension_enabled()
        || !permitted
        || crate::melee_skills::active_cap(cp.career, id.family()) == 0
        || cp.tactical.skills.effective(cp.career, id.family()) < id.required_skill()
    {
        return Err("Pet effect's saved weapon skill predecessor is not earned".into());
    }
    if crate::weapon_skill_unlocks::unlock_blocker(cp.weapon_skill_unlocks, id).is_some()
        || crate::merit_weapon_skills::use_blocker(
            cp.career,
            cp.merit_weapon_skills,
            cp.merit_weapon_skill_book,
            id,
        )
        .is_some()
        || id == Id::GreatKatanaQuested && !cp.samurai_rewards.quested_weapon_skill()
        || id == Id::QuestedPolearm
            && cp.career.main() == Some(crate::jobs::Job::Dragoon)
            && !cp.dragoon_rewards.quested_weapon_skill()
        || id == Id::QuestedAxe
            && cp.career.main() == Some(crate::jobs::Job::Beastmaster)
            && !cp.beastmaster_rewards.quested_weapon_skill()
    {
        return Err("Pet skillchain lacks its actual earned weapon skill receipt".into());
    }
    Ok(())
}
/// Candidate-only lifecycle normalization. It touches the one completed typed
/// stat transfer, never MP, recasts, defensive effects or another native source.
pub(super) fn reconcile_checkpoint_transfers(cp: &mut Checkpoint) {
    let Some((scene, owner, generation)) = cp.dark_magic.transfer_pet_source() else {
        cp.pets.hostile_mut().clear_stat_absorbs();
        return;
    };
    let pet = cp.pets.hostile();
    if !pet.alive()
        || !pet.placed()
        || pet.scene() != scene
        || pet.owner() != Some(Owner::Hostile(owner))
        || pet.generation() != generation
    {
        cp.dark_magic.clear_transfers();
        cp.pets.hostile_mut().clear_stat_absorbs();
    }
}
/// Real healing attracts existing nearby native enemies under the unchanged
/// global policy, plus this independently claimed enemy pet. Damage recipient
/// identity never aliases a native owner, even when that owner sees the heal.
pub(super) fn player_healed(s: &mut State, actual: u16) -> Result<(), String> {
    if actual == 0 {
        return Ok(());
    }
    enmity_heal(s, 0, actual);
    if !s.party_abilities.enabled()
        || crate::enmity::actor_mask(s.career, s.health.hp, s.party_battle) & 1 == 0
    {
        return Ok(());
    }
    let pet = s.pets.hostile();
    let Some(r) = pet.recipient() else {
        return Ok(());
    };
    let engaged = std::iter::once(Recipient::Player)
        .chain(
            crate::party::Member::ALL
                .into_iter()
                .map(Recipient::Companion),
        )
        .chain(s.pets.player().recipient())
        .any(|friendly| pet.recipient_entry(friendly).is_some());
    if engaged && reachable(s, r, 25.) {
        let hp = s.scale_enmity(actual);
        s.pets.hostile_mut().enmity_recipient(
            Recipient::Player,
            hp.saturating_add(1),
            hp.saturating_mul(3),
        )?;
    }
    Ok(())
}
/// The HP debit already happened in the pure PET/PFX clock. Periodic damage
/// neither grants TP nor repeats a hit/resistance roll. Bind uses exactly the
/// existing control-catalog gate and only rolls against a still-bound actor.
pub(super) fn periodic_pet_damage(
    s: &mut State,
    r: Recipient,
    actual: u16,
    player_source: bool,
) -> Result<(), String> {
    if actual == 0 {
        return Ok(());
    }
    super::bard_sleep_actions::wake_target(s, Target::Friendly(r), actual);
    let current = match r {
        Recipient::PlayerPet { .. } => s.pets.player(),
        Recipient::HostilePet { .. } => s.pets.hostile(),
        _ => return Ok(()),
    };
    if s.real_magic.control_enabled()
        && current.admits(r)
        && current.remaining(Status::Bind) > 0
        && s.tactical.skills.roll(50)
    {
        match r {
            Recipient::PlayerPet { .. } => {
                s.pets.player_mut().clear_status(Status::Bind);
            }
            Recipient::HostilePet { .. } => {
                s.pets.hostile_mut().clear_status(Status::Bind);
            }
            _ => {}
        }
    }
    if player_source {
        s.party_battle.player_hit(actual);
        if current.admits(r) {
            let hate = pet_defense::physical_damage_hate(s, actual);
            if hate > 0 {
                s.pets.hostile_mut().enmity_recipient(
                    Recipient::Player,
                    hate.saturating_mul(2),
                    hate.saturating_mul(6),
                )?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        jobs::Job,
        pets::{Admission, Target},
        spellbook::Scroll,
    };
    fn admit(h: &mut Authority) -> Recipient {
        admit_profile(h, 4)
    }
    fn admit_profile(h: &mut Authority, profile: u16) -> Recipient {
        h.state.player.position = Vec3::ZERO;
        let owner = h
            .state
            .area
            .as_ref()
            .unwrap()
            .actors()
            .iter()
            .find(|a| a.role == crate::area::Role::Hostile)
            .unwrap()
            .id;
        // Enter through the real encounter adapter and one accepted world
        // frame so population/motion and the active round agree before Save.
        h.state.auto_attack = None;
        h.state.selected_hostile_pet = None;
        h.state.selected_target = Some(owner);
        h.start_encounter(crate::practice::Opponent::Area(owner))
            .unwrap();
        h.advance(1. / 60.).unwrap();
        let level = crate::melee_skills::foe_level(h.state.practice.expect("admitted encounter"));
        let (scene, population) = pet_actions::scene(&h.state);
        h.state
            .pets
            .hostile_mut()
            .admit(
                Admission::called(Owner::Hostile(owner), profile, level, scene, population)
                    .unwrap(),
            )
            .unwrap();
        h.state
            .pets
            .hostile_mut()
            .place(scene, population, Vec3::X * 1.2, 0.);
        let generation = h.state.pets.hostile().generation();
        h.state.selected_hostile_pet = Some((owner, generation));
        h.state.selected_target = None;
        Recipient::HostilePet { owner, generation }
    }
    fn force_control(s: &mut State, spell: Spell) {
        let threshold = pet_threshold(s, s.pets.hostile(), spell);
        for _ in 0..512 {
            let mut stream = s.tactical.skills;
            if crate::control_magic::resist_divisor(stream.percentile(), threshold) > 0 {
                return;
            }
            s.tactical.skills.roll(100);
        }
        panic!("No positive saved control roll");
    }
    fn finish_real(s: &mut State) {
        for _ in 0..1200 {
            s.clock.tick();
            s.skillchains.tick();
            s.pets.player_mut().tick();
            s.pets.hostile_mut().tick();
            beastmaster_actions::tick(s).unwrap();
            if let Some(cast) = s.real_magic.advance_tick().unwrap() {
                assert!(resolve_pending_pet_spell(s, cast).unwrap());
                return;
            }
            reconcile(s);
        }
        panic!("Pet spell never completes");
    }
    #[test]
    fn paid_pet_spell_retires_interrupted_fire_only_after_acceptance() {
        let mut h = dark_knight_combat_tests::fixture();
        assert!(h.state.inventory.add(Scroll::Drain.item(), 1));
        assert!(h
            .state
            .real_magic
            .learn_scroll(
                &mut h.state.career,
                &mut h.state.inventory,
                Scroll::Drain,
                h.state.journey
            )
            .unwrap());
        admit(&mut h);
        // Controlled historical receipt isolates this boundary from area setup.
        h.state.fire_witness.begin_area(8, &[7]).unwrap();
        let player = h.state.fire_witness.player_life().unwrap();
        let target = h.state.fire_witness.creature_life(7).unwrap();
        let old = h
            .state
            .fire_witness
            .accept(8, player, target, 0, 1)
            .unwrap();
        h.state.fire_witness.interrupt(old.action, 0).unwrap();
        h.movement = Vec2::X;
        assert!(!h.begin_pet_spell(Spell::Drain).unwrap());
        assert!(h.state.fire_witness.receipt().is_some());
        h.movement = Vec2::ZERO;
        let mana = h.state.magic.mana;
        assert!(h.begin_pet_spell(Spell::Drain).unwrap());
        assert!(h.state.magic.mana < mana);
        assert!(h.state.fire_witness.receipt().is_none());
        assert!(h
            .state
            .fire_witness
            .validate_cast(h.state.real_magic)
            .is_ok());
    }
    #[test]
    fn pet_offense_real_drain_pays_once_roundtrips_original_recipient_and_never_hits_owner() {
        let mut h = dark_knight_combat_tests::fixture();
        assert!(h.state.inventory.add(Scroll::Drain.item(), 1));
        assert!(h
            .state
            .real_magic
            .learn_scroll(
                &mut h.state.career,
                &mut h.state.inventory,
                Scroll::Drain,
                h.state.journey
            )
            .unwrap());
        admit(&mut h);
        h.state
            .party_abilities
            .adopt(
                h.state.career,
                h.state.party_battle.physical,
                h.state.tactical.abilities,
                true,
            )
            .unwrap();
        let owner_actor = owner(h.state.pets.hostile());
        let (scene, pop) = pet_actions::scene(&h.state);
        h.state
            .enmity
            .claim(owner_actor, 0, 10, 20, scene, pop)
            .unwrap();
        h.state.health.hp -= 50;
        mirror_player_hp(&mut h.state).unwrap();
        let owner_hp = h.state.practice.unwrap().enemy_hp;
        let mana = h.state.magic.mana;
        let pet_hp = h.state.pets.hostile().hp();
        let hp_before = h.state.health.hp;
        assert_eq!(h.state.pet_spell_blocker(Spell::Drain), None);
        assert!(h.begin_pet_spell(Spell::Drain).unwrap());
        let paid = h.state.magic.mana;
        assert!(paid < mana);
        force_control(&mut h.state, Spell::Drain);
        reconcile(&mut h.state);
        validate_checkpoint(&h.checkpoint()).unwrap();
        let mut continued = dark_knight_combat_tests::fixture();
        continued.restore(h.checkpoint()).unwrap();
        finish_real(&mut h.state);
        finish_real(&mut continued.state);
        assert_eq!(h.checkpoint(), continued.checkpoint());
        assert_eq!(h.state.magic.mana, paid);
        assert!(h.state.pets.hostile().hp() < pet_hp);
        assert_eq!(h.state.practice.unwrap().enemy_hp, owner_hp);
        let healed = h.state.health.hp - hp_before;
        assert!(healed > 0);
        let threat = crate::equipment_mods::scale_enmity(healed, h.state.inventory);
        assert_eq!(
            h.state.enmity.entry(owner_actor, 0),
            Some((11 + threat, 20 + threat * 3))
        );
        assert!(caster_binding(&h.state, PET_SPELL).is_none());
    }
    #[test]
    fn pet_offense_stale_generation_cancels_paid_cast_without_owner_fallback() {
        let mut h = dark_knight_combat_tests::fixture();
        admit(&mut h);
        let spell = crate::dark_magic::Spell::AbsorbStr;
        assert!(h.state.dark_magic.learn(h.state.career, spell));
        let before = h.state.magic.mana;
        assert!(h.begin_pet_dark_spell(spell).unwrap());
        let paid = h.state.magic.mana;
        assert_eq!(before - paid, spell.definition().mp);
        let owner_hp = h.state.practice.unwrap().enemy_hp;
        let mut forged = h.checkpoint();
        forged.pets.hostile_mut().retire();
        assert!(validate_checkpoint(&forged).is_err());
        h.state.pets.hostile_mut().retire();
        reconcile(&mut h.state);
        assert!(h.state.dark_magic.cast().is_none());
        assert_eq!(h.state.dark_magic.recast(spell), 0);
        assert_eq!(h.state.magic.mana, paid);
        assert_eq!(h.state.practice.unwrap().enemy_hp, owner_hp);
        assert!(caster_binding(&h.state, PET_DARK).is_none());
    }
    #[test]
    fn pet_offense_dark_stat_transfer_is_generation_bound_and_owner_has_no_penalty() {
        let mut h = dark_knight_combat_tests::fixture();
        let recipient = admit(&mut h);
        let spell = crate::dark_magic::Spell::AbsorbStr;
        let _ = recipient;
        assert!(h.state.dark_magic.learn(h.state.career, spell));
        let owner_hp = h.state.practice.unwrap().enemy_hp;
        assert!(h.begin_pet_dark_spell(spell).unwrap());
        force_control(&mut h.state, Spell::Drain);
        for _ in 0..spell.definition().cast_ticks {
            h.state.pets.hostile_mut().tick();
            tick_pet_dark_magic(&mut h.state, true).unwrap();
        }
        assert!(
            h.state
                .dark_magic
                .stat_bonus(crate::dark_magic::Stat::Strength)
                > 0
        );
        {
            let p = h.state.pets.hostile();
            let amount = h
                .state
                .dark_magic
                .stat_bonus(crate::dark_magic::Stat::Strength);
            assert_eq!(p.stat_penalty(crate::dark_magic::Stat::Strength), amount);
            assert_eq!(
                h.state.dark_magic.stat_penalty(
                    p.scene(),
                    owner(p),
                    crate::dark_magic::Stat::Strength
                ),
                0
            );
            validate_checkpoint(&h.checkpoint()).unwrap();
            let mut c = h.state.clone();
            c.dark_magic = crate::dark_magic::State::decode(&c.dark_magic.encode()).unwrap();
            c.pets = crate::pets::Field::decode(&c.pets.encode()).unwrap();
            for _ in 0..40 {
                for s in [&mut h.state, &mut c] {
                    s.pets.hostile_mut().tick();
                    let _ = s.dark_magic.tick(s.career, true, false);
                    reconcile(s);
                }
            }
            assert_eq!(h.state.dark_magic, c.dark_magic);
            assert_eq!(h.state.pets, c.pets);
        }
        assert_eq!(h.state.practice.unwrap().enemy_hp, owner_hp);
    }
    #[test]
    fn pet_offense_projectile_payment_and_cancel_keep_actual_ammo_and_recovery() {
        let mut h =
            physical_authority_tests::ranged_fixture(Job::Warrior, 58, Some(17157), Some(17321), 5);
        admit(&mut h);
        let item = crate::inventory::Item::decode(17321).unwrap();
        let count = h.state.inventory.count(item);
        let owner_hp = h.state.practice.unwrap().enemy_hp;
        assert_eq!(h.state.pet_projectile_blocker(None), None);
        assert!(h.begin_pet_projectile(None, false).unwrap());
        assert_eq!(h.state.inventory.count(item), count - 1);
        validate_checkpoint(&h.checkpoint()).unwrap();
        let mut cp = h.checkpoint();
        cancel_checkpoint_channel(&mut cp, PET_PROJECTILE);
        assert_eq!(cp.inventory.count(item), count - 1);
        assert!(!cp.projectile.aiming());
        assert!(cp.projectile.busy());
        h.state.moving = true;
        assert!(tick_pet_projectile(&mut h.state).unwrap());
        assert_eq!(h.state.inventory.count(item), count - 1);
        assert_eq!(h.state.practice.unwrap().enemy_hp, owner_hp);
        assert!(caster_binding(&h.state, PET_PROJECTILE).is_none());
    }
    #[test]
    fn pet_offense_paid_ws_uses_actual_pet_hp_native_tp_and_refuses_stale_range_atomically() {
        let mut h = dark_knight_combat_tests::fixture();
        admit(&mut h);
        let id = Id::Slice;
        for _ in 0..16384 {
            if h.state
                .tactical
                .skills
                .effective(h.state.career, id.family())
                >= id.required_skill()
            {
                break;
            }
            h.state
                .tactical
                .skills
                .train(h.state.career, id.family(), 75);
        }
        h.state.tactical.weapon_skill_return(1500);
        let owner_hp = h.state.practice.unwrap().enemy_hp;
        let pet_hp = h.state.pets.hostile().hp();
        assert_eq!(h.state.pet_weapon_skill_blocker(id), None);
        assert!(h.use_pet_weapon_skill(id).unwrap());
        assert!(h.state.tactical.amount() < 1500);
        assert_eq!(h.state.practice.unwrap().enemy_hp, owner_hp);
        assert!(h.state.pets.hostile().hp() <= pet_hp);
        if h.state.pets.hostile().alive() {
            h.state.pets.hostile_mut().set_position(Vec3::X * 100., 0.);
            h.state.tactical.weapon_skill_return(1000);
            let before = h.checkpoint();
            assert!(!h.use_pet_weapon_skill(id).unwrap());
            assert_eq!(h.checkpoint(), before);
        }
    }
    #[test]
    fn pet_offense_positive_melee_magic_never_uses_dead_pet_or_owner_targets() {
        let mut h = physical_authority_tests::ranged_fixture(Job::Warrior, 1, None, None, 0);
        let r = admit(&mut h);
        let hp = h.state.practice.unwrap().enemy_hp;
        h.state.pets.hostile_mut().receive_damage(u16::MAX);
        assert_eq!(normal_melee_magic_bonus(&mut h.state, r, 10).unwrap(), 0);
        assert_eq!(h.state.practice.unwrap().enemy_hp, hp);
        assert_eq!(
            normal_melee_magic_bonus(&mut h.state, Recipient::Player, 1).unwrap(),
            0
        );
        let _ = Target::Friendly(r);
    }
    fn step_dark(s: &mut State) {
        s.clock.tick();
        s.pets.player_mut().tick();
        s.pets.hostile_mut().tick();
        beastmaster_actions::tick(s).unwrap();
        if !tick_pet_dark_magic(s, true).unwrap() {
            let _ = s.dark_magic.tick(s.career, true, false);
        }
        reconcile(s);
    }
    fn finish_dark(s: &mut State) {
        for _ in 0..600 {
            if s.dark_magic.cast().is_none() {
                return;
            }
            step_dark(s);
        }
        panic!("Pet Dark Magic never completes");
    }
    fn learn(h: &mut Authority, scroll: Scroll) {
        assert!(h.state.inventory.add(scroll.item(), 1));
        assert!(h
            .state
            .real_magic
            .learn_scroll(
                &mut h.state.career,
                &mut h.state.inventory,
                scroll,
                h.state.journey
            )
            .unwrap());
    }
    fn train(h: &mut Authority, id: Id) {
        for _ in 0..16384 {
            if h.state
                .tactical
                .skills
                .effective(h.state.career, id.family())
                >= id.required_skill()
            {
                let mut projection = h.checkpoint();
                crate::melee_skills::project_studies(&mut projection);
                h.state.sword_study = projection.sword_study;
                h.state.staff_study = projection.staff_study;
                h.state.dagger_study = projection.dagger_study;
                h.state.hand_study = projection.hand_study;
                return;
            }
            h.state
                .tactical
                .skills
                .train(h.state.career, id.family(), 75);
        }
        panic!("No earned WS skill");
    }
    fn force_ws(h: &mut Authority, id: Id) {
        let a = crate::physical::player(&h.state);
        let d = pet_actions::fighter_with_effects(&h.state, h.state.pets.hostile()).unwrap();
        for _ in 0..512 {
            let mut stream = h.state.tactical.skills;
            if crate::weapon_skills::resolve_hit(id, 0, 1000, a, d, Default::default(), &mut stream)
                .defense
                .damage
                > 0
            {
                return;
            }
            h.state.tactical.skills.roll(100);
        }
        panic!("No positive earned WS stream");
    }
    fn force_ws_bounded(h: &mut Authority, id: Id, limit: u16) {
        let a = crate::physical::player(&h.state);
        let d = pet_actions::fighter_with_effects(&h.state, h.state.pets.hostile()).unwrap();
        for _ in 0..4096 {
            let mut rng = h.state.tactical.skills;
            let sum: u32 = (0..crate::weapon_skills::definition(id).hits)
                .map(|hit| {
                    u32::from(
                        crate::weapon_skills::resolve_hit(
                            id,
                            hit,
                            1000,
                            a,
                            d,
                            Default::default(),
                            &mut rng,
                        )
                        .defense
                        .damage,
                    )
                })
                .sum();
            if sum > 0 && sum <= u32::from(limit) {
                return;
            }
            h.state.tactical.skills.roll(100);
        }
        panic!("No bounded real WS stream");
    }
    fn restore_dark(h: &Authority) -> Authority {
        let mut cp = h.checkpoint();
        {
            let cp = cp.data_mut();
            cp.dark_magic = crate::dark_magic::State::decode(&cp.dark_magic.encode()).unwrap();
        }
        {
            let cp = cp.data_mut();
            cp.pets = crate::pets::Field::decode(&cp.pets.encode()).unwrap();
        }
        {
            let cp = cp.data_mut();
            cp.pet_effects = crate::pet_effects::Field::decode(&cp.pet_effects.encode()).unwrap();
        }
        let mut continued = dark_knight_combat_tests::fixture();
        continued.restore(cp.clone()).unwrap();
        continued
    }
    #[test]
    fn pet_offense_all_eight_paid_absorbs_continue_with_exact_pet_penalty_and_hero_bonus() {
        for stat in crate::dark_magic::Stat::EVERY {
            let mut h = dark_knight_combat_tests::fixture();
            admit(&mut h);
            let spell = stat.spell();
            assert!(h.state.dark_magic.learn(h.state.career, spell));
            let owner_hp = h.state.practice.unwrap().enemy_hp;
            let env = h.state.enmity;
            let before =
                pet_actions::fighter_with_effects(&h.state, h.state.pets.hostile()).unwrap();
            let mana = h.state.magic.mana;
            assert!(h.begin_pet_dark_spell(spell).unwrap());
            assert_eq!(mana - h.state.magic.mana, spell.definition().mp);
            let paid = h.state.magic.mana;
            force_control(&mut h.state, Spell::Drain);
            for _ in 0..31 {
                step_dark(&mut h.state);
            }
            validate_checkpoint(&h.checkpoint()).unwrap();
            let mut c = restore_dark(&h);
            finish_dark(&mut h.state);
            finish_dark(&mut c.state);
            assert_eq!(h.checkpoint(), c.checkpoint(), "{stat:?}");
            assert_eq!(h.state.magic.mana, paid);
            let p = h.state.pets.hostile();
            let amount = h.state.dark_magic.stat_bonus(stat);
            assert!(amount > 0, "{stat:?}");
            assert_eq!(p.stat_penalty(stat), amount);
            assert_eq!(
                p.stat_remaining(stat),
                h.state.dark_magic.stat_remaining(stat)
            );
            assert_eq!(
                h.state.dark_magic.stat_penalty(p.scene(), owner(p), stat),
                0
            );
            let after = pet_actions::fighter_with_effects(&h.state, p).unwrap();
            if stat == crate::dark_magic::Stat::Accuracy {
                assert_eq!(after.accuracy, before.accuracy - amount);
            } else {
                assert_eq!(
                    after.stats.0[stat as usize],
                    before.stats.0[stat as usize] - amount
                );
            }
            assert_eq!(h.state.practice.unwrap().enemy_hp, owner_hp);
            assert_eq!(h.state.enmity, env);
            validate_checkpoint(&h.checkpoint()).unwrap();
            let live = h.checkpoint();
            let mut outgoing = live.clone();
            outgoing.pets.hostile_mut().retire();
            reconcile_checkpoint_transfers(&mut outgoing);
            assert_eq!(h.checkpoint(), live);
            assert_eq!(outgoing.magic.mana, paid);
            assert_eq!(
                outgoing.dark_magic.recast(spell),
                live.dark_magic.recast(spell)
            );
            assert_eq!(outgoing.dark_magic.stat_bonus(stat), 0);
            assert!(outgoing.dark_magic.transfer_pet_source().is_none());
            validate_checkpoint(&outgoing).unwrap();
        }
    }
    #[test]
    fn pet_offense_absorb_tp_debits_only_finite_pet_pool_and_drain_ii_heals_actual_hp() {
        for spell in [
            crate::dark_magic::Spell::AbsorbTp,
            crate::dark_magic::Spell::DrainII,
        ] {
            let mut h = dark_knight_combat_tests::fixture();
            admit(&mut h);
            let pet = h.state.pets.hostile();
            let owner_hp = h.state.practice.unwrap().enemy_hp;
            h.state.pets.hostile_mut().grant_tp(500);
            h.state
                .dark_magic
                .record_enemy_tp(pet.scene(), owner(pet), 900);
            h.state.tactical.clear();
            h.state.health.hp -= 80;
            mirror_player_hp(&mut h.state).unwrap();
            let health = h.state.health.hp;
            let basecap = h.state.resource_caps().hp;
            assert!(h.state.dark_magic.learn(h.state.career, spell));
            let mana = h.state.magic.mana;
            assert!(h.begin_pet_dark_spell(spell).unwrap());
            force_control(&mut h.state, Spell::Drain);
            for _ in 0..29 {
                step_dark(&mut h.state);
            }
            let mut c = restore_dark(&h);
            finish_dark(&mut h.state);
            finish_dark(&mut c.state);
            assert_eq!(h.checkpoint(), c.checkpoint());
            assert_eq!(h.state.magic.mana, mana - spell.definition().mp);
            assert_eq!(h.state.practice.unwrap().enemy_hp, owner_hp);
            assert_eq!(h.state.dark_magic.enemy_tp(pet.scene(), owner(pet)), 900);
            if spell == crate::dark_magic::Spell::AbsorbTp {
                let drained = 500 - h.state.pets.hostile().tp();
                assert!(drained > 0 && drained <= 300);
                assert_eq!(h.state.tactical.amount(), drained);
                assert_eq!(h.state.pets.hostile().hp(), pet.hp());
                assert_eq!(h.state.health.hp, health);
            } else {
                let actual = pet.hp() - h.state.pets.hostile().hp();
                assert!(actual > 0);
                assert_eq!(
                    h.state.health.hp,
                    health
                        .saturating_add(actual)
                        .min(h.state.resource_caps().hp)
                );
                assert_eq!(
                    h.state.dark_magic.max_hp_bonus(),
                    actual.saturating_sub(basecap - health).min(basecap / 2)
                );
            }
        }
    }
    #[test]
    fn pet_offense_checkpoint_rejects_unproven_player_absorb_and_unearned_pet_chain() {
        let mut h = dark_knight_combat_tests::fixture();
        admit(&mut h);
        let (scene, population) = pet_actions::scene(&h.state);
        h.state
            .pets
            .player_mut()
            .admit(Admission::called(Owner::Player, 2, 25, scene, population).unwrap())
            .unwrap();
        h.state
            .pets
            .player_mut()
            .place(scene, population, Vec3::X, 0.);
        assert!(h.state.pets.player_mut().apply_stat_absorb(
            crate::dark_magic::Stat::Intelligence,
            10,
            100
        ));
        assert!(validate_checkpoint(&h.checkpoint())
            .unwrap_err()
            .contains("NPC transfer provenance"));
        h.state.pets.player_mut().clear_stat_absorbs();
        let p = h.state.pets.hostile();
        assert!(h
            .state
            .pet_effects
            .closing(p, h.state.career, Id::SecondScythe)
            .is_some());
        assert!(validate_checkpoint(&h.checkpoint()).is_err());
        train(&mut h, Id::SecondScythe);
        validate_checkpoint(&h.checkpoint()).unwrap();
        let mut cp = h.checkpoint();
        cp.weapon_skills = Default::default();
        assert!(validate_checkpoint(&cp).is_err());
    }
    fn ranged_last() -> Authority {
        let mut h =
            physical_authority_tests::ranged_fixture(Job::Warrior, 50, Some(17154), Some(17321), 1);
        admit(&mut h);
        h.state
            .pets
            .hostile_mut()
            .apply_status(Status::Sleep, 3600, 1);
        h
    }
    fn force_projectile(h: &mut Authority) {
        for _ in 0..512 {
            let mut probe = h.state.clone();
            let before = probe.pets.hostile().hp();
            for _ in 0..1000 {
                tick_pet_projectile(&mut probe).unwrap();
                if !probe.projectile.aiming() {
                    break;
                }
            }
            if probe.pets.hostile().hp() < before {
                return;
            }
            h.state.tactical.skills.roll(100);
        }
        panic!("No positive paid projectile stream");
    }
    #[test]
    fn puppetmaster_native_player_eagle_pet_packet_retains_paid_ranged_identity_and_fivefold_power()
    {
        fn wire(h: &mut Authority, command: Command) -> bool {
            let bytes = Request {
                sequence: h.next_sequence(),
                command,
            }
            .encode()
            .unwrap();
            h.receive(&bytes).unwrap()
        }
        let mut h = ranger_combat_tests::fixture(2);
        let recipient = admit(&mut h);
        let ammo = crate::inventory::Item::StoneArrow;
        let ammunition = h.state.inventory.count(ammo);
        let tp = h.state.tactical.amount();
        let owner_hp = h.state.practice.unwrap().enemy_hp;
        let pet_hp = h.state.pets.hostile().hp();
        let command = Command::UseRangerAbility(crate::ranger::Ability::EagleEyeShot);
        assert!(wire(&mut h, command));
        assert_eq!(h.state.inventory.count(ammo), ammunition - 1);
        assert_eq!(h.state.tactical.amount(), tp);
        assert_eq!(
            h.state.shared_special_recast(),
            crate::ranger::SPECIAL_RECAST
        );
        assert_eq!(h.state.projectile.remaining(), 1);
        assert!(h.state.ranger.channel().unwrap().eagle());
        assert_eq!(
            h.state.pets.cast_recipient(PET_PROJECTILE, 1),
            Some(recipient)
        );
        // Existing bounded helper finds a positive *real* saved resolution
        // stream by executing the normal adapter on clones; it never sets a
        // hit, damage result, target HP or a special outcome.
        force_projectile(&mut h);
        let pending = h.state.projectile.pending().unwrap();
        let channel = h.state.ranger.channel().unwrap();
        assert!(!h.state.puppetmaster_feedback.adopted());
        let mut attacker = crate::ranged_combat::player(&h.state, pending.shot);
        attacker.attack = channel.ranged_attack(attacker.attack);
        attacker.accuracy = channel.accuracy(attacker.accuracy);
        let defender = pet_actions::fighter_with_effects(&h.state, h.state.pets.hostile()).unwrap();
        let mut stream = h.state.tactical.skills;
        // A read-only ordinary-shot quote on the identical saved stream
        // establishes the 100% baseline. The tested release remains actual EES.
        let baseline = crate::ranged_combat::resolve_ranger(
            attacker,
            defender,
            h.state
                .pets
                .hostile()
                .position()
                .distance(h.state.player.position),
            Default::default(),
            None,
            0,
            crate::ranged_combat::Policy {
                ignore_distance_accuracy: channel.sharp(),
                ignore_positive_level: channel.flashy(),
                ..Default::default()
            },
            &mut stream,
        );
        assert!(baseline.hit && baseline.damage > 0);
        let paid = h.checkpoint();
        validate_checkpoint(&paid).unwrap();
        let mut continued = ranger_combat_tests::fixture(2);
        continued.restore(paid.clone()).unwrap();
        TEST_LAST_PLAYER_PET_PACKET.with(|observer| observer.set(None));
        h.advance(1. / 60.).unwrap();
        let packet = TEST_LAST_PLAYER_PET_PACKET
            .with(|observer| observer.get())
            .expect("actual EES PET handoff");
        assert_eq!(
            packet.base.action,
            crate::native_recipient_packets::ACTION_PLAYER_EAGLE
        );
        assert_eq!(packet.base.attack, AttackKind::Ranged);
        assert_eq!(
            packet.base.kind,
            crate::puppetmaster_effects::DamageKind::Physical
        );
        assert_eq!(
            packet.base.source,
            Some(Target::Friendly(Recipient::Player))
        );
        assert!(!packet.base.area && !packet.base.retaliation);
        assert_eq!(packet.role, crate::puppetmaster_damage::PacketRole::Primary);
        assert_eq!(
            packet.flavor,
            crate::puppetmaster_damage_catalog::weapon_family(pending.shot.skill)
        );
        assert_eq!(
            packet.base.amount,
            baseline.damage * 5,
            "fivefold before actual HP clamp"
        );
        assert_eq!(
            h.state.pets.hostile().hp(),
            pet_hp.saturating_sub(packet.base.amount)
        );
        assert!(h.state.pets.hostile().hp() < pet_hp);
        assert_eq!(h.state.practice.unwrap().enemy_hp, owner_hp);
        assert_eq!(
            h.state.tactical.amount(),
            tp,
            "EES grants no normal shot TP"
        );
        assert_eq!(h.state.inventory.count(ammo), ammunition - 1);
        assert!(!h.state.projectile.aiming());
        assert!(h.state.projectile.busy());
        assert!(h.state.ranger.channel().is_none());
        assert!(caster_binding(&h.state, PET_PROJECTILE).is_none());
        assert_eq!(
            h.state.shared_special_recast(),
            crate::ranger::SPECIAL_RECAST - 1
        );
        continued.advance(1. / 60.).unwrap();
        assert_eq!(h.checkpoint(), continued.checkpoint());
        assert!(!wire(&mut h, command));
        assert_eq!(h.state.inventory.count(ammo), ammunition - 1);
        assert!(h.state.shared_special_recast() > 0);
    }

    #[test]
    fn pet_offense_last_ammo_positive_release_continues_once_and_actual_hp_interrupt_does_not_refund(
    ) {
        let mut h = ranged_last();
        let item = crate::inventory::Item::decode(17321).unwrap();
        let pet_hp = h.state.pets.hostile().hp();
        let owner_hp = h.state.practice.unwrap().enemy_hp;
        let tp = h.state.tactical.amount();
        assert!(h.begin_pet_projectile(None, false).unwrap());
        assert_eq!(h.state.inventory.count(item), 0);
        assert_eq!(
            h.state.inventory.loadout.get(crate::loadout::Slot::Ammo),
            None
        );
        force_projectile(&mut h);
        for _ in 0..17 {
            h.advance(1. / 60.).unwrap();
        }
        assert!(h.state.projectile.aiming());
        validate_checkpoint(&h.checkpoint()).unwrap();
        let mut c = ranged_last();
        c.restore(h.checkpoint()).unwrap();
        for _ in 0..1000 {
            if !h.state.projectile.aiming() {
                break;
            }
            h.advance(1. / 60.).unwrap();
            c.advance(1. / 60.).unwrap();
        }
        assert!(!h.state.projectile.aiming());
        assert_eq!(h.checkpoint(), c.checkpoint());
        assert_eq!(h.state.inventory.count(item), 0);
        assert!(h.state.pets.hostile().hp() < pet_hp);
        assert_eq!(h.state.practice.unwrap().enemy_hp, owner_hp);
        assert!(h.state.tactical.amount() > tp);
        assert!(caster_binding(&h.state, PET_PROJECTILE).is_none());
        let mut interrupted = ranged_last();
        assert!(interrupted.begin_pet_projectile(None, false).unwrap());
        // A monster's hit leaves the shot alone; moving ends it.
        interrupted.state.health.hp -= 1;
        assert!(tick_pet_projectile(&mut interrupted.state).unwrap());
        assert!(interrupted.state.projectile.aiming());
        interrupted.state.moving = true;
        assert!(tick_pet_projectile(&mut interrupted.state).unwrap());
        assert_eq!(interrupted.state.inventory.count(item), 0);
        assert!(!interrupted.state.projectile.aiming());
        assert!(interrupted.state.projectile.busy());
        assert_eq!(interrupted.state.pets.hostile().hp(), pet_hp);
    }
    #[test]
    fn pet_offense_actual_chain_and_burst_are_recipient_local_and_only_merge_discovery() {
        let mut h = dark_knight_combat_tests::fixture();
        admit_profile(&mut h, 2);
        learn(&mut h, Scroll::Aero);
        h.state.inventory.equip(None, h.state.career);
        assert!(h.state.inventory.add(crate::inventory::Item::Claymore, 1));
        assert!(h
            .state
            .inventory
            .equip(Some(crate::inventory::Item::Claymore), h.state.career));
        train(&mut h, Id::SecondGreatSword);
        h.state.skillchains.closing(h.state.career, Id::HardSlash);
        let owner_window = h.state.skillchains.encode();
        let owner_hp = h.state.practice.unwrap().enemy_hp;
        // re784: the retail great-sword chain Shockwave (Reverberation) >
        // Frostbite (Induration) = Induration > Shockwave = Fragmentation, a
        // tier-2 Wind burst (the authored Hard Slash escalation is gone).
        for id in [Id::Shockwave, Id::Frostbite, Id::Shockwave] {
            h.state.pets.hostile_mut().heal(u16::MAX);
            h.state.tactical.clear();
            h.state.tactical.weapon_skill_return(1000);
            force_ws_bounded(&mut h, id, 240);
            assert_eq!(h.state.pet_weapon_skill_blocker(id), None);
            assert!(h.use_pet_weapon_skill(id).unwrap());
            assert!(h.state.pets.hostile().alive());
        }
        let p = h.state.pets.hostile();
        assert_eq!(
            h.state.pet_effects.burst(p, Spell::Aero),
            Some(crate::skillchains::Chain::Fragmentation)
        );
        assert_eq!(&h.state.skillchains.encode()[18..], &owner_window[18..]);
        assert!(h
            .state
            .skillchains
            .discovered(crate::skillchains::Chain::Fragmentation));
        validate_checkpoint(&h.checkpoint()).unwrap();
        for _ in 0..100 {
            let p = h.state.pets.hostile();
            let future = h.state.clock.ticks()
                + u64::from(h.state.real_magic.definition(Spell::Aero).casting_ticks);
            let divisor = crate::campaign_magic::resistance_divisor_with_adjustment(
                future,
                Spell::Aero,
                owner(p),
                crate::melee_skills::career_level(h.state.career),
                p.level(),
                0,
            );
            if divisor > 0 {
                break;
            }
            h.state.clock.tick();
        }
        let owner_before_cast = h.state.skillchains;
        let cast_clock = h.state.clock.ticks();
        let mut plain = restore_dark(&h);
        plain.state.pet_effects.arrive(plain.state.pets);
        plain.state.selected_hostile_pet = Some((owner(p), p.generation()));
        plain.state.selected_target = None;
        let hp = p.hp();
        assert!(h.begin_pet_spell(Spell::Aero).unwrap());
        assert!(plain.begin_pet_spell(Spell::Aero).unwrap());
        let paid = h.state.magic.mana;
        let mut continued = restore_dark(&h);
        finish_real(&mut h.state);
        finish_real(&mut continued.state);
        finish_real(&mut plain.state);
        assert_eq!(h.checkpoint(), continued.checkpoint());
        assert_eq!(h.state.magic.mana, paid);
        assert_eq!(h.state.practice.unwrap().enemy_hp, owner_hp);
        let mut expected_owner = owner_before_cast;
        for _ in cast_clock..h.state.clock.ticks() {
            expected_owner.tick();
        }
        assert_eq!(
            &h.state.skillchains.encode()[18..],
            &expected_owner.encode()[18..]
        );
        let boosted = hp - h.state.pets.hostile().hp();
        let ordinary = hp - plain.state.pets.hostile().hp();
        assert!(ordinary > 0);
        assert!(boosted > ordinary);
        // The window stays with a pet that lived through the burst.
        let pet = h.state.pets.hostile();
        assert!(pet.hp() == 0 || h.state.pet_effects.burst(pet, Spell::Aero).is_some());
    }
    #[test]
    fn pet_offense_wasp_sting_has_native_120_tick_poison_and_exact_continue() {
        let mut h = dark_knight_combat_tests::fixture();
        admit_profile(&mut h, 2);
        h.state.inventory.equip(None, h.state.career);
        assert!(h
            .state
            .inventory
            .add(crate::inventory::Item::BronzeKnife, 1));
        assert!(h
            .state
            .inventory
            .equip(Some(crate::inventory::Item::BronzeKnife), h.state.career));
        let id = Id::LegacyWaspSting;
        train(&mut h, id);
        h.state.tactical.clear();
        h.state.tactical.weapon_skill_return(2500);
        force_ws(&mut h, id);
        let owner_hp = h.state.practice.unwrap().enemy_hp;
        assert_eq!(h.state.pet_weapon_skill_blocker(id), None);
        assert!(h.use_pet_weapon_skill(id).unwrap());
        let pet = h.state.pets.hostile();
        assert_eq!(h.state.pet_effects.wasp_remaining(pet), 900);
        assert_eq!(pet.remaining(Status::Poison), 0);
        let hp = pet.hp();
        let tp = pet.tp();
        let mana = h.state.magic.mana;
        for _ in 0..61 {
            step_dark(&mut h.state);
        }
        let mut c = restore_dark(&h);
        for _ in 0..839 {
            step_dark(&mut h.state);
            step_dark(&mut c.state);
        }
        assert_eq!(h.checkpoint(), c.checkpoint());
        assert_eq!(hp - h.state.pets.hostile().hp(), 14);
        assert_eq!(
            h.state.pet_effects.wasp_remaining(h.state.pets.hostile()),
            0
        );
        assert_eq!(h.state.pets.hostile().tp(), tp);
        assert_eq!(h.state.magic.mana, mana);
        assert_eq!(h.state.practice.unwrap().enemy_hp, owner_hp);
    }
    #[test]
    fn pet_offense_periodic_damage_uses_one_native_control_roll_and_never_grants_tp() {
        for pfx in [false, true] {
            let mut h = dark_knight_combat_tests::fixture();
            let r = admit(&mut h);
            assert!(h.state.real_magic.control_enabled());
            h.state
                .pets
                .hostile_mut()
                .apply_status(Status::Bind, 1000, 1);
            h.state
                .pets
                .hostile_mut()
                .apply_status(Status::Sleep, 1000, 1);
            if pfx {
                h.state
                    .pet_effects
                    .apply_elemental(h.state.pets.hostile(), Spell::Burn, 1);
            } else {
                h.state
                    .pets
                    .hostile_mut()
                    .apply_status(Status::Poison, 1000, 3);
            }
            let hp = h.state.pets.hostile().hp();
            let tp = h.state.pets.hostile().tp();
            let mut total = 0;
            for tick in 1..=180 {
                let out = h.state.pets.hostile_mut().tick();
                let mut actual = out.poison.saturating_add(out.dot);
                if pfx {
                    let requested = h.state.pet_effects.tick(h.state.pets)[1];
                    actual =
                        actual.saturating_add(h.state.pets.hostile_mut().receive_damage(requested));
                }
                let mut expected_rng = h.state.tactical.skills;
                let expected_break = actual > 0
                    && h.state.pets.hostile().remaining(Status::Bind) > 0
                    && expected_rng.roll(50);
                let mut expected_party = h.state.party_battle;
                if actual > 0 {
                    expected_party.player_hit(actual);
                }
                periodic_pet_damage(&mut h.state, r, actual, true).unwrap();
                assert_eq!(h.state.tactical.skills, expected_rng);
                assert_eq!(h.state.party_battle, expected_party);
                assert_eq!(h.state.pets.hostile().tp(), tp);
                total += actual;
                if tick < 180 {
                    assert_eq!(actual, 0);
                } else {
                    assert!(actual > 0);
                    assert_eq!(
                        h.state.pets.hostile().remaining(Status::Bind) == 0,
                        expected_break
                    );
                }
            }
            assert_eq!(hp - h.state.pets.hostile().hp(), total);
            assert_eq!(h.state.pets.hostile().remaining(Status::Sleep), 0);
            h.state.real_magic = Default::default();
            h.state.pets.hostile_mut().clear_status(Status::Bind);
            h.state
                .pets
                .hostile_mut()
                .apply_status(Status::Bind, 100, 1);
            let actual = h.state.pets.hostile_mut().receive_damage(1);
            let rng = h.state.tactical.skills;
            periodic_pet_damage(&mut h.state, r, actual, true).unwrap();
            assert_eq!(h.state.tactical.skills, rng);
            assert_eq!(h.state.pets.hostile().remaining(Status::Bind), 100);
        }
    }
    #[test]
    fn pet_offense_typed_magical_damage_applies_copied_shell_once_then_real_stoneskin_once() {
        let mut h = dark_knight_combat_tests::fixture();
        let r = admit(&mut h);
        let pet_hp = h.state.pets.hostile().hp();
        let owner_hp = h.state.practice.unwrap().enemy_hp;
        assert!(h
            .state
            .pets
            .hostile_mut()
            .apply_benefit(crate::pets::Benefit {
                spell: Some(Spell::ShellIV),
                remaining: 108000,
                pool: 0
            }));
        assert!(h
            .state
            .pets
            .hostile_mut()
            .apply_benefit(crate::pets::Benefit {
                spell: Some(Spell::Stoneskin),
                remaining: 18000,
                pool: 20
            }));
        assert_eq!(damage(&mut h.state, r, 64, true).unwrap(), 30);
        assert_eq!(h.state.pets.hostile().hp(), pet_hp - 30);
        assert_eq!(
            h.state.pets.hostile().benefit(Spell::Stoneskin),
            crate::pets::Benefit::default()
        );
        assert_eq!(h.state.practice.unwrap().enemy_hp, owner_hp);
        assert_eq!(damage(&mut h.state, r, 32, true).unwrap(), 25);
        assert_eq!(h.state.pets.hostile().hp(), pet_hp - 55);
        assert_eq!(h.state.practice.unwrap().enemy_hp, owner_hp);
    }
}
