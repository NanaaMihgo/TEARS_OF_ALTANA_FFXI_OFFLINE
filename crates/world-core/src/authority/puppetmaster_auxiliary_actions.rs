//! Actual PUP auxiliary weapon skills. Elemental damage and MP utility never
//! enter the physical duel resolver; all payments publish with their outcomes.
use super::puppetmaster_auxiliary_shared as shared;
use super::*;
use crate::{
    jobs::Job,
    pets::{Recipient, Status, Target},
    physical::Fighter,
    puppetmaster_auxiliary::{self as auxiliary, Kind, StatusKind},
    puppetmaster_damage::{DamageFlavor, PacketRole},
    puppetmaster_effects::AttackKind,
    skillchains::Element,
    spellbook::Spell,
    weapon_skills::Id,
};

const PRIMARY_RANGE: f32 = 2.5;

fn quiet_source(s: &State) -> Option<&'static str> {
    if s.stars.inside()
        || s.stars.in_trial()
        || s.career.solo_trial()
        || s.puppetmaster_trial.progress.inside()
        || s.puppetmaster_instance.active()
        || s.puppetmaster_trial_request.is_some()
        || s.castle_zvahl_challenge.phase() == crate::castle_zvahl_challenge::Phase::Active
    {
        return Some("Finish the trial or checked journey first");
    }
    if s.pets.player().present() || s.pets.hostile().present() {
        return Some("Dismiss active pets before adopting auxiliary weapon skills");
    }
    if s.battle_group.active() || s.auto_attack.is_some() || s.shop.is_some() {
        return Some("Finish the encounter or close supplies first");
    }
    if s.projectile.busy()
        || s.ranged_weapon_skill.pending().is_some()
        || s.ranger.channel().is_some()
        || s.summoner.summon().is_some()
        || s.summoner.payment().is_some()
        || s.puppetmaster.player.pending.is_some()
        || s.puppetmaster.hostile.pending.is_some()
        || s.puppetmaster_feedback.player.pending.is_some()
        || s.puppetmaster_feedback.hostile.pending.is_some()
        || s.puppetmaster_feedback.player.channel.is_some()
        || s.puppetmaster_feedback.hostile.channel.is_some()
        || s.puppetmaster_circuits.player.pending.is_some()
        || s.puppetmaster_circuits.hostile.pending.is_some()
        || s.puppetmaster_toolkit.player.pending.is_some()
        || s.puppetmaster_toolkit.hostile.pending.is_some()
        || s.puppetmaster_trial.boss.owner_pending().is_some()
        || s.puppetmaster_trial.boss.pet_pending().is_some()
        || s.practice.is_some_and(|r| r.player_swing.is_some())
        || crate::party::Member::ALL
            .into_iter()
            .any(|m| s.party_battle.casting_pose(m).is_some())
    {
        return Some("Finish paid actions before adopting auxiliary weapon skills");
    }
    s.lifecycle_blocker(true)
        .or_else(|| s.player_action_blocked().then_some("Cannot act now"))
        .or_else(|| s.puppetmaster_source_blocker(crate::puppetmaster_gear::STATION))
}

pub(super) fn current_hostile(s: &State, target: Target) -> bool {
    match target {
        Target::Enemy(id) => s
            .round_for_actor(id)
            .is_some_and(|r| r.active() && r.enemy_hp > 0),
        Target::Friendly(r @ Recipient::HostilePet { .. }) => pet_offense::recipient_pet(s, r)
            .is_some_and(|p| {
                let (scene, population) = pet_actions::scene(s);
                p.scene() == scene && p.population() == population
            }),
        _ => false,
    }
}

fn selected_hostile(s: &State) -> Option<Target> {
    let target = if s.selected_hostile_pet.is_some() {
        Target::Friendly(pet_offense::selected(s)?)
    } else {
        let r = s.practice.filter(|r| r.active() && r.enemy_hp > 0)?;
        (s.selected_target == Some(r.opponent.npc_id())).then_some(())?;
        Target::Enemy(r.opponent.npc_id())
    };
    current_hostile(s, target).then_some(target)
}

