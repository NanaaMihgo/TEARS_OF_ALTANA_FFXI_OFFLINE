//! re833: how a seated alter ego moves in a fight (LandSandBoat's Trust
//! movement types, `xi.trust.movementType` and the Trust controller; read
//! as a behaviour reference, the per-Trust types are the `movement` column
//! of `content/lsb/trusts.tsv`).
//!
//! - **Melee** (the default): closes to melee range of the target on the
//!   side it comes from and keeps repositioning while the target moves.
//! - **No move** (Kupipi, Ajido-Marujido, Shantotto ...): stays where it
//!   stands while it can reach its master and the target from there;
//!   otherwise repositions closer to the target, in reach of both.
//! - **Mid / long range** (Joachim, Ulmia, Cherukiki at 6, the long-range
//!   alter egos at 12): paths out to that distance from the target, holds
//!   while within 2.5 of it and in sight, repositions when the target moves
//!   out of that band.
//! - **Non-combat** (the Moogle, Brygid ...): keeps following the master.
//!
//! Idle (no target, or the party not assisting) every alter ego follows the
//! player in the companion formation. The engine's spell reach is shorter
//! than LandSandBoat's 15.0 casting distance for a heal
//! (`spellbook::STARTER_RANGE_METRES`), so the distances are capped to keep
//! an alter ego's heals in reach; alter egos whose distance is for a ranged
//! attack (rangers and corsairs: the engine has no alter-ego ranged attack)
//! close to melee range instead, so they still fight.
use crate::{jobs::Job, party_battle::Seat};
use glam::{Vec3, Vec3Swizzles};

/// LandSandBoat's casting distance for a no-move alter ego (yalms).
pub const CASTING_DISTANCE: f32 = 15.;
/// How far a no-move alter ego repositions from its target (LandSandBoat's
/// 9.0), capped so its master stays in the engine's heal reach.
pub const NO_MOVE_REPOSITION: f32 = 7.;
/// The band around a ranged distance an alter ego holds in (LandSandBoat's
/// `amount +/- 2.5`).
pub const RANGE_BAND: f32 = 2.5;
/// The ring a melee alter ego stands on around a target of the default
/// size, and the farthest it stays from it (the companion melee reach is
/// then 2.5, `crate::monster_size::DEFAULT_REACH`). A larger target moves
/// both out by its extra reach.
pub const MELEE_RING: f32 = 1.8;
pub const MELEE_HOLD: f32 = 2.2;
/// Beyond this an idle alter ego is placed beside its master again
/// (LandSandBoat's warp distance).
pub const WARP_DISTANCE: f32 = 30.;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stance {
    Melee,
    NoMove,
    /// Holds this far from the target.
    Range(f32),
    NonCombat,
}

/// The stance of a bound seat: its Trust's movement type, or for a
/// character companion its job's (casters hold, the rest close in).
pub fn stance(seat: Seat) -> Stance {
    use crate::trust::Movement as M;
    let job = seat.job.unwrap_or(Job::Warrior);
    let ranged_attack = matches!(job, Job::Ranger | Job::Corsair);
    // The engine's farthest range that keeps a heal on the master in reach.
    let cap = crate::spellbook::STARTER_RANGE_METRES - 1.;
    match seat.trust.and_then(crate::trust::get).map(|t| t.movement) {
        Some(M::Melee) => Stance::Melee,
        Some(M::NoMove) => Stance::NoMove,
        Some(M::NonCombat) => Stance::NonCombat,
        Some(M::MidRange | M::LongRange) if ranged_attack => Stance::Melee,
        Some(M::MidRange) => Stance::Range(6f32.min(cap)),
        Some(M::LongRange) => Stance::Range(12f32.min(cap)),
        None => match job {
            Job::WhiteMage
            | Job::BlackMage
            | Job::Scholar
            | Job::Geomancer
            | Job::Summoner
            | Job::Bard => Stance::NoMove,
            _ => Stance::Melee,
        },
    }
}

/// What one alter ego does this tick in a fight against `enemy`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// Stand where it is (facing the target).
    Hold,
    /// Walk towards this spot.
    Goal(Vec3),
    /// Follow the master in the formation.
    Follow,
}

/// Where the world lets an alter ego stand at `p` (its ground, standable),
/// and whether it sees `to` from there.
pub trait Ground {
    fn stand(&self, p: Vec3) -> Option<Vec3>;
    fn sees(&self, from: Vec3, to: Vec3) -> bool;
}

