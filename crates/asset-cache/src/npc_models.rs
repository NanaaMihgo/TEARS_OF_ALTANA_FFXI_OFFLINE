//! re756: the town NPCs' own models (`world_core::lsb_npcs::MODELS`).
//!
//! A LandSandBoat `npc_list` row with a `standard` look names the client's
//! model id; this table (the monster model table's columns, keyed
//! `npc-model:<model>`) records which owned DAT it converts from, with
//! which explicit export rule (`owned-interactable`, `owned-npc`, or
//! `owned` for a monster body standing in town) and the converted
//! fingerprint. The bake (`npc_models` example) writes one converted rig
//! per fingerprint and a manifest (`npc.models`, the creature registry
//! format, read lazily by [`crate::creature_registry::Shelf`]); the viewer
//! draws a town NPC of such a row with that rig (`FFXI_NPC_MODELS`).
use crate::monster_models::{Export, Row};

/// The NPC model table.
pub fn table() -> Result<Vec<Row>, String> {
    let rows = crate::monster_models::parse(world_core::lsb_npcs::MODELS)?;
    if rows.iter().any(|r| {
        r.model.is_none()
            || r.name != format!("npc-model:{}", r.model.unwrap_or(0))
            || !matches!(
                r.export,
                Export::Owned | Export::OwnedInteractable | Export::OwnedNpc
            )
    }) {
        return Err("NPC model rows need npc-model:<model> names and an owned export".into());
    }
    Ok(rows)
}

/// The row of an owned model id.
pub fn lookup(rows: &[Row], model: u16) -> Option<&Row> {
    rows.iter().find(|r| r.model == Some(model))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn table_rows_are_the_world_cores_model_ids() {
        let rows = table().unwrap();
        let ids: std::collections::BTreeSet<u16> = rows.iter().filter_map(|r| r.model).collect();
        assert_eq!(&ids, world_core::lsb_npcs::model_ids());
        assert_eq!(lookup(&rows, 82).unwrap().export, Export::OwnedInteractable);
        assert_eq!(lookup(&rows, 141).unwrap().export, Export::OwnedNpc);
    }

    /// The moogle, the chocobo and the shop owners' layered fixed models
    /// reproduce their fingerprints from the owned install and pose.
    #[test]
    fn owned_npc_models_reproduce_their_fingerprints() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let rows = table().unwrap();
        // The people of the story and the Qiqirn: loading checks each rig
        // against its row's fingerprint.
        for model in [78, 804, 830, 1441, 1446, 1472, 1533, 1534, 1736] {
            lookup(&rows, model)
                .unwrap()
                .load(Path::new(&root), Path::new("."))
                .unwrap_or_else(|e| panic!("{model}: {e}"));
        }
        for model in [82, 86, 141, 142, 166, 182] {
            let row = lookup(&rows, model).unwrap();
            let rig = row
                .load(Path::new(&root), Path::new("."))
                .unwrap_or_else(|e| panic!("{model}: {e}"));
            for motion in [crate::creature::Motion::Idle, crate::creature::Motion::Move] {
                let posed = rig.mesh(motion, rig.period(motion).unwrap() * 0.5).unwrap();
                assert!(!posed.is_empty());
                assert!(posed
                    .vertices
                    .iter()
                    .flat_map(|v| v.position)
                    .all(f32::is_finite));
            }
        }
    }
}