fn target_fighter(s: &State, target: Target) -> Option<Fighter> {
    if !current_hostile(s, target) {
        return None;
    }
    match target {
        Target::Enemy(id) => s.round_for_actor(id).map(|r| crate::physical::enemy(s, r)),
        Target::Friendly(r) => pet_offense::recipient_pet(s, r)
            .and_then(|p| pet_actions::fighter_with_effects(s, p).ok()),
    }
}

fn reachable(s: &State, target: Target, origin: Vec3, range: f32) -> bool {
    current_hostile(s, target)
        && pet_actions::target_position(s, target)
            .is_some_and(|p| pet_actions::reaches(s, origin, p, range))
}

pub(super) fn party_recipients(s: &State) -> Vec<Recipient> {
    std::iter::once(Recipient::Player)
        .chain(s.career.party().members().map(Recipient::Companion))
        .filter(|r| {
            if matches!(*r, Recipient::Companion(_))
                && s.party_battle.placement_scene() != pet_actions::scene(s).0
            {
                return false;
            }
            pet_actions::target_position(s, Target::Friendly(*r)).is_some_and(|p| {
                pet_actions::reaches(s, s.player.position, p, auxiliary::MOONLIGHT_RADIUS)
            })
        })
        .collect()
}

impl State {
    pub fn puppetmaster_auxiliary_adoption_blocker(&self) -> Option<&'static str> {
        if !self.puppetmaster_auxiliary_available {
            return Some("Complete auxiliary weapon-skill content is unavailable");
        }
        if self.puppetmaster_auxiliary.adopted() {
            return Some("Auxiliary weapon skills already adopted");
        }
        if !crate::campaign::nation_play(self.career.campaign())
            || !self.puppetmaster_rewards.starter_earned()
            || !self.puppetmaster_toolkit.adopted()
        {
            return Some("Earn the campaign starter and adopt the Puppetmaster toolkit first");
        }
        quiet_source(self)
    }

    pub fn puppetmaster_auxiliary_weapon_skill_blocker(&self, id: Id) -> Option<&'static str> {
        let Some(row) = auxiliary::row(id) else {
            return Some("Unknown auxiliary weapon skill");
        };
        if !self.puppetmaster_auxiliary_available
            || !self.weapon_skills_available
            || !self.weapon_skills.enabled()
        {
            return Some("Starts by itself once you are out of combat");
        }
        if let Some(reason) = auxiliary::eligibility(
            self.puppetmaster_auxiliary,
            id,
            self.career,
            self.inventory,
            self.tactical.skills,
        ) {
            return Some(reason);
        }
        if self.puppetmaster_auxiliary.recovery() > 0 {
            return Some("Weapon skill recovery");
        }
        if let Some(reason) = self.lifecycle_with_combat(false, true) {
            return Some(reason);
        }
        if self.player_action_blocked() {
            return Some("Cannot act now");
        }
        if self.projectile.busy()
            || self.summoner.summon().is_some()
            || self.summoner.payment().is_some()
        {
            return Some("Finish the current paid action first");
        }
        if self.brace.active > 0 || self.practice.is_some_and(|r| r.skill_recovery() > 0) {
            return Some("Finish the current weapon skill first");
        }
        if self
            .samurai
            .weapon_skill_payment(self.tactical.amount())
            .is_none()
        {
            return Some("Need at least 1000 actual TP");
        }
        if matches!(row.kind, Kind::SelfMp | Kind::PartyMp) {
            return None;
        }
        let Some(target) = selected_hostile(self) else {
            return Some("Select the engaged living enemy or its original hostile pet");
        };
        (!reachable(self, target, self.player.position, PRIMARY_RANGE))
            .then_some("Approach the actual target within 2.5m and sight")
    }

    pub fn puppetmaster_auxiliary_mp_quote(&self, id: Id) -> Option<u16> {
        let row = auxiliary::row(id)?;
        let tp = self
            .samurai
            .weapon_skill_payment(self.tactical.amount())
            .map_or(self.tactical.amount(), |p| p.effective_tp);
        auxiliary::mp_power(
            id,
            tp,
            self.tactical.skills.effective(self.career, row.family),
        )
    }

    pub fn puppetmaster_auxiliary_mp_room(&self) -> u16 {
        self.resource_caps().mp.saturating_sub(self.magic.mana)
    }

    pub fn puppetmaster_auxiliary_magic_quote(&self, id: Id) -> Option<u16> {
        let row = auxiliary::row(id)?;
        let target = selected_hostile(self)?;
        let defender = target_fighter(self, target)?;
        let tp = self
            .samurai
            .weapon_skill_payment(self.tactical.amount())
            .map_or(self.tactical.amount(), |p| p.effective_tp);
        auxiliary::magical_power(
            id,
            tp,
            self.tactical.skills.effective(self.career, row.family),
            crate::physical::player(self),
            defender,
        )
    }

    pub fn puppetmaster_auxiliary_target_mp(&self) -> Option<u16> {
        match selected_hostile(self)? {
            Target::Enemy(id) => shared::enemy_mp(self, id),
            Target::Friendly(r) => pet_offense::recipient_pet(self, r).map(|p| p.mp()),
        }
    }

    /// Actor0 is the player; actors1..6 are the actual in-range party members.
    pub fn puppetmaster_auxiliary_mp_recipients(&self) -> Vec<(u8, u16, u16)> {
        party_recipients(self)
            .into_iter()
            .filter_map(|r| match r {
                Recipient::Player => Some((0, self.magic.mana, self.resource_caps().mp)),
                Recipient::Companion(m) => Some((
                    m as u8,
                    self.party_battle.actor(m).mp,
                    self.party_battle.member_caps(m).mp,
                )),
                _ => None,
            })
            .collect()
    }
}