impl Ground for (&crate::collision::CollisionWorld, f32) {
    fn stand(&self, p: Vec3) -> Option<Vec3> {
        let (world, ceiling) = *self;
        world
            .ground(p.xz(), ceiling)
            .map(|g| Vec3::new(p.x, g.height, p.z))
            .filter(|pos| world.can_stand(*pos, 0.3))
    }
    fn sees(&self, from: Vec3, to: Vec3) -> bool {
        self.0.segment_hit(from + Vec3::Y, to + Vec3::Y).is_none()
    }
}

/// The first standable spot `radius` from `enemy`, starting on the side
/// `from` stands on and turning either way in eighth-turns, that `ok`
/// accepts (and that sees the enemy).
fn ring(
    world: &impl Ground,
    enemy: Vec3,
    from: Vec3,
    radius: f32,
    spread: f32,
    ok: impl Fn(Vec3) -> bool,
) -> Option<Vec3> {
    let side = (from - enemy).xz();
    let base = if side.length_squared() > 0.0001 {
        side.y.atan2(side.x)
    } else {
        0.
    } + spread;
    (0..16).find_map(|k| {
        let turn = (k + 1) / 2;
        let sign = if k % 2 == 0 { 1. } else { -1. };
        let angle = base + sign * turn as f32 * std::f32::consts::TAU / 16.;
        world
            .stand(enemy + Vec3::new(angle.cos(), 0., angle.sin()) * radius)
            .filter(|p| world.sees(*p, enemy) && ok(*p))
    })
}

/// LandSandBoat's movement for `stance` in seat `slot` (0-5), at
/// `position` (`moving`: it walked last tick, so a reposition carries on to
/// its spot), with the master at `owner` and the target at `enemy`, whose
/// melee reach is `reach` (`crate::monster_size::melee_reach`).
#[allow(clippy::too_many_arguments)]
pub fn step_reaching(
    world: &impl Ground,
    stance: Stance,
    slot: usize,
    position: Vec3,
    moving: bool,
    owner: Vec3,
    enemy: Vec3,
    reach: f32,
) -> Step {
    let to_enemy = position.distance(enemy);
    // A bigger target is reached from farther away.
    let extra = (reach - crate::monster_size::DEFAULT_REACH).max(0.);
    // Seats spread a little around the target so they do not stack.
    let spread = (slot as f32 - 2.5) * 0.45;
    match stance {
        Stance::NonCombat => Step::Follow,
        Stance::Melee => {
            if to_enemy <= MELEE_HOLD + extra {
                return Step::Hold;
            }
            ring(world, enemy, position, MELEE_RING + extra, spread, |_| true)
                .map_or(Step::Goal(enemy), Step::Goal)
        }
        Stance::NoMove => {
            let reach = crate::spellbook::STARTER_RANGE_METRES;
            let in_reach = |p: Vec3| {
                p.distance(owner) <= reach
                    && p.distance(enemy) <= CASTING_DISTANCE
                    && world.sees(p, owner)
                    && world.sees(p, enemy)
            };
            let spot = |p: Vec3| p.distance(owner) <= reach - 1. && world.sees(p, owner);
            // A reposition carries on until it stands its distance from the
            // target (the ring spot turns with it, so only the distance
            // counts).
            if in_reach(position) && (!moving || to_enemy <= NO_MOVE_REPOSITION + 0.5) {
                return Step::Hold;
            }
            match ring(world, enemy, position, NO_MOVE_REPOSITION, spread, spot)
                .or_else(|| ring(world, enemy, owner, NO_MOVE_REPOSITION, spread, spot))
            {
                Some(goal) => Step::Goal(goal),
                None if in_reach(position) => Step::Hold,
                None => Step::Follow,
            }
        }
        Stance::Range(distance) => {
            let band = if moving { 0.5 } else { RANGE_BAND };
            if (to_enemy - distance).abs() <= band && world.sees(position, enemy) {
                return Step::Hold;
            }
            ring(world, enemy, position, distance, spread, |_| true)
                .or_else(|| ring(world, enemy, owner, distance, spread, |_| true))
                .map_or(Step::Follow, Step::Goal)
        }
    }
}

/// LandSandBoat's formation distances: the first alter ego keeps to its
/// master closely, the others to the one in front (too close, most, ideal).
pub const FIRST_FOLLOW: (f32, f32, f32) = (1., 2., 1.5);
pub const FOLLOW: (f32, f32, f32) = (1.5, 3.5, 3.);

