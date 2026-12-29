//! What a character keeps in the Mog House room itself: the furniture set
//! up there (`content/lsb/furnishings.tsv`), the plants in its flowerpots
//! ([`crate::gardening`]) and the delivery box.
//!
//! Furniture stands on the floor, on a surface (a table) or against a wall,
//! as LandSandBoat's table says, turned by quarters. ENGINE: a piece may
//! stand anywhere on the floor instead of on the original's squares, and the
//! Moghancements and the extra storage of furniture are not given.
//!
//! ENGINE: the delivery box sends to the other characters of the same save
//! folder. A parcel stays in its *sender's* record until the receiver's own
//! save says it was taken, so no character's save is ever written for
//! another, and a parcel whose sender quit without saving never was sent.
use crate::gardening::{Pot, POT_SIZE};
use std::sync::LazyLock;

pub const SOURCE: &str = include_str!("../content/lsb/furnishings.tsv");
/// ENGINE: pieces set up at once.
pub const MAX_PLACED: usize = 40;
/// Parcels one character has under way (the original box's eight places).
pub const MAX_SENT: usize = 8;
const MAX_TAKEN: usize = 512;
/// ENGINE: the farthest a piece stands from the room's origin, cm.
const REACH: i16 = 2000;
/// ENGINE: the side of one square of the table's footprints, cm.
const SQUARE: i32 = 50;

/// Where a furnishing goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Floor,
    /// On the floor, and things stand on it.
    Surface,
    /// On the floor or on a surface.
    Table,
    Wall,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Furnishing {
    pub item: u16,
    pub element: u8,
    pub aura: u16,
    pub place: Place,
    /// The footprint in squares, across and deep.
    pub size: (u8, u8),
    /// cm.
    pub height: u16,
}
impl Furnishing {
    /// A flowerpot to plant in.
    pub fn pot(&self) -> bool {
        (216..=221).contains(&self.item)
    }
}

pub fn furnishings() -> &'static [Furnishing] {
    static ROWS: LazyLock<Vec<Furnishing>> = LazyLock::new(|| parse(SOURCE).expect("furnishings"));
    &ROWS
}

pub fn furnishing(item: u16) -> Option<&'static Furnishing> {
    let rows = furnishings();
    rows.binary_search_by_key(&item, |f| f.item)
        .ok()
        .map(|at| &rows[at])
}

fn parse(text: &str) -> Result<Vec<Furnishing>, String> {
    let mut out: Vec<Furnishing> = Vec::new();
    for line in text.lines().filter(|l| !l.starts_with('#')) {
        let bad = || format!("Bad furnishing row: {line}");
        let f: Vec<&str> = line.split('\t').collect();
        let [item, _storage, element, aura, place, x, z, height] = f[..] else {
            return Err(bad());
        };
        let n = |s: &str| s.parse::<u16>().map_err(|_| bad());
        let small = |s: &str| s.parse::<u8>().map_err(|_| bad());
        let row = Furnishing {
            item: n(item)?,
            element: small(element)?,
            aura: n(aura)?,
            place: match place {
                "floor" => Place::Floor,
                "surface" => Place::Surface,
                "table" => Place::Table,
                "wall" => Place::Wall,
                _ => return Err(bad()),
            },
            size: (small(x)?, small(z)?),
            height: n(height)?,
        };
        if row.element > 8 || out.last().is_some_and(|l| l.item >= row.item) {
            return Err(bad());
        }
        out.push(row);
    }
    Ok(out)
}

