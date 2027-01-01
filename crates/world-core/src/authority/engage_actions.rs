//! Engaging a field monster without provoking it.
//!
//! ENGINE-AUTHORED (tester report, 0.141.0). Engaging an ordinary field
//! monster ([`applies`]) draws the weapon and holds the target from as far
//! as [`ENGAGE_LIMIT`]; the monster is not
//! touched by that alone. Out of melee reach, and with no fight of its own
//! yet, the engagement is *pending*: `State::auto_attack` names the target
//! (so the weapon is drawn and the Attack controls show) and
//! `State::engage_pending` marks it as not yet begun. The monster keeps its
//! idle or roaming behaviour. The fight (its round) begins when the player
//! first acts on it:
//! - walking into melee reach, where the player's first swing comes before
//!   the monster's (a new round's monster waits its full recovery);
//! - an action that needs a fight with the target, such as a spell, job
//!   ability, weapon skill or ranged attack on it ([`retry_provoked`]).
//!   Alter egos follow their master in then, as LandSandBoat's do after the
//!   master's first swing: having some out never wakes a distant target;
//! - any rule that begins its round on its own: its aggression or linking,
//!   an action that opens a fight itself.
//!
//! A monster that already fights the player (aggression, a link, a parked
//! body) is engaged at once, as before. The field leash
//! ([`crate::battle_group::ENGAGE_RANGE`], [`crate::battle_group::Group::leashes`])
//! is unchanged: a fight still begins only inside it.
//!
//! Nothing here is saved: like `auto_attack`, a pending engagement is
//! session input, so a restored game is simply not engaged.
use super::*;

/// ENGINE-AUTHORED: how far away a field monster may be engaged (weapon
/// drawn, target held). Separate from the field leash
/// [`crate::battle_group::ENGAGE_RANGE`], which still bounds where a fight
/// may run.
pub const ENGAGE_LIMIT: f32 = 30.;
/// The refusal for a target beyond [`ENGAGE_LIMIT`].
pub const BEYOND_LIMIT: &str = "Attack target beyond 30m";
const LEASH: &str = "Beyond enemy home range";

/// The pending engagement: the engaged target while it has no fight as the
/// player's focus yet.
pub(super) fn pending(s: &State) -> Option<crate::practice::Opponent> {
    s.engage_pending.filter(|o| {
        s.auto_attack == Some(*o) && !s.practice.is_some_and(|r| r.active() && r.opponent == *o)
    })
}

/// Whether engaging `target` follows these rules: an ordinary field
/// monster ([`crate::battle_group::Group::field_actor`]) outside a
/// battlefield, a solo trial and the Puppetmaster trial instance, and not
/// the Puppetmaster quest's witnessed source monster (its capture is staged
/// on the engage). Battlefield, room, trial and quest-source opponents keep
/// the engage that begins their fight at once, within
/// [`crate::battle_group::ENGAGE_RANGE`].
pub(super) fn applies(s: &State, target: u32) -> bool {
    !s.battle_group.active()
        && !s.stars.inside()
        && !s.puppetmaster_instance.active()
        && !puppetmaster_trial_runtime_actions::active(s)
        && !(s.puppetmaster_witness.adopted()
            && target == crate::puppetmaster_trial_witness::SOURCE_ACTOR)
        && s.area
            .as_ref()
            .is_some_and(|a| s.battle_group.field_actor(target, a.binding().scene))
}

/// Whether the player's first swing at `id` can start: it faces it, or its
/// facing lock turns it there ([`State::may_swing_at`]).
fn faced(s: &State, id: u32) -> bool {
    s.facing_lock != Some(false)
        || s.may_swing_at(s.npcs.iter().find(|n| n.id == id).map(|n| n.position))
}

/// Whether engaging `target` begins its fight now: it is in melee reach
/// with the player facing it, or it already fights the player.
fn begins_now(s: &State, target: u32) -> bool {
    npc_reachable(s, target) && faced(s, target)
        || s.round_for_actor(target).is_some_and(|r| r.active())
}

/// The engage refusal for a field monster (`State::engage_blocker`).
pub(super) fn area_blocker(s: &State, target: u32) -> Option<&'static str> {
    let reason = s.encounter_target_blocker(target);
    if let Some(r) = reason.filter(|r| *r != LEASH) {
        return Some(r);
    }
    let far = s.npcs.iter().find(|n| n.id == target).is_some_and(|n| {
        n.position.distance_squared(s.player.position) > ENGAGE_LIMIT * ENGAGE_LIMIT
    });
    if far {
        return Some(BEYOND_LIMIT);
    }
    // In reach, the fight would begin now: the leash applies.
    if reason.is_some() && npc_reachable(s, target) {
        return reason;
    }
    None
}