/// re834: where an idle alter ego at `position` walks to keep its place
/// behind `leader` (its master when `first`, else the alter ego seated
/// before it): away to the ideal distance plus a half when too close, up
/// to the ideal distance when too far, `None` while in formation.
pub fn formation(position: Vec3, leader: Vec3, first: bool) -> Option<Vec3> {
    let (close, far, ideal) = if first { FIRST_FOLLOW } else { FOLLOW };
    let offset = (position - leader).xz();
    let distance = offset.length();
    let away = if distance > 0.0001 {
        offset / distance
    } else {
        glam::Vec2::Y
    };
    let at = |d: f32| leader + Vec3::new(away.x, 0., away.y) * d;
    if distance < close {
        Some(at(ideal + 0.5))
    } else if distance > far {
        Some(at(ideal))
    } else {
        None
    }
}

/// ENGINE-AUTHORED (testers' wish): how thick an object or a wall an alter
/// ego walks through. LandSandBoat's Trusts path with its wall pass too
/// (`PATHFLAG_WALLHACK`).
pub const THROUGH: f32 = 6.;
/// How many ticks one that gets nowhere tries before it is placed beside its
/// master.
pub const LOST: u16 = 180;

/// The far side of what stands between `from` and `toward`: the nearest spot
/// on that line, within [`THROUGH`], where an alter ego can stand, about as
/// high as the line there. `blocked`: whether someone stands on a spot.
pub fn far_side(
    world: &crate::collision::CollisionWorld,
    from: Vec3,
    toward: Vec3,
    blocked: impl Fn(Vec3) -> bool,
) -> Option<Vec3> {
    const STEP: f32 = 0.25;
    const RISE: f32 = 1.5;
    let way = (toward - from).xz();
    let length = way.length();
    let steps = (length.min(THROUGH) / STEP) as usize;
    (2..=steps).find_map(|n| {
        let d = n as f32 * STEP;
        let at = from.xz() + way / length * d;
        let level = from.y + (toward.y - from.y) * d / length;
        let floor = world.ground(at, level + RISE)?.height;
        let spot = Vec3::new(at.x, floor, at.y);
        ((floor - level).abs() <= RISE && world.can_stand(spot, 0.3) && !blocked(spot))
            .then_some(spot)
    })
}