pub(super) fn physical_pair(
    s: &State,
    id: Id,
    attacker: Fighter,
    defender: Fighter,
) -> (Fighter, Fighter) {
    let attacker =
        if s.puppetmaster_auxiliary.adopted() && s.career.main() == Some(Job::Puppetmaster) {
            auxiliary::adjust_physical(id, attacker)
        } else {
            attacker
        };
    (attacker, defender)
}

fn immune(s: &State, target: Target, spell: Spell) -> bool {
    if !matches!(
        spell,
        Spell::Aspir | Spell::Drain | Spell::Sleep | Spell::SleepII
    ) {
        return false;
    }
    match target {
        Target::Enemy(id) => s
            .round_for_actor(id)
            .is_some_and(crate::control_magic::undead),
        Target::Friendly(r) => pet_offense::recipient_pet(s, r).is_some_and(pet_offense::undead),
    }
}

pub(super) fn control_divisor(s: &mut State, target: Target, spell: Spell) -> u16 {
    if !current_hostile(s, target) || immune(s, target, spell) {
        return 0;
    }
    let level = puppetmaster_feedback_actions::target_level(s, target).unwrap_or(1);
    let mut threshold =
        crate::control_magic::resist_threshold(crate::melee_skills::career_level(s.career), level);
    if let Target::Enemy(id) = target {
        threshold = s.secret_weapon.control_threshold(id, spell, threshold);
    }
    let threshold = (i16::from(threshold)
        + super::bard_enfeebling_actions::threshold_bonus(s, target, spell))
    .clamp(0, 95) as u8;
    let divisor = u16::from(crate::control_magic::resist_divisor(
        s.tactical.skills.percentile(),
        threshold,
    ));
    match target {
        Target::Enemy(id) => s.secret_weapon.control_divisor(id, spell, divisor),
        _ => divisor,
    }
}

