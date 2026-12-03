//! Owned weapon data for the connected midgame pack. Family props, shops,
//! placement and damage integration remain authored; old equipment IDs stay fixed.
use crate::{equipment::Weapon, inventory::Item};
pub const WEAPONS: [Weapon; 10] = [
    Weapon {
        item: Item::MetalKnuckles,
        level: 20,
        jobs: 0x803e6,
        damage: 6,
        client_delay: 96,
    },
    Weapon {
        item: Item::Katars,
        level: 33,
        jobs: 0x40126,
        damage: 8,
        client_delay: 84,
    },
    Weapon {
        item: Item::MythrilDagger,
        level: 23,
        jobs: 0x30fff2,
        damage: 10,
        client_delay: 183,
    },
    Weapon {
        item: Item::MythrilKnife,
        level: 31,
        jobs: 0xe7dc2,
        damage: 12,
        client_delay: 195,
    },
    Weapon {
        item: Item::MythrilDegen,
        level: 36,
        jobs: 0xa44a2,
        damage: 20,
        client_delay: 224,
    },
    Weapon {
        item: Item::Longsword,
        level: 18,
        jobs: 0x4001a2,
        damage: 16,
        client_delay: 240,
    },
    Weapon {
        item: Item::ChestnutClub,
        level: 16,
        jobs: 0x7ffffe,
        damage: 9,
        client_delay: 264,
    },
    Weapon {
        item: Item::MythrilRod,
        level: 34,
        jobs: 0x308018,
        damage: 14,
        client_delay: 288,
    },
    Weapon {
        item: Item::ElmStaff,
        level: 23,
        jobs: 0x30863e,
        damage: 15,
        client_delay: 366,
    },
    Weapon {
        item: Item::OakPole,
        level: 40,
        jobs: 0x30801c,
        damage: 37,
        client_delay: 402,
    },
];
pub fn is_weapon(item: Item) -> bool {
    WEAPONS.iter().any(|w| w.item == item)
}
pub fn is_hand_to_hand(item: Item) -> bool {
    matches!(
        item,
        Item::Cesti | Item::MetalKnuckles | Item::Katars | Item::InfernoClaws
    ) || crate::progression_weapons::family(item) == Some(crate::melee_skills::Skill::HandToHand)
        || crate::artifact_chains::is_hand_to_hand(item)
        || crate::gear_extensions::family(item) == Some(crate::melee_skills::Skill::HandToHand)
        || crate::kept_gear::family(item) == Some(crate::melee_skills::Skill::HandToHand)
}
/// Raw family1 is supported only by the description-cross-checked additions.
pub fn hand_bonus(item: Item) -> Option<&'static Weapon> {
    is_hand_to_hand(item)
        .then(|| crate::equipment::definition(item))
        .flatten()
}
pub fn staff(item: Item) -> bool {
    matches!(
        item,
        Item::KukulcanStaff | Item::OnionStaff | Item::AshStaff | Item::ElmStaff | Item::OakPole
    ) || crate::progression_weapons::family(item) == Some(crate::melee_skills::Skill::Staff)
        || crate::gear_extensions::family(item) == Some(crate::melee_skills::Skill::Staff)
        || crate::kept_gear::family(item) == Some(crate::melee_skills::Skill::Staff)
}
pub fn club(item: Item) -> bool {
    matches!(item, Item::OnionRod | Item::ChestnutClub | Item::MythrilRod)
        || crate::progression_weapons::family(item) == Some(crate::melee_skills::Skill::Club)
        || crate::gear_extensions::family(item) == Some(crate::melee_skills::Skill::Club)
        || crate::kept_gear::family(item) == Some(crate::melee_skills::Skill::Club)
}
pub fn dagger(item: Item) -> bool {
    matches!(
        item,
        Item::OnionDagger | Item::BronzeKnife | Item::MythrilDagger | Item::MythrilKnife
    ) || crate::progression_weapons::family(item) == Some(crate::melee_skills::Skill::Dagger)
        || crate::gear_extensions::family(item) == Some(crate::melee_skills::Skill::Dagger)
        || crate::kept_gear::family(item) == Some(crate::melee_skills::Skill::Dagger)
}
pub const FIELD_ENEMIES: [u32; 18] = [
    0x010690bc, 0x010690c5, 0x010690cf, 0x010690e1, 0x0107e013, 0x0107e014, 0x0107e015, 0x0107e016,
    0x01078021, 0x01078066, 0x0107801d, 0x01078062, 0x0107801e, 0x01078063, 0x0107806c, 0x010780c5,
    0x010780e6, 0x0107801c,
];
pub fn field_enemy(actor: u32) -> bool {
    FIELD_ENEMIES.contains(&actor)
}
pub const COUMUNA: u32 = 0x010f404a;