/// re834: LandSandBoat's declump: an engaged alter ego holding within 1.5
/// of another alter ego that stands still sidesteps a yalm round the
/// target, on the side away from it (`peers`: the other alter egos'
/// positions and whether they are walking). `None` when nothing is close
/// or the side step has no standable ground in sight of the target.
pub fn declump(
    world: &impl Ground,
    position: Vec3,
    enemy: Vec3,
    peers: &[(Vec3, bool)],
) -> Option<Vec3> {
    let near = peers
        .iter()
        .filter(|(p, moving)| !moving && p.xz().distance(position.xz()) < 1.5)
        .map(|(p, _)| *p)
        .min_by(|a, b| a.distance(position).total_cmp(&b.distance(position)))?;
    let to_enemy = (enemy - position).xz();
    if to_enemy.length_squared() < 0.0001 {
        return None;
    }
    let tangent = to_enemy.perp().normalize();
    let apart = (position - near).xz();
    let sign = if tangent.dot(apart) >= 0. { 1. } else { -1. };
    [1f32, -1.].into_iter().find_map(|turn| {
        let side = tangent * sign * turn;
        world
            .stand(position + Vec3::new(side.x, 0., side.y))
            .filter(|p| world.sees(*p, enemy))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Open ground with a wall along x = 0 from z = -3 to z = 3 (sight
    /// blocked across it).
    struct Field {
        wall: bool,
    }
    impl Ground for Field {
        fn stand(&self, p: Vec3) -> Option<Vec3> {
            (!(self.wall && p.x.abs() < 0.5 && p.z.abs() < 3.)).then_some(Vec3::new(p.x, 0., p.z))
        }
        fn sees(&self, from: Vec3, to: Vec3) -> bool {
            if !self.wall || (from.x < 0.) == (to.x < 0.) {
                return true;
            }
            let t = from.x / (from.x - to.x);
            (from.z + (to.z - from.z) * t).abs() >= 3.
        }
    }
    const OPEN: Field = Field { wall: false };

    fn seat(trust: u16) -> Seat {
        let t = crate::trust::get(trust).unwrap();
        Seat {
            job: Some(t.main),
            sub: t.sub,
            trust: Some(trust),
            role: crate::gambit::Role::default(),
        }
    }

    /// A step against a target of the default size.
    fn step(
        world: &impl Ground,
        stance: Stance,
        slot: usize,
        position: Vec3,
        moving: bool,
        owner: Vec3,
        enemy: Vec3,
    ) -> Step {
        let reach = crate::monster_size::DEFAULT_REACH;
        step_reaching(world, stance, slot, position, moving, owner, enemy, reach)
    }

    #[test]
    fn melee_rings_a_big_target_farther_out() {
        let enemy = Vec3::new(10., 0., 0.);
        let reach = crate::monster_size::DEFAULT_REACH + 2.;
        let Step::Goal(g) = step_reaching(
            &OPEN,
            Stance::Melee,
            2,
            Vec3::ZERO,
            false,
            Vec3::ZERO,
            enemy,
            reach,
        ) else {
            panic!("melee closes");
        };
        assert!((g.distance(enemy) - (MELEE_RING + 2.)).abs() < 0.01);
        // It holds where a small target's ring would have made it close in.
        let here = enemy - Vec3::X * (MELEE_HOLD + 1.5);
        assert_eq!(
            step_reaching(
                &OPEN,
                Stance::Melee,
                2,
                here,
                false,
                Vec3::ZERO,
                enemy,
                reach
            ),
            Step::Hold
        );
        assert_ne!(
            step(&OPEN, Stance::Melee, 2, here, false, Vec3::ZERO, enemy),
            Step::Hold
        );
    }

    #[test]
    fn stances_follow_the_lsb_movement_column() {
        assert_eq!(stance(seat(899)), Stance::Melee, "Excenmille");
        assert_eq!(stance(seat(900)), Stance::Melee, "Ayame");
        assert_eq!(stance(seat(898)), Stance::NoMove, "Kupipi");
        assert_eq!(stance(seat(904)), Stance::NoMove, "Ajido-Marujido");
        assert_eq!(stance(seat(911)), Stance::Range(6.), "Joachim");
        assert_eq!(stance(seat(916)), Stance::Range(6.), "Cherukiki");
        // Semih Lafihna's long range is for her ranged attack: she closes.
        assert_eq!(stance(seat(940)), Stance::Melee, "Semih Lafihna");
        let companion = |job| Seat {
            job: Some(job),
            sub: None,
            trust: None,
            role: crate::gambit::Role::default(),
        };
        assert_eq!(stance(companion(Job::WhiteMage)), Stance::NoMove);
        assert_eq!(stance(companion(Job::Monk)), Stance::Melee);
        assert_eq!(stance(companion(Job::Ranger)), Stance::Melee);
    }

    #[test]
    fn melee_closes_on_its_own_side_and_follows_a_moving_target() {
        let enemy = Vec3::new(10., 0., 0.);
        let Step::Goal(g) = step(
            &OPEN,
            Stance::Melee,
            2,
            Vec3::ZERO,
            false,
            Vec3::ZERO,
            enemy,
        ) else {
            panic!()
        };
        assert!((g.distance(enemy) - MELEE_RING).abs() < 0.01);
        assert!(g.x < enemy.x, "the near side: {g}");
        let here = Vec3::new(8.5, 0., 0.5);
        assert_eq!(
            step(&OPEN, Stance::Melee, 2, here, true, Vec3::ZERO, enemy),
            Step::Hold
        );
        // The target walks off: the alter ego goes after it.
        let moved = Vec3::new(14., 0., 3.);
        let Step::Goal(g) = step(&OPEN, Stance::Melee, 2, here, false, Vec3::ZERO, moved) else {
            panic!()
        };
        assert!(g.distance(moved) <= MELEE_HOLD);
    }

    #[test]
    fn no_move_holds_in_reach_and_repositions_out_of_it() {
        let enemy = Vec3::new(10., 0., 0.);
        let owner = Vec3::new(8.5, 0., 0.);
        // 6 from the owner, 8 from the target: stays.
        let near = Vec3::new(2., 0., 0.5);
        assert_eq!(
            step(&OPEN, Stance::NoMove, 1, near, false, owner, enemy),
            Step::Hold
        );
        // At the call spot 14 from the master: walks to 7 from the target.
        let far = Vec3::new(-5., 0., 2.);
        let Step::Goal(g) = step(&OPEN, Stance::NoMove, 1, far, false, owner, enemy) else {
            panic!()
        };
        assert!((g.distance(enemy) - NO_MOVE_REPOSITION).abs() < 0.01);
        assert!(g.distance(owner) <= crate::spellbook::STARTER_RANGE_METRES);
        // Behind a wall from the target: moves to where it sees it.
        let walled = Field { wall: true };
        let enemy = Vec3::new(3., 0., 0.);
        let owner = Vec3::new(1.5, 0., 0.);
        let behind = Vec3::new(-3., 0., 0.);
        let Step::Goal(g) = step(&walled, Stance::NoMove, 1, behind, false, owner, enemy) else {
            panic!()
        };
        assert!(walled.sees(g, enemy) && walled.sees(g, owner), "{g}");
    }

    #[test]
    fn ranged_holds_its_band_and_repositions_when_the_target_moves() {
        let enemy = Vec3::new(10., 0., 0.);
        let Step::Goal(g) = step(
            &OPEN,
            Stance::Range(6.),
            3,
            Vec3::new(-2., 0., 0.),
            false,
            Vec3::ZERO,
            enemy,
        ) else {
            panic!()
        };
        assert!((g.distance(enemy) - 6.).abs() < 0.01);
        assert_eq!(
            step(&OPEN, Stance::Range(6.), 3, g, false, Vec3::ZERO, enemy),
            Step::Hold
        );
        // Within the band: holds; the target walks 5 away: repositions.
        let off = g + Vec3::new(1.5, 0., 0.);
        assert_eq!(
            step(&OPEN, Stance::Range(6.), 3, off, false, Vec3::ZERO, enemy),
            Step::Hold
        );
        let moved = enemy + Vec3::new(5., 0., 0.);
        let Step::Goal(g2) = step(&OPEN, Stance::Range(6.), 3, g, false, Vec3::ZERO, moved) else {
            panic!()
        };
        assert!((g2.distance(moved) - 6.).abs() < 0.01);
        assert_eq!(
            step(&OPEN, Stance::NonCombat, 0, g, false, Vec3::ZERO, moved),
            Step::Follow
        );
    }

    /// re834: LandSandBoat's formation: the first alter ego keeps 1-2 of
    /// its master (1.5 ideal), the others 1.5-3.5 of the one in front (3
    /// ideal); too close steps away, too far closes, in between stands.
    #[test]
    fn formation_keeps_each_alter_ego_behind_the_one_in_front() {
        let leader = Vec3::new(0., 0., 0.);
        assert_eq!(formation(Vec3::new(0., 0., 1.8), leader, true), None);
        let close = formation(Vec3::new(0., 0., 0.5), leader, true).unwrap();
        assert!(
            (close.distance(leader) - 2.).abs() < 0.01 && close.z > 0.,
            "{close}"
        );
        let far = formation(Vec3::new(0., 0., 6.), leader, true).unwrap();
        assert!((far.distance(leader) - 1.5).abs() < 0.01, "{far}");
        assert_eq!(formation(Vec3::new(3., 0., 0.), leader, false), None);
        let far = formation(Vec3::new(8., 0., 0.), leader, false).unwrap();
        assert!((far - Vec3::new(3., 0., 0.)).length() < 0.01, "{far}");
        let close = formation(Vec3::new(-1., 0., 0.), leader, false).unwrap();
        assert!((close - Vec3::new(-3.5, 0., 0.)).length() < 0.01, "{close}");
    }

    /// re834: the declump: beside a still peer an alter ego sidesteps a
    /// yalm round the target, away from the peer; a walking peer or one
    /// 1.5 off leaves it be.
    #[test]
    fn declump_sidesteps_round_the_target_away_from_a_still_peer() {
        let enemy = Vec3::new(0., 0., 0.);
        let me = Vec3::new(0., 0., 1.8);
        let peer = Vec3::new(0.6, 0., 1.7);
        let side = declump(&OPEN, me, enemy, &[(peer, false)]).unwrap();
        assert!((side.distance(me) - 1.).abs() < 0.01, "{side}");
        assert!(side.x < me.x, "away from the peer: {side}");
        assert_eq!(declump(&OPEN, me, enemy, &[(peer, true)]), None);
        assert_eq!(
            declump(&OPEN, me, enemy, &[(Vec3::new(1.6, 0., 1.8), false)]),
            None
        );
        assert_eq!(declump(&OPEN, me, enemy, &[]), None);
    }
}
