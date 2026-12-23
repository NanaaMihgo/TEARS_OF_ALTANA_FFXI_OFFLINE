//! Independent ordinary native ownership. Formation records remain authoritative.
use super::*;
use crate::{
    ambient_combat::Roster,
    pets::Target,
    practice::{Outcome, Round},
};

fn projection(
    primary: Option<Round>,
    group: crate::battle_group::Group,
    roster: Roster,
) -> Vec<Option<Round>> {
    let mut rounds = group.rounds(primary).to_vec();
    if roster.has_rounds() {
        rounds.extend(roster.rounds());
    }
    rounds
}
/// Generic consumers see every actual combat body. The unused policy keeps the
/// exact predecessor sparse projection. The used policy returns the checked
/// complete owner union, including overflow lives and a parked formation root.
/// Fallible callers should use `try_combat_rounds`. A malformed used projection
/// falls back to the predecessor subset only inside staged used work, whose
/// ownership validation refuses publication.
macro_rules! combat_rounds {
    ($ty:ty) => {
        impl $ty {
            pub fn combat_rounds(&self) -> Vec<Option<Round>> {
                if self.mixed.owners.used() {
                    if let Ok(rows) = self.try_combat_rounds() {
                        return rows;
                    }
                }
                projection(self.practice, self.battle_group, self.ambient)
            }
        }
    };
}
combat_rounds!(State);
combat_rounds!(Checkpoint);
impl Authority {
    pub fn with_ambient_content(mut self, available: bool) -> Result<Self, String> {
        if self.state.career.main().is_some() {
            return Err("Configure ambient combat before creation or restore".into());
        }
        if available {
            if !self.state.physical_available
                || !self.state.control_available
                || !self.state.party_abilities_available
            {
                return Err(
                    "Ambient combat requires physical, control and party ability content".into(),
                );
            }
            crate::ambient_combat::validate_definition()?;
        }
        self.state.ambient_available = available;
        Ok(self)
    }
}

pub(super) fn ordinary_actor(id: u32) -> Result<bool, String> {
    if crate::battle_group::scripted_actor(id)?
        || id == crate::puppetmaster_trial::MENTOR_ACTOR
        || crate::jobs::Job::ALL
            .into_iter()
            .any(|j| crate::limit_break::stars::maat_actor(j) == id)
    {
        return Ok(false);
    }
    crate::enemies::builtin()?.actor(id)?;
    Ok(true)
}
pub fn validate_ambient_checkpoint(cp: &Checkpoint, scene: u64) -> Result<(), String> {
    cp.ambient.validate(
        cp.practice,
        cp.career,
        scene,
        cp.area_identity,
        &cp.area_combat,
    )?;
    cp.ambient
        .validate_poison(cp.dagger_study, cp.battle_group.controls)?;
    if !cp.ambient.has_rounds() {
        return Ok(());
    }
    if cp.battle_group.active()
        || cp.stars.inside()
        || cp.puppetmaster_instance.active()
        || cp.puppetmaster_trial.progress.inside()
        || !cp.career.encounters_enabled()
        || !cp.tactical.skills.enabled()
        || !cp.real_magic.control_enabled()
        || !cp.party_abilities.enabled()
    {
        return Err("Ambient peers lack ordinary adopted combat context".into());
    }
    if cp.qubia_challenge.phase() == crate::qubia_challenge::Phase::Active
        || cp.horlais_challenge.phase() == crate::horlais_challenge::Phase::Active
        || cp.castle_zvahl_challenge.phase() == crate::castle_zvahl_challenge::Phase::Active
    {
        return Err("Challenge participants cannot become ordinary ambient bodies".into());
    }
    if !cp
        .practice
        .is_some_and(|r| matches!(r.opponent, crate::practice::Opponent::Area(_)))
        || !ordinary_actor(cp.practice.unwrap().opponent.npc_id())?
    {
        return Err("Ambient primary is not an ordinary native body".into());
    }
    let caps = checkpoint_resource_caps(cp);
    for r in cp.ambient.rounds().into_iter().flatten() {
        r.validate_for_cap(caps.hp)?;
        if !ordinary_actor(r.opponent.npc_id())? {
            return Err("Scripted participant cannot be restored as an ambient body".into());
        }
        if cp.pets.player().source_actor() == Some(r.opponent.npc_id())
            || cp.pets.hostile().source_actor() == Some(r.opponent.npc_id())
            || r.active() && r.player_hp != cp.health.hp
        {
            return Err("Ambient body aliases a pet lease or shared player HP".into());
        }
    }
    Ok(())
}

