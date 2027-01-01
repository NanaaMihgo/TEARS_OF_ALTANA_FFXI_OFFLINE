//! The account bank: one store of items for every character of a saves
//! folder.
//!
//! ENGINE-AUTHORED: the original has none. It has 500 places and takes
//! anything, Rare and Ex pieces too (a place holds one stack of its item, so
//! one copy of a Rare). A character still carries only one of a Rare item.
//!
//! The bank lives in a file of its own, apart from the characters' saves
//! (`world_host::account_bank`), and a character can be continued from an
//! older save. So the bank also keeps what every character put in and took
//! out, numbered, and a character's save says up to which number it knows
//! ([`crate::mog_room::Record::bank`]). Writing the bank's file is what makes
//! a transfer happen. When a character is loaded, what its save does not know
//! yet is settled ([`Bank::unknown_to`]): **the bank is right**. What went into
//! the bank leaves the character; what came out of it and is not on the
//! character goes back. Nothing is lost and nothing is there twice, whatever
//! was written last. (What an older save's character no longer holds, because
//! it was got after that save, cannot be taken from it.)
use crate::inventory::{stack_limit, Item};

/// Places for stacks.
pub const SLOTS: usize = 500;
/// The most of one item a transfer moves.
pub const MOST: u16 = 99;
/// Transfers kept; a save older than the oldest settles with those left.
const OPS: usize = 20_000;
/// An item that only the crafting satchel holds has this in its key
/// ([`Key::code`]).
const SATCHEL: u32 = 1 << 16;

/// What a place holds: an item of the inventory or of the crafting satchel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Item(Item),
    Satchel(u16),
}
impl Key {
    pub fn code(self) -> u32 {
        match self {
            Self::Item(item) => item as u32,
            Self::Satchel(id) => SATCHEL | u32::from(id),
        }
    }
    pub fn decode(code: u32) -> Result<Self, String> {
        if code & SATCHEL == 0 {
            return Item::recorded(code).map(Self::Item);
        }
        u16::try_from(code & !SATCHEL)
            .ok()
            .filter(|id| crate::crafting::satchel_item(*id))
            .map(Self::Satchel)
            .ok_or_else(|| "Unknown satchel item".into())
    }
    /// Which of a character's [`Known`] numbers counts for it: the inventory's
    /// items and the two parts of the crafting satchel are saved in files of
    /// their own, and a crash can leave one newer than the others.
    pub fn part(self) -> usize {
        match self {
            Self::Item(_) => 0,
            Self::Satchel(id) if crate::crafting::legacy_satchel_item(id) => 1,
            Self::Satchel(_) => 2,
        }
    }
    /// How many of it one place holds.
    fn place(self) -> u32 {
        match self {
            Self::Item(item) if !crate::inventory::shares_place(item) => 1,
            Self::Item(item) => stack_limit(item).into(),
            Self::Satchel(_) => 99,
        }
    }
}

/// The last transfer a character knows, per [`Key::part`].
pub type Known = [u32; 3];
/// A new character's: it has nothing to settle, whatever the bank remembers of
/// another of its name.
pub const NEW: Known = [u32::MAX; 3];