pub(super) fn physical_effect(
    s: &mut State,
    id: Id,
    target: Target,
    effective_tp: u16,
    contact: bool,
    actual_hp: u16,
) -> Result<(), String> {
    if !s.puppetmaster_auxiliary.adopted()
        || s.career.main() != Some(Job::Puppetmaster)
        || !contact
        || actual_hp == 0
        || !current_hostile(s, target)
    {
        return Ok(());
    }
    let Some(quote) = auxiliary::status(id, effective_tp) else {
        return Ok(());
    };
    if quote.spell.is_some_and(|spell| immune(s, target, spell)) {
        return Ok(());
    }
    let divisor = if quote.kind == StatusKind::Poison {
        control_divisor(s, target, Spell::PoisonII)
    } else if s.tactical.skills.roll(quote.chance) {
        1
    } else {
        0
    };
    if divisor == 0 {
        return Ok(());
    }
    let ticks = quote.ticks / divisor;
    if ticks == 0 {
        return Ok(());
    }
    if quote.kind == StatusKind::IntelligenceDown {
        if let Some(key) = puppetmaster_feedback_actions::key(s, target)? {
            s.ptk_set_effect(
                key,
                crate::puppetmaster_toolkit::EffectKind::IntelligenceDown,
                quote.power,
                ticks,
            )?;
        }
        return Ok(());
    }
    let spell = quote
        .spell
        .ok_or("Auxiliary control quote lacks its native status")?;
    match target {
        Target::Enemy(actor) => {
            let wasp = s
                .poison
                .effect()
                .is_some_and(|p| p.target.npc_id() == actor);
            let existing =
                s.mixed
                    .control
                    .buff_for(&s.battle_group.controls, actor, Spell::PoisonII);
            if quote.kind == StatusKind::Poison
                && existing.spell == Some(Spell::PoisonII)
                && existing.remaining >= ticks
            {
                return Ok(());
            }
            if quote.kind == StatusKind::Poison
                && wasp
                && u32::from(quote.power) * u32::from(crate::poison::PERIOD)
                    < u32::from(crate::poison::DAMAGE) * 180
            {
                return Ok(());
            }
            let applied = control_ops!(s).apply_duration(actor, spell, ticks);
            if applied && quote.kind == StatusKind::Poison && wasp {
                s.poison = Default::default();
            }
        }
        Target::Friendly(r) => {
            let Some(pet) = pet_offense::recipient_pet(s, r) else {
                return Ok(());
            };
            if quote.kind == StatusKind::Poison && !s.pet_effects.prepare_poison(pet, quote.power) {
                return Ok(());
            }
            let status = match quote.kind {
                StatusKind::Poison => Status::Poison,
                StatusKind::Bind => Status::Bind,
                StatusKind::Stun => Status::Stun,
                StatusKind::IntelligenceDown => unreachable!(),
            };
            s.pets
                .hostile_mut()
                .apply_status(status, ticks, quote.power);
        }
    }
    Ok(())
}

fn magic_targets(s: &State, primary: Target, area: bool) -> Vec<Target> {
    let mut targets = vec![primary];
    if !area {
        return targets;
    }
    let Some(center) = pet_actions::target_position(s, primary) else {
        return Vec::new();
    };
    for round in s.combat_rounds().into_iter().flatten() {
        let target = Target::Enemy(round.opponent.npc_id());
        if !targets.contains(&target) && reachable(s, target, center, auxiliary::CYCLONE_RADIUS) {
            targets.push(target);
        }
    }
    if let Some(r) = s.pets.hostile().recipient() {
        let target = Target::Friendly(r);
        if !targets.contains(&target) && reachable(s, target, center, auxiliary::CYCLONE_RADIUS) {
            targets.push(target);
        }
    }
    targets
}

pub(super) fn magic_divisor(s: &State, target: Target, spell: Spell, target_level: u8) -> u16 {
    let (actor, adjustment) = match target {
        Target::Enemy(id) => (
            id,
            crate::campaign_magic::elemental_resistance_adjustment(id, spell)
                + s.real_magic
                    .additional
                    .effects
                    .expanded(&s.mixed.complete_magic)
                    .resistance_adjustment(id, spell)
                + i16::from(s.mixed.control.elemental_resistance_bonus(
                    &s.battle_group.controls,
                    id,
                    spell,
                )),
        ),
        Target::Friendly(r @ Recipient::HostilePet { owner, .. }) => {
            let Some(pet) = pet_offense::recipient_pet(s, r) else {
                return 0;
            };
            (owner, s.pet_effects.magic_resistance_bonus(pet, spell))
        }
        _ => return 0,
    };
    u16::from(crate::campaign_magic::resistance_divisor_with_adjustment(
        s.clock.ticks(),
        spell,
        actor,
        crate::melee_skills::career_level(s.career),
        target_level,
        adjustment + super::bard_enfeebling_actions::threshold_bonus(s, target, spell),
    ))
}

