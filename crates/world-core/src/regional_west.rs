//! Source-checked western regional camps and local work rewards. These levels,
//! combat values, drops, positions and visual proxies are authored offline policy.
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/campaign/regional-west.txt");

pub fn packet() -> Result<&'static crate::regional_content::Packet, String> {
    static DATA: OnceLock<Result<crate::regional_content::Packet, String>> = OnceLock::new();
    DATA.get_or_init(|| crate::regional_content::parse(SOURCE, "west", 1000..1100))
        .as_ref()
        .map_err(Clone::clone)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::area::Role;

    #[test]
    fn western_camps_keep_checked_identities_and_three_victory_local_rewards() {
        let p = packet().unwrap();
        assert_eq!((p.areas.len(), p.actors.len()), (5, 27));
        for (ordinal, slot, hash, giver, lower, upper) in [
            (106, 6826, 0x8685e7a0f87d4fe5, 0x0106a2cd, 1, 10),
            (107, 6827, 0xba208fac3f3a8b02, 0x0106b2b9, 1, 10),
            (108, 6828, 0x4943a6ade2f6a919, 0x0106c249, 11, 20),
            (109, 6829, 0x115d30c2779b78cf, 0x0106d2a2, 21, 30),
            (110, 6830, 0xcdd35bf136ed07b2, 0x0106e25a, 31, 40),
        ] {
            let region = p.areas.iter().find(|r| r.ordinal == ordinal).unwrap();
            assert_eq!((region.entity_slot, region.entity_source), (slot, hash));
            assert_eq!(region.area_source, 0xb297813519156883);
            assert_eq!((region.min_level, region.max_level), (lower, upper));
            assert_eq!((region.giver, region.required), (giver, 3));
            assert_eq!(
                (region.reward_xp, region.reward_gil),
                (upper as u32 * 10, upper as u32 * 15)
            );
            let actors = p
                .actors
                .iter()
                .filter(|a| a.ordinal == ordinal)
                .collect::<Vec<_>>();
            let manual = actors.iter().find(|a| a.id == giver).unwrap();
            assert_eq!(
                (manual.name.as_str(), manual.role, manual.enemy_id),
                ("Field Manual", Role::Interactable, 0)
            );
            assert_eq!((manual.base_exp, manual.gil, manual.drop), (0, 0, None));
            assert_eq!(
                actors.iter().filter(|a| a.role == Role::Hostile).count(),
                if ordinal <= 107 { 5 } else { 4 }
            );
            assert!(actors.iter().any(|a| a.drop.is_some()));
        }
        // Source rows, particularly the Field Manuals, need not match ID low bits:
        // retain the independently read row as well as the actual ID/name.
        for (id, row, name) in [
            (0x0106a0d3, 211, "Rock Lizard"),
            (0x0106b0bd, 189, "Young Quadav"),
            (0x0106c058, 88, "Veteran Quadav"),
            (0x0106d038, 56, "Goobbue"),
            (0x0106e02f, 47, "Copper Quadav"),
            (0x0106a2cd, 706, "Field Manual"),
            (0x0106e25a, 592, "Field Manual"),
        ] {
            let actor = p.actors.iter().find(|a| a.id == id).unwrap();
            assert_eq!((actor.row, actor.name.as_str()), (row, name));
        }
    }

    #[test]
    fn western_material_and_gil_camps_bridge_every_player_level_through_forty() {
        let p = packet().unwrap();
        let enemies = crate::enemies::builtin().unwrap();
        for level in 1..=40 {
            let available = p
                .actors
                .iter()
                .filter(|a| {
                    a.role == Role::Hostile
                        && i16::from(a.level) >= i16::from(level) - 3
                        && i16::from(a.level) <= i16::from(level) + 2
                })
                .collect::<Vec<_>>();
            assert!(
                !available.is_empty(),
                "No western EXP bridge for level{level}"
            );
            assert!(available.iter().all(|a| {
                let def = enemies.actor(a.id).unwrap();
                def.reference.id == a.enemy_id
                    && def.level == a.level
                    && def.gil == a.gil
                    && def.reward(level) > 0
            }));
        }
        for ordinal in [106, 107] {
            let levels = p
                .actors
                .iter()
                .filter(|a| a.ordinal == ordinal && a.role == Role::Hostile)
                .map(|a| a.level)
                .collect::<Vec<_>>();
            assert_eq!(levels, [1, 3, 5, 8, 10]);
        }
        for actor in p.actors.iter().filter(|a| a.role == Role::Hostile) {
            assert_eq!(
                actor.base_exp,
                crate::regional_content::base_exp(actor.level).unwrap()
            );
            assert_eq!(actor.gil, u32::from(actor.level) * 40);
            assert_ne!(
                actor.visual, "anchor",
                "Hostile must have an explicit visible proxy"
            );
        }
    }

    #[test]
    fn western_packet_refuses_duplicate_actor_zero_economy_and_wrong_enemy_domain() {
        let actor_line = SOURCE
            .lines()
            .find(|l| l.starts_with("actor 106 "))
            .unwrap();
        let duplicate = format!("{SOURCE}\n{actor_line}\n");
        assert!(crate::regional_content::parse(&duplicate, "west", 1000..1100).is_err());
        let no_economy = SOURCE.replacen("1000 1 48 8 100 40", "1000 1 48 8 100 0", 1);
        assert!(crate::regional_content::parse(&no_economy, "west", 1000..1100).is_err());
        let wrong_domain = SOURCE.replacen("1000 1 48 8", "2000 1 48 8", 1);
        assert!(crate::regional_content::parse(&wrong_domain, "west", 1000..1100).is_err());
    }
}
