//! Engine-authored encounter bounds. These are not decoded retail room rules.
//! Policy IDs and geometry semantics are permanent once saved in actor motion.
use crate::area::Definition;
use glam::{Vec2, Vec3, Vec3Swizzles};

pub(crate) const SAINTLY: u32 = 1;
pub(crate) const MEMBERS: [u32; 4] = [0x01092007, 0x01092008, 0x01092009, 0x0109200a];
const SCENE: u64 = 0x294e4a17fa8580c9;
const RADIUS: f32 = 16.;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Room {
    pub policy: u32,
    pub area_identity: u64,
    homes: [Vec3; 4],
}
impl Room {
    pub fn load(policy: u32, area: &Definition) -> Result<Self, String> {
        if policy != SAINTLY || area.binding().scene != SCENE || area.binding().area_ordinal != 146
        {
            return Err("Unknown or mismatched encounter room policy".into());
        }
        let mut homes = [Vec3::ZERO; 4];
        for (home, id) in homes.iter_mut().zip(MEMBERS) {
            *home = area
                .actor(id)
                .filter(|a| a.role == crate::area::Role::Hostile)
                .ok_or("Room policy lacks its exact hostile roster")?
                .home;
        }
        // Refuse an unexpectedly remapped population rather than allowing an
        // enormous/disconnected domain from a changed set of authored homes.
        if homes.iter().any(|p| {
            p.x < -151. || p.x > -129. || p.z < -231. || p.z > -209. || p.y < -58. || p.y > -54.
        }) {
            return Err("Room policy homes are outside the authored Balga room".into());
        }
        Ok(Self {
            policy,
            area_identity: area.identity(),
            homes,
        })
    }
    pub fn member(id: u32) -> bool {
        MEMBERS.contains(&id)
    }
    pub fn homes(self) -> [Vec3; 4] {
        self.homes
    }
    pub fn center(self) -> Vec3 {
        self.homes.into_iter().sum::<Vec3>() / 4.
    }
    pub fn radius(self) -> f32 {
        let center = self.center();
        self.homes
            .into_iter()
            .map(|p| p.xz().distance(center.xz()) + RADIUS)
            .fold(RADIUS, f32::max)
    }
    pub fn floor_ceiling(self) -> f32 {
        self.homes
            .iter()
            .map(|h| h.y)
            .fold(f32::NEG_INFINITY, f32::max)
            + 2.
    }
    pub fn contains(self, p: Vec3) -> bool {
        // The floor band prevents an overlapping upper/lower room from gaining
        // admission solely through XZ. Ground support is checked separately.
        p.is_finite()
            && p.y >= self.homes.iter().map(|h| h.y).fold(f32::INFINITY, f32::min) - 2.
            && p.y <= self.floor_ceiling()
            && self
                .homes
                .iter()
                .any(|h| p.xz().distance_squared(h.xz()) <= RADIUS * RADIUS)
    }
    pub fn contains_segment(self, from: Vec3, to: Vec3) -> bool {
        self.contains(from)
            && self.contains(to)
            && disk_union_segment(&self.homes.map(|p| p.xz()), RADIUS, from.xz(), to.xz())
    }
}

// Exact interval coverage, rather than sampling or testing only endpoints.
// A union of overlapping disks need not be convex.
fn disk_union_segment(homes: &[Vec2], radius: f32, from: Vec2, to: Vec2) -> bool {
    let delta = to - from;
    let a = delta.length_squared();
    if a <= 1e-12 {
        return homes
            .iter()
            .any(|h| from.distance_squared(*h) <= radius * radius);
    }
    let mut intervals = Vec::with_capacity(homes.len());
    for home in homes {
        let offset = from - *home;
        let b = offset.dot(delta);
        let disc = b * b - a * (offset.length_squared() - radius * radius);
        if disc < 0. {
            continue;
        }
        let root = disc.sqrt();
        let lo = ((-b - root) / a).max(0.);
        let hi = ((-b + root) / a).min(1.);
        if lo <= hi {
            intervals.push((lo, hi));
        }
    }
    intervals.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut covered = 0.;
    for (lo, hi) in intervals {
        if lo > covered + 1e-6 {
            return false;
        }
        covered = f32::max(covered, hi);
        if covered >= 1. - 1e-6 {
            return true;
        }
    }
    false
}

/// Analytical flat-floor fixture using the owned roster and XZ separation.
/// It exercises bounds/authority policy, not the fidelity of the owned terrain.
#[cfg(test)]
pub(crate) fn fixture_area() -> Definition {
    use crate::area::{Actor, Binding, Role};
    let mut actors: Vec<_> = MEMBERS
        .into_iter()
        .zip([
            (-150., -214.),
            (-146., -210.),
            (-130., -226.),
            (-146., -230.),
        ])
        .enumerate()
        .map(|(i, (id, (x, z)))| Actor {
            id,
            source_row: i as u32 + 1,
            name: format!("Room opponent {id:08x}"),
            home: Vec3::new(x, -56., z),
            radius: 0.3,
            height: 1.8,
            role: Role::Hostile,
        })
        .collect();
    actors.extend(
        [
            (0x01092001, Vec3::new(-170., -56., -225.), Role::Hostile),
            (0x01092002, Vec3::new(-175., -56., -230.), Role::Hostile),
            (0x01092241, Vec3::new(5., -56., 10.), Role::Interactable),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (id, home, role))| Actor {
            id,
            source_row: i as u32 + 10,
            name: format!("Other actor {id:08x}"),
            home,
            radius: 0.3,
            height: 1.8,
            role,
        }),
    );
    Definition::new_with_spawn(
        Binding {
            scene: SCENE,
            area_ordinal: 146,
            entity_slot: 6966,
            entity_source: 91,
            area_source: 92,
        },
        actors,
        Vec3::new(3., -56., 10.),
    )
    .unwrap()
}

#[cfg(test)]
pub(crate) fn fixture_world() -> crate::collision::CollisionWorld {
    crate::collision::CollisionWorld::new([
        [
            [-200., -56., -260.],
            [200., -56., 220.],
            [200., -56., -260.],
        ],
        [
            [-200., -56., -260.],
            [-200., -56., 220.],
            [200., -56., 220.],
        ],
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn room_segment_cannot_cut_a_concave_gap() {
        let homes = [Vec2::new(-2., 0.), Vec2::new(2., 0.)];
        let (a, b) = (Vec2::new(-2., 3.), Vec2::new(2., 3.));
        assert!(!disk_union_segment(&homes, 3., a, b));
        assert!(disk_union_segment(&homes, 3., a, Vec2::ZERO));
        assert!(disk_union_segment(&homes, 3., Vec2::ZERO, b));
    }
    #[test]
    fn room_policy_is_bounded_to_the_roster_floor_and_scene() {
        let area = fixture_area();
        let room = Room::load(SAINTLY, &area).unwrap();
        assert!(room.contains(Vec3::new(-141., -56., -204.)));
        for p in [
            Vec3::new(3., -56., 10.),
            Vec3::new(180., -56., 175.),
            Vec3::new(-141., -50., -204.),
        ] {
            assert!(!room.contains(p));
        }
        assert!(!Room::member(0x01092001));
        assert!(Room::load(2, &area).is_err());
        let mut binding = area.binding();
        binding.scene ^= 1;
        let wrong =
            Definition::new_with_spawn(binding, area.actors().to_vec(), area.spawn().unwrap())
                .unwrap();
        assert!(Room::load(SAINTLY, &wrong).is_err());
    }
}
