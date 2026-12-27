//! The bags carried beside the inventory: the Mog Satchel, Sack and Case,
//! which hold as many stacks as the inventory does, and the eight Mog
//! Wardrobes, which hold equipment only and are worn from.
//!
//! ENGINE: every character has all of them, opened anywhere; the original
//! gives them out one by one (services, quests, purchases). A piece worn
//! from a wardrobe takes a place in the inventory while it is worn and goes
//! back to its wardrobe when it is taken off.
use crate::{
    inventory::{stack_limit, Bag, Item, Stack},
    loadout::Slot,
};

pub const BAGS: usize = 11;
/// The first wardrobe's number.
pub const WARDROBES: usize = 3;
/// Stacks a wardrobe holds.
pub const WARDROBE_CAPACITY: usize = 80;

pub fn label(bag: usize) -> &'static str {
    const LABELS: [&str; BAGS] = [
        "Mog Satchel",
        "Mog Sack",
        "Mog Case",
        "Mog Wardrobe",
        "Mog Wardrobe 2",
        "Mog Wardrobe 3",
        "Mog Wardrobe 4",
        "Mog Wardrobe 5",
        "Mog Wardrobe 6",
        "Mog Wardrobe 7",
        "Mog Wardrobe 8",
    ];
    LABELS[bag]
}
/// The satchel, sack and case grow with the inventory.
pub fn capacity(bag: usize, inventory: &Bag) -> usize {
    if bag < WARDROBES {
        inventory.capacity()
    } else {
        WARDROBE_CAPACITY
    }
}
fn equipment(item: Item) -> bool {
    Slot::ALL
        .into_iter()
        .any(|s| crate::loadout::supports_slot(s, item))
}
/// Why `bag` does not take `item`. What a quest or the save's own rules
/// count stays in the inventory.
fn refuses(bag: usize, item: Item) -> Option<&'static str> {
    if !crate::storage::storable(item)
        || crate::mog_house::quest_counted(item)
        || item.stars_rare() && !equipment(item)
    {
        return Some("This item cannot be stored");
    }
    (bag >= WARDROBES && !equipment(item)).then_some("A Mog Wardrobe holds equipment only")
}

