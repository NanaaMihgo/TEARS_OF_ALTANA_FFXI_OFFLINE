//! The battlefields' arenas: where a fight starts, the circle inside the
//! arena that leads out, the scenes a mission's fight opens and ends with,
//! and its level cap.
//!
//! **Where a fight starts.** The original sets the party down at the far end
//! of the arena's own tunnel, beside a second Burning Circle (a Shimmering
//! Circle, an Ore Door, ...), 40 to 130 yalms from the monsters. Those places
//! are the entry events' (32000) last player poses in the owned install, which
//! agree with LandSandBoat's `npc_list` rows of the inner circles (read as
//! positions).
//!
//! **The way out.** There is no line to cross: examining the inner circle asks
//! whether to run away (the owned event 32003) and leaves the fight. ENGINE:
//! without an event cache it leaves at once.
//!
//! **Scenes.** A mission fight's entry (32000) and win (32001) events, by the
//! fight's number in LandSandBoat's battlefield scripts (`index`; read as a
//! behaviour reference).
//!
//! **ENGINE-AUTHORED.** A mission formation's monsters wait while the
//! character prepares: the fight, and its clock, begin as the character comes
//! within [`WAKE`] yalms of one of them. The Throne Room's and two of Qu'Bia
//! Arena's formations stand where the area plan authored them, not in an arena
//! with a tunnel; there the start is a clear spot [`RING`] yalms away.
use crate::collision::CollisionWorld;
use glam::{Vec2, Vec3};

/// How near a waiting formation's monster notices the character (yalms):
/// farther than any spell reaches.
pub const WAKE: f32 = 21.;
/// How far a fight in an arena may range from a monster's own place.
pub const REACH: f32 = 160.;
/// The distances tried for a start where the arena has no tunnel.
pub const RING: [f32; 4] = [30., 28., 26., 24.];
/// The nearest and farthest a start may be from the fight's monsters.
const SPAN: std::ops::RangeInclusive<f32> = 15. ..=160.;

/// Where the fights of an arena start: the area and the place (engine frame).
const STARTS: [(u16, [f32; 3]); 27] = [
    (139, [-416.581, -118.29, -27.347]),
    (139, [-176.798, 1.709, 152.569]),
    (139, [63.131, 121.709, 332.551]),
    (140, [-209.2, 10.6, 31.6]),
    (144, [-260.8, -60.304, -139.564]),
    (144, [-60.971, -0.304, 20.262]),
    (144, [139.246, 59.695, 140.031]),
    (146, [-139.043, -55.885, -140.739]),
    (146, [21.007, 4.114, 59.248]),
    (146, [180.94, 64.114, 259.256]),
    (206, [-399.882, 199.5, 496.178]),
    (206, [0.015, -0.499, 96.205]),
    (206, [399.915, -200.499, -303.828]),
    (165, [-441.6, 167.0, -240.2]),
    (168, [-0.039, -97.124, -306.483]),
    (170, [383.134, -47.499, -419.967]),
    (170, [-16.963, -9.5, -20.0]),
    (57, [-179.0, -32.1, 125.1]),
    (64, [286.5, 124.4, 379.9]),
    (67, [219.1, 31.0, 274.2]),
    (6, [-440.1, 0.2, 836.1]),
    (8, [-635.0, 0.2, -524.1]),
    (10, [-240.035, 18.249, 209.766]),
    (13, [-530.3, -120.0, -100.0]),
    (17, [-240.0, 62.0, -36.1]),
    (21, [-240.0, -58.0, 36.1]),
    (31, [-529.3, -80.3, -0.8]),
];

