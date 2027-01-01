//! Actual Requiem consumers. Other hostile families stay gated until their
//! independent named mechanics and compatible receipts are implemented.
use super::*;
use crate::{
    bard_catalog::Family,
    bard_music::{Aim, Key, Origin, Source},
    pets::{Recipient, Target},
};

fn world(s: &State) -> (u64, u64) {
    s.area
        .as_ref()
        .map_or((0, 0), |a| (a.binding().scene, a.identity()))
}
pub(super) fn native_live(s: &State, id: u32) -> bool {
    s.area.as_ref().is_some_and(|a| {
        a.actor(id)
            .is_some_and(|a| a.role == crate::area::Role::Hostile)
    }) && s.area_combat.available(id)
        && !s.area_motion.returning(id)
        && s.round_for_actor(id)
            .is_some_and(|r| r.active() && r.enemy_hp > 0)
}
pub(super) fn live(s: &State, key: Key) -> bool {
    let listed = s
        .bard_effects
        .expanded(&s.mixed.bard)
        .keys()
        .any(|k| k == key);
    let in_world = (key.scene, key.population) == world(s);
    listed
        && match key.target {
            Target::Enemy(id) => in_world && native_live(s, id),
            Target::Friendly(r @ Recipient::HostilePet { .. }) => {
                in_world && pet_offense::recipient_pet(s, r).is_some_and(|p| p.scene() == key.scene)
            }
            // Friendly keys are world-less; an enemy Bard's song on the player
            // lives while the player does.
            Target::Friendly(Recipient::Player) => s.health.hp > 0,
            _ => false,
        }
}
fn position(s: &State, target: Target) -> Option<Vec3> {
    match target {
        Target::Enemy(id) => control_position(s, id),
        Target::Friendly(r @ Recipient::HostilePet { .. }) => {
            pet_offense::recipient_pet(s, r).map(|p| p.position())
        }
        _ => None,
    }
}
fn reachable(s: &State, target: Target, range: u16) -> bool {
    position(s, target).is_some_and(|p| {
        p.distance_squared(s.player.position) <= (f32::from(range) / 100.).powi(2)
            && s.collision
                .segment_hit(s.player.position + Vec3::Y, p + Vec3::Y)
                .is_none()
    })
}
pub(super) fn target_blocker(s: &State, target: Target) -> Option<&'static str> {
    if !s.bard_hostile_available {
        return Some("This catalog lacks actual hostile song consumers");
    }
    if s.bard_effects.expanded(&s.mixed.bard).counters().1 == u64::MAX {
        return Some("The hostile song random stream is exhausted");
    }
    match target {
        Target::Enemy(id) => {
            if let Some(reason) = s.encounter_target_blocker(id) {
                return Some(reason);
            }
        }
        Target::Friendly(r @ Recipient::HostilePet { .. }) => {
            if pet_offense::recipient_pet(s, r).is_none() || !dragoon_actions::targetable(s, r) {
                return Some("Choose the current living hostile pet");
            }
        }
        _ => return Some("Choose a hostile song target"),
    }
    if !reachable(s, target, 2000) {
        return Some("Approach the hostile target within20m and sight");
    }
    let mut field = s.bard_effects;
    let mut overflow = s.mixed.bard.clone();
    let used = s.mixed.owners.used();
    // Preview the same life cleanup as actual admission. Inert legacy keys
    // must not falsely exhaust capacity before the first compatible request.
    let stale: Vec<_> = field
        .expanded(&overflow)
        .keys()
        .filter(|key| {
            matches!(
                key.target,
                Target::Enemy(_) | Target::Friendly(Recipient::HostilePet { .. })
            ) && !live(s, *key)
        })
        .collect();
    let bound = world(s);
    let mut fx = super::bard_fx_ops::BardFx::new(used, &mut overflow, &mut field);
    for key in stale {
        fx.retire(key);
    }
    if fx.ensure_key(target, bound).is_err() {
        return Some("No free hostile song lifetime slot");
    }
    None
}

impl Authority {
    pub fn with_bard_hostile_content(mut self, available: bool) -> Result<Self, String> {
        if self.state.career.main().is_some() {
            return Err("Configure hostile songs before creation or restore".into());
        }
        if available {
            if !self.state.bard_available {
                return Err("Hostile songs require every Bard primitive policy".into());
            }
            crate::bard_hostile::validate_definition()?;
        }
        self.state.bard_hostile_available = available;
        Ok(self)
    }
}

