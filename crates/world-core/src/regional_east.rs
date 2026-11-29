//! Windurst-side authored camps over source-checked retained actor identities.
//! Field rewards and drops are offline selections; no retail spawn, level,
//! quest, family move or actor/model join is asserted by these definitions.
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/campaign/regional-east.txt");

pub fn packet() -> Result<&'static crate::regional_content::Packet, String> {
    static DATA: OnceLock<Result<crate::regional_content::Packet, String>> = OnceLock::new();
    DATA.get_or_init(|| crate::regional_content::parse(SOURCE, "east", 2000..2100))
        .as_ref()
        .map_err(Clone::clone)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::area::Role;

    #[test]
    fn eastern_camps_keep_checked_sources_and_bind_every_field_reward_to_a_real_manual() {
        let content = packet().unwrap();
        assert_eq!((content.areas.len(), content.actors.len()), (3, 27));
        for (ordinal, slot, hash, giver, minimum, maximum) in [
            (115, 6835, 0x4b8b1e973cb37e45, 0x01073253, 1, 12),
            (116, 6836, 0x8b70528f35e4d048, 0x010742cb, 1, 12),
            (117, 6837, 0x23aea9da61778993, 0x01075276, 11, 28),
        ] {
            let region = content
                .areas
                .iter()
                .find(|area| area.ordinal == ordinal)
                .unwrap();
            assert_eq!((region.entity_slot, region.entity_source), (slot, hash));
            assert_eq!(region.area_source, 0xb297813519156883);
            assert_eq!((region.min_level, region.max_level), (minimum, maximum));
            assert_eq!((region.giver, region.required), (giver, 3));
            assert_eq!(
                (region.reward_xp, region.reward_gil),
                (maximum as u32 * 10, maximum as u32 * 15)
            );
            let rows = content
                .actors
                .iter()
                .filter(|actor| actor.ordinal == ordinal)
                .collect::<Vec<_>>();
            assert_eq!(
                rows.iter()
                    .filter(|actor| actor.role == Role::Hostile)
                    .count(),
                8
            );
            let manual = rows.iter().find(|actor| actor.id == giver).unwrap();
            assert_eq!(manual.name, "Field Manual");
            assert_eq!(manual.role, Role::Interactable);
            assert_eq!((manual.enemy_id, manual.base_exp, manual.gil), (0, 0, 0));
            // Audited road shoulders keep physical approach lanes between
            // future living enemies and the visible plan board.
            for (index, actor) in rows.iter().enumerate() {
                for other in &rows[..index] {
                    let dx = actor.offset[0] - other.offset[0];
                    let dz = actor.offset[1] - other.offset[1];
                    assert!(
                        dx * dx + dz * dz >= 100.,
                        "regional camp bodies crowded in area{ordinal}"
                    );
                }
            }
            // The retained entry is adjacent to an outward loading boundary.
            // New camps must point into this area, never across that boundary.
            for actor in rows {
                assert!(if ordinal == 115 {
                    actor.offset[0] < 0.
                } else {
                    actor.offset[1] < 0.
                });
            }
        }
    }

    #[test]
    fn eastern_ordinary_camps_offer_a_positive_experience_bridge_through_level31() {
        let content = packet().unwrap();
        let enemies = crate::enemies::builtin().unwrap();
        let rows = content
            .actors
            .iter()
            .filter(|actor| actor.role == Role::Hostile)
            .collect::<Vec<_>>();
        for actor in &rows {
            let definition = enemies.actor(actor.id).unwrap();
            assert_eq!(
                (definition.level, definition.hp, definition.damage),
                (actor.level, actor.hp, actor.damage)
            );
            assert_eq!(
                (definition.base_exp, definition.gil),
                (actor.base_exp, actor.gil)
            );
            assert!(definition.reward(actor.level) > 0);
            assert_eq!(definition.gil, u32::from(actor.level) * 40);
        }
        for level in 1..=31 {
            assert!(
                rows.iter().any(|actor| {
                    let definition = enemies.actor(actor.id).unwrap();
                    definition.level <= level + 3 && definition.reward(level) > 0
                }),
                "no ordinary positive-EXP eastern encounter for level{level}"
            );
        }
        // Existing Sauromugue camps, not a fabricated new source, provide the
        // following 26–36 bridge; the packet deliberately stops at Tahrongi28.
        assert_eq!(rows.iter().map(|actor| actor.level).max(), Some(28));
    }

    #[test]
    fn eastern_packet_refuses_reserved_enemy_ids_and_duplicate_source_actors() {
        assert!(crate::regional_content::parse(
            &SOURCE.replacen("2000 1 48", "1999 1 48", 1),
            "east",
            2000..2100,
        )
        .is_err());
        let row = SOURCE
            .lines()
            .find(|line| line.starts_with("actor 115 "))
            .unwrap();
        assert!(
            crate::regional_content::parse(&format!("{SOURCE}{row}\n"), "east", 2000..2100)
                .is_err()
        );
    }
}