/// A piece set up in the room.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placed {
    pub item: u16,
    /// Where it stands in the room, cm.
    pub at: [i16; 3],
    /// Quarter turns.
    pub turn: u8,
    pub pot: Option<Pot>,
}
impl Placed {
    pub fn position(&self) -> glam::Vec3 {
        glam::Vec3::from_array(self.at.map(|v| f32::from(v) / 100.))
    }
    pub fn yaw(&self) -> f32 {
        // The models' fronts look along -z.
        f32::from((self.turn + 2) % 4) * std::f32::consts::FRAC_PI_2
    }
    /// Half its footprint along x and z, cm.
    fn half(&self) -> [i32; 2] {
        let (x, z) = furnishing(self.item).map_or((1, 1), |f| f.size);
        let (x, z) = if self.turn.is_multiple_of(2) {
            (x, z)
        } else {
            (z, x)
        };
        [i32::from(x) * SQUARE / 2, i32::from(z) * SQUARE / 2]
    }
    fn place(&self) -> Option<Place> {
        furnishing(self.item).map(|f| f.place)
    }
    /// Whether (x, z) in cm lies over the piece grown by `more`.
    fn covers(&self, x: i32, z: i32, more: i32) -> bool {
        let [hx, hz] = self.half();
        (x - i32::from(self.at[0])).abs() < hx + more
            && (z - i32::from(self.at[2])).abs() < hz + more
    }
    fn overlaps(&self, other: &Self) -> bool {
        let [hx, hz] = other.half();
        let [mx, mz] = self.half();
        (i32::from(self.at[0]) - i32::from(other.at[0])).abs() < hx + mx
            && (i32::from(self.at[2]) - i32::from(other.at[2])).abs() < hz + mz
    }
}

/// Something under way to another character.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Parcel {
    /// The sender's own number for it, never used again.
    pub id: u32,
    pub to: u64,
    /// 0: gil.
    pub item: u16,
    pub count: u32,
}

/// The saved room.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Record {
    pub placed: Vec<Placed>,
    pub sent: Vec<Parcel>,
    /// The parcels taken from others: sender and number.
    pub taken: Vec<(u64, u32)>,
    /// The last parcel number used.
    pub last: u32,
    /// The Mog Satchel, Sack, Case and Wardrobes, carried everywhere.
    pub bags: crate::mog_bags::Record,
    /// The last transfer of the account bank this character knows
    /// (`crate::account_bank`). Kept in a file of its own beside the save
    /// (`world_host::account_bank`), not in [`Self::encode`].
    pub bank: crate::account_bank::Known,
}

/// Another character of the save folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Person {
    pub profile: u64,
    pub name: String,
    /// Their parcels for this character.
    pub parcels: Vec<Parcel>,
    /// The numbers of this character's parcels they have taken.
    pub taken: Vec<u32>,
}

/// The other characters, read from their own saves at the start of a
/// session; never saved.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Post {
    pub people: Vec<Person>,
}