pub(super) fn cast(
    s: &mut State,
    quote: crate::bard_music::Quote,
    target: Target,
) -> Result<bool, String> {
    let mut next = s.clone();
    reconcile(&mut next);
    let peaceful = !aggro_actions::busy(&next);
    if let Target::Enemy(id) = target {
        start_encounter_state(&mut next, crate::practice::Opponent::Area(id))?;
    }
    let bound = world(&next);
    let key = bard_fx!(next).ensure_key(target, bound)?;
    if !live(&next, key) {
        return Ok(false);
    }
    if !next
        .bard_runtime
        .begin(Source::Player, world(&next), quote, Aim::Hostile(key))?
    {
        return Ok(false);
    }
    super::bard_actions::hurry(&mut next);
    // A valid song can pull an ordinary native encounter without autoattack.
    // Its hostile action claims the same real hate ledger as other enfeebles;
    // a monster at peace is claimed when the song reaches it.
    match target {
        Target::Enemy(id) if peaceful && engage_actions::applies(&next, id) => {}
        Target::Enemy(id) => enmity_action(&mut next, id, 0),
        Target::Friendly(Recipient::HostilePet { .. }) => {
            if next.party_abilities.enabled() {
                next.pets
                    .hostile_mut()
                    .enmity_recipient(Recipient::Player, 1, 3)?;
            }
        }
        _ => return Ok(false),
    }
    *s = next;
    Ok(true)
}

/// Reconcile actual lives, including an ended pending cast. Empty old keys may
/// occur as inert saved history; this does not enable another hostile family.
pub(super) fn reconcile(s: &mut State) {
    if !s.bard_hostile_available {
        return;
    }
    let keys: Vec<_> = s
        .bard_effects
        .expanded(&s.mixed.bard)
        .keys()
        .filter(|k| {
            matches!(
                k.target,
                Target::Enemy(_)
                    | Target::Friendly(Recipient::HostilePet { .. } | Recipient::Player)
            )
        })
        .collect();
    for key in keys {
        if !live(s, key) {
            bard_fx!(s).retire(key);
        }
    }
    if s.bard_runtime
        .pending(Source::Player)
        .is_some_and(|p| matches!(p.aim, Aim::Hostile(k) if !live(s,k)))
    {
        s.bard_runtime.interrupt(Source::Player);
    }
}

pub(super) fn retire_target(s: &mut State, target: Target) {
    if !s.bard_hostile_available {
        return;
    }
    let keys: Vec<_> = s
        .bard_effects
        .expanded(&s.mixed.bard)
        .keys()
        .filter(|k| k.target == target)
        .collect();
    for key in keys {
        bard_fx!(s).retire(key);
    }
}

/// Where a released song's reach is measured from.
#[derive(Clone, Copy)]
enum Reach {
    /// The singer, with the captured song range (single-target resolution).
    Player,
    /// The living anchor of an area song, with the captured song radius.
    Anchor(Vec3),
}

pub(super) fn release(s: &mut State, p: crate::bard_runtime::Pending) -> Result<bool, String> {
    if p.quote.song.native() == crate::bard_sleep::HORDE {
        // Atomic batch: any refusal (e.g. exhausted capacity) leaves every
        // owner, life, key, draw and hate unchanged; the paid recast stays.
        let mut next = s.clone();
        return Ok(match release_horde(&mut next, p) {
            Ok(applied) => {
                *s = next;
                applied
            }
            Err(_) => {
                s.battle.push(
                    s.clock.ticks(),
                    crate::battle::Kind::BardSongResolved {
                        song: p.quote.song,
                        target: match p.aim {
                            Aim::Hostile(key) => key.target,
                            _ => Target::Friendly(Recipient::Player),
                        },
                        divisor: None,
                        applied: false,
                    },
                );
                false
            }
        });
    }
    let mut next = s.clone();
    let applied = release_inner(&mut next, p, Reach::Player)?;
    *s = next;
    Ok(applied)
}