/// What the bags hold, and where the pieces worn from a wardrobe belong.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Record {
    bags: [Vec<Stack>; BAGS],
    home: [Option<(u8, Item)>; 16],
}
impl Record {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
    pub fn slots(&self, bag: usize) -> &[Stack] {
        &self.bags[bag]
    }
    pub fn count(&self, bag: usize, item: Item) -> u16 {
        self.bags[bag]
            .iter()
            .find(|s| s.item == Some(item))
            .map_or(0, |s| s.count)
    }
    /// How many of `item` can be worn from the wardrobes.
    pub fn wardrobe_count(&self, item: Item) -> u16 {
        (WARDROBES..BAGS)
            .map(|b| self.count(b, item))
            .fold(0, u16::saturating_add)
    }
    /// Whether any bag holds `item`.
    pub fn holds(&self, item: Item) -> bool {
        (0..BAGS).any(|b| self.count(b, item) > 0)
    }
    /// The wardrobe the piece worn in `slot` goes back to.
    pub fn home(&self, slot: Slot) -> Option<usize> {
        self.home[slot as usize].map(|(b, _)| usize::from(b))
    }
    fn put_blocker(&self, bag: usize, inventory: &Bag, item: Item, n: u16) -> Option<&'static str> {
        let held = self.count(bag, item);
        if held.saturating_add(n) > stack_limit(item) {
            return Some("Its stack there is full");
        }
        (held == 0 && self.bags[bag].len() >= capacity(bag, inventory))
            .then_some("That bag is full")
    }
    fn put(&mut self, bag: usize, item: Item, n: u16) {
        match self.bags[bag].iter_mut().find(|s| s.item == Some(item)) {
            Some(s) => s.count += n,
            None => self.bags[bag].push(Stack {
                item: Some(item),
                count: n,
            }),
        }
    }
    fn take(&mut self, bag: usize, item: Item, n: u16) {
        if let Some(s) = self.bags[bag].iter_mut().find(|s| s.item == Some(item)) {
            s.count = s.count.saturating_sub(n);
        }
        self.bags[bag].retain(|s| s.count > 0);
    }
    /// Why `count` of `item` cannot move between the inventory and `bag`;
    /// `expected`: how many the source holds, as the player saw it.
    pub fn blocker(
        &self,
        bag: usize,
        inventory: &Bag,
        item: Item,
        count: u16,
        expected: u16,
        deposit: bool,
    ) -> Option<&'static str> {
        if bag >= BAGS {
            return Some("There is no such bag");
        }
        let owned = if deposit {
            inventory.count(item)
        } else {
            self.count(bag, item)
        };
        if count == 0 || count > owned || owned != expected {
            return Some("Item quantity changed; select it again");
        }
        if !deposit {
            let mut trial = *inventory;
            return (!trial.add(item, count)).then_some("Make room in your bag");
        }
        if let Some(reason) = refuses(bag, item) {
            return Some(reason);
        }
        if owned - count < inventory.equipped_count(item) {
            return Some("Unequip this item first");
        }
        self.put_blocker(bag, inventory, item, count)
    }
    pub fn transfer(
        &mut self,
        bag: usize,
        inventory: &mut Bag,
        item: Item,
        count: u16,
        expected: u16,
        deposit: bool,
    ) -> bool {
        if self
            .blocker(bag, inventory, item, count, expected, deposit)
            .is_some()
        {
            return false;
        }
        if deposit {
            if !inventory.remove(item, count) {
                return false;
            }
            self.put(bag, item, count);
        } else {
            if !inventory.add(item, count) {
                return false;
            }
            self.take(bag, item, count);
        }
        true
    }
    /// Bring `item` from its wardrobe into the inventory to be worn in
    /// `slot`, first taking off (and home) a wardrobe's piece worn there.
    /// Ammunition comes as its whole stack.
    pub(crate) fn fetch(
        &mut self,
        inventory: &mut Bag,
        slot: Slot,
        item: Item,
    ) -> Result<(), &'static str> {
        let from = (WARDROBES..BAGS)
            .find(|b| self.count(*b, item) > 0)
            .ok_or("No Mog Wardrobe holds that")?;
        if self.home[slot as usize].is_some_and(|(_, i)| inventory.equipped(slot) == Some(i)) {
            if slot == Slot::Main {
                inventory.weapon = None;
            } else {
                inventory.loadout.set(slot, None);
            }
            self.send_home(slot, inventory);
        }
        let n = if slot == Slot::Ammo {
            self.count(from, item)
        } else {
            1
        };
        if !inventory.add(item, n) {
            return Err("Make room in your bag");
        }
        self.take(from, item, n);
        self.home[slot as usize] = Some((from as u8, item));
        Ok(())
    }
    fn send_home(&mut self, slot: Slot, inventory: &mut Bag) {
        let Some((bag, item)) = self.home[slot as usize].take() else {
            return;
        };
        let bag = usize::from(bag);
        let spare = inventory
            .count(item)
            .saturating_sub(inventory.equipped_count(item));
        let n = if slot == Slot::Ammo {
            spare
        } else {
            spare.min(1)
        };
        // With no room left there it stays in the inventory.
        if n > 0 && self.put_blocker(bag, inventory, item, n).is_none() && inventory.remove(item, n)
        {
            self.put(bag, item, n);
        }
    }
    /// Put back what was worn from a wardrobe and is worn no more.
    pub(crate) fn settle(&mut self, inventory: &mut Bag) {
        for slot in Slot::ALL {
            if self.home[slot as usize].is_some_and(|(_, i)| inventory.equipped(slot) != Some(i)) {
                self.send_home(slot, inventory);
            }
        }
    }
    pub(crate) fn encode(&self, b: &mut Vec<u8>) {
        if self.is_default() {
            return;
        }
        for bag in &self.bags {
            b.push(bag.len() as u8);
            for s in bag {
                b.extend_from_slice(&s.item.map_or(0, |i| i as u32).to_le_bytes());
                b.push(s.count as u8);
            }
        }
        for home in self.home {
            let (bag, item) = home.map_or((0, 0), |(b, i)| (b, i as u32));
            b.push(bag);
            b.extend_from_slice(&item.to_le_bytes());
        }
    }
    /// The record at the front of `b`, and how long it was.
    pub(crate) fn decode(b: &[u8]) -> Result<(Self, usize), String> {
        let mut out = Self::default();
        let mut at = 0;
        let mut take = |n: usize| {
            let part = b.get(at..at + n).ok_or("Mog bags extent")?;
            at += n;
            Ok::<_, String>(part)
        };
        let item = |b: &[u8]| Item::decode(u32::from_le_bytes(b.try_into().unwrap()));
        for bag in &mut out.bags {
            for _ in 0..take(1)?[0] {
                bag.push(Stack {
                    item: Some(item(take(4)?)?),
                    count: take(1)?[0].into(),
                });
            }
        }
        for home in &mut out.home {
            let bag = take(1)?[0];
            let id = take(4)?;
            if bag != 0 {
                *home = Some((bag, item(id)?));
            } else if id != [0; 4] {
                return Err("Invalid Mog bags.".into());
            }
        }
        out.validate()?;
        Ok((out, at))
    }
    pub fn validate(&self) -> Result<(), String> {
        let stacks = self.bags.iter().enumerate().all(|(b, bag)| {
            bag.len()
                <= if b < WARDROBES {
                    crate::inventory::CAPACITY
                } else {
                    WARDROBE_CAPACITY
                }
                && bag.iter().enumerate().all(|(i, s)| {
                    s.item.is_some_and(|item| {
                        refuses(b, item).is_none()
                            && (1..=stack_limit(item)).contains(&s.count)
                            && !bag[..i].iter().any(|o| o.item == s.item)
                    })
                })
        });
        let homes = self.home.iter().flatten().all(|(b, item)| {
            (WARDROBES..BAGS).contains(&usize::from(*b))
                && refuses(usize::from(*b), *item).is_none()
        });
        (stacks && homes)
            .then_some(())
            .ok_or_else(|| "Invalid Mog bags.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        campaign::Campaign,
        jobs::{Career, Job},
    };

    fn dressed() -> (Bag, Career) {
        let career = Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria).unwrap();
        let mut bag = Bag::default();
        bag.enable_loadout(career, Default::default()).unwrap();
        (bag, career)
    }

    #[test]
    fn the_small_bags_grow_with_the_inventory_and_wardrobes_take_equipment() {
        let (bag, _) = dressed();
        let small = Bag::default();
        for b in 0..WARDROBES {
            assert_eq!(capacity(b, &small), small.capacity());
            assert_eq!(capacity(b, &bag), bag.capacity());
        }
        assert_eq!(capacity(WARDROBES, &small), 80);
        let mut bag = bag;
        let mut r = Record::default();
        assert!(r.transfer(0, &mut bag, Item::TrainingSalve, 2, 3, true));
        assert_eq!(
            r.blocker(3, &bag, Item::TrainingSalve, 1, 1, true),
            Some("A Mog Wardrobe holds equipment only")
        );
        assert!(!r.transfer(0, &mut bag, Item::TrainingSalve, 2, 3, false));
        assert!(r.transfer(0, &mut bag, Item::TrainingSalve, 2, 2, false));
        assert!(r.is_default());
        assert_eq!(bag.count(Item::TrainingSalve), 3);
        assert!(bag.add(Item::MythrilSand, 1));
        assert!(!r.transfer(1, &mut bag, Item::MythrilSand, 1, 1, true));
        assert!(!r.transfer(BAGS, &mut bag, Item::TrainingSalve, 1, 3, true));
    }

    #[test]
    fn a_piece_worn_from_a_wardrobe_goes_back_to_it() {
        let (mut bag, career) = dressed();
        let mut r = Record::default();
        assert!(bag.add(Item::BronzeHarness, 1));
        assert!(r.transfer(5, &mut bag, Item::BronzeHarness, 1, 1, true));
        assert_eq!(
            (
                bag.count(Item::BronzeHarness),
                r.wardrobe_count(Item::BronzeHarness)
            ),
            (0, 1)
        );
        r.fetch(&mut bag, Slot::Body, Item::BronzeHarness).unwrap();
        assert!(bag.equip_slot(Slot::Body, Some(Item::BronzeHarness), career));
        assert_eq!(r.home(Slot::Body), Some(5));
        // Worn, it stays; the record survives a save.
        r.settle(&mut bag);
        let mut bytes = Vec::new();
        r.encode(&mut bytes);
        assert_eq!(Record::decode(&bytes).unwrap(), (r.clone(), bytes.len()));
        assert!(Record::decode(&bytes[..bytes.len() - 1]).is_err());
        assert!(bag.equip_slot(Slot::Body, None, career));
        r.settle(&mut bag);
        assert_eq!(
            (
                bag.count(Item::BronzeHarness),
                r.count(5, Item::BronzeHarness)
            ),
            (0, 1)
        );
        assert_eq!(r.home(Slot::Body), None);
        // A full inventory has no place for it.
        while bag.used() < bag.capacity() {
            let next = (1..)
                .filter_map(|i| Item::decode(i).ok())
                .find(|i| *i != Item::BronzeHarness && bag.count(*i) == 0)
                .unwrap();
            assert!(bag.add(next, 1));
        }
        let before = (bag, r.clone());
        assert!(r.fetch(&mut bag, Slot::Body, Item::BronzeHarness).is_err());
        assert_eq!(before, (bag, r));
    }
}