/// Portable, candidate-only departure. World used-history and native respawn
/// progress remain; character/PET arrival adapters retain their own contracts.
pub fn retire_ambient_checkpoint(cp: &mut Checkpoint) -> Result<(), String> {
    if !cp.ambient.has_rounds() {
        return Ok(());
    }
    let mut next = Box::new(cp.clone());
    {
        let d = next.data_mut();
        d.ambient.synchronize(None, d.career, d.health.hp)?;
    }
    let rows = next.ambient.rounds();
    for r in rows.into_iter().flatten() {
        next.area_combat.resolve(Some(r));
    }
    {
        let d = next.data_mut();
        d.area_motion
            .settle_terminal_participants(&d.area_combat, &rows)?;
    }
    next.ambient.depart();
    let rounds = next.combat_rounds();
    next.battle_group.controls.reconcile(&rounds);
    {
        let d = next.data_mut();
        d.field_magic
            .reconcile(d.ambient.world().map_or(0, |w| w.0), &rounds);
    }
    let ids: Vec<_> = rounds
        .into_iter()
        .flatten()
        .filter(|r| r.active())
        .map(|r| r.opponent.npc_id())
        .collect();
    next.enmity.retain_targets(&ids);
    next.weapon_skill_effects.retain(&ids);
    for r in rows.into_iter().flatten() {
        let target = Target::Enemy(r.opponent.npc_id());
        let keys: Vec<_> = next
            .bard_effects
            .expanded(&next.mixed.bard)
            .keys()
            .filter(|k| k.target == target)
            .collect();
        for key in keys {
            next.bard_effects.retire(key);
        }
    }
    if next.bard_runtime.pending(crate::bard_music::Source::Player).is_some_and(|p| {
        matches!(p.aim, crate::bard_music::Aim::Hostile(k) if rows.into_iter().flatten().any(|r| k.target == Target::Enemy(r.opponent.npc_id())))
    }) { next.bard_runtime.interrupt(crate::bard_music::Source::Player); }
    *cp = *next;
    Ok(())
}

pub(super) fn admission_blocker(s: &State, target: u32) -> Option<&'static str> {
    admission(s, target, false)
}
/// Mixed native admission applies every ordinary rule except the legacy
/// seven-peer roster bound; the complete owner capacity is enforced by
/// `Owners::insert`.
pub(super) fn native_admission_blocker(s: &State, target: u32) -> Option<&'static str> {
    if s.ambient.enemy(target).is_some() {
        return Some("The prior target is still settling");
    }
    match s.native_body(target) {
        Ok(Some(_)) => return Some("The prior native target is still settling"),
        Ok(None) => {}
        Err(_) => return Some("Native ownership context is invalid"),
    }
    admission(s, target, true)
}
fn admission(s: &State, target: u32, beyond_roster: bool) -> Option<&'static str> {
    if !s.ambient_available {
        return Some("Finish the current encounter");
    }
    if s.battle_group.active()
        || s.stars.inside()
        || s.puppetmaster_instance.active()
        || s.puppetmaster_trial.progress.inside()
    {
        return Some("Mixed scripted and ambient combat is not available");
    }
    if !ordinary_actor(target).unwrap_or(false)
        || s.practice
            .is_some_and(|r| !ordinary_actor(r.opponent.npc_id()).unwrap_or(false))
        || s.qubia_challenge.phase() == crate::qubia_challenge::Phase::Active
        || s.horlais_challenge.phase() == crate::horlais_challenge::Phase::Active
        || s.castle_zvahl_challenge.phase() == crate::castle_zvahl_challenge::Phase::Active
    {
        return Some("Only ordinary native bodies can enter this ambient roster");
    }
    if !s.career.encounters_enabled()
        || !s.tactical.skills.enabled()
        || !s.real_magic.control_enabled()
        || !s.party_abilities.enabled()
    {
        return Some("Adopt the ordinary physical, control and enmity rules first");
    }
    if s.ambient.enemy(target).is_some_and(|r| r.active()) {
        return None;
    }
    if s.ambient.enemy(target).is_some() {
        return Some("The prior target is still settling");
    }
    if !beyond_roster && s.ambient.len() >= crate::ambient_combat::MAX_OTHERS {
        return Some("The ordinary combat roster is full");
    }
    None
}