/// After `State::engage_blocker` accepted a field monster: hold it pending
/// (`true`), or leave the fight to begin now (`false`: the caller starts
/// the encounter).
pub(super) fn hold(s: &mut State, opponent: crate::practice::Opponent) -> bool {
    let id = opponent.npc_id();
    if s.encounter_target_blocker(id).is_none() && begins_now(s, id) {
        return false;
    }
    s.auto_attack = Some(opponent);
    s.engage_pending = Some(opponent);
    s.health.resting = None;
    s.emote = None;
    true
}

/// A pending target that may still be held: present, alive, not returning
/// home and within targeting range. Sight and the leash are not required
/// while it is only held.
fn holdable(s: &State, id: u32) -> bool {
    s.health.hp > 0
        && s.npc_visible(id)
        && s.area_combat.available(id)
        && !s.area_motion.returning(id)
        && s.npcs.iter().any(|n| {
            n.id == id && n.position.distance_squared(s.player.position) <= TARGET_RANGE.powi(2)
        })
}

/// Whether the player is free to begin a fight now (not casting, bracing,
/// emoting or talking).
fn free(s: &State) -> bool {
    !s.paused
        && s.health.hp > 0
        && !s.conversation.is_open()
        && s.paladin.reprisal_cast_ticks() == 0
        && s.dark_magic.cast().is_none()
        && s.magic.casting.is_none()
        && s.real_magic.cast().is_none()
        && s.brace.active == 0
        && s.emote.is_none()
}

/// Begin `opponent`'s fight as the player's focus, keeping the player
/// engaged on it. Staged: `s` changes only on success.
pub(super) fn provoke(s: &mut State, opponent: crate::practice::Opponent) -> bool {
    let id = opponent.npc_id();
    if s.encounter_target_blocker(id).is_some() {
        return false;
    }
    let mut next = s.clone();
    if start_encounter_state(&mut next, opponent).is_err()
        || !next
            .practice
            .is_some_and(|r| r.active() && r.opponent == opponent)
    {
        return false;
    }
    next.auto_attack = Some(opponent);
    next.engage_pending = None;
    *s = next;
    true
}

/// One host tick, before the fight's own step: drop a stale or lost
/// pending engagement, and begin the fight once the player reaches it.
pub(super) fn tick(s: &mut State) {
    let Some(opponent) = pending(s) else {
        s.engage_pending = None;
        return;
    };
    let id = opponent.npc_id();
    if !holdable(s, id) {
        s.auto_attack = None;
        s.engage_pending = None;
        return;
    }
    // It learns of the player by the swing, and one that faces away does
    // not swing yet.
    if free(s) && npc_reachable(s, id) && faced(s, id) {
        provoke(s, opponent);
    }
}

/// `start_encounter_state` began `opponent`'s round: a player engaged on
/// it stays engaged; a pending engagement on another target is kept;
/// otherwise the player is not made to swing.
/// (Read before or after the round is set: the held target is compared,
/// not whether it fights yet.)
pub(super) fn settle_started(s: &mut State, opponent: crate::practice::Opponent) {
    match s.engage_pending.filter(|o| s.auto_attack == Some(*o)) {
        Some(held) if held == opponent => s.engage_pending = None,
        Some(_) => {}
        None => s.auto_attack = None,
    }
}

/// Whether `target` is an enemy other than the one being fought that an
/// action of the player's may be turned on ([`turn_to`]): an ordinary field
/// monster, whether it fights already or not.
pub(super) fn second_target_blocker(s: &State, target: u32) -> Option<&'static str> {
    if let Some(reason) = s.spell_target_blocker() {
        if s.selected_hostile_pet.is_some() || !applies(s, target) {
            return Some(reason);
        }
    }
    if s.round_for_actor(target).is_some_and(|r| r.active()) {
        return None;
    }
    if s.mixed.owners.used() || ambient_actions::native_entry(s, target) {
        ambient_actions::native_admission_blocker(s, target)
    } else {
        ambient_actions::admission_blocker(s, target)
    }
}