fn magical(
    s: &mut State,
    id: Id,
    primary: Target,
    tp: u16,
    skill: u16,
    kind: Kind,
) -> Result<(), String> {
    let area = kind == Kind::WindArea;
    let (spell, element) = if kind == Kind::Light {
        (Spell::Banish, Element::Light)
    } else {
        (Spell::Aero, Element::Wind)
    };
    let keys = puppetmaster_feedback_shared::capture_master_target(s, primary)?;
    let center = pet_actions::target_position(s, primary)
        .ok_or("Auxiliary primary retired before admission")?;
    if area {
        super::area_targets::gather(s, center, auxiliary::CYCLONE_RADIUS, 0)?;
    }
    let targets = magic_targets(s, primary, area);
    let mut primary_actual = 0;
    for target in targets.iter().copied() {
        if s.health.hp == 0
            || !reachable(
                s,
                target,
                center,
                if area {
                    auxiliary::CYCLONE_RADIUS
                } else {
                    0.01
                },
            )
        {
            continue;
        }
        let Some(defender) = target_fighter(s, target) else {
            continue;
        };
        let source = crate::physical::player(s);
        let raw = auxiliary::magical_power(id, tp, skill, source, defender)
            .ok_or("Auxiliary magical row lacks a damage quote")?;
        let divisor = magic_divisor(s, target, spell, defender.level);
        let amount = raw.checked_div(divisor).unwrap_or(0);
        let actual = puppetmaster_feedback_actions::packet_v2_area(
            s,
            Target::Friendly(Recipient::Player),
            target,
            amount,
            true,
            0x1000 + id.id(),
            AttackKind::Special,
            false,
            true,
            DamageFlavor::Magical(Some(element)),
            PacketRole::Primary,
            area,
        )?
        .actual;
        if target == primary {
            primary_actual = actual;
        }
        match target {
            Target::Enemy(actor) => {
                enmity_damage(s, actor, 0, actual);
                if let Some(round) = s.round_for_actor(actor) {
                    s.battle.push(
                        s.clock.ticks(),
                        crate::battle::Kind::Hit {
                            opponent: round.opponent,
                            outgoing: true,
                            amount: actual,
                            source: crate::battle::Source::WeaponSkill(id),
                            braced: false,
                        },
                    );
                }
            }
            Target::Friendly(r) => s.battle.push(
                s.clock.ticks(),
                crate::battle::Kind::PetHit {
                    pet: r,
                    target: Target::Friendly(Recipient::Player),
                    amount: actual,
                    outgoing: false,
                },
            ),
        }
    }
    puppetmaster_feedback_shared::landed_master(s, keys, id, primary_actual, primary_actual > 0)?;
    for target in targets {
        puppetmaster_feedback_actions::settle(s, target)?;
    }
    Ok(())
}

pub(super) fn drain(
    s: &mut State,
    id: Id,
    target: Target,
    tp: u16,
    skill: u16,
) -> Result<(), String> {
    let divisor = control_divisor(s, target, Spell::Aspir);
    let quote = auxiliary::mp_power(id, tp, skill).ok_or("Auxiliary MP drain quote missing")?;
    let requested = quote
        .checked_div(divisor)
        .unwrap_or(0)
        .min(s.resource_caps().mp.saturating_sub(s.magic.mana));
    let actual = match target {
        Target::Enemy(actor) => shared::drain_enemy_mp(s, actor, requested),
        Target::Friendly(r) => {
            let amount = pet_offense::recipient_pet(s, r).map_or(0, |p| requested.min(p.mp()));
            if amount > 0 && s.pets.hostile_mut().spend_mp(amount) {
                amount
            } else {
                0
            }
        }
    };
    s.magic.mana = s
        .magic
        .mana
        .saturating_add(actual)
        .min(s.resource_caps().mp);
    s.battle.push(
        s.clock.ticks(),
        crate::battle::Kind::AuxiliaryMp {
            id,
            target,
            amount: actual,
        },
    );
    Ok(())
}

