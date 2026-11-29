//! Blue Mage artifact equipment. Native ids, levels, slots, jobs and printed
//! DEF/HP/attributes/DMG/delay come from the bounded owned probe
//! `target/dev-tools/blue-exact-gear-help-r1.py` (6 exact EN/JP records).
//! Armor and weapon feed the shared DEF and attribute consumers only; printed
//! HP/MP and special effects (monster correlation, Blue Magic skill, learn
//! chance, parrying/evasion skill, interruption rate, enmity) have no consumer
//! yet and are recorded here as an explicit gap. Blue Mage stays gated.
use crate::{
    artifact_chains::Piece, equipment::Weapon, inventory::Item, loadout::Armor, melee_skills::Skill,
};
use std::sync::OnceLock;

/// Native Blue Mage job bit (jobs=65536).
pub const JOB_MASK: u32 = 1 << 16;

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
        item: Item::ImmortalsScimitar,
        level: 40,
        piece: Piece::Weapon,
        slot_mask: 3,
        damage: 26,
        delay: 236,
        defense: 0,
        hp: 0,
        attributes: [1, 0, 0, 0, 1, 0, 0],
    },
    Artifact {
        item: Item::MagusKeffiyeh,
        level: 60,
        piece: Piece::Head,
        slot_mask: 16,
        damage: 0,
        delay: 0,
        defense: 23,
        hp: 0,
        attributes: [0, 0, 0, 0, 3, 3, 0],
    },
    Artifact {
        item: Item::MagusJubbah,
        level: 58,
        piece: Piece::Body,
        slot_mask: 32,
        damage: 0,
        delay: 0,
        defense: 44,
        hp: 12,
        attributes: [3, 3, 0, 0, 0, 0, 0],
    },
    Artifact {
        item: Item::MagusBazubands,
        level: 56,
        piece: Piece::Hands,
        slot_mask: 64,
        damage: 0,
        delay: 0,
        defense: 16,
        hp: 0,
        attributes: [0; 7],
    },
    Artifact {
        item: Item::MagusShalwar,
        level: 54,
        piece: Piece::Legs,
        slot_mask: 128,
        damage: 0,
        delay: 0,
        defense: 33,
        hp: 20,
        attributes: [0, 0, 3, 3, 0, 0, 0],
    },
    Artifact {
        item: Item::MagusCharuqs,
        level: 52,
        piece: Piece::Feet,
        slot_mask: 256,
        damage: 0,
        delay: 0,
        defense: 13,
        hp: 13,
        attributes: [0; 7],
    },
];

pub fn artifact(piece: Piece) -> &'static Artifact {
    &ARTIFACTS[piece as usize - 1]
}
pub fn is_artifact(item: Item) -> bool {
    ARTIFACTS.iter().any(|a| a.item == item)
}
pub(crate) fn weapon_catalog() -> &'static [Weapon] {
    static DATA: OnceLock<[Weapon; 1]> = OnceLock::new();
    DATA.get_or_init(|| {
        let row = artifact(Piece::Weapon);
        [Weapon {
            item: row.item,
            level: row.level,
            jobs: JOB_MASK,
            damage: row.damage,
            client_delay: row.delay,
        }]
    })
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
                key: format!("gear.artifact.blu.{}", row.piece.key()),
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
pub fn family(item: Item) -> Option<Skill> {
    (item == Item::ImmortalsScimitar).then_some(Skill::Sword)
}
pub fn validate_definition() -> Result<(), String> {
    for (i, row) in ARTIFACTS.iter().enumerate() {
        if row.piece as usize != i + 1
            || Item::decode(row.item as u32)? != row.item
            || row.piece.is_armor() != (row.damage == 0)
        {
            return Err("Blue Mage artifact census differs".into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blue_artifacts_match_the_owned_probe_and_reach_shared_consumers() {
        validate_definition().unwrap();
        assert_eq!(ARTIFACTS.map(|a| a.level), [40, 60, 58, 56, 54, 52]);
        let w = crate::equipment::definition(Item::ImmortalsScimitar).unwrap();
        assert_eq!((w.damage, w.client_delay, w.jobs), (26, 236, 65536));
        assert_eq!(
            crate::loadout::definition(Item::MagusJubbah).map(|a| a.defense),
            Some(44)
        );
        let mut bag = crate::inventory::Bag::default();
        bag.weapon = Some(Item::ImmortalsScimitar);
        assert_eq!(crate::melee_skills::weapon(bag), Skill::Sword);
    }
}