/// Admit an available ordinary hostile as a parked native life without
/// changing player focus (Horde aggro). Staged by the caller; no reward/cost.
pub(super) fn admit_parked(
    s: &mut State,
    opponent: crate::practice::Opponent,
) -> Result<(), String> {
    let target = opponent.npc_id();
    if let Some(reason) = native_admission_blocker(s, target) {
        return Err(reason.into());
    }
    let world = s
        .area
        .as_ref()
        .map(|a| (a.binding().scene, a.identity()))
        .ok_or("Native admission requires a real area")?;
    let mut round = Round::for_career(opponent, s.health.hp, s.career)?;
    round.park_player();
    let view = crate::native_owners::View {
        primary: s.practice,
        poison: s.poison,
        group: &s.battle_group,
        ambient: &s.ambient,
    };
    let mut owners = s.mixed.owners.clone();
    if !owners.insert(
        crate::native_owners::Body {
            round,
            poison: Default::default(),
        },
        world,
        view,
    )? {
        return Err("Horde admission found the body already owned".into());
    }
    s.mixed.owners = owners;
    s.synchronize_native_hp(None)
}

/// Retail Charm active return: the freed living source re-enters combat with
/// its exact current HP. It takes focus when the player has no live target,
/// otherwise a legacy roster lane (unused policy, with room) or a native
/// overflow life. Staged; refusal leaves the caller free to fall back.
pub(super) fn return_native(s: &mut State, mut round: Round) -> Result<(), String> {
    let id = round.opponent.npc_id();
    let mut next = s.clone();
    let world = next
        .area
        .as_ref()
        .map(|a| (a.binding().scene, a.identity()))
        .ok_or("Charm return requires its actual area")?;
    if next.practice.is_none_or(|r| !r.active()) {
        if let Some(old) = next.practice {
            round.carry_player_from(old);
        }
        next.practice = Some(round);
        next.poison = Default::default();
    } else {
        round.park_player();
        if !next.mixed.owners.used() && next.ambient.len() < crate::ambient_combat::MAX_OTHERS {
            if !next.ambient.insert(round, Default::default(), world)? {
                return Err("Charm return found the source already owned".into());
            }
        } else {
            let view = crate::native_owners::View {
                primary: next.practice,
                poison: next.poison,
                group: &next.battle_group,
                ambient: &next.ambient,
            };
            let mut owners = next.mixed.owners.clone();
            if !owners.insert(
                crate::native_owners::Body {
                    round,
                    poison: Default::default(),
                },
                world,
                view,
            )? {
                return Err("Charm return found the source already owned".into());
            }
            next.mixed.owners = owners;
        }
    }
    if next.mixed.owners.used() {
        next.synchronize_native_hp(None)?;
    } else {
        next.ambient
            .synchronize(next.practice, next.career, next.health.hp)?;
    }
    enmity_action(&mut next, id, 0);
    // The ending lease still names the source until the caller drops it.
    if next.pets.player().source_actor() == Some(id) {
        next.validate_native_owners_with_lease_source(id)?;
    } else {
        next.validate_native_owners()?;
    }
    *s = next;
    Ok(())
}

/// Whether a new ordinary target enters through the native owner overflow:
/// always under the used policy, and once the legacy roster is full otherwise.
pub(super) fn native_entry(s: &State, target: u32) -> bool {
    s.practice
        .is_some_and(|r| r.active() && r.opponent.npc_id() != target)
        && !s.battle_group.active()
        && s.ambient.enemy(target).is_none()
        && (s.mixed.owners.used() || s.ambient.len() >= crate::ambient_combat::MAX_OTHERS)
}

