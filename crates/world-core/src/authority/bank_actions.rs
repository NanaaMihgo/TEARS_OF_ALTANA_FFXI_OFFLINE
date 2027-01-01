//! The account bank's transfers (`crate::account_bank`). The host checks
//! [`State::bank_blocker`], writes the bank's file and then sends the command
//! on; what a character's save does not know of, [`Authority::settle_bank`]
//! puts right.
use super::*;
use crate::{
    account_bank::{Key, Known, View},
    loadout::Slot,
};

impl State {
    /// How many of `key` the character has to put in: the inventory's or the
    /// crafting satchel's.
    pub fn bank_held(&self, key: Key) -> u16 {
        match key {
            Key::Item(item) => self.inventory.count(item),
            Key::Satchel(id) => self.crafts.satchel_for(id).count(id),
        }
    }
    /// How many of `key` the bank holds, as a command names them.
    pub fn bank_count(&self, key: Key) -> u16 {
        u16::try_from(self.bank.bank.count(key)).unwrap_or(u16::MAX)
    }
    /// Why the account bank is out of reach: it is where the Mog Safe and the
    /// home storage are.
    pub fn bank_access_blocker(&self) -> Option<&'static str> {
        if self.career.campaign().is_none() {
            return Some("The account bank requires a campaign character");
        }
        if let Some(reason) = self.projectile_equipment_blocker() {
            return Some(reason);
        }
        if !self.with_moogle() && self.storage_access_blocker().is_some() {
            return Some("Speak with the moogle in your Mog House");
        }
        self.bank.closed
    }
    /// Whether the character has `item` anywhere, for what it may own one of.
    pub(super) fn owns(&self, item: crate::inventory::Item) -> bool {
        self.inventory.count(item) > 0
            || self.storage.count(item) > 0
            || self.mog_house.safe.count(item) > 0
            || self.mog_room.bags.holds(item)
    }
    /// Why `count` of `key` cannot move now.
    pub fn bank_blocker(
        &self,
        key: Key,
        count: u16,
        expected: u16,
        deposit: bool,
    ) -> Option<&'static str> {
        if let Some(reason) = self.bank_access_blocker() {
            return Some(reason);
        }
        let owned = if deposit {
            self.bank_held(key)
        } else {
            self.bank_count(key)
        };
        if count == 0 || count > owned || count > crate::account_bank::MOST || owned != expected {
            return Some("Item quantity changed; select it again");
        }
        match (key, deposit) {
            (Key::Item(item), true) if owned - count < self.inventory.equipped_count(item) => {
                Some("Unequip this item first")
            }
            (_, true) => (!self.bank.bank.fits(key, count)).then_some("The account bank is full"),
            (Key::Item(item), false) => {
                if item.single_owned() && (count > 1 || self.owns(item)) {
                    return Some("You can hold only one of these");
                }
                if crate::storage::Storage::admits(item, self.career, self.loot).is_err() {
                    return Some("This character cannot hold that yet");
                }
                let mut trial = self.inventory;
                (!trial.add(item, count)).then_some("Make room in your bag")
            }
            (Key::Satchel(id), false) => {
                let rare = crate::crafting::item(id).is_some_and(|i| i.rare());
                if rare && (count > 1 || self.bank_held(key) > 0) {
                    return Some("You can hold only one of these");
                }
                (!self.crafts.satchel_for(id).fits(id, count))
                    .then_some("Your crafting satchel is full")
            }
        }
    }
    /// Move `count` of `key` off the character or onto it; whether it was done.
    fn bank_move(&mut self, key: Key, count: u16, deposit: bool) -> bool {
        match (key, deposit) {
            (Key::Item(item), true) => self.inventory.remove(item, count),
            (Key::Item(item), false) => self.inventory.add(item, count),
            (Key::Satchel(id), true) => self.crafts.satchel_for_mut(id).remove(id, count),
            (Key::Satchel(id), false) => self.crafts.satchel_for_mut(id).add(id, count),
        }
    }
    /// Take up to `count` of `key` from wherever the character has it, what is
    /// worn last; how many there were.
    fn bank_take(&mut self, key: Key, count: u32) -> u32 {
        let mut left = u16::try_from(count).unwrap_or(u16::MAX);
        let all = left;
        let (item, id) = match key {
            Key::Satchel(id) => {
                let n = self.bank_held(key).min(left);
                if n > 0 && self.bank_move(key, n, true) {
                    left -= n;
                }
                (None, Some(id))
            }
            // The engine's own training items (1 to 5) have the numbers of real
            // furniture; they are never set up in the room.
            Key::Item(item) => {
                let id = u16::try_from(item as u32).ok();
                let own = item as u32 <= crate::inventory::Item::ElementalPrimer as u32;
                (Some(item), id.filter(|_| !own))
            }
        };
        if let Some(item) = item {
            let spare = |bag: &crate::inventory::Bag| {
                bag.count(item).saturating_sub(bag.equipped_count(item))
            };
            let n = spare(&self.inventory).min(left);
            if n > 0 && self.inventory.remove(item, n) {
                left -= n;
            }
            left -= self.storage.take(item, left);
            left -= self.mog_house.safe.take(item, left);
            for bag in 0..crate::mog_bags::BAGS {
                let n = self.mog_room.bags.count(bag, item).min(left);
                if n > 0 {
                    self.mog_room.bags.take(bag, item, n);
                    left -= n;
                }
            }
            if left > 0 && self.inventory.count(item) > 0 {
                for slot in Slot::ALL {
                    if self.inventory.equipped(slot) == Some(item) {
                        if slot == Slot::Main {
                            self.inventory.weapon = None;
                        } else {
                            self.inventory.equip_slot(slot, None, self.career);
                        }
                    }
                }
                let n = spare(&self.inventory).min(left);
                if n > 0 && self.inventory.remove(item, n) {
                    left -= n;
                }
                self.mog_room.bags.settle(&mut self.inventory);
            }
        }
        // A piece still set up in the room.
        while left > 0 {
            let Some(at) = self
                .mog_room
                .placed
                .iter()
                .position(|p| Some(p.item) == id && p.pot.is_none())
            else {
                break;
            };
            self.mog_room.placed.remove(at);
            left -= 1;
        }
        u32::from(all - left)
    }
}