/// Horde Lullaby. The living anchor resolves exactly like Foe Lullaby. Every
/// other ordinary hostile in the captured radius with line of sight from the
/// anchor's current pose is admitted (if not yet engaged), keyed, given action
/// enmity and resolved with its own resistance draw, all in one staged batch.
/// No silent truncation: a refused member refuses the whole batch.
fn release_horde(s: &mut State, p: crate::bard_runtime::Pending) -> Result<bool, String> {
    let Aim::Hostile(anchor) = p.aim else {
        return Err("Horde Lullaby lacks its actual anchor life".into());
    };
    let Target::Enemy(anchor_id) = anchor.target else {
        return Err("Horde Lullaby requires a native anchor".into());
    };
    if !live(s, anchor) {
        return Ok(false);
    }
    let center = position(s, anchor.target).ok_or("Horde anchor lacks its actual pose")?;
    let radius = f32::from(p.quote.radius) / 100.;
    if radius <= 0. {
        return Err("Horde Lullaby lacks its captured radius".into());
    }
    let area = s
        .area
        .clone()
        .ok_or("Horde Lullaby requires its actual area")?;
    let mut members = Vec::new();
    for actor in area.actors() {
        let id = actor.id;
        if id == anchor_id
            || actor.role != crate::area::Role::Hostile
            || !ambient_actions::ordinary_actor(id).unwrap_or(false)
            || !s.area_combat.available(id)
            || s.area_motion.returning(id)
        {
            continue;
        }
        let Some(pos) = control_position(s, id) else {
            continue;
        };
        if pos.distance_squared(center) > radius * radius
            || s.collision
                .segment_hit(center + Vec3::Y, pos + Vec3::Y)
                .is_some()
        {
            continue;
        }
        match s.round_for_actor(id) {
            Some(r) if !r.active() => continue,
            _ => members.push(id),
        }
    }
    let mut applied = release_inner(s, p, Reach::Player)?;
    for id in members {
        if s.round_for_actor(id).is_none() {
            ambient_actions::admit_parked(s, crate::practice::Opponent::Area(id))?;
        }
        let bound = world(s);
        let key = bard_fx!(s).ensure_key(Target::Enemy(id), bound)?;
        enmity_action(s, id, 0);
        let member = crate::bard_runtime::Pending {
            aim: Aim::Hostile(key),
            ..p
        };
        applied |= release_inner(s, member, Reach::Anchor(center))?;
    }
    s.validate_native_owners()?;
    Ok(applied)
}
fn release_inner(
    s: &mut State,
    p: crate::bard_runtime::Pending,
    reach: Reach,
) -> Result<bool, String> {
    let Aim::Hostile(key) = p.aim else {
        return Err("Hostile song lacks its actual life".into());
    };
    let definition = crate::bard_catalog::definition(p.quote.song);
    let extra = matches!(
        definition.family,
        Family::Threnody | Family::Finale | Family::Elegy
    );
    let sleep = crate::bard_sleep::lullaby(p.quote.song.native());
    if !s.bard_hostile_available
        || (definition.family != Family::Requiem && !extra && !sleep)
        || extra && !s.bard_enfeebling_available
        || sleep && !s.bard_sleep_available
    {
        return Err("Hostile song consumer is unavailable".into());
    }
    if !live(s, key) {
        return Ok(false);
    }
    let mut field = s.bard_effects;
    let mut overflow = s.mixed.bard.clone();
    let used = s.mixed.owners.used();
    if !field
        .expanded(&overflow)
        .hostile_release_fresh(key, p.origin)?
    {
        return Ok(false);
    }
    let mut divisor = None;
    let mut applied = false;
    let mut finale_roll = None;
    let in_reach = match reach {
        Reach::Player => reachable(s, key.target, p.quote.range),
        Reach::Anchor(center) => position(s, key.target).is_some_and(|pos| {
            pos.distance_squared(center) <= (f32::from(p.quote.radius) / 100.).powi(2)
        }),
    };
    if in_reach {
        if let Target::Enemy(id) = key.target {
            concealment_actions::shed(s, concealment_actions::Shed::Detectable);
            aggro_actions::landed(s, id);
        }
        let level = puppetmaster_feedback_actions::target_level(s, key.target)
            .ok_or("Living song target lacks its actual level")?;
        let affinity_element = match definition.cast_element {
            crate::bard_catalog::Element::Fire => Some(crate::enemies::Element::Fire),
            crate::bard_catalog::Element::Ice => Some(crate::enemies::Element::Ice),
            crate::bard_catalog::Element::Wind => Some(crate::enemies::Element::Wind),
            crate::bard_catalog::Element::Earth => Some(crate::enemies::Element::Earth),
            crate::bard_catalog::Element::Lightning => Some(crate::enemies::Element::Lightning),
            crate::bard_catalog::Element::Water => Some(crate::enemies::Element::Water),
            crate::bard_catalog::Element::Light => Some(crate::enemies::Element::Light),
            crate::bard_catalog::Element::Dark => None,
        };
        let resistance = match key.target {
            Target::Enemy(id) => {
                let reference = s
                    .round_for_actor(id)
                    .and_then(|r| r.enemy_reference())
                    .ok_or("Requiem target lacks its actual bound enemy definition")?;
                let def = crate::enemies::builtin()?.resolve(reference)?;
                affinity_element.map_or(0, |e| i16::from(def.resistance_adjustment(e)))
            }
            Target::Friendly(r @ Recipient::HostilePet { .. })
                if s.bard_enfeebling_available || sleep =>
            {
                pet_offense::recipient_pet(s, r)
                    .and_then(|p| p.source_actor())
                    .and_then(|id| crate::enemies::builtin().ok()?.actor(id).ok())
                    .zip(affinity_element)
                    .map_or(0, |(def, e)| i16::from(def.resistance_adjustment(e)))
            }
            _ => 0,
        };
        let resistance = resistance
            - bard_enfeebling_actions::element_bonus(s, key.target, definition.cast_element)
            - s.job_rank("song_accuracy_bonus") as i16;
        let roll = field.sample_percentile()?;
        let d = crate::control_magic::resist_divisor(
            roll,
            crate::bard_hostile::threshold(p.quote.capture, level, resistance),
        );
        divisor = Some(d);
        if d != 0 && definition.family == Family::Finale {
            finale_roll = Some(u16::from(roll));
        } else if d != 0 && (!sleep || !bard_sleep_actions::lullaby_blocked(s, key.target)) {
            applied = super::bard_fx_ops::BardFx::new(used, &mut overflow, &mut field)
                .apply_hostile(key, p.origin, p.quote, d)?;
        }
    }
    if !applied {
        if used {
            field
                .expanded_mut(&mut overflow)
                .consume_hostile_release(key, p.origin)?;
        } else {
            field.consume_hostile_release(key, p.origin)?;
        }
    }
    s.bard_effects = field;
    s.mixed.bard = overflow;
    if applied && sleep {
        bard_sleep_actions::applied(s, key.target)?;
    }
    if let Some(roll) = finale_roll {
        applied = bard_enfeebling_actions::dispel_target(s, key.target, roll);
    }
    s.battle.push(
        s.clock.ticks(),
        crate::battle::Kind::BardSongResolved {
            song: p.quote.song,
            target: key.target,
            divisor,
            applied,
        },
    );
    Ok(applied)
}

