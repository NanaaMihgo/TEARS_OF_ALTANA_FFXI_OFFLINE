//! Authoritative Dragoon admissions. Pure books never grant external resources.
use super::*;
use crate::dragoon::{self as drg, Ability, UseContext};
use crate::pets::{Benefit, Kind, Owner, Recipient, Target};

pub(super) fn selected_target(state: &State) -> Option<Target> {
    if let Some((owner, generation)) = state.selected_hostile_pet {
        return state
            .hostile_pet_selection_blocker(owner, generation)
            .is_none()
            .then_some(Target::Friendly(Recipient::HostilePet {
                owner,
                generation,
            }));
    }
    state
        .attack_target()
        .filter(|id| state.encounter_target_blocker(*id).is_none())
        .map(Target::Enemy)
}

fn empathy_benefits(state: &State) -> [Benefit; 5] {
    use crate::spellbook::Spell;
    let mut result = [Benefit::default(); 5];
    for buff in state.real_magic.effects.at(0) {
        let slot = match buff.spell {
            Some(Spell::Protect | Spell::ProtectII | Spell::ProtectIII | Spell::ProtectIV) => {
                Some(0)
            }
            Some(Spell::Shell | Spell::ShellII | Spell::ShellIII | Spell::ShellIV) => Some(1),
            Some(Spell::Haste) => Some(2),
            Some(Spell::Regen | Spell::RegenII | Spell::RegenIII) => Some(4),
            _ => None,
        };
        if let Some(slot) = slot {
            if buff.remaining > 0 {
                result[slot] = Benefit {
                    spell: buff.spell,
                    remaining: buff.remaining,
                    pool: 0,
                };
            }
        }
    }
    let skin = state.party_battle.absorption.at(0);
    if skin.capacity > 0 && skin.remaining > 0 {
        result[3] = Benefit {
            spell: Some(Spell::Stoneskin),
            remaining: u32::from(skin.remaining),
            pool: skin.capacity,
        };
    }
    result
}

fn context(state: &State) -> UseContext {
    let pet = state.pets.player();
    let (scene, population) = pet_actions::scene(state);
    let mut preview = pet;
    let empathy_available = empathy_benefits(state)
        .into_iter()
        .any(|b| preview.apply_benefit(b));
    UseContext {
        scene,
        population,
        pet,
        player_hp: state.health.hp,
        player_max_hp: state.resource_caps().hp,
        shared_special: state.shared_special_recast(),
        target: selected_target(state),
        empathy_available,
        angon_equipped: state.inventory.loadout.get(crate::loadout::Slot::Ammo)
            == Some(crate::inventory::Item::Angon)
            && state.inventory.count(crate::inventory::Item::Angon) > 0,
        pet_strength: pet_actions::fighter_with_effects(state, pet)
            .ok()
            .map_or(0, |f| f.stats.get(crate::attributes::Attribute::Strength)),
    }
}

impl State {
    pub fn dragoon_ability_blocker(&self, ability: Ability) -> Option<&'static str> {
        if self.dragoon.airborne_remaining() > 0 {
            return Some("Wait until Super Jump lands");
        }
        if let Some(reason) = self.special_lifecycle_blocker() {
            return Some(reason);
        }
        if self.item_use.busy()
            || self.projectile.busy()
            || self.real_magic.cast().is_some()
            || self.magic.casting.is_some()
            || self.party_battle.traits_extra.petrified(0)
        {
            return Some("Finish the current action first");
        }
        if !self.tactical.skills.enabled() || !self.party_battle.physical.enabled() {
            return Some("Adopt shared attributes, melee and skill rules first");
        }
        let ctx = context(self);
        if let Some(reason) =
            self.dragoon
                .blocker(self.career, ability, ctx, self.dragoon_rewards.merits())
        {
            return Some(reason);
        }
        if matches!(
            ability,
            Ability::SpiritLink | Ability::SpiritSurge | Ability::DeepBreathing
        ) && (!ctx.pet.placed()
            || !pet_actions::reaches(self, self.player.position, ctx.pet.position(), 20.))
        {
            return Some("Approach your living wyvern within20m and sight");
        }
        if matches!(
            ability,
            Ability::Jump | Ability::HighJump | Ability::SuperJump | Ability::Angon
        ) {
            let Some(target) = ctx.target else {
                return Some("Select a hostile target");
            };
            if !target_position(self, target).is_some_and(|p| {
                pet_actions::reaches(
                    self,
                    self.player.position,
                    p,
                    if ability == Ability::Angon { 15. } else { 10. },
                )
            }) {
                return Some("Approach the hostile target and retain sight");
            }
        }
        None
    }
    pub fn dragoon_spirit_link_hp_cost(&self) -> u16 {
        let mut preview = self.dragoon;
        preview
            .begin(
                self.career,
                Ability::SpiritLink,
                context(self),
                self.dragoon_rewards.merits(),
            )
            .map_or(0, |out| out.hp_cost)
    }
}