/// Admit a new ordinary native life. The current focus parks into the owner
/// overflow with its own Poison and paid state; the new target becomes focus
/// carrying the one player's paid recovery. Staged and atomic; no reward, refund
/// or rearm. Under the unused policy this adopts the used owner policy.
pub(super) fn admit_native(
    s: &mut State,
    opponent: crate::practice::Opponent,
) -> Result<(), String> {
    let target = opponent.npc_id();
    if let Some(reason) = native_admission_blocker(s, target) {
        return Err(reason.into());
    }
    let old = s
        .practice
        .filter(|r| r.active() && r.opponent != opponent)
        .ok_or("Native admission requires an actual active focus")?;
    if old.player_swing.is_some() {
        return Err("Finish the current swing before changing enemies".into());
    }
    let mut next = s.clone();
    let world = next
        .area
        .as_ref()
        .map(|a| (a.binding().scene, a.identity()))
        .ok_or("Native admission requires a real area")?;
    let mut primary = Round::for_career(opponent, next.health.hp, next.career)?;
    primary.carry_player_from(old);
    let mut parked = old;
    parked.park_player();
    let parked_poison = next.poison;
    next.practice = Some(primary);
    next.poison = Default::default();
    let view = crate::native_owners::View {
        primary: next.practice,
        poison: next.poison,
        group: &next.battle_group,
        ambient: &next.ambient,
    };
    let mut owners = next.mixed.owners.clone();
    if !owners.insert(
        crate::native_owners::Body {
            round: parked,
            poison: parked_poison,
        },
        world,
        view,
    )? {
        return Err("Native admission found the old focus already owned".into());
    }
    next.mixed.owners = owners;
    capture_new_puppetmaster_source(&mut next, primary)?;
    next.health.resting = None;
    next.emote = None;
    engage_actions::settle_started(&mut next, opponent);
    next.synchronize_native_hp(None)?;
    next.validate_native_owners()?;
    *s = next;
    Ok(())
}

/// Handles another ordinary body only. A new round becomes the sole player
/// action owner; parked bodies preserve their independent native clocks.
pub(super) fn start(s: &mut State, opponent: crate::practice::Opponent) -> Result<bool, String> {
    if s.ambient.has_rounds() && s.practice.is_none_or(|r| !r.active()) {
        // History settlement cannot mint a second life for an existing peer.
        settle(s)?;
    }
    let Some(old) = s.practice.filter(|r| r.active() && r.opponent != opponent) else {
        return Ok(false);
    };
    if let Some(reason) = admission_blocker(s, opponent.npc_id()) {
        return Err(reason.into());
    }
    if old.player_swing.is_some() {
        return Err("Finish the current swing before changing enemies".into());
    }
    let mut next = s.clone();
    if next
        .ambient
        .enemy(opponent.npc_id())
        .is_some_and(|r| r.active())
    {
        if !next.ambient.switch(
            next.practice.as_mut().unwrap(),
            &mut next.poison,
            opponent.npc_id(),
        )? {
            return Err("Ambient target could not take the player action owner".into());
        }
    } else {
        let mut primary = Round::for_career(opponent, next.health.hp, next.career)?;
        primary.carry_player_from(old);
        let world = next
            .area
            .as_ref()
            .map(|a| (a.binding().scene, a.identity()))
            .ok_or("Ambient combat requires a real area")?;
        if !next.ambient.insert(old, next.poison, world)? {
            return Err("Ambient old primary is already owned".into());
        }
        next.practice = Some(primary);
        next.poison = Default::default();
        capture_new_puppetmaster_source(&mut next, primary)?;
    }
    next.health.resting = None;
    next.emote = None;
    engage_actions::settle_started(&mut next, opponent);
    next.ambient
        .synchronize(next.practice, next.career, next.health.hp)?;
    *s = next;
    Ok(true)
}

pub(super) fn secondary_rounds(s: &State) -> Result<Vec<Option<Round>>, String> {
    if s.mixed.owners.used() {
        let rounds: Vec<_> = s
            .native_bodies()?
            .into_iter()
            .filter(|owned| owned.owner != crate::native_owners::Owner::Practice)
            .map(|owned| Some(owned.body.round))
            .collect();
        if rounds.len() > crate::native_owners::MAX_NATIVE - 1 {
            return Err("Secondary owner projection exceeds127 actual bodies".into());
        }
        return Ok(rounds);
    }
    if !s.ambient.has_rounds() {
        return Ok(s
            .battle_group
            .secondary_ids()
            .map(|id| id.and_then(|id| s.round_for_actor(id)))
            .to_vec());
    }
    if s.battle_group.active() {
        return Err("Mixed ambient/formation secondary ownership".into());
    }
    let mut rounds = [None; crate::battle_group::MAX_OTHERS];
    for (i, r) in s.ambient.rounds().into_iter().enumerate() {
        rounds[i] = r.filter(|r| r.active());
    }
    Ok(rounds.to_vec())
}

