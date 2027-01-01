//! The bags carried beside the inventory: the Mog Satchel, Sack and Case,
//! which hold as many stacks as the inventory does, and the eight Mog
//! Wardrobes, which hold equipment only and are worn from.
//!
//! ENGINE: every character has all of them, opened anywhere; the original
//! gives them out one by one (services, quests, purchases). A piece worn
//! from a wardrobe takes no place in the inventory (`inventory::Bag::worn`);
//! its place in the wardrobe is kept, and it goes back there when it is taken
//! off.
use crate::{
    inventory::{places, places_of, shares_place, stack_limit, Bag, Item, Stack},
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
    /// The places taken in `bag` (`inventory::places`).
    pub fn used(&self, bag: usize) -> usize {
        places_of(&self.bags[bag])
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
        // What is worn from here keeps its place.
        let away: Vec<(Item, u16)> = Slot::ALL
            .into_iter()
            .filter(|s| self.home[*s as usize].is_some_and(|(b, _)| usize::from(b) == bag))
            .filter_map(|s| Some((inventory.worn(s).item?, inventory.worn(s).count)))
            .collect();
        let held = away
            .iter()
            .filter(|(i, _)| *i == item)
            .fold(self.count(bag, item), |n, (_, c)| n.saturating_add(*c));
        if held.saturating_add(n) > stack_limit(item) {
            return Some("Its stack there is full");
        }
        let used = self.used(bag)
            + away
                .iter()
                .enumerate()
                .filter(|(at, (i, _))| {
                    !shares_place(*i)
                        || self.count(bag, *i) == 0 && !away[..*at].iter().any(|(o, _)| o == i)
                })
                .map(|(_, (i, n))| places(*i, *n))
                .sum::<usize>();
        let more = places(item, held + n) - places(item, held);
        (more > 0 && used + more > capacity(bag, inventory)).then_some("That bag is full")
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
    pub(crate) fn take(&mut self, bag: usize, item: Item, n: u16) {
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
    /// Take `item` out of its wardrobe to be worn in `slot`, first taking off
    /// (and home) a wardrobe's piece worn there. It takes no place in the
    /// inventory; ammunition comes as its whole stack. The caller equips it.
    pub fn fetch(
        &mut self,
        inventory: &mut Bag,
        slot: Slot,
        item: Item,
    ) -> Result<(), &'static str> {
        if self.wardrobe_count(item) == 0 {
            return Err("No Mog Wardrobe holds that");
        }
        let worn = inventory.worn(slot);
        if worn.count > 0 && inventory.equipped(slot) == worn.item {
            if slot == Slot::Main {
                inventory.weapon = None;
            } else {
                inventory.loadout.set(slot, None);
            }
        }
        self.send_home(slot, inventory);
        self.lift(inventory, slot, item);
        Ok(())
    }
    /// Move `item` from the first wardrobe that holds it to `slot`.
    fn lift(&mut self, inventory: &mut Bag, slot: Slot, item: Item) {
        let own = self.home[slot as usize].map(|(b, _)| usize::from(b));
        let Some(from) = own
            .into_iter()
            .chain(WARDROBES..BAGS)
            .find(|b| self.count(*b, item) > 0)
        else {
            return;
        };
        let count = if slot == Slot::Ammo {
            self.count(from, item)
        } else {
            1
        };
        self.take(from, item, count);
        inventory.set_worn(
            slot,
            Stack {
                item: Some(item),
                count,
            },
        );
        self.home[slot as usize] = Some((from as u8, item));
    }
    /// The piece worn in `slot` goes back to its wardrobe, where its place was
    /// kept ([`Self::put_blocker`]).
    fn send_home(&mut self, slot: Slot, inventory: &mut Bag) {
        let worn = inventory.worn(slot);
        inventory.set_worn(slot, Stack::default());
        if let (Some((bag, _)), Some(item)) = (self.home[slot as usize].take(), worn.item) {
            self.put(bag.into(), item, worn.count);
        }
    }
    /// Put back what was worn from a wardrobe and is worn no more.
    pub fn settle(&mut self, inventory: &mut Bag) {
        for slot in Slot::ALL {
            let worn = inventory.worn(slot);
            let Some(item) = worn.item else {
                // Nothing of it is left (the last arrow is shot).
                self.home[slot as usize] = None;
                continue;
            };
            if inventory.equipped(slot) == Some(item) {
                continue;
            }
            // Moved to another slot meanwhile: it is worn there.
            let other = (inventory.count(item) - worn.count < inventory.equipped_count(item))
                .then(|| {
                    Slot::ALL.into_iter().find(|s| {
                        inventory.equipped(*s) == Some(item) && inventory.worn(*s).count == 0
                    })
                })
                .flatten();
            if let Some(other) = other {
                inventory.set_worn(slot, Stack::default());
                inventory.set_worn(other, worn);
                self.home[other as usize] = self.home[slot as usize].take();
            } else {
                self.send_home(slot, inventory);
            }
        }
    }
    /// The bags as a save keeps them: every piece worn from a wardrobe lies
    /// in it, and `home` says which slot it is worn in.
    pub fn stowed(&self, inventory: &Bag) -> Self {
        let mut out = self.clone();
        for slot in Slot::ALL {
            let worn = inventory.worn(slot);
            if let (Some((bag, _)), Some(item)) = (out.home[slot as usize], worn.item) {
                out.put(bag.into(), item, worn.count);
            } else {
                out.home[slot as usize] = None;
            }
        }
        out
    }
    /// After a load: put on again what [`Self::stowed`] put away, in `slots`.
    /// What cannot be worn stays in its wardrobe. A save from before pieces
    /// were worn straight from a wardrobe has them in the inventory: they
    /// leave it, or stay the inventory's own where the wardrobe is full.
    pub fn wear(
        &mut self,
        inventory: &mut Bag,
        slots: &[Slot],
        career: crate::jobs::Career,
        journey: crate::journey::Journey,
    ) {
        for &slot in slots {
            let Some((bag, item)) = self.home[slot as usize] else {
                continue;
            };
            if inventory.worn(slot).count > 0 {
                continue;
            }
            let before = (*inventory, self.clone());
            let done = match inventory.equipped(slot) {
                Some(i) if i == item => {
                    let count = if slot == Slot::Ammo {
                        inventory.stacked(item)
                    } else {
                        1
                    };
                    self.put_blocker(bag.into(), inventory, item, count)
                        .is_none()
                        && inventory.lift_worn(slot, item, count)
                }
                None if self.count(bag.into(), item) > 0 => {
                    self.lift(inventory, slot, item);
                    inventory.equip_slot(slot, Some(item), career)
                        && inventory.validate(journey).is_ok()
                        && inventory.loadout.validate(*inventory, career).is_ok()
                }
                _ => false,
            };
            if !done {
                (*inventory, *self) = before;
                self.home[slot as usize] = None;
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
        let item = |b: &[u8]| Item::recorded(u32::from_le_bytes(b.try_into().unwrap()));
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
                    crate::inventory::MAX_CAPACITY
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
        // Worn, it takes no place in the bag, and no other piece may take its
        // place in the wardrobe.
        r.settle(&mut bag);
        assert_eq!((bag.stacked(Item::BronzeHarness), bag.used()), (0, 1));
        assert!(!bag.remove(Item::BronzeHarness, 1), "it is worn");
        // A save has it in its wardrobe, and wears it again.
        let kept = r.stowed(&bag);
        let (plain, beside) = bag.split_beside();
        assert_eq!(plain.equipped(Slot::Body), None);
        assert!(beside.is_empty() && plain.validate(Default::default()).is_ok());
        assert_eq!(kept.count(5, Item::BronzeHarness), 1);
        let mut bytes = Vec::new();
        kept.encode(&mut bytes);
        assert_eq!(Record::decode(&bytes).unwrap(), (kept.clone(), bytes.len()));
        assert!(Record::decode(&bytes[..bytes.len() - 1]).is_err());
        let (mut loaded, mut again) = (plain, kept);
        again.wear(&mut loaded, &Slot::ALL, career, Default::default());
        assert_eq!((loaded, again.clone()), (bag, r.clone()));
        // Another job on load: it stays in the wardrobe, once.
        let mage = Career::start_campaign_encounters(Job::WhiteMage, Campaign::SanDoria).unwrap();
        let (mut loaded, mut again) = (plain, r.stowed(&bag));
        again.wear(&mut loaded, &Slot::ALL, mage, Default::default());
        if loaded.equipped(Slot::Body).is_none() {
            assert_eq!(again.count(5, Item::BronzeHarness), 1);
        }
        assert_eq!(
            loaded.count(Item::BronzeHarness) + again.wardrobe_count(Item::BronzeHarness),
            1
        );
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
        // A full inventory changes nothing.
        while bag.used() < bag.capacity() {
            let next = (1..)
                .filter_map(|i| Item::decode(i).ok())
                .find(|i| *i != Item::BronzeHarness && bag.count(*i) == 0)
                .unwrap();
            assert!(bag.add(next, 1));
        }
        let stacks = bag.stacks;
        r.fetch(&mut bag, Slot::Body, Item::BronzeHarness).unwrap();
        assert!(bag.equip_slot(Slot::Body, Some(Item::BronzeHarness), career));
        assert_eq!(bag.stacks, stacks);
        assert!(bag.equip_slot(Slot::Body, None, career));
        r.settle(&mut bag);
        assert_eq!(bag.stacks, stacks);
        assert_eq!(r.count(5, Item::BronzeHarness), 1);
    }

    /// A worn piece's place in a full wardrobe is kept for it.
    #[test]
    fn a_worn_piece_keeps_its_place_in_the_wardrobe() {
        let (mut bag, career) = dressed();
        let mut r = Record::default();
        let mut pieces = (1..)
            .filter_map(|i| Item::decode(i).ok())
            .filter(|i| *i != Item::BronzeHarness && refuses(3, *i).is_none());
        r.put(3, Item::BronzeHarness, 1);
        for item in pieces.by_ref().take(WARDROBE_CAPACITY - 1) {
            r.put(3, item, 1);
        }
        r.fetch(&mut bag, Slot::Body, Item::BronzeHarness).unwrap();
        assert!(bag.equip_slot(Slot::Body, Some(Item::BronzeHarness), career));
        let extra = pieces.next().unwrap();
        assert!(bag.add(extra, 1));
        assert_eq!(
            r.blocker(3, &bag, extra, 1, 1, true),
            Some("That bag is full")
        );
        r.stowed(&bag).validate().unwrap();
        assert!(bag.equip_slot(Slot::Body, None, career));
        r.settle(&mut bag);
        assert_eq!(r.slots(3).len(), WARDROBE_CAPACITY);
        r.validate().unwrap();
    }

    /// The satchel grows with the inventory (Bluffnix's Gobbiebags), and so
    /// does what its save may hold.
    #[test]
    fn a_satchel_as_large_as_the_largest_bag_is_read_back() {
        let mut r = Record::default();
        let items = (1..)
            .filter_map(|i| Item::decode(i).ok())
            .filter(|i| refuses(0, *i).is_none());
        for item in items.take(crate::inventory::MAX_CAPACITY) {
            r.put(0, item, 1);
        }
        assert_eq!(r.slots(0).len(), crate::inventory::MAX_CAPACITY);
        let mut b = Vec::new();
        r.encode(&mut b);
        assert_eq!(Record::decode(&b).unwrap(), (r, b.len()));
    }

    /// An older save has the worn piece in the inventory; it gives the place
    /// free.
    #[test]
    fn an_older_save_frees_the_place_of_a_worn_piece() {
        let (mut bag, career) = dressed();
        let used = bag.used();
        let mut r = Record::default();
        r.home[Slot::Body as usize] = Some((4, Item::BronzeHarness));
        assert!(bag.add(Item::BronzeHarness, 1));
        assert!(bag.equip_slot(Slot::Body, Some(Item::BronzeHarness), career));
        r.wear(&mut bag, &Slot::ALL, career, Default::default());
        assert_eq!((bag.used(), bag.count(Item::BronzeHarness)), (used, 1));
        assert!(bag.equip_slot(Slot::Body, None, career));
        r.settle(&mut bag);
        assert_eq!(r.count(4, Item::BronzeHarness), 1);
        assert_eq!(bag.count(Item::BronzeHarness), 0);
    }
}
