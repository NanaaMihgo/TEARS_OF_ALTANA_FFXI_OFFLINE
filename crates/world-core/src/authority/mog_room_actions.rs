//! The Mog House room's own work (`crate::mog_room`): setting up furniture,
//! seeing to the plants (`crate::gardening`) and the delivery box. All of it
//! only while the visit is open.
use super::*;
use crate::gardening::{self, Plant, Pot, Stage};
use crate::mog_room::{self, Parcel, Placed};

impl State {
    /// The furnishings the character holds: item and count, by item.
    pub fn furniture_held(&self) -> Vec<(u16, u16)> {
        mog_room::furnishings()
            .iter()
            .map(|f| (f.item, self.fish_held(f.item)))
            .filter(|(_, n)| *n > 0)
            .collect()
    }
    /// Why the piece `item` cannot be set up there.
    pub fn furnish_blocker(&self, item: u16, at: [i16; 3], turn: u8) -> Option<&'static str> {
        if !self.mog_house.inside() {
            return Some("Furniture is set up in the Mog House");
        }
        if self.fish_held(item) == 0 {
            return Some("You do not have that");
        }
        let piece = Placed {
            item,
            at,
            turn,
            pot: None,
        };
        self.mog_room.blocker(&piece, None)
    }
    /// Why this cannot be done to flowerpot `piece`.
    pub fn garden_blocker(&self, piece: u8, care: Care) -> Option<&'static str> {
        if !self.mog_house.inside() {
            return Some("The flowerpots are in the Mog House");
        }
        let Some(placed) = self.mog_room.placed.get(usize::from(piece)) else {
            return Some("Nothing stands there");
        };
        if !mog_room::furnishing(placed.item).is_some_and(|f| f.pot()) {
            return Some("That is no flowerpot");
        }
        match (care, placed.pot) {
            (Care::Give(item), _) if self.fish_held(item) == 0 => Some("You do not have that"),
            (Care::Give(item), None) => {
                (Plant::of_seed(item).is_none()).then_some("The flowerpot needs seeds")
            }
            (Care::Give(item), Some(pot)) => {
                if gardening::crystal_element(item).is_none() {
                    Some("Something grows there already")
                } else {
                    (!pot.takes_crystal()).then_some("The plant does not need a crystal now")
                }
            }
            (_, None) => Some("The flowerpot is empty"),
            (Care::Harvest, Some(pot)) => {
                (pot.stage != Stage::Ripe).then_some("The plant is not ripe")
            }
            (Care::Examine | Care::Clear, Some(_)) => None,
        }
    }
    /// Why `count` of `item` (0: gil) cannot be sent to person `to`.
    pub fn parcel_blocker(&self, to: u8, item: u16, count: u32) -> Option<&'static str> {
        if !self.with_moogle() {
            return Some("The delivery box is in the Mog House");
        }
        if self.post.people.get(usize::from(to)).is_none() {
            return Some("There is nobody to send it to");
        }
        if self.mog_room.sent.len() >= mog_room::MAX_SENT {
            return Some("The delivery box is full");
        }
        if count == 0 {
            return Some("Nothing to send");
        }
        if item == 0 {
            return (self.wallet.gil() < count).then_some("Not enough gil");
        }
        if u32::from(self.fish_held(item)) < count {
            return Some("You do not have that");
        }
        mog_room::undeliverable(item)
    }
    fn give_parcel(&mut self, parcel: Parcel) -> bool {
        match parcel.item {
            0 => self.wallet.credit(parcel.count),
            item => u16::try_from(parcel.count).is_ok_and(|n| self.fish_give(item, n)),
        }
    }
}

