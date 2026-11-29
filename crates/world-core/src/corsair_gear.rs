//! Corsair artifact equipment. Native ids, levels, slots, jobs and printed
//! DEF/HP/attributes/DMG/delay come from the bounded owned probe
//! `target/dev-tools/corsair-exact-gear-help-r1.py` (6 exact EN/JP records).
//! The artifact weapon (Trump Gun) occupies Range, never Main, and fires
//! through the ordinary closed ranged-gear Gun/Bullet compatibility path, as
//! the Ranger artifact bow does. Armor feeds the shared DEF and attribute
//! consumers only; printed HP and special effects (ranged accuracy, Quick
//! Draw enhancement, parrying skill, enmity) and the weapon's printed AGI have
//! no consumer yet and are recorded here as an explicit gap. Corsair stays
//! gated.
use crate::{
    artifact_chains::Piece,
    inventory::Item,
    loadout::Armor,
    ranged_gear::{Gear, Kind as RangedKind},
};
use std::sync::OnceLock;

/// Native Corsair job bit (jobs=131072).
pub const JOB_MASK: u32 = 1 << 17;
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
        item: Item::TrumpGun,
        level: 40,
        piece: Piece::Weapon,
        slot_mask: RANGE_MASK,
        damage: 28,
        delay: 480,
        defense: 0,
        hp: 0,
        attributes: [0, 0, 0, 2, 0, 0, 0],
    },
    Artifact {
        item: Item::CorsairsTricorne,
        level: 60,
        piece: Piece::Head,
        slot_mask: 16,
        damage: 0,
        delay: 0,
        defense: 22,
        hp: 8,
        attributes: [2, 0, 0, 0, 0, 0, 0],
    },
    Artifact {
        item: Item::CorsairsFrac,
        level: 58,
        piece: Piece::Body,
        slot_mask: 32,
        damage: 0,
        delay: 0,
        defense: 42,
        hp: 15,
        attributes: [0, 2, 0, 2, 0, 0, 0],
    },
    Artifact {
        item: Item::CorsairsGants,
        level: 54,
        piece: Piece::Hands,
        slot_mask: 64,
        damage: 0,
        delay: 0,
        defense: 11,
        hp: 10,
        attributes: [0, 2, 0, 0, 0, 2, 0],
    },
    Artifact {
        item: Item::CorsairsCulottes,
        level: 52,
        piece: Piece::Legs,
        slot_mask: 128,
        damage: 0,
        delay: 0,
        defense: 28,
        hp: 20,
        attributes: [0, 0, 0, 0, 3, 0, 0],
    },
    Artifact {
        item: Item::CorsairsBottes,
        level: 56,
        piece: Piece::Feet,
        slot_mask: 256,
        damage: 0,
        delay: 0,
        defense: 11,
        hp: 10,
        attributes: [2, 0, 0, 2, 0, 0, 0],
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
            kind: RangedKind::Gun,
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
                key: format!("gear.artifact.cor.{}", row.piece.key()),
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
            return Err("Corsair artifact census differs".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn corsair_artifacts_match_the_owned_probe_and_reach_shared_consumers() {
        validate_definition().unwrap();
        assert_eq!(ARTIFACTS.map(|a| a.level), [40, 60, 58, 54, 52, 56]);
        let gun = crate::ranged_gear::definition(Item::TrumpGun).unwrap();
        assert_eq!(
            (gun.damage, gun.delay, gun.jobs, gun.kind),
            (28, 480, 131072, RangedKind::Gun)
        );
        assert!(crate::equipment::definition(Item::TrumpGun).is_none());
        assert_eq!(
            crate::loadout::definition(Item::CorsairsFrac).map(|a| a.defense),
            Some(42)
        );
        assert!(crate::loadout::supports_slot(
            crate::loadout::Slot::Range,
            Item::TrumpGun
        ));
        assert!(!crate::loadout::supports_slot(
            crate::loadout::Slot::Main,
            Item::TrumpGun
        ));
    }
}
