//! Authored offline home storage. Stable service sandoria.home.storage, revision1.
//! Capacity and stacking are our current campaign policy, not retail parity claims.
use crate::{
    inventory::{Bag, Item, Stack},
    jobs::Career,
};
pub const CAPACITY: usize = 50;
pub const RECORD_SIZE: usize = 8 + CAPACITY * 8;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Storage {
    enabled: bool,
    slots: [Stack; CAPACITY],
}
impl Default for Storage {
    fn default() -> Self {
        Self {
            enabled: false,
            slots: [Stack::default(); CAPACITY],
        }
    }
}
pub fn storable(item: Item) -> bool {
    // An item kept beside the save stays in the bag, but for equipment: the
    // storage record older builds read leaves it out ([`Storage::encode`])
    // and the host keeps it beside the save ([`Storage::kept`]).
    (!item.kept_beside() || crate::kept_gear::is_gear(item))
        && !matches!(
            item,
            Item::TrailToken | Item::TrainingBlade | Item::HealingPrimer | Item::ElementalPrimer
        )
}
impl Storage {
    pub fn enabled(self) -> bool {
        self.enabled
    }
    pub fn slots(&self) -> &[Stack] {
        &self.slots
    }
    /// The places taken (`inventory::places`).
    pub fn used(&self) -> usize {
        crate::inventory::places_of(&self.slots)
    }
    pub fn count(&self, item: Item) -> u16 {
        self.slots
            .iter()
            .find(|s| s.item == Some(item))
            .map_or(0, |s| s.count)
    }
    pub fn validate(&self, career: Career) -> Result<(), String> {
        if !self.enabled {
            return if *self == Self::default() {
                Ok(())
            } else {
                Err("Disabled storage contains items.".into())
            };
        }
        if career.campaign().is_none() {
            return Err("Home storage requires a campaign character.".into());
        }
        for (i, stack) in self.slots.iter().enumerate() {
            match stack.item {
                None if stack.count == 0 => {}
                Some(item)
                    if storable(item)
                        && (1..=crate::inventory::stack_limit(item)).contains(&stack.count)
                        && !self.slots[..i].iter().any(|s| s.item == Some(item)) =>
                {
                    let mut bag = Bag::default();
                    bag.stacks.fill(Stack::default());
                    bag.stacks[0] = *stack;
                    if (bag.requires_upgrade_format() && !career.upgrades_enabled())
                        || (bag.requires_hand_to_hand_format()
                            && !career.hand_to_hand_enabled()
                            && !crate::campaign_timing::enabled(career))
                        || (bag.requires_equipment_format() && !career.equipment_enabled())
                        || (bag.requires_real_spell_format() && !career.real_spells_enabled())
                    {
                        return Err("Stored item requires compatible character rules.".into());
                    }
                }
                _ => return Err("Invalid home storage item, count or duplicate stack.".into()),
            }
        }
        Ok(())
    }
    /// Take up to `count` of `item` out; how many it took.
    pub(crate) fn take(&mut self, item: Item, count: u16) -> u16 {
        let Some(stack) = self.slots.iter_mut().find(|s| s.item == Some(item)) else {
            return 0;
        };
        let taken = stack.count.min(count);
        stack.count -= taken;
        if stack.count == 0 {
            *stack = Stack::default();
        }
        taken
    }
    /// Whether a character of `career` and `loot` rules may hold `item`, by
    /// the same rules as its storage.
    pub(crate) fn admits(
        item: Item,
        career: Career,
        loot: crate::loot::Pool,
    ) -> Result<(), String> {
        if !storable(item) {
            return Ok(());
        }
        let mut one = Self {
            enabled: true,
            ..Self::default()
        };
        one.slots[0] = Stack {
            item: Some(item),
            count: 1,
        };
        one.validate(career)?;
        one.validate_loot(loot)
    }
    pub fn validate_loot(&self, loot: crate::loot::Pool) -> Result<(), String> {
        if (self.count(Item::YagudoFeather) > 0 || self.count(Item::RockSalt) > 0)
            && !loot.midgame_enabled()
        {
            return Err("Stored midgame materials require their versioned loot policy".into());
        }
        if self.count(Item::RabbitHide) > 0 && !loot.rabbit_enabled() {
            return Err("Stored rabbit/bomb materials require their versioned loot policy.".into());
        }
        if [
            Item::RabbitHide,
            Item::BatFang,
            Item::BatWing,
            Item::BombAsh,
            Item::Sleepshroom,
        ]
        .into_iter()
        .any(|item| self.count(item) > 0)
            && !loot.materials_enabled()
        {
            return Err("Stored materials require their extended loot policy.".into());
        }
        if self.count(Item::Sleepshroom) > 0 && !loot.sleepshroom_enabled() {
            return Err("Stored Sleepshrooms require their versioned loot policy.".into());
        }
        Ok(())
    }
    /// Destination capacity is checked before either container is published.
    pub fn blocker(
        &self,
        bag: Bag,
        item: Item,
        count: u16,
        expected: u16,
        deposit: bool,
    ) -> Option<&'static str> {
        if !storable(item) {
            return Some("This item cannot be stored");
        }
        let owned = if deposit {
            bag.count(item)
        } else {
            self.count(item)
        };
        if count == 0 || count > owned || owned != expected {
            return Some("Item quantity changed; select it again");
        }
        if deposit {
            if bag.equipped_count(item) > 0 {
                return Some(if bag.weapon == Some(item) {
                    "Unequip this weapon first"
                } else {
                    "Unequip this item first"
                });
            }
            if self
                .count(item)
                .checked_add(count)
                .is_none_or(|n| n > crate::inventory::stack_limit(item))
            {
                return Some("Storage stack is full");
            }
            let held = self.count(item);
            let more =
                crate::inventory::places(item, held + count) - crate::inventory::places(item, held);
            if more > 0 && self.used() + more > self.slots.len() {
                return Some("Storage is full");
            }
        } else {
            let mut trial = bag;
            if !trial.add(item, count) {
                return Some("Make room in your bag");
            }
        }
        None
    }
    pub fn transfer(
        &mut self,
        bag: &mut Bag,
        item: Item,
        count: u16,
        expected: u16,
        deposit: bool,
    ) -> bool {
        if self.blocker(*bag, item, count, expected, deposit).is_some() {
            return false;
        }
        let mut next = *self;
        let mut next_bag = *bag;
        if deposit {
            if !next_bag.remove(item, count) {
                return false;
            }
            let index = next
                .slots
                .iter()
                .position(|s| s.item == Some(item))
                .or_else(|| next.slots.iter().position(|s| s.item.is_none()))
                .unwrap();
            next.slots[index].item = Some(item);
            next.slots[index].count += count;
        } else {
            if !next_bag.add(item, count) {
                return false;
            }
            let slot = next
                .slots
                .iter_mut()
                .find(|s| s.item == Some(item))
                .unwrap();
            slot.count -= count;
            if slot.count == 0 {
                *slot = Stack::default();
            }
        }
        next.enabled = true;
        *self = next;
        *bag = next_bag;
        true
    }
    /// The stored equipment the record leaves out: `(slot, item, count)`.
    pub fn kept(&self) -> Vec<(u8, Item, u16)> {
        self.slots
            .iter()
            .enumerate()
            .filter_map(|(at, s)| Some((at as u8, s.item?, s.count)))
            .filter(|(_, i, _)| i.kept_beside())
            .collect()
    }
    /// Put back what [`Self::kept`] listed, each stack in its slot or the
    /// first free one. Returns how many were.
    pub fn restore_kept(&mut self, kept: &[(u8, Item, u16)], career: Career) -> usize {
        let mut placed = 0;
        for &(slot, item, count) in kept {
            if !item.kept_beside() || self.count(item) > 0 {
                continue;
            }
            let mut next = *self;
            next.enabled = true;
            let own = next
                .slots
                .get(usize::from(slot))
                .is_some_and(|s| s.item.is_none());
            let Some(at) = own
                .then_some(usize::from(slot))
                .or_else(|| next.slots.iter().position(|s| s.item.is_none()))
            else {
                continue;
            };
            next.slots[at] = Stack {
                item: Some(item),
                count,
            };
            if next.validate(career).is_ok() {
                *self = next;
                placed += 1;
            }
        }
        placed
    }
    /// The record older builds read: without the stored equipment
    /// ([`Self::kept`]).
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut bytes = [0; RECORD_SIZE];
        if self.enabled {
            bytes[..4].copy_from_slice(b"STO1");
            bytes[4..8].copy_from_slice(&1u32.to_le_bytes());
            for (slot, row) in self.slots.iter().zip(bytes[8..].as_chunks_mut::<8>().0) {
                if slot.item.is_some_and(Item::kept_beside) {
                    continue;
                }
                row[..4].copy_from_slice(&slot.item.map_or(0, |i| i as u32).to_le_bytes());
                row[4..].copy_from_slice(&u32::from(slot.count).to_le_bytes());
            }
        }
        bytes
    }
    pub fn decode(bytes: &[u8], career: Career) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE {
            return Err("Invalid storage record size.".into());
        }
        if bytes.iter().all(|b| *b == 0) {
            return Ok(Self::default());
        }
        if &bytes[..4] != b"STO1" || bytes[4..8] != 1u32.to_le_bytes() {
            return Err(
                "Unknown home storage revision; retain the save for compatible content.".into(),
            );
        }
        let mut result = Self {
            enabled: true,
            ..Self::default()
        };
        for (slot, row) in result.slots.iter_mut().zip(bytes[8..].as_chunks::<8>().0) {
            let id = u32::from_le_bytes(row[..4].try_into().unwrap());
            slot.item = if id == 0 {
                None
            } else {
                Some(Item::recorded(id)?)
            };
            slot.count = u32::from_le_bytes(row[4..].try_into().unwrap())
                .try_into()
                .map_err(|_| "Storage count overflow")?;
        }
        result.validate(career)?;
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn career() -> Career {
        Career::start_campaign(
            crate::jobs::Job::Warrior,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap()
    }
    #[test]
    fn ranged_storage_conserves_era_bounded_ammo_and_equipped_protection() {
        use crate::loadout::Slot;
        let mut bag = Bag::default();
        bag.enable_loadout(career(), crate::journey::Journey::Available)
            .unwrap();
        let mut bank = Storage::default();
        assert!(bag.add(Item::Pebble, 99));
        assert!(bank.transfer(&mut bag, Item::Pebble, 99, 99, true));
        assert_eq!(bank.count(Item::Pebble), 99);
        assert!(bag.add(Item::Pebble, 1));
        let before = (bag, bank);
        assert!(!bank.transfer(&mut bag, Item::Pebble, 1, 1, true));
        assert_eq!((bag, bank), before);
        assert!(bag.remove(Item::Pebble, 1));
        assert!(bank.transfer(&mut bag, Item::Pebble, 99, 99, false));
        assert!(bag.equip_slot(Slot::Ammo, Some(Item::Pebble), career()));
        let before = (bag, bank);
        assert!(!bank.transfer(&mut bag, Item::Pebble, 99, 99, true));
        assert_eq!((bag, bank), before);
        assert_eq!(bag.count(Item::Pebble) + bank.count(Item::Pebble), 99);
        bank.validate(career()).unwrap();
    }
    #[test]
    fn expanded_bag_last_slot_transfers_and_equipped_protection_are_atomic() {
        let mut bag = Bag::default();
        bag.expand(career(), crate::journey::Journey::Available)
            .unwrap();
        bag.stacks[29] = Stack {
            item: Some(Item::OnionSword),
            count: 1,
        };
        let mut storage = Storage::default();
        assert!(bag.equip(Some(Item::OnionSword), career()));
        let before = (bag, storage);
        assert!(!storage.transfer(&mut bag, Item::OnionSword, 1, 1, true));
        assert_eq!((bag, storage), before);
        assert!(bag.equip(None, career()));
        assert!(storage.transfer(&mut bag, Item::OnionSword, 1, 1, true));
        assert_eq!(bag.count(Item::OnionSword), 0);
        assert_eq!(storage.count(Item::OnionSword), 1);
        assert!(storage.transfer(&mut bag, Item::OnionSword, 1, 1, false));
        assert_eq!(bag.count(Item::OnionSword), 1);
        assert_eq!(storage.count(Item::OnionSword), 0);
        assert_eq!(bag.capacity(), 30);
        storage.validate(career()).unwrap();
    }
    #[test]
    fn transfers_conserve_items_and_fail_atomically_for_full_stacks_and_equipment() {
        let mut bank = Storage::default();
        let mut bag = Bag::default();
        assert!(bank.transfer(&mut bag, Item::TrainingSalve, 2, 3, true));
        assert_eq!(
            (
                bag.count(Item::TrainingSalve),
                bank.count(Item::TrainingSalve)
            ),
            (1, 2)
        );
        let before = (bank, bag);
        assert!(!bank.transfer(&mut bag, Item::TrainingSalve, 2, 3, true));
        assert_eq!((bank, bag), before);
        assert!(bag.add(Item::TrainingSalve, 98));
        let before = (bank, bag);
        assert!(!bank.transfer(&mut bag, Item::TrainingSalve, 1, 2, false));
        assert_eq!((bank, bag), before);
        assert!(bag.remove(Item::TrainingSalve, 99));
        assert!(bank.transfer(&mut bag, Item::TrainingSalve, 2, 2, false));
        assert!(bank.enabled());
        assert_eq!(bank.count(Item::TrainingSalve), 0);
        assert!(bag.add(Item::OnionSword, 1));
        bag.weapon = Some(Item::OnionSword);
        assert_eq!(
            bank.blocker(bag, Item::OnionSword, 1, 1, true),
            Some("Unequip this weapon first")
        );
        bag.weapon = None;
        assert!(bank.transfer(&mut bag, Item::OnionSword, 1, 1, true));
        let room = (bag.capacity() - bag.used()) as u16;
        assert!(bag.add(Item::OnionSword, room));
        assert!(!bank.transfer(&mut bag, Item::OnionSword, 1, 1, false));
        assert_eq!(
            bank.count(Item::OnionSword) + bag.count(Item::OnionSword),
            room + 1
        );
        bank.validate(career()).unwrap();
    }
    #[test]
    fn stored_materials_retain_their_required_content_policy() {
        let mut bank = Storage::default();
        let mut bag = Bag::default();
        assert!(bag.add(Item::RabbitHide, 1));
        assert!(bank.transfer(&mut bag, Item::RabbitHide, 1, 1, true));
        assert!(bank.validate_loot(crate::loot::Pool::default()).is_err());
        assert!(bank
            .validate_loot(crate::loot::Pool::start().prepare_materials(0).unwrap())
            .is_err());
        let pool = crate::loot::Pool::start().prepare_rabbit(0).unwrap();
        bank.validate_loot(pool).unwrap();
    }

    #[test]
    fn storage_codec_rejects_unknown_policy_duplicates_counts_and_legacy_characters() {
        let mut bank = Storage::default();
        let mut bag = Bag::default();
        assert!(bank.transfer(&mut bag, Item::TrainingSalve, 3, 3, true));
        let bytes = bank.encode();
        assert_eq!(Storage::decode(&bytes, career()).unwrap(), bank);
        assert!(Storage::decode(&bytes, Career::default()).is_err());
        let mut unknown = bytes;
        unknown[4] = 2;
        assert!(Storage::decode(&unknown, career()).is_err());
        let mut duplicate = bytes;
        duplicate[16..24].copy_from_slice(&bytes[8..16]);
        assert!(Storage::decode(&duplicate, career()).is_err());
        let mut invalid = bytes;
        invalid[12..16].copy_from_slice(&100u32.to_le_bytes());
        assert!(Storage::decode(&invalid, career()).is_err());
        assert!(Storage::decode(&bytes[..bytes.len() - 1], career()).is_err());
        assert_eq!(
            Storage::decode(&[0; RECORD_SIZE], Career::default()).unwrap(),
            Storage::default()
        );
    }
}
