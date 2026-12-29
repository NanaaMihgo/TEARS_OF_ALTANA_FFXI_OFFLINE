//! Wide Scan: who stands around the player, listed beside the large map.
//!
//! The ranges are LandSandBoat's defaults (every job scans; a Ranger or
//! Beastmaster, as main or support job, farther by level). The original
//! lists only people and monsters on the player's own floor and hides a few;
//! ENGINE: this lists everyone the area shows but its Treasure Caskets. The Ranger's and
//! Beastmaster's own trait panels keep their earlier, shorter ranges.
use crate::authority::State;
use crate::interaction::Npc;
use crate::jobs::{Career, Job};
use glam::Vec3;

/// Metres every job scans.
const EVERYONE: u16 = 150;

/// How far the player scans, in metres.
pub fn range(career: Career) -> u16 {
    crate::magic_skills::jobs(career)
        .map(|(job, level)| of(job, level))
        .fold(EVERYONE, u16::max)
}

fn of(job: Job, level: u8) -> u16 {
    let steps = match level {
        80.. => 4,
        60.. => 3,
        40.. => 2,
        20.. => 1,
        _ => 0,
    };
    match job {
        Job::Ranger => 150 + 50 * steps,
        Job::Beastmaster => 100 + 50 * steps.max(1),
        _ => EVERYONE,
    }
}

/// One line of the list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Found {
    pub id: u32,
    /// Metres away.
    pub distance: f32,
}

impl State {
    /// Everyone within the player's scan, the nearest first.
    pub fn wide_scan(&self) -> Vec<Found> {
        let range = f32::from(range(self.career));
        let zone = self.area.as_ref().map(|a| a.binding().area_ordinal);
        within(&self.npcs, self.player.position, range, |id| {
            self.npc_visible(id)
                && !zone.is_some_and(|z| crate::side_systems::caskets::is_casket(z, id))
        })
    }

    /// The name of the notorious monster that monster `id` holds the place
    /// of, as this area names it (`None` for any other monster).
    pub fn placeholder_of(&self, id: u32) -> Option<String> {
        crate::field_spawns::lotteries_of_placeholder(id)
            .iter()
            .find_map(|nm| self.area.as_ref()?.actor(*nm))
            .map(|nm| nm.name.clone())
    }
}

fn within(npcs: &[Npc], from: Vec3, range: f32, there: impl Fn(u32) -> bool) -> Vec<Found> {
    let mut found: Vec<Found> = npcs
        .iter()
        .filter(|n| !n.name.trim().is_empty() && n.position.is_finite())
        .map(|n| Found {
            id: n.id,
            distance: n.position.distance(from),
        })
        .filter(|f| f.distance <= range && there(f.id))
        .collect();
    found.sort_by(|a, b| a.distance.total_cmp(&b.distance).then(a.id.cmp(&b.id)));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rangers_and_beastmasters_scan_farther_by_level() {
        for (job, level, metres) in [
            (Job::Warrior, 99, 150),
            (Job::Ranger, 1, 150),
            (Job::Ranger, 20, 200),
            (Job::Ranger, 59, 250),
            (Job::Ranger, 80, 350),
            (Job::Beastmaster, 1, 150),
            (Job::Beastmaster, 39, 150),
            (Job::Beastmaster, 40, 200),
            (Job::Beastmaster, 99, 300),
        ] {
            assert_eq!(of(job, level), metres, "{job:?} {level}");
        }
    }

    #[test]
    fn the_list_is_near_first_within_range_and_only_who_is_there() {
        let npc = |id: u32, name: &str, x: f32| Npc {
            id,
            name: name.into(),
            position: Vec3::X * x,
            pages: Vec::new(),
        };
        let npcs = [
            npc(1, "Far", 151.),
            npc(2, "Mid", 20.),
            npc(3, "Near", 5.),
            npc(4, "Gone", 6.),
            npc(5, " ", 7.),
        ];
        let found = within(&npcs, Vec3::ZERO, 150., |id| id != 4);
        assert_eq!(found.iter().map(|f| f.id).collect::<Vec<_>>(), [3, 2]);
        assert_eq!(found[0].distance, 5.);
    }
}