pub(super) fn pulse(
    s: &mut State,
    key: Key,
    amount: u16,
    origin: Origin,
    native_wake: bool,
) -> Result<bool, String> {
    let enemy_on_player = matches!(origin.source, Source::Enemy(_))
        && key.target == Target::Friendly(Recipient::Player);
    if !s.bard_hostile_available || origin.source != Source::Player && !enemy_on_player {
        return Err("Requiem pulse requires its actual player consumer".into());
    }
    if !live(s, key) {
        return Ok(false);
    }
    let mut primary_fatal = false;
    let actual = match key.target {
        Target::Enemy(id) => {
            let mut round = s
                .round_for_actor(id)
                .ok_or("Requiem native life disappeared")?;
            let n = round.poison(amount).unwrap_or(0);
            store_control_round(s, round)?;
            enmity_damage(s, id, 0, n);
            // Ordinary frames already compare this actual HP debit in their
            // shared wake pass. Emote frames need the direct callback instead;
            // doing both would give Bind two break rolls for one DOT pulse.
            if native_wake {
                hurt_control_target(s, id, n > 0);
            }
            s.party_battle.player_hit(n);
            if s.practice.is_some_and(|r| r.opponent == round.opponent) {
                // The enclosing frame owns the primary victory. Returning this
                // fact lets its ordinary OR emote branch settle it once.
                primary_fatal = round.outcome == crate::practice::Outcome::Won;
            } else {
                award_control_secondary(s, round)?;
            }
            if round.outcome == crate::practice::Outcome::Won {
                s.area_combat.resolve(Some(round));
                let rounds = s.combat_rounds();
                s.area_motion
                    .resolve_participants(s.area.as_deref(), &s.area_combat, &rounds);
            }
            n
        }
        Target::Friendly(r @ Recipient::HostilePet { .. }) => {
            // Authenticate key/generation before touching HP, not afterward.
            let n = s.pets.hostile_mut().receive_damage(amount);
            pet_offense::periodic_pet_damage(s, r, n, true)?;
            if n > 0 {
                bard_fx!(s).wake(key);
            }
            n
        }
        // Enemy Bard Requiem on the player: actual status damage through the
        // shared player path (mitigation, absorption, KO), no reward.
        Target::Friendly(Recipient::Player) if enemy_on_player => {
            let n = hurt_player(s, amount);
            sync_player_hp(s);
            n
        }
        _ => return Err("Player Requiem cannot damage a friendly body".into()),
    };
    s.battle.push(
        s.clock.ticks(),
        crate::battle::Kind::BardSongDamage {
            target: key.target,
            amount: actual,
        },
    );
    reconcile(s);
    Ok(primary_fatal)
}