impl Record {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
    /// Why `piece` cannot stand where it says; `but`: the piece moved.
    pub fn blocker(&self, piece: &Placed, but: Option<usize>) -> Option<&'static str> {
        let Some(place) = piece.place() else {
            return Some("That is not furniture");
        };
        if but.is_none() && self.placed.len() >= MAX_PLACED {
            return Some("The room is full");
        }
        if piece.turn > 3 || piece.at.iter().any(|v| v.abs() > REACH) {
            return Some("It cannot stand there");
        }
        let others = || {
            self.placed
                .iter()
                .enumerate()
                .filter(|(i, _)| Some(*i) != but)
                .map(|(_, p)| p)
        };
        let clash = match place {
            Place::Floor | Place::Surface => others().any(|p| {
                matches!(p.place(), Some(Place::Floor | Place::Surface)) && p.overlaps(piece)
            }),
            // Beside or on top of the big pieces, not in another small one
            // at the same height.
            Place::Table => others().any(|p| match p.place() {
                Some(Place::Floor) => p.overlaps(piece),
                Some(Place::Table) => p.overlaps(piece) && (p.at[1] - piece.at[1]).abs() < 10,
                _ => false,
            }),
            Place::Wall => others().any(|p| {
                p.place() == Some(Place::Wall) && p.at == piece.at && p.turn == piece.turn
            }),
        };
        clash.then_some("Something already stands there")
    }
    /// The top of the surface under (x, z) in cm, above the floor.
    pub fn surface(&self, x: i16, z: i16) -> Option<i16> {
        self.placed
            .iter()
            .filter(|p| p.place() == Some(Place::Surface))
            .find(|p| p.covers(x.into(), z.into(), 0))
            .and_then(|p| Some(p.at[1] + furnishing(p.item)?.height as i16))
    }
    /// Whether furniture stands in the way of a body at `feet`.
    pub fn in_the_way(&self, feet: glam::Vec3) -> bool {
        let (x, z) = ((feet.x * 100.) as i32, (feet.z * 100.) as i32);
        self.placed
            .iter()
            .any(|p| matches!(p.place(), Some(Place::Floor | Place::Surface)) && p.covers(x, z, 15))
    }
    /// Let the plants grow until world tick `now`.
    pub fn grow(&mut self, now: u64) {
        for pot in self.placed.iter_mut().filter_map(|p| p.pot.as_mut()) {
            pot.grow(now);
        }
    }
    /// The parcels waiting for this character: person and parcel.
    pub fn waiting<'a>(&'a self, post: &'a Post) -> impl Iterator<Item = (&'a Person, Parcel)> {
        post.people.iter().flat_map(move |who| {
            who.parcels
                .iter()
                .filter(move |p| !self.taken.contains(&(who.profile, p.id)))
                .map(move |p| (who, *p))
        })
    }
    /// Forget what both sides' saves say is over.
    pub fn settle(&mut self, post: &Post) {
        let person = |id: u64| post.people.iter().find(|p| p.profile == id);
        self.sent
            .retain(|s| person(s.to).is_none_or(|p| !p.taken.contains(&s.id)));
        self.taken.retain(|(from, id)| {
            person(*from).is_none_or(|p| p.parcels.iter().any(|q| q.id == *id))
        });
    }
    pub fn encode(&self) -> Vec<u8> {
        let mut b = Vec::new();
        b.extend_from_slice(&self.last.to_le_bytes());
        b.push(self.placed.len() as u8);
        for p in &self.placed {
            b.extend_from_slice(&p.item.to_le_bytes());
            for v in p.at {
                b.extend_from_slice(&v.to_le_bytes());
            }
            b.push(p.turn);
            b.push(u8::from(p.pot.is_some()));
            if let Some(pot) = &p.pot {
                b.extend_from_slice(&pot.encode());
            }
        }
        b.push(self.sent.len() as u8);
        for s in &self.sent {
            b.extend_from_slice(&s.id.to_le_bytes());
            b.extend_from_slice(&s.to.to_le_bytes());
            b.extend_from_slice(&s.item.to_le_bytes());
            b.extend_from_slice(&s.count.to_le_bytes());
        }
        b.extend_from_slice(&(self.taken.len() as u16).to_le_bytes());
        for (from, id) in &self.taken {
            b.extend_from_slice(&from.to_le_bytes());
            b.extend_from_slice(&id.to_le_bytes());
        }
        // Nothing when they are empty, as before there were any.
        self.bags.encode(&mut b);
        b
    }
    /// Read a record, the whole of `b`, and how long it was.
    pub fn decode(b: &[u8]) -> Result<(Self, usize), String> {
        let mut r = Reader { b, at: 0 };
        let mut out = Self {
            last: u32::from_le_bytes(r.take()?),
            ..Self::default()
        };
        for _ in 0..r.byte()? {
            out.placed.push(Placed {
                item: u16::from_le_bytes(r.take()?),
                at: [
                    i16::from_le_bytes(r.take()?),
                    i16::from_le_bytes(r.take()?),
                    i16::from_le_bytes(r.take()?),
                ],
                turn: r.byte()?,
                pot: match r.byte()? {
                    0 => None,
                    1 => Some(Pot::decode(&r.take::<POT_SIZE>()?)?),
                    _ => return Err("Invalid Mog House room.".into()),
                },
            });
        }
        for _ in 0..r.byte()? {
            out.sent.push(Parcel {
                id: u32::from_le_bytes(r.take()?),
                to: u64::from_le_bytes(r.take()?),
                item: u16::from_le_bytes(r.take()?),
                count: u32::from_le_bytes(r.take()?),
            });
        }
        for _ in 0..u16::from_le_bytes(r.take()?) {
            out.taken
                .push((u64::from_le_bytes(r.take()?), u32::from_le_bytes(r.take()?)));
        }
        if r.at < b.len() {
            let (bags, size) = crate::mog_bags::Record::decode(&b[r.at..])?;
            out.bags = bags;
            r.at += size;
        }
        out.validate()?;
        Ok((out, r.at))
    }
    pub fn validate(&self) -> Result<(), String> {
        let piece = |p: &Placed| {
            furnishing(p.item).is_some_and(|f| f.pot() || p.pot.is_none())
                && p.turn < 4
                && p.at.iter().all(|v| v.unsigned_abs() <= REACH as u16)
        };
        let parcel = |(i, s): (usize, &Parcel)| {
            s.id != 0
                && s.id <= self.last
                && s.count != 0
                && self.sent[..i].iter().all(|o| o.id != s.id)
        };
        if self.placed.len() > MAX_PLACED
            || self.sent.len() > MAX_SENT
            || self.taken.len() > MAX_TAKEN
            || !self.placed.iter().all(piece)
            || !self.sent.iter().enumerate().all(parcel)
        {
            return Err("Invalid Mog House room.".into());
        }
        self.bags.validate()
    }
    pub fn can_take_more(&self) -> bool {
        self.taken.len() < MAX_TAKEN
    }
}