/// A real native lease removes its old combat body without a synthetic kill.
pub(super) fn lease_primary(s: &mut State, actor: u32) -> Result<bool, String> {
    if !s.ambient.has_rounds() || !s.practice.is_some_and(|r| r.opponent.npc_id() == actor) {
        return Ok(false);
    }
    if s.ambient
        .release_primary(s.practice.as_mut().unwrap(), &mut s.poison)?
    {
        s.auto_attack = None;
        s.selected_target = None;
    } else {
        s.practice = None;
        s.auto_attack = None;
        s.poison = Default::default();
    }
    s.ambient.synchronize(s.practice, s.career, s.health.hp)?;
    Ok(true)
}

/// re759: an ordinary field peer also holds a player in engage range of
/// where it stands ([`crate::battle_group::Group::leashes`]).
fn field_leash(
    group: crate::battle_group::Group,
    area: &crate::area::Definition,
    motion: &crate::area_motion::Motion,
    id: u32,
    player: glam::Vec3,
    chase: f32,
) -> bool {
    group.field_actor(id, area.binding().scene)
        && motion
            .pose(id)
            .is_some_and(|p| group.leashes(area, id, p.position, player, chase))
}

pub(super) fn leash_peers(s: &mut State) -> Result<(), String> {
    if s.mixed.owners.used() {
        let mut next = s.clone();
        leash_native_peers(&mut next)?;
        *s = next;
        return Ok(());
    }
    if !s.ambient.has_rounds() {
        return Ok(());
    }
    let area = s
        .area
        .as_ref()
        .ok_or("Ambient peers lack their actual area")?;
    let mut stopped = Vec::new();
    for mut r in s
        .ambient
        .rounds()
        .into_iter()
        .flatten()
        .filter(|r| r.active())
    {
        let id = r.opponent.npc_id();
        let actor = area.actor(id).ok_or("Ambient peer is no longer loaded")?;
        if s.player.position.xz().distance_squared(actor.home.xz())
            > crate::area_combat::HOME_RANGE.powi(2)
            && !field_leash(
                s.battle_group,
                area,
                &s.area_motion,
                id,
                s.player.position,
                s.chase_range,
            )
            || s.area_motion.returning(id)
            || !s.area_combat.available(id)
        {
            r.finish(Outcome::Stopped);
            s.ambient.update_enemy(r)?;
            s.area_combat.resolve(Some(r));
            stopped.push(Some(r));
        }
    }
    s.area_motion
        .resolve_participants(s.area.as_deref(), &s.area_combat, &stopped);
    Ok(())
}

pub(super) fn settle(s: &mut State) -> Result<(), String> {
    if s.mixed.owners.used() {
        let mut next = s.clone();
        settle_native(&mut next)?;
        *s = next;
        return Ok(());
    }
    leash_peers(s)?;
    if !s.ambient.has_rounds() {
        return Ok(());
    }
    s.ambient.synchronize(s.practice, s.career, s.health.hp)?;
    let rounds = s.combat_rounds();
    for r in rounds.iter().flatten() {
        s.area_combat.resolve(Some(*r));
    }
    s.area_motion
        .resolve_participants(s.area.as_deref(), &s.area_combat, &rounds);
    let retired: Vec<_> = s
        .ambient
        .rounds()
        .into_iter()
        .flatten()
        .filter(|r| !r.active())
        .map(|r| r.opponent.npc_id())
        .collect();
    for id in retired {
        s.ambient.retire(id);
        bard_hostile_actions::retire_target(s, Target::Enemy(id));
        puppetmaster_feedback_actions::retire_target(s, Target::Enemy(id))?;
        puppetmaster_circuits_actions::retire_target(s, Target::Enemy(id))?;
        puppetmaster_toolkit_actions::retire_target(s, Target::Enemy(id))?;
        pet_actions::cancel_enemy_cast(s, id);
    }
    if s.practice.is_some_and(|r| r.outcome == Outcome::Won) {
        let old = s.practice.unwrap().opponent.npc_id();
        if s.ambient
            .advance_target(s.practice.as_mut().unwrap(), &mut s.poison)?
        {
            bard_hostile_actions::retire_target(s, Target::Enemy(old));
            puppetmaster_feedback_actions::retire_target(s, Target::Enemy(old))?;
            s.auto_attack = None;
            s.selected_target = None;
        }
    }
    let rounds = s.combat_rounds();
    control_ops!(s).reconcile(&rounds);
    reconcile_party_abilities(s)?;
    reconcile_weapon_skill_effects(s)?;
    Ok(())
}