/// One of the room's intents; `false`: refused, nothing changed.
pub(super) fn command(state: &mut State, intent: MogHouseCommand) -> bool {
    // A Nomad Moogle keeps the delivery box, not the room.
    let parcel = matches!(
        intent,
        MogHouseCommand::SendParcel { .. }
            | MogHouseCommand::TakeParcel { .. }
            | MogHouseCommand::RecallParcel { .. }
    );
    if !(state.mog_house.inside() || parcel && state.with_moogle()) {
        return false;
    }
    let now = state.clock.ticks();
    match intent {
        MogHouseCommand::Furnish { item, at, turn } => {
            if state.furnish_blocker(item, at, turn).is_some() || !state.fish_take(item, 1) {
                return false;
            }
            state.mog_room.placed.push(Placed {
                item,
                at,
                turn,
                pot: None,
            });
            true
        }
        MogHouseCommand::Rearrange { piece, at, turn } => {
            let at_index = usize::from(piece);
            let Some(old) = state.mog_room.placed.get(at_index).copied() else {
                return false;
            };
            let next = Placed { at, turn, ..old };
            if state.mog_room.blocker(&next, Some(at_index)).is_some() {
                return false;
            }
            state.mog_room.placed[at_index] = next;
            true
        }
        MogHouseCommand::PutAway(piece) => {
            let Some(old) = state.mog_room.placed.get(usize::from(piece)).copied() else {
                return false;
            };
            // A planted pot is cleared or harvested first.
            if old.pot.is_some() || !state.fish_give(old.item, 1) {
                return false;
            }
            state.mog_room.placed.remove(usize::from(piece));
            true
        }
        MogHouseCommand::Garden { piece, care } => {
            if state.garden_blocker(piece, care).is_some() {
                return false;
            }
            let pot = state.mog_room.placed[usize::from(piece)].pot;
            let next = match (care, pot) {
                (Care::Give(seed), None) => {
                    let Some(plant) = Plant::of_seed(seed).filter(|_| state.fish_take(seed, 1))
                    else {
                        return false;
                    };
                    Some(Pot::sow(plant, roll(now, piece), now))
                }
                (Care::Give(crystal), Some(mut pot)) => {
                    if !state.fish_take(crystal, 1) {
                        return false;
                    }
                    pot.feed(crystal, now);
                    Some(pot)
                }
                (Care::Examine, Some(mut pot)) => {
                    pot.examine();
                    Some(pot)
                }
                (Care::Harvest, Some(pot)) => {
                    let Some((item, count)) = pot.harvest() else {
                        return false;
                    };
                    if !state.fish_give(item, count) {
                        return false;
                    }
                    None
                }
                (Care::Clear, _) => None,
                (_, None) => return false,
            };
            state.mog_room.placed[usize::from(piece)].pot = next;
            true
        }
        MogHouseCommand::SendParcel { to, item, count } => {
            if state.parcel_blocker(to, item, count).is_some() {
                return false;
            }
            let Some(id) = state.mog_room.last.checked_add(1) else {
                return false;
            };
            let paid = match item {
                0 => state.wallet.debit(count),
                item => u16::try_from(count).is_ok_and(|n| state.fish_take(item, n)),
            };
            if !paid {
                return false;
            }
            let to = state.post.people[usize::from(to)].profile;
            state.mog_room.last = id;
            state.mog_room.sent.push(Parcel {
                id,
                to,
                item,
                count,
            });
            true
        }
        MogHouseCommand::TakeParcel { from, id } => {
            let post = state.post.clone();
            let Some(person) = post.people.get(usize::from(from)) else {
                return false;
            };
            let found = state
                .mog_room
                .waiting(&post)
                .find(|(who, p)| who.profile == person.profile && p.id == id)
                .map(|(_, p)| p);
            let Some(parcel) = found.filter(|_| state.mog_room.can_take_more()) else {
                return false;
            };
            if !state.give_parcel(parcel) {
                return false;
            }
            state.mog_room.taken.push((person.profile, id));
            true
        }
        MogHouseCommand::RecallParcel(id) => {
            let Some(at) = state.mog_room.sent.iter().position(|s| s.id == id) else {
                return false;
            };
            if !state.give_parcel(state.mog_room.sent[at]) {
                return false;
            }
            state.mog_room.sent.remove(at);
            true
        }
        MogHouseCommand::Enter(_)
        | MogHouseCommand::Leave
        | MogHouseCommand::Moogle
        | MogHouseCommand::Safe { .. }
        | MogHouseCommand::Bag { .. }
        | MogHouseCommand::Wear { .. }
        | MogHouseCommand::Bank { .. } => false,
    }
}