impl Authority {
    /// The account bank as the host read it (session configuration).
    pub fn set_bank(&mut self, view: View) {
        self.state.as_mut().bank = std::sync::Arc::new(view);
    }
    /// This character is new: whatever the bank remembers of another of its
    /// name is not its own.
    pub fn new_to_bank(&mut self) {
        self.state.as_mut().mog_room.bank = crate::account_bank::NEW;
    }
    /// The bank has written `op`: the command that follows applies it.
    pub(super) fn bank_command(&mut self, key: Key, count: u16, deposit: bool) -> bool {
        let state = self.state.as_mut();
        let signed = if deposit {
            i32::from(count)
        } else {
            -i32::from(count)
        };
        let Some(op) = state
            .bank
            .written
            .filter(|op| op.key == key && op.count == signed)
        else {
            return false;
        };
        if !state.bank_move(key, count, deposit) {
            return false;
        }
        state.mog_room.bank = [op.id; 3];
        std::sync::Arc::make_mut(&mut state.bank).written = None;
        true
    }
    /// Take what the bank already has off a character continued from an older
    /// save, which then knows every transfer up to `head`. How many of each
    /// were there to take.
    pub fn settle_bank(&mut self, taken: &[(Key, u32)], head: u32) -> Vec<(Key, u32)> {
        let state = self.state.as_mut();
        let out = taken
            .iter()
            .map(|(key, n)| (*key, state.bank_take(*key, *n)))
            .filter(|r| r.1 > 0)
            .collect();
        state.mog_room.bank = known_after(state.mog_room.bank, head);
        out
    }
}