/// One transfer: `count` into the bank, or out of it (negative).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Op {
    pub id: u32,
    /// Which character (`fingerprint` of its name).
    pub profile: u64,
    pub key: Key,
    pub count: i32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bank {
    rows: Vec<(Key, u32)>,
    ops: Vec<Op>,
    last: u32,
}
impl Bank {
    /// What it holds, in the order it came.
    pub fn rows(&self) -> &[(Key, u32)] {
        &self.rows
    }
    pub fn count(&self, key: Key) -> u32 {
        self.rows.iter().find(|r| r.0 == key).map_or(0, |r| r.1)
    }
    /// The number of the last transfer.
    pub fn last(&self) -> u32 {
        self.last
    }
    pub fn used(&self) -> usize {
        self.rows
            .iter()
            .map(|(k, n)| n.div_ceil(k.place()) as usize)
            .sum()
    }
    /// Whether `count` more of `key` find a place.
    pub fn fits(&self, key: Key, count: u16) -> bool {
        let held = self.count(key);
        let more = (held + u32::from(count)).div_ceil(key.place()) - held.div_ceil(key.place());
        more == 0 || self.used() + more as usize <= SLOTS
    }
    /// Move `count` in, or out (negative). `known`: the last transfer the
    /// character's save knows, which the new number exceeds even where this
    /// file is an older copy. `None`, and nothing changed, where the bank does
    /// not hold as many. The places are the caller's to check ([`Self::fits`]):
    /// what comes back to the bank always finds one.
    pub fn apply(&mut self, profile: u64, key: Key, count: i32, known: u32) -> Option<Op> {
        let left = i64::from(self.count(key)) + i64::from(count);
        let left = u32::try_from(left).ok().filter(|_| count != 0)?;
        let id = self.last.max(known).checked_add(1)?;
        match self.rows.iter_mut().find(|r| r.0 == key) {
            Some(row) => row.1 = left,
            None => self.rows.push((key, left)),
        }
        self.rows.retain(|r| r.1 > 0);
        self.last = id;
        let op = Op {
            id,
            profile,
            key,
            count,
        };
        self.ops.push(op);
        let over = self.ops.len().saturating_sub(OPS);
        self.ops.drain(..over);
        Some(op)
    }
    /// The number of `profile`'s last transfer.
    pub fn head(&self, profile: u64) -> u32 {
        self.ops
            .iter()
            .rev()
            .find(|o| o.profile == profile)
            .map_or(0, |o| o.id)
    }
    /// What `profile` moved after `known`, in sum per item: into the bank, or
    /// out of it (negative).
    pub fn unknown_to(&self, profile: u64, known: Known) -> Vec<(Key, i32)> {
        let mut out: Vec<(Key, i32)> = Vec::new();
        for o in &self.ops {
            if o.profile != profile || o.id <= known[o.key.part()] {
                continue;
            }
            match out.iter_mut().find(|r| r.0 == o.key) {
                Some(r) => r.1 += o.count,
                None => out.push((o.key, o.count)),
            }
        }
        out.retain(|r| r.1 != 0);
        out
    }
    pub fn encode(&self) -> Vec<u8> {
        let mut b = Vec::with_capacity(12 + self.rows.len() * 8 + self.ops.len() * 20);
        b.extend_from_slice(&self.last.to_le_bytes());
        b.extend_from_slice(&(self.rows.len() as u32).to_le_bytes());
        for (k, n) in &self.rows {
            b.extend_from_slice(&k.code().to_le_bytes());
            b.extend_from_slice(&n.to_le_bytes());
        }
        b.extend_from_slice(&(self.ops.len() as u32).to_le_bytes());
        for o in &self.ops {
            b.extend_from_slice(&o.id.to_le_bytes());
            b.extend_from_slice(&o.profile.to_le_bytes());
            b.extend_from_slice(&o.key.code().to_le_bytes());
            b.extend_from_slice(&o.count.to_le_bytes());
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let mut at = 0;
        let mut take = |n: usize| {
            let part = b.get(at..at + n).ok_or("Account bank extent")?;
            at += n;
            Ok::<_, String>(part)
        };
        let int = |b: &[u8]| u32::from_le_bytes(b.try_into().unwrap());
        let mut out = Self {
            last: int(take(4)?),
            ..Self::default()
        };
        for _ in 0..int(take(4)?) {
            let code = int(take(4)?);
            let (key, former) = crate::inventory::noting_former(|| Key::decode(code));
            let (key, count) = (key?, int(take(4)?));
            match out.rows.iter_mut().find(|r| r.0 == key) {
                _ if count == 0 => return Err("Invalid account bank row".into()),
                // A piece under its former number and under its own.
                Some(row) if former => row.1 = row.1.saturating_add(count),
                Some(_) => return Err("Invalid account bank row".into()),
                None => out.rows.push((key, count)),
            }
        }
        for _ in 0..int(take(4)?) {
            let id = int(take(4)?);
            let profile = u64::from_le_bytes(take(8)?.try_into().unwrap());
            let key = Key::decode(int(take(4)?))?;
            let count = int(take(4)?) as i32;
            if id > out.last || out.ops.last().is_some_and(|o| o.id >= id) {
                return Err("Invalid account bank order".into());
            }
            out.ops.push(Op {
                id,
                profile,
                key,
                count,
            });
        }
        if at != b.len() {
            return Err("Account bank extent".into());
        }
        Ok(out)
    }
}

/// The bank as a session sees it (never saved with a character).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct View {
    pub bank: Bank,
    /// Why the bank cannot be used now (its file cannot be read or written).
    pub closed: Option<&'static str>,
    /// The character it was opened for, and that character's last transfer.
    pub profile: u64,
    pub head: u32,
    /// What settling an older save moved, for the player to read; the number
    /// tells a new line from the last.
    pub note: Option<(u32, String)>,
    /// The transfer the host has written, for the command it forwards next.
    pub written: Option<Op>,
}
impl Default for View {
    fn default() -> Self {
        Self {
            bank: Bank::default(),
            closed: Some("The account bank needs a saves folder"),
            profile: 0,
            head: 0,
            note: None,
            written: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SALVE: Key = Key::Item(Item::TrainingSalve);

    #[test]
    fn places_count_stacks_and_a_rare_piece_takes_one_each() {
        let rare = (1..)
            .filter_map(|i| Item::decode(i).ok())
            .find(|i| stack_limit(*i) == 1)
            .unwrap();
        let mut b = Bank::default();
        b.apply(1, SALVE, 99, 0).unwrap();
        assert_eq!(b.used(), 1);
        b.apply(1, SALVE, 1, 0).unwrap();
        assert_eq!(b.used(), 2);
        b.apply(1, Key::Item(rare), 1, 0).unwrap();
        b.apply(2, Key::Item(rare), 1, 0).unwrap();
        assert_eq!(b.used(), 4);
        b.apply(1, SALVE, 97 + 99 * 495, 0).unwrap();
        assert_eq!(b.used(), SLOTS - 1);
        assert!(b.fits(SALVE, 99) && b.fits(SALVE, 1));
        b.apply(1, SALVE, 99, 0).unwrap();
        assert_eq!(b.used(), SLOTS);
        assert!(b.fits(SALVE, 1), "its last stack has room");
        assert!(!b.fits(SALVE, 2) && !b.fits(Key::Item(rare), 1));
        assert!(b.apply(1, Key::Item(rare), -3, 0).is_none());
        assert_eq!(Bank::decode(&b.encode()).unwrap(), b);
        let bytes = b.encode();
        assert!(Bank::decode(&bytes[..bytes.len() - 1]).is_err());
    }

    #[test]
    fn a_save_learns_what_it_does_not_know_in_sum() {
        let mut b = Bank::default();
        let first = b.apply(7, SALVE, 5, 0).unwrap();
        b.apply(8, SALVE, 9, 0).unwrap();
        b.apply(7, SALVE, -2, 0).unwrap();
        assert_eq!(b.unknown_to(7, [0; 3]), [(SALVE, 3)]);
        assert_eq!(b.unknown_to(7, [first.id; 3]), [(SALVE, -2)]);
        assert_eq!(b.unknown_to(7, [b.head(7); 3]), []);
        // An older copy of the file never gives a number out twice.
        assert_eq!(b.apply(7, SALVE, 1, 40).unwrap().id, 41);
        assert_eq!(b.count(SALVE), 13);
    }
}