impl Authority {
    pub(super) fn use_dragoon_ability(&mut self, ability: Ability) -> Result<bool, String> {
        if self.state.dragoon_ability_blocker(ability).is_some() || self.movement != Vec2::ZERO {
            return Ok(false);
        }
        let mut next = self.state.clone();
        let ctx = context(&next);
        let out = next
            .dragoon
            .begin(next.career, ability, ctx, next.dragoon_rewards.merits())?;
        let mut amount = 0;
        match ability {
            Ability::CallWyvern => {
                let level = crate::melee_skills::career_level(next.career);
                let admission = crate::pets::Admission::called(
                    Owner::Player,
                    3,
                    level,
                    ctx.scene,
                    ctx.population,
                )?;
                if !next.pets.player_mut().admit(admission)?
                    || !next.dragoon.bind_wyvern(next.pets.player())
                {
                    return Ok(false);
                }
            }
            Ability::Dismiss => {
                pet_actions::release_player(&mut next)?;
            }
            Ability::SpiritLink => {
                if !next.pets.player().alive()
                    || next.pets.player().generation() != out.pet_generation
                {
                    return Ok(false);
                }
                let kept = out.hp_cost * next.job_rank("spirit_link_effect") / 100;
                next.health.hp = next.health.hp.saturating_sub(out.hp_cost - kept);
                amount = next.pets.player_mut().heal(out.pet_heal);
                // This bounded old-era cleanse policy is authored; it adds no
                // post2012 Amnesia/Curse/Doom removal or TP transfer.
                for status in [
                    crate::pets::Status::Poison,
                    crate::pets::Status::Blind,
                    crate::pets::Status::Paralyze,
                ] {
                    next.pets.player_mut().clear_status(status);
                }
                let mut copied = 0;
                for benefit in empathy_benefits(&next) {
                    if copied >= out.empathy_limit {
                        break;
                    }
                    if next.pets.player_mut().apply_benefit(benefit) {
                        copied += 1;
                    }
                }
                sync_player_hp(&mut next);
            }
            Ability::SpiritSurge => {
                // Pure begin captured actual resources and pre-retirement cap.
                // Retirement is never a voluntary full-HP Dismiss.
                pet_actions::release_player(&mut next)?;
                amount = out
                    .hp_heal
                    .min(next.resource_caps().hp.saturating_sub(next.health.hp));
                next.health.hp = next.health.hp.saturating_add(amount);
                next.tactical.weapon_skill_return(out.tp_grant);
                sync_player_hp(&mut next);
            }
            Ability::Angon => {
                let target = ctx.target.ok_or("Angon target disappeared")?;
                if !next
                    .inventory
                    .consume_equipped_ammo(crate::inventory::Item::Angon)
                {
                    return Ok(false);
                }
                if let Target::Enemy(enemy) = target {
                    pet_actions::claim_enemy(&mut next, enemy, true)?;
                }
                if !next.dragoon.apply_angon(
                    next.career,
                    next.dragoon_rewards.merits(),
                    ctx.scene,
                    target,
                ) {
                    return Err("Paid Angon failed its actual target admission".into());
                }
            }
            Ability::Jump | Ability::HighJump | Ability::SuperJump => {
                amount = jump(&mut next, out.jump.ok_or("Paid Jump lacks its target")?)?;
            }
            Ability::AncientCircle | Ability::DeepBreathing => {}
        }
        reconcile(&mut next)?;
        next.battle.push(
            next.clock.ticks(),
            crate::battle::Kind::DragoonAbility {
                ability,
                amount,
                target: ctx.target,
            },
        );
        self.state = next;
        Ok(true)
    }
}