/// Make `opponent` what the player acts on while they fight another: it joins
/// the fight, and a player engaged on the other stays so. That engagement is
/// held as a pending one, which [`tick`] takes up again after the action.
/// Staged: `s` changes only on success.
pub(super) fn turn_to(s: &mut State, opponent: crate::practice::Opponent) -> bool {
    if second_target_blocker(s, opponent.npc_id()).is_some() {
        return false;
    }
    let mut next = s.clone();
    let held = next.auto_attack.filter(|o| *o != opponent);
    next.engage_pending = held;
    if let Some(round) = &mut next.practice {
        // The action takes the swing's place.
        round.player_swing = None;
    }
    if start_encounter_state(&mut next, opponent).is_err()
        || !next
            .practice
            .is_some_and(|r| r.active() && r.opponent == opponent)
    {
        return false;
    }
    next.auto_attack = held.or(next.auto_attack);
    next.engage_pending = held;
    *s = next;
    true
}

/// The state to retry an action refused only because its target is not the
/// enemy being fought: that target taken into the fight ([`turn_to`]). A
/// melee weapon skill stays with the enemy engaged.
pub(super) fn turned(before: &Authority, command: Command) -> Option<Authority> {
    let s = &before.state;
    let fought = s.practice.filter(|r| r.active())?.opponent;
    let melee = matches!(
        command,
        Command::FastBlade | Command::HeavySwing | Command::WaspSting | Command::Combo
    ) || matches!(command, Command::UseWeaponSkill(id)
        if !crate::ranged_weapon_skills::is_ranged(id));
    if melee || !provoking(command) || !free(s) {
        return None;
    }
    let opponent = s.attack_opponent().filter(|o| *o != fought)?;
    let mut next = before.clone();
    turn_to(&mut next.state, opponent).then_some(next)
}

/// Whether a refused `command` may be retried with the pending target's
/// fight begun: an action other than movement, targeting, engaging and the
/// melee swing (melee provokes by reach, [`tick`]).
fn provoking(command: Command) -> bool {
    !matches!(
        command,
        Command::Input { .. }
            | Command::TogglePause
            | Command::Respawn
            | Command::SelectTarget(_)
            | Command::Engage
            | Command::Disengage
            | Command::SetAutoAttack(_)
            | Command::Attack
            | Command::Practice
            | Command::Rest
            | Command::Interact
            | Command::CloseDialogue
            | Command::Emote(_)
    )
}

/// The state to retry a refused `command` from: `before` (the authority
/// before the command) with the pending target's fight begun, when the
/// command acts on that target (it is the attack target) and the fight may
/// begin. An action that needs a fight with its target is refused without
/// one, so a retry that is accepted is an action on the target: it
/// provokes. One that is still refused changes nothing.
pub(super) fn provoked(before: &Authority, command: Command) -> Option<Authority> {
    let opponent = pending(&before.state)?;
    if !provoking(command)
        || before.state.attack_target() != Some(opponent.npc_id())
        || !free(&before.state)
    {
        return None;
    }
    let mut next = before.clone();
    provoke(&mut next.state, opponent).then_some(next)
}

/// The state a melee weapon skill used without an engagement runs from:
/// the fight with its target begun, the player still not engaged (it does
/// not swing on its own). `None` when the command is no such weapon skill,
/// the player is engaged or already fights the target, or the weapon skill
/// would be refused. (ENGINE-AUTHORED: a player's wish; the original client
/// asks for an engagement first.)
pub(super) fn weapon_skill_opening(before: &Authority, command: Command) -> Option<Authority> {
    let s = &before.state;
    let refused = match command {
        Command::FastBlade => s.fast_blade_blocker(),
        Command::HeavySwing => s.heavy_swing_blocker(),
        Command::WaspSting => s.wasp_sting_blocker(),
        Command::Combo => s.combo_blocker(),
        Command::UseWeaponSkill(id) if !crate::ranged_weapon_skills::is_ranged(id) => {
            s.weapon_skill_blocker(id)
        }
        _ => return None,
    };
    if refused.is_some()
        || s.auto_attack.is_some()
        || s.selected_hostile_pet.is_some()
        || before.movement != Vec2::ZERO
    {
        return None;
    }
    let opponent = s.attack_opponent()?;
    if s.practice
        .is_some_and(|r| r.active() && r.opponent == opponent)
    {
        return None;
    }
    let mut next = before.clone();
    start_encounter_state(&mut next.state, opponent).ok()?;
    let begun = next
        .state
        .practice
        .is_some_and(|r| r.active() && r.opponent == opponent);
    next.state.auto_attack = None;
    begun.then_some(next)
}

/// Tests whose subject is the fight, not how it begins: the player's first
/// action on a held target, begun at once (a no-op when nothing is held).
#[cfg(test)]
pub(super) fn act(h: &mut Authority) {
    if let Some(opponent) = pending(&h.state) {
        assert!(provoke(&mut h.state, opponent), "the held target refused");
    }
}