struct Reader<'a> {
    b: &'a [u8],
    at: usize,
}
impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N], String> {
        let part = self
            .b
            .get(self.at..self.at + N)
            .ok_or("Mog House room extent")?;
        self.at += N;
        Ok(part.try_into().unwrap())
    }
    fn byte(&mut self) -> Result<u8, String> {
        Ok(self.take::<1>()?[0])
    }
}

/// Why `item` cannot be sent: LandSandBoat's own flags (an item that may go
/// between one player's characters may go here).
pub fn undeliverable(item: u16) -> Option<&'static str> {
    const NO_DELIVERY: u32 = 0x2000;
    const EX: u32 = 0x4000;
    const SAME_ACCOUNT: u32 = 0x0010;
    let known = crate::inventory::Item::decode(u32::from(item)).ok();
    let flags = crate::crafting::item(item).map_or(0, |i| i.flags);
    let kept = flags & SAME_ACCOUNT == 0 && flags & (NO_DELIVERY | EX) != 0
        || flags == 0
            && known
                .and_then(crate::lsb_shops::value)
                .is_some_and(|v| v.ex())
        || known.is_some_and(|i| crate::limit_break::ITEMS.contains(&i));
    kept.then_some("That cannot be sent")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gardening::Plant;

    fn piece(item: u16, x: i16, z: i16) -> Placed {
        Placed {
            item,
            at: [x, 0, z],
            turn: 0,
            pot: None,
        }
    }

    #[test]
    fn every_furnishing_has_a_place() {
        assert_eq!(furnishings().len(), 495);
        let pots = furnishings().iter().filter(|f| f.pot()).count();
        assert_eq!(pots, 6);
        assert!(parse("1\t1\t9\t2\tfloor\t5\t5\t160").is_err());
        assert!(parse("1\t1\t8\t2\troof\t5\t5\t160").is_err());
    }

    #[test]
    fn furniture_does_not_stand_in_furniture() {
        // A bed of 4 by 6 squares.
        let mut room = Record::default();
        assert_eq!(room.blocker(&piece(2, 0, 0), None), None);
        room.placed.push(piece(2, 0, 0));
        assert!(room.blocker(&piece(2, 150, 0), None).is_some());
        assert_eq!(room.blocker(&piece(2, 200, 0), None), None);
        // Turned it is wider.
        let turned = Placed {
            turn: 1,
            ..piece(2, 200, 0)
        };
        assert!(room.blocker(&turned, None).is_some());
        // Moving it a little is not in its own way.
        assert_eq!(room.blocker(&piece(2, 20, 0), Some(0)), None);
        assert!(room.blocker(&piece(4096, 500, 0), None).is_some());
        assert!(room.blocker(&piece(2, 5000, 0), None).is_some());
        assert!(room.in_the_way(glam::Vec3::new(0.5, 0., 0.)));
        assert!(!room.in_the_way(glam::Vec3::new(2., 0., 0.)));
    }

    #[test]
    fn a_small_piece_stands_on_a_table() {
        let of = |place| furnishings().iter().find(|f| f.place == place).unwrap();
        let (table, small) = (of(Place::Surface), of(Place::Table));
        let mut room = Record::default();
        assert_eq!(room.surface(0, 0), None);
        room.placed.push(piece(table.item, 0, 0));
        let top = room.surface(0, 0).unwrap();
        assert_eq!(top, table.height as i16);
        let mut on = piece(small.item, 0, 0);
        on.at[1] = top;
        assert_eq!(room.blocker(&on, None), None);
        room.placed.push(on);
        assert!(room.blocker(&on, None).is_some());
    }

    #[test]
    fn a_room_round_trips() {
        let mut room = Record {
            last: 7,
            ..Record::default()
        };
        room.placed.push(piece(2, -120, 300));
        room.placed.push(Placed {
            pot: Some(Pot::sow(Plant::Herb, 3, 99)),
            ..piece(216, 400, 0)
        });
        room.sent.push(Parcel {
            id: 7,
            to: 42,
            item: 0,
            count: 5000,
        });
        room.taken.push((42, 3));
        let mut b = room.encode();
        let long = b.len();
        assert_eq!(Record::decode(&b).unwrap(), (room.clone(), long));
        assert!(Record::decode(&b[..long - 1]).is_err());
        b.push(9);
        assert!(Record::decode(&b).is_err());
        // The carried bags follow the room.
        let mut bag = crate::inventory::Bag::default();
        let salve = crate::inventory::Item::TrainingSalve;
        assert!(room.bags.transfer(1, &mut bag, salve, 3, 3, true));
        let b = room.encode();
        assert_eq!(Record::decode(&b).unwrap(), (room.clone(), b.len()));
        room.bags = Default::default();
        // Only a flowerpot holds a plant.
        room.placed[0].pot = room.placed[1].pot;
        assert!(Record::decode(&room.encode()).is_err());
    }

    #[test]
    fn a_parcel_is_over_when_both_saves_say_so() {
        let parcel = Parcel {
            id: 1,
            to: 2,
            item: 0,
            count: 10,
        };
        let person = |profile, parcels: &[Parcel], taken: &[u32]| Post {
            people: vec![Person {
                profile,
                name: "Other".into(),
                parcels: parcels.to_vec(),
                taken: taken.to_vec(),
            }],
        };
        let mut sender = Record {
            sent: vec![parcel],
            last: 1,
            ..Record::default()
        };
        let mut receiver = Record::default();
        assert_eq!(receiver.waiting(&person(1, &[parcel], &[])).count(), 1);
        receiver.taken.push((1, 1));
        assert_eq!(receiver.waiting(&person(1, &[parcel], &[])).count(), 0);
        // The sender does not know yet: both keep it.
        receiver.settle(&person(1, &[parcel], &[]));
        assert_eq!(receiver.taken.len(), 1);
        sender.settle(&person(2, &[], &[]));
        assert_eq!(sender.sent.len(), 1);
        // The receiver saved: the sender forgets it, then the receiver.
        sender.settle(&person(2, &[], &[1]));
        assert!(sender.sent.is_empty());
        receiver.settle(&person(1, &[], &[]));
        assert!(receiver.taken.is_empty());
        // A character that is gone changes nothing.
        receiver.taken.push((9, 1));
        receiver.settle(&person(1, &[], &[]));
        assert_eq!(receiver.taken.len(), 1);
    }
}