/// The circles inside the arenas that lead out: the area, the owned entity id,
/// its owned name and place (engine frame). The Shrouded Maw's and Monarch
/// Linn's take the id after their own, which `bcnm::ENTRANCES` uses.
pub const EXITS: [(u16, u32, &str, [f32; 3]); 21] = [
    (139, 0x0108_b224, CIRCLE, [-416.581, -118.29, -27.347]),
    (139, 0x0108_b225, CIRCLE, [-176.798, 1.709, 152.569]),
    (139, 0x0108_b226, CIRCLE, [63.131, 121.709, 332.551]),
    (144, 0x0109_02dc, CIRCLE, [-260.8, -60.304, -139.564]),
    (144, 0x0109_02dd, CIRCLE, [-60.971, -0.304, 20.262]),
    (144, 0x0109_02de, CIRCLE, [139.246, 59.695, 140.031]),
    (146, 0x0109_2242, CIRCLE, [-139.043, -55.885, -140.739]),
    (146, 0x0109_2243, CIRCLE, [21.007, 4.114, 59.248]),
    (146, 0x0109_2244, CIRCLE, [180.94, 64.114, 259.256]),
    (206, 0x010c_e253, CIRCLE, [-399.882, 199.5, 496.178]),
    (206, 0x010c_e254, CIRCLE, [0.015, -0.499, 96.205]),
    (206, 0x010c_e255, CIRCLE, [399.915, -200.499, -303.828]),
    (165, 0x010a_50da, "Ore Door", [-435.85, 169.65, -240.0]),
    (168, 0x010a_80b4, SHIMMER, [-0.039, -97.124, -306.483]),
    (168, 0x010a_80b5, SHIMMER, [-0.014, 2.874, -66.402]),
    (168, 0x010a_80b6, SHIMMER, [0.016, 102.874, 173.852]),
    (170, 0x010a_a08f, SPIRAL, [383.134, -47.499, -419.967]),
    (170, 0x010a_a090, SPIRAL, [-16.963, -9.5, -20.0]),
    (170, 0x010a_a091, SPIRAL, [-336.809, 52.499, 340.007]),
    (
        10,
        0x0100_a049,
        "Memento Circle",
        [-240.035, 18.249, 209.766],
    ),
    (
        31,
        0x0101_f093,
        "Spatial Displacement",
        [-518.521, -77.452, -1.691],
    ),
];
const CIRCLE: &str = "Burning Circle";
const SHIMMER: &str = "Shimmering Circle";
const SPIRAL: &str = "Moon Spiral";

/// Whether `id` is a circle inside an arena of `zone`.
pub fn is_exit(zone: u16, id: u32) -> bool {
    EXITS.iter().any(|e| (e.0, e.1) == (zone, id))
}

/// Whether `id` is a Burning Circle of `zone`, at an arena's way in or inside
/// it: one flat sigil draws them all.
pub fn is_burning_circle(zone: u16, id: u32) -> bool {
    crate::bcnm::is_circle(zone, id)
        || EXITS
            .iter()
            .any(|e| (e.0, e.1) == (zone, id) && e.2 == CIRCLE)
}

/// Where a fight in `zone` with monsters at `spots` starts: the arena's own
/// start nearest to them, if they stand in an arena.
pub fn start(zone: u16, spots: &[Vec3]) -> Option<Vec3> {
    let near = |at: Vec3| {
        spots
            .iter()
            .map(|s| s.distance(at))
            .min_by(f32::total_cmp)
            .filter(|d| SPAN.contains(d))
    };
    STARTS
        .iter()
        .filter(|(z, _)| *z == zone)
        .filter_map(|(_, at)| {
            let at = Vec3::from(*at);
            Some((near(at)?, at))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, at)| at)
}

fn floor(
    world: &CollisionWorld,
    at: Vec3,
    tolerance: f32,
    blocked: &impl Fn(Vec3) -> bool,
) -> Option<Vec3> {
    let ground = world.ground(Vec2::new(at.x, at.z), at.y + tolerance)?;
    let p = Vec3::new(at.x, ground.height, at.z);
    ((p.y - at.y).abs() <= tolerance && world.can_stand(p, 0.3) && !blocked(p)).then_some(p)
}

fn middle(spots: &[Vec3]) -> Vec3 {
    spots.iter().sum::<Vec3>() / spots.len().max(1) as f32
}