/// Canonical policy for the shared pet-panel Dismiss route.
pub(super) fn dismiss(state: &mut State) -> Result<bool, String> {
    if state.pets.player().kind() != Some(Kind::Wyvern) {
        return Ok(false);
    }
    if state.dragoon_ability_blocker(Ability::Dismiss).is_some() {
        return Ok(false);
    }
    let ctx = context(state);
    state.dragoon.begin(
        state.career,
        Ability::Dismiss,
        ctx,
        state.dragoon_rewards.merits(),
    )?;
    pet_actions::release_player(state)?;
    reconcile(state)?;
    Ok(true)
}

pub(super) fn target_position(state: &State, target: Target) -> Option<Vec3> {
    match target {
        Target::Enemy(enemy) if npc_targetable(state, enemy) => state
            .area
            .as_ref()
            .and_then(|a| a.actor(enemy))
            .filter(|a| a.role == crate::area::Role::Hostile)
            .and_then(|_| control_position(state, enemy)),
        Target::Friendly(r) if targetable(state, r) => pet_actions::target_position(state, target),
        _ => None,
    }
}

pub(super) fn targetable(state: &State, recipient: Recipient) -> bool {
    match recipient {
        Recipient::Player => state.dragoon.airborne_remaining() == 0,
        Recipient::PlayerPet { generation } => {
            !(state.dragoon.airborne_remaining() > 0
                && state.pets.player().kind() == Some(Kind::Wyvern)
                && state.dragoon.generation() == generation)
        }
        Recipient::HostilePet { owner, generation } => {
            !(owner == crate::limit_break::stars::DRAGOON_MAAT
                && state.maat.job() == Some(crate::jobs::Job::Dragoon)
                && state.maat.dragoon_airborne() > 0
                && state.maat.dragoon_pet_generation() == Some(generation))
        }
        Recipient::Companion(_) => true,
    }
}
pub(super) fn npc_targetable(state: &State, enemy: u32) -> bool {
    !(enemy == crate::limit_break::stars::DRAGOON_MAAT
        && state.maat.job() == Some(crate::jobs::Job::Dragoon)
        && state.maat.dragoon_airborne() > 0)
}