/// Formation bodies use their logical room/deadline lifecycle. Only ordinary
/// parked peers independently leash to their actual authored home.
fn leash_native_peers(s: &mut State) -> Result<(), String> {
    use crate::native_owners::Owner;
    let rows = s.native_bodies()?;
    let area = s
        .area
        .as_ref()
        .ok_or("Native peers lack their actual area")?
        .clone();
    let mut stopped = Vec::new();
    for row in rows {
        if !matches!(
            row.owner,
            Owner::AmbientLegacy(_) | Owner::AmbientOverflow(_)
        ) || !row.body.round.active()
        {
            continue;
        }
        let mut round = row.body.round;
        let id = round.opponent.npc_id();
        let actor = area.actor(id).ok_or("Native peer is no longer loaded")?;
        if s.player.position.xz().distance_squared(actor.home.xz())
            > crate::area_combat::HOME_RANGE.powi(2)
            && !field_leash(
                s.battle_group,
                &area,
                &s.area_motion,
                id,
                s.player.position,
                s.chase_range,
            )
            || s.area_motion.returning(id)
            || !s.area_combat.available(id)
        {
            round.finish(Outcome::Stopped);
            s.store_native_round(round)?;
            s.area_combat.resolve(Some(round));
            stopped.push(Some(round));
        }
    }
    s.area_motion
        .resolve_participants(Some(&area), &s.area_combat, &stopped);
    Ok(())
}

/// Rewards are consumed by actual Action→Won sites before this idempotent
/// population/motion/effect settlement. Never award a loaded terminal record.
fn settle_native(s: &mut State) -> Result<(), String> {
    use crate::native_owners::Owner;
    s.native_bodies()?;
    s.synchronize_native_hp(None)?;
    leash_native_peers(s)?;
    let rows = s.native_bodies()?;
    let rounds: Vec<_> = rows.iter().map(|row| Some(row.body.round)).collect();
    for round in rounds.iter().flatten() {
        s.area_combat.resolve(Some(*round));
    }
    // Authenticate terminal bodies before removing them: retirement must not
    // conceal an invalid reference, world, lease alias or missing population.
    s.validate_native_owners()?;
    s.area_motion
        .resolve_participants(s.area.as_deref(), &s.area_combat, &rounds);
    for row in rows.iter().filter(|row| !row.body.round.active()) {
        let actor = row.body.round.opponent.npc_id();
        let ordinary = matches!(
            row.owner,
            Owner::AmbientLegacy(_) | Owner::AmbientOverflow(_)
        ) || row.owner == Owner::Practice && !s.battle_group.member(actor)?;
        if !ordinary {
            continue;
        }
        native_retirement_actions::retire_target(s, actor)?;
        match row.owner {
            Owner::AmbientLegacy(_) => {
                s.ambient.retire(actor);
            }
            Owner::AmbientOverflow(_) => {
                s.mixed.owners.retire(actor);
            }
            _ => {}
        }
    }
    if let Some(primary) = s.practice {
        if matches!(primary.outcome, Outcome::Won | Outcome::Stopped)
            && !s.battle_group.member(primary.opponent.npc_id())?
            && s.mixed.owners.advance_primary(
                &mut s.practice,
                &mut s.poison,
                &mut s.battle_group,
                &mut s.ambient,
            )?
        {
            s.auto_attack = None;
            s.selected_target = None;
        }
    }
    let rounds = s.try_combat_rounds()?;
    s.mixed
        .control
        .reconcile(&mut s.battle_group.controls, &rounds)?;
    s.validate_native_owners()?;
    Ok(())
}