/// The place the character is set down for a fight with monsters at `spots`
/// (beside the arena's own [`start`], on the monsters' side, on the floor of
/// `world`), and what they face. `blocked`: where a body stands.
pub fn place(
    world: &CollisionWorld,
    zone: u16,
    spots: &[Vec3],
    blocked: impl Fn(Vec3) -> bool,
) -> Option<(Vec3, Vec3)> {
    let at = start(zone, spots)?;
    let middle = middle(spots);
    let on = (middle - at).with_y(0.).normalize_or_zero();
    [on * 1.5, on * 2.5, on, Vec3::ZERO]
        .into_iter()
        .chain([Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z].map(|v| v * 1.5))
        .find_map(|o| floor(world, at + o, 2., &blocked))
        .map(|p| (p, middle))
}

/// The start where the monsters stand in no arena with a tunnel
/// (ENGINE-AUTHORED places of the Throne Room and Qu'Bia Arena): a clear spot
/// in sight of them and well away from them.
pub fn ring(
    world: &CollisionWorld,
    zone: u16,
    spots: &[Vec3],
    blocked: impl Fn(Vec3) -> bool,
) -> Option<(Vec3, Vec3)> {
    if !matches!(zone, 165 | 206) || start(zone, spots).is_some() {
        return None;
    }
    let middle = middle(spots);
    // Monsters in an alcove: the circle beside them.
    let beside = STARTS
        .iter()
        .filter(|(z, _)| *z == zone)
        .map(|(_, at)| Vec3::from(*at))
        .filter(|at| at.distance(middle) < *SPAN.start());
    let seen: Vec<Vec3> = spots.iter().copied().chain(beside).collect();
    RING.into_iter().find_map(|r| {
        (0..64).find_map(|i| {
            let a = i as f32 * std::f32::consts::TAU / 64.;
            let p = floor(
                world,
                middle + Vec3::new(a.sin(), 0., a.cos()) * r,
                2.,
                &blocked,
            )?;
            (spots.iter().all(|s| s.distance(p) >= 20.)
                && seen
                    .iter()
                    .any(|s| world.segment_hit(p + Vec3::Y, *s + Vec3::Y).is_none()))
            .then_some((p, middle))
        })
    })
}

/// The number of the arena of `zone` that `at` is in (1 to 3), as the
/// battlefield events count them.
pub fn arena(zone: u16, at: Vec3) -> i32 {
    EXITS
        .iter()
        .filter(|e| e.0 == zone)
        .enumerate()
        .min_by(|a, b| {
            let d = |e: &(u16, u32, &str, [f32; 3])| Vec3::from(e.3).distance(at);
            d(a.1).total_cmp(&d(b.1))
        })
        .map_or(1, |(i, _)| i as i32 + 1)
}

/// The owned events of a battlefield: its entry, its win and its way out.
pub const ENTRY: u16 = 32000;
pub const WIN: u16 = 32001;
pub const LEAVE: u16 = 32003;
/// What [`LEAVE`] ends with when the character runs away.
pub const RUN_AWAY: i32 = 4;

/// What a mission formation's fight is besides its monsters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mission {
    pub formation: u32,
    /// Its entry scene's fight number.
    pub entry: Option<i32>,
    /// Its win scene's (`None` where a mission step plays that scene itself,
    /// or it holds none).
    pub win: Option<i32>,
    /// LandSandBoat's level cap.
    pub cap: u8,
}

const fn mission(formation: u32, entry: Option<i32>, win: Option<i32>, cap: u8) -> Mission {
    Mission {
        formation,
        entry,
        win,
        cap,
    }
}

/// The formations fought in an arena (`content/campaign/formations.txt`).
/// The two parts of Heir to the Light and of Where Two Paths Converge share
/// one scene at each end. LandSandBoat has no fight for 16, and 15 is fought
/// in the field.
pub const MISSIONS: [Mission; 14] = [
    mission(1, Some(0), Some(0), 75),
    mission(2, Some(0), Some(0), 25),
    mission(3, Some(0), Some(0), 25),
    mission(4, Some(0), None, 50),
    mission(5, Some(0), None, 75),
    mission(9, Some(3), Some(3), 75),
    mission(13, Some(4), None, 75),
    mission(14, None, Some(4), 75),
    mission(15, None, None, 75),
    mission(16, None, None, 75),
    mission(17, Some(3), Some(3), 75),
    mission(19, Some(1), None, 75),
    mission(20, None, None, 75),
    mission(21, Some(1), None, 75),
];

