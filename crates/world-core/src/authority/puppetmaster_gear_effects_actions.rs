//! Earned PGE adoption and the actual generation-bound action consumers.
//! Frozen oil receipts, paid spell recovery and prior absent-policy behavior stay
//! authoritative. Gear queries never create a receipt or a resource grant.
use super::*;
use crate::{
    loadout::Slot,
    pets::{Kind, Order, Owner, Recipient, Status, Target},
    puppetmaster::{self as pup, Actor},
    puppetmaster_damage::{IncomingV2, PacketRole},
    puppetmaster_effects::{AttackKind, DamageKind},
    puppetmaster_gear_effects as gear,
    weapon_skills::Id,
};

/// Captures survive ordinary travel while the real own PET is unplaced. Rest
/// and damage admission impose their additional current-placement checks.
fn own_pet(s: &State) -> Option<crate::pets::State> {
    let p = s.pets.player();
    (s.health.hp > 0
        && p.alive()
        && p.kind() == Some(Kind::Automaton)
        && p.owner() == Some(Owner::Player)
        && p.generation() == s.puppetmaster.player.generation
        && pup::assembly_from_profile(p.profile_reference().map_or(0, |r| r.id))
            == Some((s.puppetmaster.head(), s.puppetmaster.frame()))
        && pup::effective_level(s.career) > 0)
        .then_some(p)
}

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
        return Some("Dismiss active pets before adopting gear effects");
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
        || s.puppetmaster_effects.player.pending.is_some()
        || s.puppetmaster_effects.hostile.pending.is_some()
        || s.puppetmaster_triggers.player.wind.is_some()
        || s.puppetmaster_triggers.hostile.wind.is_some()
        || s.puppetmaster_triggers.player.spikes.is_some()
        || s.puppetmaster_triggers.hostile.spikes.is_some()
        || s.puppetmaster_trial.boss.owner_pending().is_some()
        || s.puppetmaster_trial.boss.pet_pending().is_some()
        || s.practice.is_some_and(|r| r.player_swing.is_some())
        || crate::party::Member::ALL
            .into_iter()
            .any(|m| s.party_battle.casting_pose(m).is_some())
    {
        return Some("Finish paid actions before adopting gear effects");
    }
    s.lifecycle_blocker(true)
        .or_else(|| s.player_action_blocked().then_some("Cannot act now"))
        .or_else(|| s.puppetmaster_source_blocker(crate::puppetmaster_gear::STATION))
}

impl State {
    pub fn puppetmaster_gear_effects_adoption_blocker(&self) -> Option<&'static str> {
        if !self.puppetmaster_gear_effects_available {
            return Some("Complete Puppetmaster gear effects are unavailable");
        }
        if self.puppetmaster_gear_effects.adopted() {
            return Some("Puppetmaster gear effects already adopted");
        }
        if !crate::campaign::nation_play(self.career.campaign())
            || !self.puppetmaster_rewards.starter_earned()
            || !self.puppetmaster_toolkit.adopted()
        {
            return Some("Earn the campaign starter and adopt the Puppetmaster toolkit first");
        }
        quiet_source(self)
    }
}

impl Authority {
    pub(super) fn adopt_puppetmaster_gear_effects(&mut self) -> Result<bool, String> {
        if self.movement != Vec2::ZERO
            || self
                .state
                .puppetmaster_gear_effects_adoption_blocker()
                .is_some()
        {
            return Ok(false);
        }
        let mut next = self.state.clone();
        if !next.puppetmaster_gear_effects.adopt() {
            return Ok(false);
        }
        gear::validate_context(
            next.puppetmaster_gear_effects,
            next.career,
            next.puppetmaster_rewards,
            next.puppetmaster_toolkit,
        )?;
        next.battle.push(
            next.clock.ticks(),
            crate::battle::Kind::LimitBreakEvent(
                "Adopted Puppetmaster gear and master effects at Endracion; no resources granted.",
            ),
        );
        self.state = next;
        Ok(true)
    }
}