fn reduce_hate(
    state: &mut State,
    target: Target,
    recipient: Recipient,
    percent: u16,
) -> Result<(), String> {
    match target {
        Target::Enemy(enemy) => {
            let actor = match recipient {
                Recipient::Player => 0,
                Recipient::Companion(m) => m as u8,
                _ => return Ok(()),
            };
            if let Some((ce, ve)) = state.enmity_view().and_then(|v| v.entry(enemy, actor)) {
                enmity_ops!(state).withdraw(
                    enemy,
                    actor,
                    (u32::from(ce) * u32::from(percent) / 100) as u16,
                    (u32::from(ve) * u32::from(percent) / 100) as u16,
                )?;
            }
        }
        Target::Friendly(r @ Recipient::HostilePet { .. }) if state.pets.hostile().admits(r) => {
            if let Some((ce, ve)) = state.pets.hostile().recipient_entry(recipient) {
                state.pets.hostile_mut().set_recipient_enmity(
                    recipient,
                    ce.saturating_sub((u32::from(ce) * u32::from(percent) / 100) as u16),
                    ve.saturating_sub((u32::from(ve) * u32::from(percent) / 100) as u16),
                )?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn rear_ally(state: &State, target: Target) -> Option<crate::party::Member> {
    let from = target_position(state, target)?;
    let direction = (state.player.position - from).xz().try_normalize()?;
    state
        .career
        .party()
        .members()
        .filter(|m| state.career.party().is_active(*m))
        .filter_map(|m| {
            let a = state.party_battle.actor(m);
            let offset = (a.position - state.player.position).xz();
            let distance = offset.length();
            (a.hp > 0
                && a.placed
                && distance <= 20.
                && offset.dot(direction) > 0.
                && offset.dot(direction) >= distance * 0.5
                && pet_actions::reaches(state, state.player.position, a.position, 20.))
            .then_some((m, distance))
        })
        .min_by(|(_, a), (_, b)| a.total_cmp(b))
        .map(|(m, _)| m)
}

fn jump(state: &mut State, payment: drg::JumpPayment) -> Result<u16, String> {
    let attack = if payment.ability == Ability::Jump {
        125
    } else {
        100
    };
    strike(state, payment, attack, 1)
}

/// The gate Spirit and Soul Jump (`crate::post75_abilities`) share with
/// Jump: on the ground, the melee rules adopted, a hostile target within
/// 10 m and sight.
pub(super) fn late_jump_blocker(state: &State) -> Option<&'static str> {
    if state.dragoon.airborne_remaining() > 0 {
        return Some("Wait until Super Jump lands");
    }
    if !state.tactical.skills.enabled() || !state.party_battle.physical.enabled() {
        return Some("Adopt shared attributes, melee and skill rules first");
    }
    let Some(target) = selected_target(state) else {
        return Some("Select a hostile target");
    };
    if !target_position(state, target)
        .is_some_and(|p| pet_actions::reaches(state, state.player.position, p, 10.))
    {
        return Some("Approach the hostile target and retain sight");
    }
    None
}

/// Spirit or Soul Jump: Jump's strike (no Spirit Surge riders). With a
/// living wyvern out the attack rises by the ability's power and the TP it
/// earns is doubled or tripled (LandSandBoat's `useSpiritJump` /
/// `useSoulJump`); the forced critical hit there has no hook in the jump
/// strike and is left out.
pub(super) fn late_jump(
    state: &mut State,
    ability: crate::post75_abilities::Ability,
) -> Result<u16, String> {
    let target = selected_target(state).ok_or("Jump target disappeared")?;
    let (scene, population) = pet_actions::scene(state);
    let pet = state.pets.player();
    let (attack, tp_times) = if pet.kind() == Some(Kind::Wyvern) && pet.alive() {
        (
            100 + u32::from(ability.definition().power),
            ability.jump_tp_times(),
        )
    } else {
        (100, 1)
    };
    strike(
        state,
        drg::JumpPayment {
            ability: Ability::Jump,
            target,
            scene,
            population,
            surge: false,
        },
        attack,
        tp_times,
    )
}

/// A jump's strike: `attack_percent` scales the resolved damage and the TP
/// earned is taken `tp_times` over.
fn strike(
    state: &mut State,
    payment: drg::JumpPayment,
    attack_percent: u32,
    tp_times: u32,
) -> Result<u16, String> {
    if (payment.scene, payment.population) != pet_actions::scene(state)
        || !target_position(state, payment.target)
            .is_some_and(|p| pet_actions::reaches(state, state.player.position, p, 10.))
    {
        return Err("Paid Jump lost its captured target before publication".into());
    }
    if let Target::Enemy(enemy) = payment.target {
        pet_actions::claim_enemy(state, enemy, true)?;
    }
    if payment.ability == Ability::SuperJump {
        if state.pets.player().kind() == Some(Kind::Wyvern) {
            state.pets.player_mut().cancel_action();
            state.dragoon.clear_payment();
        }
        if payment.surge {
            if let Some(m) = rear_ally(state, payment.target) {
                reduce_hate(state, payment.target, Recipient::Companion(m), 50)?;
            }
        }
        reduce_hate(state, payment.target, Recipient::Player, 100)?;
        return Ok(0);
    }
    let mut source = crate::physical::player(state);
    let more = if payment.ability == Ability::HighJump {
        "high_jump_effect"
    } else {
        "jump_effect"
    };
    source.attack = source.attack.saturating_add(3 * state.job_rank(more));
    let defender = match payment.target {
        Target::Enemy(enemy) => crate::physical::enemy(
            state,
            state
                .round_for_actor(enemy)
                .ok_or("Jump encounter disappeared")?,
        ),
        Target::Friendly(r @ Recipient::HostilePet { .. }) if state.pets.hostile().admits(r) => {
            pet_actions::fighter_with_effects(state, state.pets.hostile())?
        }
        _ => return Err("Jump requires an actual hostile recipient".into()),
    };
    let chance = crate::melee_skills::hit_rate(
        source.accuracy,
        defender.evasion,
        source.level,
        defender.level,
    );
    let requested = if state.tactical.skills.roll(chance) {
        let base = crate::physical::resolve(source, defender, &mut state.tactical.skills);
        (u32::from(base) * attack_percent / 100).min(u32::from(u16::MAX)) as u16
    } else {
        0
    };
    let target_cap = match payment.target {
        Target::Enemy(enemy) => state.round_for_actor(enemy).map_or(1, |r| r.max_hp()),
        _ => state.puppetmaster_pet_caps(state.pets.hostile()).hp,
    };
    let before_tp = enemy_tp::amount(state, payment.target);
    let actual = match payment.target {
        Target::Enemy(enemy) => {
            let mut round = state
                .round_for_actor(enemy)
                .ok_or("Jump encounter disappeared")?;
            let mut actual = round.support_damage(requested);
            dark_knight_player_impact(
                &mut round,
                &mut actual,
                state.dark_knight,
                state.career,
                state.resource_caps().hp,
                100,
                false,
            );
            state.health.hp = round.player_hp;
            store_control_round(state, round)?;
            state.party_battle.player_hit(actual);
            enmity_damage(state, enemy, 0, actual);
            hurt_control_target(state, enemy, actual > 0);
            if round.outcome == crate::practice::Outcome::Won
                && state
                    .practice
                    .is_none_or(|primary| primary.opponent != round.opponent)
            {
                award_control_secondary(state, round)?;
            }
            actual
        }
        Target::Friendly(r) => pet_defense::player_physical_impact(state, r, requested, false)?,
    };
    if actual > 0 {
        let delay = state.strike_delay();
        let tp_before = state.tactical.amount();
        samurai_normal_tp(
            (store_tp_bonus(state), &mut state.tactical),
            state.samurai,
            state.career,
            true,
            actual,
            delay,
            0,
        );
        if tp_times > 1 {
            let earned = state.tactical.amount().saturating_sub(tp_before);
            state
                .tactical
                .weapon_skill_return(earned.saturating_mul(tp_times as u16 - 1));
        }
        enemy_tp::add(state, payment.target, 100)?;
        if payment.surge && payment.ability == Ability::HighJump {
            let drain = (u32::from(before_tp) * u32::from(actual) / u32::from(target_cap.max(1)))
                .min(u32::from(before_tp)) as u16;
            enemy_tp::drain(state, payment.target, drain)?;
        }
        if payment.surge && payment.ability == Ability::Jump {
            state
                .dragoon
                .apply_jump_break(payment.scene, payment.target);
        }
    }
    // Landed or not.
    let bonus = state.gear(crate::gear_mods::Mod::JumpTp).clamp(0, 3000) as u32;
    if bonus > 0 {
        let bonus = bonus * (100 + store_tp_bonus(state) as u32) / 100;
        state.tactical.weapon_skill_return(bonus.min(3000) as u16);
    }
    if payment.ability == Ability::HighJump {
        let more = state
            .gear(crate::gear_mods::Mod::HighJumpEnmity)
            .clamp(0, 50) as u16;
        reduce_hate(state, payment.target, Recipient::Player, 50 + more)?;
    }
    if state
        .practice
        .is_some_and(|r| r.outcome == crate::practice::Outcome::Won)
    {
        award_victory(state)?;
    }
    pet_actions::settle_lifecycle(state)?;
    Ok(actual)
}

fn settle_surge_cap_loss(state: &mut State, previous_bonus: u16, previous_cap: u16) {
    if state.dragoon.surge_hp_bonus() < previous_bonus {
        let cap = state.resource_caps().hp;
        if cap < previous_cap && state.health.hp > cap {
            state.health.hp = cap;
            sync_player_hp(state);
        }
    }
}

pub(super) fn reconcile(state: &mut State) -> Result<(), String> {
    let previous_bonus = state.dragoon.surge_hp_bonus();
    let previous_cap = if previous_bonus > 0 {
        state.resource_caps().hp
    } else {
        0
    };
    let pet = state.pets.player();
    if pet.kind() == Some(Kind::Wyvern)
        && (!pet.alive()
            || state.health.hp == 0
            || state.career.main() != Some(crate::jobs::Job::Dragoon)
            || pet.level() > crate::melee_skills::career_level(state.career))
    {
        pet_actions::release_player(state)?;
    }
    state.dragoon.reconcile(
        state.career,
        state.health.hp > 0,
        state.dragoon_rewards.merits(),
        state.pets.player(),
    );
    if let Some(effect) = state.dragoon.angon() {
        if effect.scene != pet_actions::scene(state).0
            || target_position(state, effect.target).is_none()
        {
            // Clear only world-bound finite effects; the paid recast remains.
            state.dragoon.clear_target_effects();
        }
    }
    state.pet_effects.reconcile(state.pets);
    settle_surge_cap_loss(state, previous_bonus, previous_cap);
    Ok(())
}
pub(super) fn tick(state: &mut State) -> Result<(), String> {
    // Tick can expire Surge before reconcile observes it. Retain the actual
    // previous cap, and settle only HP which no longer fits that paid effect.
    let previous_bonus = state.dragoon.surge_hp_bonus();
    let previous_cap = if previous_bonus > 0 {
        state.resource_caps().hp
    } else {
        0
    };
    state.dragoon.tick(
        state.career,
        state.health.hp > 0,
        state.dragoon_rewards.merits(),
        state.pets.player(),
    );
    reconcile(state)?;
    settle_surge_cap_loss(state, previous_bonus, previous_cap);
    Ok(())
}
pub(super) fn reconcile_respec(state: &mut State) -> Result<(), String> {
    if state.pets.player().kind() == Some(Kind::Wyvern) {
        state.pets.player_mut().cancel_action();
        state.pets.player_mut().clear_benefits();
    }
    state.dragoon.cancel_master();
    state.dragoon.clear_merit_effects();
    reconcile(state)
}

pub(super) fn is_dragon(state: &State, target: Target) -> bool {
    match target {
        Target::Enemy(enemy) => state
            .round_for_actor(enemy)
            .and_then(|r| r.enemy_reference())
            .is_some_and(|r| matches!(r.id, 38 | 40 | 138)),
        Target::Friendly(r @ Recipient::HostilePet { .. }) => {
            state.pets.hostile().admits(r) && state.pets.hostile().kind() == Some(Kind::Wyvern)
        }
        _ => false,
    }
}
pub(super) fn intimidation(state: &State, enemy: u32, player: bool) -> u8 {
    if player {
        state
            .dragoon
            .dragon_intimidation(state.career, is_dragon(state, Target::Enemy(enemy)))
    } else if state.dragoon.circle_remaining() > 0 && is_dragon(state, Target::Enemy(enemy)) {
        25
    } else {
        0
    }
}

pub(super) fn validate_checkpoint(cp: &Checkpoint, scene: u64) -> Result<(), String> {
    cp.dragoon_rewards.validate()?;
    if cp.dragoon_rewards.quested_weapon_skill()
        && !cp
            .weapon_skill_unlocks
            .learned(crate::weapon_skills::Id::QuestedPolearm)
    {
        return Err("Dragoon quested polearm lacks its paid generic unlock".into());
    }
    cp.dragoon.validate(
        cp.career,
        cp.health.hp > 0,
        cp.dragoon_rewards.merits(),
        cp.pets.player(),
    )?;
    let pet = cp.pets.player();
    if pet.kind() == Some(Kind::Wyvern)
        && (cp.dragoon.generation() != pet.generation()
            || cp.career.main() != Some(crate::jobs::Job::Dragoon))
    {
        return Err("Wyvern lacks its actual main-Dragoon admission receipt".into());
    }
    if pet.benefits().into_iter().any(|b| b.spell.is_some())
        && (pet.kind() != Some(Kind::Wyvern)
            || cp.dragoon.generation() != pet.generation()
            || drg::earned_merits(cp.career, cp.dragoon_rewards.merits()).empathy == 0)
    {
        return Err("Copied pet benefits lack their living Empathy provenance".into());
    }
    if let Some(effect) = cp.dragoon.angon() {
        let valid = match effect.target {
            Target::Enemy(enemy) => cp
                .combat_rounds()
                .into_iter()
                .flatten()
                .any(|r| r.active() && r.opponent.npc_id() == enemy),
            Target::Friendly(r) => cp.pets.hostile().admits(r),
        };
        if effect.scene != scene || !valid {
            return Err("Dragoon defense effect lost its real target".into());
        }
    }
    wyvern_actions::validate_checkpoint(cp, scene)
}
