//! Dancer artifact equipment. Native ids, levels, slots, jobs and printed
//! DEF/HP/attributes/DMG/delay come from the bounded owned probe
//! `target/dev-tools/dancer-exact-gear-help-r1.py` (6 exact EN/JP records).
//! The armor rows are the races=298 client variants; the races=212 twins
//! (16139, 14579, 15003, 15660, 15747) carry the same printed metadata and
//! stay unregistered because the engine models no player sex.
//! The artifact weapon (War Hoop) occupies Range, never Main, and throws
//! through the ordinary closed ranged-gear returning-weapon path. Armor feeds
//! the shared DEF and attribute consumers only; printed HP and special effects
//! (Samba/Jig duration, Waltz potency, Step accuracy, accuracy, attack,
//! evasion, enmity) and the weapon's printed CHR have no consumer yet and are
//! recorded here as an explicit gap. Dancer stays gated.
use crate::{
    artifact_chains::Piece,
    inventory::Item,
    loadout::Armor,
    ranged_gear::{Gear, Kind as RangedKind},
};
use std::sync::OnceLock;

/// Native Dancer job bit (jobs=524288).
pub const JOB_MASK: u32 = 1 << 19;
/// Native Range slot bit of the artifact weapon (slots=4).
pub const RANGE_MASK: u16 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Artifact {
    pub item: Item,
    pub level: u8,
    pub piece: Piece,
    pub slot_mask: u16,
    pub damage: u16,
    pub delay: u16,
    pub defense: u16,
    pub hp: u16,
    /// STR, DEX, VIT, AGI, INT, MND, CHR.
    pub attributes: [i16; 7],
}

pub const ARTIFACTS: [Artifact; 6] = [
    Artifact {
        item: Item::WarHoop,
        level: 40,
        piece: Piece::Weapon,
        slot_mask: RANGE_MASK,
        damage: 21,
        delay: 286,
        defense: 0,
        hp: 0,
        attributes: [0, 0, 0, 0, 0, 0, 3],
    },
    Artifact {
        item: Item::DancersTiara,
        level: 54,
        piece: Piece::Head,
        slot_mask: 16,
        damage: 0,
        delay: 0,
        defense: 18,
        hp: 10,
        attributes: [0, 0, 0, 0, 0, 0, 4],
    },
    Artifact {
        item: Item::DancersCasaque,
        level: 60,
        piece: Piece::Body,
        slot_mask: 32,
        damage: 0,
        delay: 0,
        defense: 38,
        hp: 20,
        attributes: [2, 2, 0, 0, 0, 0, 0],
    },
    Artifact {
        item: Item::DancersBangles,
        level: 52,
        piece: Piece::Hands,
        slot_mask: 64,
        damage: 0,
        delay: 0,
        defense: 15,
        hp: 12,
        attributes: [0, 2, 0, 2, 0, 0, 0],
    },
    Artifact {
        item: Item::DancersTights,
        level: 58,
        piece: Piece::Legs,
        slot_mask: 128,
        damage: 0,
        delay: 0,
        defense: 28,
        hp: 10,
        attributes: [0, 0, 0, 0, 0, 0, 3],
    },
    Artifact {
        item: Item::DancersToeShoes,
        level: 56,
        piece: Piece::Feet,
        slot_mask: 256,
        damage: 0,
        delay: 0,
        defense: 14,
        hp: 7,
        attributes: [0; 7],
    },
];

pub fn artifact(piece: Piece) -> &'static Artifact {
    &ARTIFACTS[piece as usize - 1]
}
pub fn is_artifact(item: Item) -> bool {
    ARTIFACTS.iter().any(|a| a.item == item)
}
/// The artifact weapon occupies Range, never Main.
pub fn ranged_catalog() -> &'static [Gear] {
    static DATA: OnceLock<[Gear; 1]> = OnceLock::new();
    DATA.get_or_init(|| {
        let row = artifact(Piece::Weapon);
        [Gear {
            item: row.item,
            level: row.level,
            jobs: JOB_MASK,
            damage: row.damage,
            delay: row.delay,
            stack: 1,
            kind: RangedKind::Returning,
            buy: 0,
        }]
    })
}
pub fn ranged_definition(item: Item) -> Option<&'static Gear> {
    ranged_catalog().iter().find(|row| row.item == item)
}
pub(crate) fn armor_catalog() -> &'static [Armor] {
    static DATA: OnceLock<Vec<Armor>> = OnceLock::new();
    DATA.get_or_init(|| {
        ARTIFACTS
            .iter()
            .filter(|r| r.piece.is_armor())
            .map(|row| Armor {
                item: row.item,
                revision: 1,
                key: format!("gear.artifact.dnc.{}", row.piece.key()),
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
        let slot_mask = if row.piece.is_armor() {
            1 << row.piece.slot() as u8
        } else {
            RANGE_MASK
        };
        if row.piece as usize != i + 1
            || Item::decode(row.item as u32)? != row.item
            || row.piece.is_armor() != (row.damage == 0)
            || row.slot_mask != slot_mask
        {
            return Err("Dancer artifact census differs".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dancer_artifacts_match_the_owned_probe_and_reach_shared_consumers() {
        validate_definition().unwrap();
        assert_eq!(ARTIFACTS.map(|a| a.level), [40, 54, 60, 52, 58, 56]);
        let hoop = crate::ranged_gear::definition(Item::WarHoop).unwrap();
        assert_eq!(
            (hoop.damage, hoop.delay, hoop.jobs, hoop.kind),
            (21, 286, 524288, RangedKind::Returning)
        );
        assert!(crate::equipment::definition(Item::WarHoop).is_none());
        assert_eq!(
            crate::loadout::definition(Item::DancersCasaque).map(|a| a.defense),
            Some(38)
        );
        assert!(crate::loadout::supports_slot(
            crate::loadout::Slot::Range,
            Item::WarHoop
        ));
        assert!(!crate::loadout::supports_slot(
            crate::loadout::Slot::Main,
            Item::WarHoop
        ));
    }
}