fn rest_eligible(s: &State) -> bool {
    let Some(p) = own_pet(s) else { return false };
    let (scene, population) = pet_actions::scene(s);
    p.placed()
        && p.scene() == scene
        && p.population() == population
        && p.order() == Order::Follow
        && p.pending().is_none()
        && s.puppetmaster.player.pending.is_none()
        && s.puppetmaster_feedback.player.pending.is_none()
        && s.puppetmaster_feedback.player.channel.is_none()
        && s.puppetmaster_circuits.player.pending.is_none()
        && s.puppetmaster_toolkit.player.pending.is_none()
        && s.puppetmaster_effects.player.pending.is_none()
        && s.puppetmaster_triggers.player.wind.is_none()
        && s.puppetmaster_triggers.player.spikes.is_none()
        && !s.practice.is_some_and(|r| r.active())
        && !s.battle_group.active()
        && pet_actions::reaches(s, s.player.position, p.position(), 20.)
}

pub(super) fn reconcile(s: &mut State) {
    if !s.puppetmaster_gear_effects.adopted() {
        return;
    }
    let generation = own_pet(s).map_or(0, |p| p.generation());
    s.puppetmaster_gear_effects
        .reconcile(generation, s.puppetmaster.player.maneuvers);
    if s.health.resting.is_none() || !rest_eligible(s) {
        s.puppetmaster_gear_effects.rest_tick(generation, false);
    }
    s.health.hp = s.health.hp.min(s.resource_caps().hp);
    if let Some(round) = s.practice.as_mut() {
        round.player_hp = s.health.hp;
    }
    if let Some(p) = own_pet(s) {
        let caps = gear::pet_caps(
            s.puppetmaster_gear_effects,
            s.career,
            s.inventory,
            s.puppetmaster,
            p.level(),
            s.puppetmaster_effects.adopted(),
        );
        s.pets.player_mut().clamp_caps(caps);
    }
}

/// Parent invokes this after the actual admitted maneuver, never a menu quote.
pub(super) fn record_maneuver(s: &mut State, before: Actor) {
    if !s.puppetmaster_gear_effects.adopted() {
        return;
    }
    let Some(p) = own_pet(s) else {
        reconcile(s);
        return;
    };
    let now = s.puppetmaster.player;
    // A newly generated overload returns an accepted action without insertion.
    // Condenser's successful prevention can consume another slot, so compare
    // the actual last-slot receipt rather than assuming a plain rotation.
    if now.generation != before.generation
        || now.overload > 0
        || now.maneuvers == before.maneuvers
        || now.maneuvers[2].remaining != pup::MANEUVER_DURATION
    {
        reconcile(s);
        return;
    }
    let enhanced = s.inventory.equipped(Slot::Hands)
        == Some(crate::inventory::Item::PuppetryDastanas)
        && gear::overload_threshold(s.puppetmaster_gear_effects, s.career, s.inventory) == 105;
    s.puppetmaster_gear_effects
        .record_maneuver(p.generation(), now.maneuvers, enhanced);
}

/// Called after the frozen PUP actor clock; rest has its own once-per-live-frame
/// hook and never shares the owner's accelerated120-tick recovery pulse.
pub(super) fn tick(s: &mut State) {
    if !s.puppetmaster_gear_effects.adopted() || s.paused {
        return;
    }
    s.puppetmaster_gear_effects.tick_maneuvers();
    reconcile(s);
}

pub(super) fn rest_needed(s: &State) -> bool {
    if !s.puppetmaster_gear_effects.adopted() || !rest_eligible(s) {
        return false;
    }
    let p = s.pets.player();
    let caps = puppetmaster_actions::effective_caps(s, p);
    p.hp() < caps.hp || p.mp() < caps.mp
}

pub(super) fn rest_tick(s: &mut State) {
    if !s.puppetmaster_gear_effects.adopted() || s.paused {
        return;
    }
    let generation = own_pet(s).map_or(0, |p| p.generation());
    let eligible = s.health.resting.is_some() && rest_eligible(s);
    if s.puppetmaster_gear_effects.rest_tick(generation, eligible) {
        let caps = puppetmaster_actions::effective_caps(s, s.pets.player());
        let (hp, mp) = gear::rest_gain(s.puppetmaster_gear_effects, s.career, s.inventory);
        s.pets.player_mut().heal_capped(hp, caps.hp);
        s.pets.player_mut().restore_mp_capped(mp, caps.mp);
    }
}

pub(super) fn repair_cleanse(s: &mut State) {
    if !gear::repair_enabled(s.puppetmaster_gear_effects, s.career, s.inventory)
        || own_pet(s).is_none()
    {
        return;
    }
    for status in [
        Status::Petrify,
        Status::Curse,
        Status::Plague,
        Status::Virus,
        Status::Silence,
        Status::Paralyze,
        Status::Blind,
        Status::Poison,
        Status::Bind,
        Status::Slow,
    ] {
        if s.pets.player().remaining(status) > 0 {
            s.pets.player_mut().clear_status(status);
            break;
        }
    }
}