/// A new character knows all there was; another never forgets a number.
fn known_after(known: Known, head: u32) -> Known {
    known.map(|k| if k == u32::MAX { head } else { k.max(head) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{account_bank::Bank, inventory::Item};

    /// In the Mog House with an open bank.
    fn home(bank: Bank) -> Authority {
        let mut host = super::super::mog_house_tests::town(230, &[]);
        let state = host.state.as_mut();
        state.mog_house.visit = Some(crate::mog_house::Visit {
            zone: 230,
            entrance: 1,
            model: 0,
            back: Vec3::ZERO,
            back_heading: 0.,
        });
        state.bank = std::sync::Arc::new(View {
            bank,
            closed: None,
            ..View::default()
        });
        host
    }

    #[test]
    fn the_bank_takes_rare_items_and_a_character_carries_one() {
        let rare = Item::MineGravel;
        assert!(rare.single_owned());
        let mut bank = Bank::default();
        bank.apply(9, Key::Item(rare), 2, 0).unwrap();
        let mut host = home(bank);
        let key = Key::Item(rare);
        assert_eq!(host.state.bank_blocker(key, 1, 2, false), None);
        assert_eq!(
            host.state.bank_blocker(key, 2, 2, false),
            Some("You can hold only one of these")
        );
        assert!(host.state.as_mut().inventory.add(rare, 1));
        assert_eq!(
            host.state.bank_blocker(key, 1, 2, false),
            Some("You can hold only one of these")
        );
        assert_eq!(host.state.bank_blocker(key, 1, 1, true), None);
        // Nothing moves until the host has written the bank.
        assert!(!host.bank_command(key, 1, true));
        assert_eq!(host.state.inventory.count(rare), 1);
        let view = std::sync::Arc::make_mut(&mut host.state.as_mut().bank);
        view.written = view.bank.apply(3, key, 1, 0);
        assert!(!host.bank_command(key, 1, false));
        assert!(host.bank_command(key, 1, true));
        assert!(!host.bank_command(key, 1, true), "written once, moved once");
        assert_eq!(host.state.inventory.count(rare), 0);
        assert_eq!(host.state.mog_room.bank, [2; 3]);
        // Away from every moogle and storage it is out of reach.
        host.state.as_mut().mog_house.visit = None;
        assert!(host.state.bank_access_blocker().is_some());
    }

    #[test]
    fn settling_finds_a_piece_where_it_lies() {
        let mut host = home(Bank::default());
        let salve = Item::TrainingSalve;
        let state = host.state.as_mut();
        let had = state.inventory.count(salve);
        assert!(state.inventory.add(salve, 3));
        state.mog_room.placed.push(crate::mog_room::Placed {
            item: 2,
            at: [0; 3],
            turn: 0,
            pot: None,
        });
        // The salve's number is that of a real piece of furniture, which
        // stays where it is.
        assert_eq!(salve as u32, 2);
        let out = host.settle_bank(&[(Key::Item(salve), 500)], 11);
        assert_eq!(out.len(), 1);
        assert_eq!(host.state.mog_room.placed.len(), 1);
        let piece = Key::Satchel(2);
        host.state.as_mut().inventory.add(salve, 1);
        let mut out = [out, host.settle_bank(&[(piece, 1)], 12)].concat();
        assert_eq!(host.state.inventory.count(salve), 1);
        assert_eq!(out.pop(), Some((piece, 1)));
        assert_eq!(out[0], (Key::Item(salve), u32::from(had) + 3));
        assert!(host.state.mog_room.placed.is_empty());
        assert_eq!(host.state.mog_room.bank, [12; 3]);
        host.settle_bank(&[], 5);
        assert_eq!(host.state.mog_room.bank, [12; 3]);
        assert_eq!(known_after(crate::account_bank::NEW, 7), [7; 3]);
    }
}
