//! re823: the Trust alter egos' own models (`world_core::trust::MODELS`).
//!
//! A Trust's LandSandBoat pool look is a model id of the client's alter-ego
//! range (3000-3499; `formats::ftable::model_slot`). This table (the
//! monster model table's columns, keyed `trust-model:<model>`) records the
//! owned DAT each converts from, the export rule the converter accepts
//! and the converted fingerprint. The bake (`trust_models` example) writes
//! one converted rig per fingerprint and a manifest (`trust.models`, the
//! creature registry format, read lazily by
//! [`crate::creature_registry::Shelf`]); the viewer draws a seated Trust
//! with that rig (`FFXI_TRUST_MODELS`).
use crate::monster_models::Row;

/// The Trust model table.
pub fn table() -> Result<Vec<Row>, String> {
    let rows = crate::monster_models::parse(world_core::trust::MODELS)?;
    if rows
        .iter()
        .any(|r| r.model.is_none() || r.name != format!("trust-model:{}", r.model.unwrap_or(0)))
    {
        return Err("Trust model rows need trust-model:<model> names".into());
    }
    Ok(rows)
}

/// ENGINE-AUTHORED: Tenzen's own file (3012) holds no rig the converter
/// accepts; he is drawn as Tenzen II, his later look.
const DRAWN_AS: (u16, u16) = (3012, 3097);

/// The row of a model id.
pub fn lookup(rows: &[Row], model: u16) -> Option<&Row> {
    let model = if model == DRAWN_AS.0 {
        DRAWN_AS.1
    } else {
        model
    };
    rows.iter().find(|r| r.model == Some(model))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn table_covers_the_obtainable_trusts() {
        let rows = table().unwrap();
        assert!(rows.len() >= 100);
        // Every alter ego a cipher teaches has a body.
        for c in world_core::trust::CIPHERS {
            let t = world_core::trust::get(c.spell).unwrap();
            assert!(lookup(&rows, t.model).is_some(), "{}", t.name);
        }
        for spell in [896, 897, 898, 899, 900, 901, 902, 903, 904, 905, 917] {
            let model = world_core::trust::get(spell).unwrap().model;
            assert!(lookup(&rows, model).is_some(), "{spell}");
        }
    }

    /// The starter alter egos convert to their fingerprints and pose.
    #[test]
    fn owned_trust_models_reproduce_their_fingerprints() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let rows = table().unwrap();
        for model in [3001, 3002, 3003, 3006] {
            let row = lookup(&rows, model).unwrap();
            let rig = row
                .load(Path::new(&root), Path::new("."))
                .unwrap_or_else(|e| panic!("{model}: {e}"));
            for motion in [
                crate::creature::Motion::Idle,
                crate::creature::Motion::Move,
                crate::creature::Motion::Strike,
            ] {
                let posed = rig.mesh(motion, rig.period(motion).unwrap() * 0.5).unwrap();
                assert!(!posed.is_empty());
            }
        }
    }
}