pub(super) fn validate_checkpoint(
    cp: &Checkpoint,
    scene: u64,
    area: Option<&crate::area::Definition>,
    available: bool,
) -> Result<(), String> {
    let mut keys: Vec<Key> = cp
        .bard_effects
        .expanded(&cp.mixed.bard)
        .harmful_songs()
        .map(|(k, _)| k)
        .collect();
    if let Some(p) = cp.bard_runtime.pending(Source::Player) {
        if let Aim::Hostile(k) = p.aim {
            keys.push(k);
        }
    }
    // An enemy singer's own buff needs its living singer.
    keys.extend(
        cp.bard_effects
            .expanded(&cp.mixed.bard)
            .beneficial_songs()
            .filter_map(|(t, _)| match t {
                crate::bard_effects::BuffTarget::Enemy(k) => Some(k),
                _ => None,
            }),
    );
    // An enemy singer's pending song needs its living caster and, when
    // hostile, the player recipient key.
    if let Some(caster) = cp.bard_runtime.enemy_key() {
        if let Some(p) = cp.bard_runtime.pending(Source::Enemy(caster)) {
            keys.push(caster);
            if let Aim::Hostile(k) = p.aim {
                keys.push(k);
            }
        }
    }
    for key in keys {
        if !available {
            return Err(
                "Saved hostile songs require their exact consumer policy; preserve save".into(),
            );
        }
        if !cp
            .bard_effects
            .expanded(&cp.mixed.bard)
            .keys()
            .any(|k| k == key)
            || key.target != Target::Friendly(Recipient::Player)
                && (key.scene, key.population) != (scene, cp.area_identity)
        {
            return Err("Saved hostile song lacks its exact world life".into());
        }
        let alive = match key.target {
            Target::Enemy(id) => {
                area.is_some_and(|a| {
                    a.actor(id)
                        .is_some_and(|a| a.role == crate::area::Role::Hostile)
                }) && cp.area_combat.available(id)
                    && !cp.area_motion.returning(id)
                    && cp
                        .combat_rounds()
                        .into_iter()
                        .flatten()
                        .any(|r| r.active() && r.enemy_hp > 0 && r.opponent.npc_id() == id)
            }
            Target::Friendly(r @ Recipient::HostilePet { owner, .. }) => {
                let p = cp.pets.hostile();
                p.alive()
                    && p.placed()
                    && p.scene() == scene
                    && p.admits(r)
                    && cp
                        .combat_rounds()
                        .into_iter()
                        .flatten()
                        .any(|r| r.active() && r.opponent.npc_id() == owner)
            }
            // Only an enemy singer harms the player; world-less while alive.
            Target::Friendly(Recipient::Player) => cp.health.hp > 0,
            _ => false,
        };
        if !alive {
            return Err("Saved hostile song belongs to an ended or missing body".into());
        }
    }
    Ok(())
}

/// Candidate-only cleanup for explicit scene/life departure. Callers already
/// retire combat; keep historical counters, paid recasts and friendly songs.
pub fn retire_bard_hostile_checkpoint(cp: &mut Checkpoint) {
    let d = cp.data_mut();
    crate::bard_hostile::depart(&mut d.bard_effects, &mut d.bard_runtime);
}

pub(super) fn depart(s: &mut State) {
    crate::bard_hostile::depart(&mut s.bard_effects, &mut s.bard_runtime);
}