/// The dice of a planting: any number, another for every tick and pot.
fn roll(now: u64, piece: u8) -> u64 {
    let mut z = now.wrapping_mul(256).wrapping_add(u64::from(piece));
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

impl Authority {
    /// The other characters' parcels, as the host read them from their
    /// saves (session configuration, never saved). What both saves agree is
    /// over is forgotten.
    pub fn set_post(&mut self, post: crate::mog_room::Post) {
        let state = self.state.as_mut();
        state.mog_room.settle(&post);
        state.post = std::sync::Arc::new(post);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mog_room::{Person, Post};

    const POT: u16 = 216;
    const GRAIN: u16 = 575;

    fn room() -> State {
        let area = super::super::mog_house_tests::town(230, &[]);
        let mut state = area.state().clone();
        state.wallet = state.wallet.prepare();
        state.mog_house.visit = Some(crate::mog_house::Visit {
            zone: 230,
            entrance: 1,
            model: 0x121,
            back: Vec3::ZERO,
            back_heading: 0.,
        });
        state
    }

    fn does(state: &mut State, intent: MogHouseCommand) -> bool {
        command(state, intent)
    }

    #[test]
    fn furniture_is_set_up_moved_and_taken_back() {
        let mut s = room();
        let put = MogHouseCommand::Furnish {
            item: POT,
            at: [100, 0, 100],
            turn: 1,
        };
        assert!(!does(&mut s, put));
        assert!(s.fish_give(POT, 2));
        assert_eq!(s.furniture_held(), vec![(POT, 2)]);
        assert!(does(&mut s, put));
        // Not in the same place.
        assert!(!does(&mut s, put));
        assert_eq!((s.fish_held(POT), s.mog_room.placed.len()), (1, 1));
        assert!(does(
            &mut s,
            MogHouseCommand::Rearrange {
                piece: 0,
                at: [300, 0, 0],
                turn: 0
            }
        ));
        assert_eq!(s.mog_room.placed[0].at, [300, 0, 0]);
        assert!(!does(&mut s, MogHouseCommand::PutAway(1)));
        assert!(does(&mut s, MogHouseCommand::PutAway(0)));
        assert_eq!(s.fish_held(POT), 2);
        s.mog_house.visit = None;
        assert!(!does(&mut s, put));
    }

    #[test]
    fn a_plant_is_sown_fed_and_harvested() {
        let mut s = room();
        assert!(s.fish_give(POT, 1) && s.fish_give(GRAIN, 1) && s.fish_give(4096, 1));
        assert!(does(
            &mut s,
            MogHouseCommand::Furnish {
                item: POT,
                at: [0; 3],
                turn: 0
            }
        ));
        let care = |care| MogHouseCommand::Garden { piece: 0, care };
        assert!(!does(&mut s, care(Care::Examine)));
        assert!(!does(&mut s, care(Care::Give(4096))));
        assert!(does(&mut s, care(Care::Give(GRAIN))));
        assert_eq!(s.fish_held(GRAIN), 0);
        assert!(!does(&mut s, MogHouseCommand::PutAway(0)));
        let day = gardening::DAY_TICKS;
        let now = s.clock.ticks();
        s.mog_room.grow(now + 9 * day);
        assert!(!does(&mut s, care(Care::Harvest)));
        assert!(does(&mut s, care(Care::Give(4096))));
        assert_eq!(s.fish_held(4096), 0);
        s.mog_room.grow(now + 100 * day);
        let (item, count) = s.mog_room.placed[0].pot.unwrap().harvest().unwrap();
        let before = s.fish_held(item);
        assert!(does(&mut s, care(Care::Harvest)));
        assert_eq!(s.fish_held(item), before + count);
        assert!(s.mog_room.placed[0].pot.is_none());
        assert!(does(&mut s, MogHouseCommand::PutAway(0)));
    }

    #[test]
    fn a_parcel_goes_from_one_character_to_the_other() {
        let person = |profile, parcels: Vec<Parcel>, taken| Person {
            profile,
            name: "Other".into(),
            parcels,
            taken,
        };
        let mut a = room();
        a.post = std::sync::Arc::new(Post {
            people: vec![person(2, vec![], vec![])],
        });
        assert!(a.wallet.credit(1000) && a.fish_give(GRAIN, 12));
        let send = |to, item, count| MogHouseCommand::SendParcel { to, item, count };
        assert!(!does(&mut a, send(1, 0, 10)));
        assert!(!does(&mut a, send(0, 0, 1001)));
        assert!(!does(&mut a, send(0, GRAIN, 13)));
        assert!(does(&mut a, send(0, 0, 400)));
        assert!(does(&mut a, send(0, GRAIN, 12)));
        assert_eq!((a.wallet.gil(), a.fish_held(GRAIN)), (600, 0));
        // Taken back, it is here again.
        assert!(does(&mut a, MogHouseCommand::RecallParcel(1)));
        assert_eq!(a.wallet.gil(), 1000);
        // The other character finds the rest, once.
        let mut b = room();
        b.post = std::sync::Arc::new(Post {
            people: vec![person(1, a.mog_room.sent.clone(), vec![])],
        });
        let take = MogHouseCommand::TakeParcel { from: 0, id: 2 };
        let before = b.fish_held(GRAIN);
        assert!(does(&mut b, take));
        assert!(!does(&mut b, take));
        assert_eq!(b.fish_held(GRAIN), before + 12);
        // Eight at a time.
        for _ in 0..7 {
            assert!(does(&mut a, send(0, 0, 1)));
        }
        assert_eq!(a.parcel_blocker(0, 0, 1), Some("The delivery box is full"));
    }
}
