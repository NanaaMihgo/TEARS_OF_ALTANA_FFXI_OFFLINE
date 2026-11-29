//! Scholar artifact equipment. Native ids, levels, slots, jobs and printed
//! DEF/attributes come from the bounded owned probe
//! `target/dev-tools/scholar-exact-gear-help-r1.py` (5 exact EN/JP records).
//! The era Scholar artifact set has no weapon: the native metadata holds no
//! Scholar-exclusive Rare/Ex weapon at an artifact level (the only exclusive
//! staves are level 75 later rewards), so the Weapon piece is absent and never
//! claimable. Armor feeds the shared DEF and attribute consumers only; printed
//! MP and special effects (Sublimation, Light/Dark Arts enhancement,
//! interruption rate, Grimoire casting time, enmity) have no consumer yet and
//! are recorded here as an explicit gap. Scholar stays gated.
use crate::{artifact_chains::Piece, inventory::Item, loadout::Armor};
use std::sync::OnceLock;

/// Native Scholar job bit (jobs=1048576).
pub const JOB_MASK: u32 = 1 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Artifact {
    pub item: Item,
    pub level: u8,
    pub piece: Piece,
    pub slot_mask: u16,
    pub defense: u16,
    /// STR, DEX, VIT, AGI, INT, MND, CHR.
    pub attributes: [i16; 7],
}

/// Head, body, hands, legs, feet.
pub const ARTIFACTS: [Artifact; 5] = [
    Artifact {
        item: Item::ScholarsMortarboard,
        level: 60,
        piece: Piece::Head,
        slot_mask: 16,
        defense: 15,
        attributes: [0, 0, 0, 0, 4, 0, 0],
    },
    Artifact {
        item: Item::ScholarsGown,
        level: 58,
        piece: Piece::Body,
        slot_mask: 32,
        defense: 38,
        attributes: [0, 0, 0, 0, 1, 1, 0],
    },
    Artifact {
        item: Item::ScholarsBracers,
        level: 52,
        piece: Piece::Hands,
        slot_mask: 64,
        defense: 13,
        attributes: [0, 0, 0, 0, 0, 3, 0],
    },
    Artifact {
        item: Item::ScholarsPants,
        level: 56,
        piece: Piece::Legs,
        slot_mask: 128,
        defense: 27,
        attributes: [0; 7],
    },
    Artifact {
        item: Item::ScholarsLoafers,
        level: 54,
        piece: Piece::Feet,
        slot_mask: 256,
        defense: 10,
        attributes: [0; 7],
    },
];

/// The piece's artifact; `None` for the absent Weapon piece.
pub fn artifact(piece: Piece) -> Option<&'static Artifact> {
    ARTIFACTS.iter().find(|a| a.piece == piece)
}
pub fn is_artifact(item: Item) -> bool {
    ARTIFACTS.iter().any(|a| a.item == item)
}
pub(crate) fn armor_catalog() -> &'static [Armor] {
    static DATA: OnceLock<Vec<Armor>> = OnceLock::new();
    DATA.get_or_init(|| {
        ARTIFACTS
            .iter()
            .map(|row| Armor {
                item: row.item,
                revision: 1,
                key: format!("gear.artifact.sch.{}", row.piece.key()),
                level: row.level,
                slots: row.slot_mask,
                jobs: JOB_MASK,
                defense: row.defense,
                modifiers: row.attributes,
                buy: 0,
                sell: 0,
            })
            .collect()
    })
}
pub(crate) fn armor_definition(item: Item) -> Option<&'static Armor> {
    armor_catalog().iter().find(|row| row.item == item)
}
pub fn validate_definition() -> Result<(), String> {
    for (i, row) in ARTIFACTS.iter().enumerate() {
        if row.piece as usize != i + 2
            || !row.piece.is_armor()
            || Item::decode(row.item as u32)? != row.item
            || row.slot_mask != 1 << row.piece.slot() as u8
            || row.defense == 0
        {
            return Err("Scholar artifact census differs".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scholar_artifacts_match_the_owned_probe_and_reach_shared_consumers() {
        validate_definition().unwrap();
        assert_eq!(ARTIFACTS.map(|a| a.level), [60, 58, 52, 56, 54]);
        assert!(artifact(Piece::Weapon).is_none());
        assert_eq!(
            crate::loadout::definition(Item::ScholarsGown).map(|a| (a.defense, a.jobs)),
            Some((38, 1048576))
        );
        assert_eq!(
            crate::loadout::definition(Item::ScholarsMortarboard).map(|a| a.modifiers[4]),
            Some(4)
        );
    }
}