pub(super) fn recover(
    s: &mut State,
    id: Id,
    tp: u16,
    skill: u16,
    party: bool,
) -> Result<(), String> {
    let quote = auxiliary::mp_power(id, tp, skill).ok_or("Auxiliary MP recovery quote missing")?;
    let recipients = if party {
        party_recipients(s)
    } else {
        vec![Recipient::Player]
    };
    for recipient in recipients {
        let actual = match recipient {
            Recipient::Player => {
                let n = quote.min(s.resource_caps().mp.saturating_sub(s.magic.mana));
                s.magic.mana += n;
                n
            }
            Recipient::Companion(m) => s.party_battle.refresh_member(s.career.party(), m, quote),
            _ => continue,
        };
        s.battle.push(
            s.clock.ticks(),
            crate::battle::Kind::AuxiliaryMp {
                id,
                target: Target::Friendly(recipient),
                amount: actual,
            },
        );
    }
    Ok(())
}

impl Authority {
    pub fn adopt_puppetmaster_auxiliary(&mut self) -> Result<bool, String> {
        if self.movement != Vec2::ZERO
            || self
                .state
                .puppetmaster_auxiliary_adoption_blocker()
                .is_some()
        {
            return Ok(false);
        }
        let mut next = self.state.clone();
        if !next.puppetmaster_auxiliary.adopt() {
            return Ok(false);
        }
        auxiliary::validate_context(
            next.puppetmaster_auxiliary,
            next.career,
            next.puppetmaster_rewards,
            next.puppetmaster_toolkit,
        )?;
        next.battle.push(
            next.clock.ticks(),
            crate::battle::Kind::LimitBreakEvent(
                "Adopted PUP auxiliary weapon skills at Endracion; no skills or resources granted.",
            ),
        );
        self.state = next;
        Ok(true)
    }

    pub(super) fn use_puppetmaster_auxiliary_weapon_skill(
        &mut self,
        id: Id,
    ) -> Result<bool, String> {
        let Some(row) = auxiliary::row(id) else {
            return Ok(false);
        };
        if self.movement != Vec2::ZERO
            || self
                .state
                .puppetmaster_auxiliary_weapon_skill_blocker(id)
                .is_some()
        {
            return Ok(false);
        }
        if row.kind == Kind::Physical {
            return self.use_standard_weapon_skill(id);
        }
        let mut next = self.state.clone();
        let target = if matches!(row.kind, Kind::SelfMp | Kind::PartyMp) {
            Target::Friendly(Recipient::Player)
        } else {
            selected_hostile(&next).ok_or("Auxiliary admitted target missing")?
        };
        let current = next.tactical.amount();
        let payment = next
            .samurai
            .weapon_skill_payment(current)
            .ok_or("Auxiliary WS lacks actual TP payment")?;
        let actor = match target {
            Target::Enemy(id) => id,
            Target::Friendly(Recipient::HostilePet { owner, .. }) => owner,
            _ => 0,
        };
        if payment.mode > 0
            && !next.samurai.accept_weapon_skill(
                payment,
                id,
                actor,
                pet_actions::scene(&next).0,
                false,
            )
        {
            return Err("Auxiliary WS payment disagrees with admission".into());
        }
        next.tactical.clear();
        next.tactical.weapon_skill_return(current - payment.cost);
        shared::commit_recovery(&mut next)?;
        let skill = next.tactical.skills.effective(next.career, row.family);
        match row.kind {
            Kind::Wind | Kind::WindArea | Kind::Light => {
                magical(&mut next, id, target, payment.effective_tp, skill, row.kind)?
            }
            Kind::Drain => drain(&mut next, id, target, payment.effective_tp, skill)?,
            Kind::SelfMp | Kind::PartyMp => recover(
                &mut next,
                id,
                payment.effective_tp,
                skill,
                row.kind == Kind::PartyMp,
            )?,
            Kind::Physical => unreachable!(),
        }
        master_completion::instant_weapon_skill(
            &mut next,
            id,
            target,
            payment.cost,
            payment.effective_tp,
        )?;
        self.state = next;
        Ok(true)
    }
}
