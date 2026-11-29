//! Source-bound remote field camps and explicit town/transit roles. Client names
//! are retained identities; placements, levels, rewards and visual proxies are
//! authored offline choices. No Campaign Ops or historical quest is asserted.
use crate::regional_content::{self, Packet};
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/campaign/regional-remote.txt");
pub const AREA_COUNT: usize = 9;
pub const HOSTILE_COUNT: usize = 29;

pub fn packet() -> Result<&'static Packet, String> {
    static DATA: OnceLock<Result<Packet, String>> = OnceLock::new();
    DATA.get_or_init(|| regional_content::parse(SOURCE, "remote", 3000..3100))
        .as_ref()
        .map_err(Clone::clone)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::area::Role;

    #[test]
    fn remote_packet_declares_transit_and_town_without_inventing_combat_or_free_rewards() {
        let data = packet().unwrap();
        assert_eq!(data.areas.len(), AREA_COUNT);
        assert_eq!(data.areas.iter().filter(|row| row.required == 3).count(), 7);
        assert_eq!(
            data.actors
                .iter()
                .filter(|row| row.role == Role::Hostile)
                .count(),
            HOSTILE_COUNT
        );
        let transit = data.areas.iter().find(|row| row.ordinal == 157).unwrap();
        assert_eq!(
            (transit.required, transit.reward_xp, transit.reward_gil),
            (0, 0, 0)
        );
        assert!(!data.actors.iter().any(|row| row.ordinal == 157));
        let town = data.areas.iter().find(|row| row.ordinal == 80).unwrap();
        assert_eq!((town.required, town.reward_xp, town.reward_gil), (0, 0, 0));
        let guide = data.actors.iter().find(|row| row.ordinal == 80).unwrap();
        assert_eq!(
            (guide.id, guide.row, guide.name.as_str()),
            (0x0105_01aa, 409, "Landeric")
        );
        assert_eq!(guide.role, Role::Interactable);
    }

    #[test]
    fn remote_camps_bridge_every_level_twenty_through_seventy_five_without_zero_xp() {
        let data = packet().unwrap();
        let levels = data
            .actors
            .iter()
            .filter(|row| row.role == Role::Hostile)
            .map(|row| row.level)
            .collect::<Vec<_>>();
        for level in 20u8..=75 {
            assert!(levels.iter().any(|foe| {
                let delta = i16::from(*foe) - i16::from(level);
                (-3..=2).contains(&delta)
            }), "No ordinary remote target with positive authored EXP and <= Tough difficulty at level{level}");
        }
        let yowie = data.actors.iter().find(|row| row.name == "Yowie").unwrap();
        assert_eq!(
            (yowie.ordinal, yowie.id, yowie.row, yowie.level),
            (174, 0x010a_e11c, 284, 68)
        );
        assert!(yowie.hp > 2000 && yowie.gil >= 300);
    }

    #[test]
    fn remote_rewards_follow_the_declared_earned_curve_and_known_source_groups() {
        let progression = crate::campaign::progression().unwrap();
        for actor in &packet().unwrap().actors {
            assert_eq!(actor.id >> 12, 0x1000 + u32::from(actor.ordinal));
            if actor.role != Role::Hostile {
                continue;
            }
            let start = actor.level.min(74);
            let gap =
                progression.threshold(start + 1).unwrap() - progression.threshold(start).unwrap();
            assert_eq!(actor.base_exp, gap.div_ceil(8).max(100));
            assert!(actor.drop.is_some() && actor.gil > 0);
        }
    }

    #[test]
    fn remote_packet_refuses_duplicate_source_actor_rows_and_unknown_hashes() {
        let actor = SOURCE
            .lines()
            .find(|line| line.starts_with("actor 173 "))
            .unwrap();
        let duplicate = format!("{SOURCE}{actor}\n");
        assert!(regional_content::parse(&duplicate, "remote", 3000..3100).is_err());
        let invalid = SOURCE.replacen("0xb297813519156883", "0x0", 1);
        assert!(regional_content::parse(&invalid, "remote", 3000..3100).is_err());
    }
}