pub fn mission_of(formation: u32) -> Option<&'static Mission> {
    MISSIONS.iter().find(|m| m.formation == formation)
}

/// The entry event's parameters that play fight `index`'s scene with no menu.
pub fn entry_params(index: i32) -> [i32; 8] {
    [0, index, 0, 0, 0, 0, 0, 1]
}

/// The win event's: the arena, the time (seconds) and the party's size.
pub fn win_params(zone: u16, index: i32, arena: i32, seconds: i32, party: i32) -> [i32; 8] {
    [arena, seconds, party, seconds, i32::from(zone), index, 0, 0]
}

/// The places of the scenes' cast.
pub const CAST: &str = include_str!("../content/lsb/battlefield-cast.tsv");

/// Where the cast of battlefield event `event` of `zone` stands before the
/// scene moves it: the owned entity id, the place and the heading (engine
/// frame).
pub fn cast(zone: u16, event: u16) -> Vec<(u32, Vec3, f32)> {
    if !(ENTRY..=32004).contains(&event) {
        return Vec::new();
    }
    static ROWS: std::sync::OnceLock<Vec<(u16, u32, Vec3, f32)>> = std::sync::OnceLock::new();
    ROWS.get_or_init(|| {
        CAST.lines()
            .filter(|l| !l.starts_with('#') && !l.is_empty())
            .map(|l| {
                let f: Vec<&str> = l.split('\t').collect();
                assert_eq!(f.len(), 6, "battlefield-cast: {l}");
                let n = |i: usize| f[i].parse::<f32>().expect("battlefield-cast number");
                (
                    f[1].parse().expect("battlefield-cast zone"),
                    u32::from_str_radix(f[0], 16).expect("battlefield-cast id"),
                    Vec3::new(n(2), -n(3), n(4)),
                    crate::lsb_npcs::heading(f[5].parse().expect("battlefield-cast turn")),
                )
            })
            .collect()
    })
    .iter()
    .filter(|r| r.0 == zone)
    .map(|r| (r.1, r.2, r.3))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every orb and mission battlefield starts at its arena's own start, far
    /// from its monsters.
    #[test]
    fn every_battlefield_starts_away_from_its_monsters() {
        for f in crate::bcnm::table() {
            let spots: Vec<_> = f.spots().collect();
            let at = start(f.zone, &spots).unwrap_or_else(|| panic!("{} has no start", f.key));
            assert!(spots.iter().all(|s| s.distance(at) >= 15.), "{}", f.key);
        }
        for zone in [139, 144, 146, 206] {
            let starts: Vec<_> = STARTS.iter().filter(|s| s.0 == zone).collect();
            assert_eq!(starts.len(), 3);
            for (i, s) in starts.iter().enumerate() {
                assert_eq!(arena(zone, Vec3::from(s.1)), i as i32 + 1);
            }
        }
    }

    #[test]
    fn every_arena_formation_has_its_cap_and_the_rank_two_fights_their_scenes() {
        let catalog = crate::battle_group::builtin().unwrap();
        for id in 1..=32 {
            let Ok(f) = catalog.current(id) else { continue };
            // San d'Oria 9-1's birds come up beside the player, on the island.
            let arena = mission_of(id).is_some() && id != 15;
            assert_eq!(f.room_transport, arena, "formation {id}");
        }
        for id in [2, 3] {
            let m = mission_of(id).unwrap();
            assert_eq!((m.entry, m.win, m.cap), (Some(0), Some(0), 25));
        }
    }

    #[test]
    fn the_cast_of_a_scene_stands_in_its_arena() {
        let cast = cast(146, ENTRY);
        let guard = cast.iter().find(|c| c.0 == 0x0109_224c).unwrap();
        assert!(guard.1.distance(Vec3::new(-139.056, -55.732, -211.568)) < 0.01);
        assert!(super::cast(146, 1).is_empty());
    }
}