fn matching_spell(s: &State, p: crate::pets::State) -> bool {
    let Some(q) = p.pending() else { return false };
    let (scene, population) = pet_actions::scene(s);
    if q.remaining == 0
        || q.generation != p.generation()
        || q.scene != scene
        || p.scene() != scene
        || p.population() != population
        || !p.placed()
    {
        return false;
    }
    let assembly = s.puppetmaster.assembly();
    if puppetmaster_toolkit_actions::owns_action(q.action) {
        return s.puppetmaster_toolkit.player.pending.is_some_and(|r| {
            r.validate().is_ok()
                && r.bound(p, assembly)
                && s.puppetmaster_toolkit.player.bound(p, assembly)
                && r.rng_after == s.puppetmaster_toolkit.player.conserve_rng
                && r.spell.action() == q.action
                && r.target == q.target
                && r.windup == q.windup
                && r.paid_mp == q.paid_mp
                && q.paid_tp == 0
                && r.key.is_none_or(|k| s.pfd_cell(k).is_some())
        });
    }
    s.puppetmaster.player.pending.is_some_and(|r| {
        r.action.spell()
            && r.action as u16 == q.action
            && r.target == q.target
            && r.generation == p.generation()
            && r.scene == scene
            && r.population == population
            && r.assembly == assembly
            && r.mp == q.paid_mp
            && r.tp == q.paid_tp
            && r.action.windup() == q.windup
    })
}

pub(super) fn after_damage(s: &mut State, pet: crate::pets::State, typed: IncomingV2, actual: u16) {
    if !s.puppetmaster_gear_effects.adopted() || actual == 0 {
        return;
    }
    let Some(p) = own_pet(s).filter(|p| p.recipient() == pet.recipient()) else {
        return;
    };
    s.puppetmaster_gear_effects.rest_tick(p.generation(), false);
    let incoming = typed.base;
    if incoming.kind != DamageKind::Physical
        || incoming.retaliation
        || !matches!(typed.role, PacketRole::Primary | PacketRole::Additional)
        || !matches!(
            incoming.attack,
            AttackKind::Melee | AttackKind::Ranged | AttackKind::Special
        )
        || !matching_spell(s, p)
    {
        return;
    }
    let Some(chance) = gear::interrupt_chance(s.puppetmaster_gear_effects, s.career, s.inventory)
    else {
        return;
    };
    if !s.tactical.skills.roll(chance) {
        return;
    }
    s.pets.player_mut().cancel_action();
    s.puppetmaster.player.pending = None;
    s.puppetmaster_effects.player.pending = None;
    s.puppetmaster_effects.player.augment = None;
    s.puppetmaster_feedback.player.pending = None;
    s.puppetmaster_feedback.player.channel = None;
    s.puppetmaster_circuits.player.pending = None;
    s.puppetmaster_toolkit.player.pending = None;
    s.battle.push(s.clock.ticks(), crate::battle::Kind::LimitBreakEvent(
        "Physical injury interrupted the automaton's paid spell; costs and recovery remain consumed.",
    ));
}

/// Returning true suppresses the old guaranteed Stun even when this proc fails.
pub(super) fn shoulder(
    s: &mut State,
    id: Id,
    target: Target,
    tp: u16,
    actual: u16,
) -> Result<bool, String> {
    if !s.puppetmaster_gear_effects.adopted() || id != Id::PupShoulderTackle {
        return Ok(false);
    }
    if actual == 0 {
        return Ok(true);
    }
    let live = match target {
        Target::Enemy(id) => s
            .round_for_actor(id)
            .is_some_and(|r| r.active() && r.enemy_hp > 0),
        Target::Friendly(r @ Recipient::HostilePet { .. }) => pet_offense::recipient_pet(s, r)
            .is_some_and(|p| {
                let (scene, population) = pet_actions::scene(s);
                p.scene() == scene
                    && p.population() == population
                    && pet_actions::target_position(s, target).is_some()
            }),
        _ => false,
    };
    if live && s.tactical.skills.roll(gear::shoulder_chance(tp)) {
        puppetmaster_toolkit_master_actions::stun(s, target)?;
    }
    Ok(true)
}
