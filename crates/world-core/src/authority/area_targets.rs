//! Who an area spell, weapon skill or pet move of the player's side reaches.
//!
//! As the original does it: every living enemy that could be attacked and
//! stands within the radius is struck, whether or not it fights already, and
//! there is no limit to their number. The ones that were idle join the fight
//! ([`gather`]) before the move counts its targets, so each is resolved,
//! rewarded and answered like any other. LandSandBoat is the behavioural
//! reference for the centre (the target's own place) and the radii.
//!
//! A wall between the centre and an enemy shelters nobody, as in the original:
//! only the distance and the height count ([`within`]). The caster's own line
//! of sight to the target is the cast's to judge.
//!
//! Left out are the bodies an ordinary attack could not reach either: people,
//! hidden and scripted bodies, monsters on their way home, a charmed monster
//! and, in a battlefield, whoever is not part of that battle.
use super::*;

/// How far above or below its centre an area action reaches (LandSandBoat).
pub(super) const HEIGHT: f32 = 8.;

/// Whether an area action of `radius` round `center` reaches `at`.
pub(super) fn within(center: Vec3, at: Vec3, radius: f32) -> bool {
    at.distance(center) <= radius && (at.y - center.y).abs() < HEIGHT
}

/// Bring every idle enemy `inside` holds into the fight, nearest first;
/// `victim` (0 the player, 1-6 a companion) is who it turns on. A body a rule refuses stays out and is not struck.
pub(super) fn gather_where(
    s: &mut State,
    from: Vec3,
    victim: u8,
    inside: impl Fn(Vec3) -> bool,
) -> Result<(), String> {
    let Some(area) = s.area.clone() else {
        return Ok(());
    };
    // Nobody is added to a scripted battle.
    if s.battle_group.active() {
        return Ok(());
    }
    let mut idle: Vec<(f32, u32)> = area
        .actors()
        .iter()
        .filter(|a| a.role == crate::area::Role::Hostile)
        .filter_map(|a| {
            let at = idle_at(s, a.id)?;
            inside(at).then(|| (at.distance(from), a.id))
        })
        .collect();
    idle.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let mut joined = false;
    for (_, id) in idle {
        joined |= aggro_actions::admit(s, id, victim) || beyond(s, id, victim);
    }
    if joined && s.real_magic.control_enabled() {
        let rounds = s.combat_rounds();
        control_ops!(s).prepare_pools(&rounds);
    }
    Ok(())
}

/// [`gather_where`] for a circle of `radius` yalms round `center`.
pub(super) fn gather(s: &mut State, center: Vec3, radius: f32, victim: u8) -> Result<(), String> {
    gather_where(s, center, victim, |at| within(center, at, radius))
}

/// Where `id` stands, when it is an enemy the player could attack that does
/// not fight yet.
fn idle_at(s: &State, id: u32) -> Option<Vec3> {
    if s.round_for_actor(id).is_some()
        || !s.area_combat.available(id)
        || s.area_motion.returning(id)
        || !ambient_actions::ordinary_actor(id).unwrap_or(false)
        || !s.npc_visible(id)
        || !dragoon_actions::npc_targetable(s, id)
        || !limbus_actions::targetable(s, id)
        || pet_actions::suppressed(s, id)
        || s.waits_in_arena(id)
    {
        return None;
    }
    control_position(s, id)
}

/// A body past the ordinary roster's seven beside the focus goes to the
/// larger one, as Horde Lullaby's do. Staged: `s` changes only on success.
fn beyond(s: &mut State, id: u32, victim: u8) -> bool {
    if s.ambient.len() < crate::ambient_combat::MAX_OTHERS {
        return false;
    }
    let mut next = s.clone();
    if ambient_actions::admit_parked(&mut next, crate::practice::Opponent::Area(id)).is_err()
        || next.validate_native_owners().is_err()
    {
        return false;
    }
    enmity_action(&mut next, id, victim);
    *s = next;
    true
}

/// The other enemies in the fight within `radius` yalms of `center`, after
/// [`gather`].
pub(super) fn others(s: &State, center: Vec3, radius: f32, main: u32) -> Vec<u32> {
    s.combat_rounds()
        .into_iter()
        .flatten()
        .filter(|r| r.active() && r.enemy_hp > 0)
        .map(|r| r.opponent.npc_id())
        .filter(|id| {
            *id != main && control_position(s, *id).is_some_and(|at| within(center, at, radius))
        })
        .collect()
}

/// An area weapon skill that struck `main` for `amount` at `center`.
/// ENGINE: the others within its radius take what the first took, as with an
/// alter ego's area move; the original resolves each by itself.
pub(super) fn weapon_skill(
    s: &mut State,
    id: crate::weapon_skills::Id,
    main: u32,
    center: Vec3,
    amount: u16,
    tp: u16,
) -> Result<(), String> {
    let radius = retail_weapon_skill_actions::row(s, id).map_or(0, |r| r.radius);
    if radius == 0 || retail_weapon_skill_actions::is_mp_row(s, id) {
        return Ok(());
    }
    gather(s, center, f32::from(radius), 0)?;
    for other in others(s, center, f32::from(radius), main) {
        let Some(mut round) = s.round_for_actor(other).filter(|r| r.active()) else {
            continue;
        };
        enmity_action(s, other, 0);
        let dealt = round.apply_extra_damage(amount);
        store_control_round(s, round)?;
        if dealt > 0 {
            hurt_control_target(s, other, true);
            enmity_damage(s, other, 0, dealt);
            record_dark_enemy_tp(s, other, 60);
        }
        s.battle.push(
            s.clock.ticks(),
            crate::battle::Kind::Hit {
                opponent: round.opponent,
                outgoing: true,
                amount: dealt,
                source: crate::battle::Source::WeaponSkill(id),
                braced: false,
            },
        );
        retail_weapon_skill_actions::added_effect(s, id, round.opponent, tp, dealt > 0)?;
        award_control_secondary(s, round)?;
    }
    Ok(())
}
