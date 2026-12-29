//! The account bank's file (`world_core::account_bank`): one for every
//! character of a saves folder, `account.bank`, with a second copy
//! `account.bank.bak`.
//!
//! How a transfer stays whole:
//!
//! 1. under `account.bank.lock` the newest good copy is read again (another
//!    game may play another character of the folder);
//! 2. the transfer is checked and written: a new file, synced, renamed over
//!    the old one, then the same for the second copy. **The rename is the
//!    transfer.** Where it fails nothing has moved;
//! 3. the authority moves the item on the character, and the character's save
//!    then says up to which transfer it knows ([`write`]).
//!
//! A character that comes from a save that knows less is settled when it is
//! next in the world ([`crate::Host`], `open_bank`): the bank is right. A
//! crash after step 2, a save that failed, another character played meanwhile
//! and an older save continued are all this one case. What must go back into
//! the bank is written there first, as a transfer of its own, so a crash while
//! settling settles to the same.
//!
//! Neither copy good: the bank stays closed and is not written over. The file:
//! magic `FFXIBNK1`, version u32 (1), revision u64 (each write's, so that the
//! newer copy is known), `Bank::encode`, a fingerprint u64 of all before it.
//!
//! What a save knows is kept beside it in `<save>.bank`: for the last
//! [`KEPT`] writes of that save its length, fingerprint and revision and the
//! known transfers. An older copy of a save put back is found by its bytes;
//! one written by a build without the bank takes the last entry before its
//! revision. The entry is written before the save and the older ones stay, so
//! a crash between the two leaves the save its own entry.

use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

use world_core::account_bank::{Bank, Key, Known, Op, View};

use crate::save::{fingerprint, SaveStore, Snapshot};

const MAGIC: &[u8; 8] = b"FFXIBNK1";
const VERSION: u32 = 1;
const NAME: &str = "account.bank";
const DAMAGED: &str = "The account bank's file is damaged; it is left as it is";
const UNWRITTEN: &str = "The account bank could not be written; nothing moved";
const BUSY: &str = "The account bank is in use; try again";

const SEEN_MAGIC: &[u8; 8] = b"FFXIBKS1";
const SEEN: usize = 8 + 8 + 8 + 12;
/// Writes of a save remembered.
const KEPT: usize = 2048;

fn main_path(root: &Path) -> PathBuf {
    root.join(NAME)
}
fn copy_path(root: &Path) -> PathBuf {
    root.join(format!("{NAME}.bak"))
}

fn seal(bank: &Bank, revision: u64) -> Vec<u8> {
    let mut b = MAGIC.to_vec();
    b.extend_from_slice(&VERSION.to_le_bytes());
    b.extend_from_slice(&revision.to_le_bytes());
    b.extend_from_slice(&bank.encode());
    let check = fingerprint(&b);
    b.extend_from_slice(&check.to_le_bytes());
    b
}

/// A copy as found.
enum Copy {
    Missing,
    Damaged,
    /// Whole, but written by a newer build or not to be read now.
    Unreadable,
    Good(u64, Bank),
}
fn open(path: &Path) -> Copy {
    let b = match fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Copy::Missing,
        Err(_) => return Copy::Unreadable,
    };
    if b.len() < 28 || &b[..8] != MAGIC {
        return Copy::Damaged;
    }
    let (data, check) = b.split_at(b.len() - 8);
    if fingerprint(data).to_le_bytes() != check {
        return Copy::Damaged;
    }
    if data[8..12] != VERSION.to_le_bytes() {
        return Copy::Unreadable;
    }
    match Bank::decode(&data[20..]) {
        Ok(bank) => Copy::Good(u64::from_le_bytes(data[12..20].try_into().unwrap()), bank),
        // An item only a newer build knows.
        Err(_) => Copy::Unreadable,
    }
}

/// The newest good copy; an empty bank where there never was one.
fn load(root: &Path) -> Result<(u64, Bank), &'static str> {
    match (open(&main_path(root)), open(&copy_path(root))) {
        (Copy::Unreadable, _) | (_, Copy::Unreadable) => {
            Err("The account bank's file cannot be read by this build")
        }
        (Copy::Good(a, x), Copy::Good(b, y)) => Ok(if b > a { (b, y) } else { (a, x) }),
        (Copy::Good(a, x), _) | (_, Copy::Good(a, x)) => Ok((a, x)),
        (Copy::Missing, Copy::Missing) => Ok((0, Bank::default())),
        _ => Err(DAMAGED),
    }
}

fn replace(path: PathBuf, bytes: &[u8]) -> Result<(), String> {
    SaveStore { zone: 0, path }.replace_with(|file| file.write_all(bytes))
}

/// Write `bank` as `revision`. Whether it is the bank from now on.
fn store(root: &Path, bank: &Bank, revision: u64) -> bool {
    let main = main_path(root);
    // A damaged file is kept for whoever wants to look into it.
    if matches!(open(&main), Copy::Damaged) {
        if let Ok(b) = fs::read(&main) {
            let kept = root.join(format!("{NAME}.damaged-{:016x}", fingerprint(&b)));
            if replace(kept, &b).is_err() {
                return false;
            }
        }
    }
    let bytes = seal(bank, revision);
    if let Err(error) = replace(main.clone(), &bytes) {
        log::warn!("Account bank: {error}");
        // The rename may have happened all the same.
        if fs::read(&main).ok().as_deref() != Some(&bytes[..]) {
            return false;
        }
    }
    if let Err(error) = replace(copy_path(root), &bytes) {
        log::warn!("Account bank's second copy: {error}");
    }
    true
}

fn locked<T>(
    root: &Path,
    work: impl FnOnce() -> Result<T, &'static str>,
) -> Result<T, &'static str> {
    for _ in 0..20 {
        if let Ok(_lock) = crate::journal::lock(&root.join(format!("{NAME}.lock"))) {
            return work();
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    Err(BUSY)
}

fn view(bank: Bank, profile: u64) -> View {
    View {
        head: bank.head(profile),
        bank,
        closed: None,
        profile,
        note: None,
        written: None,
    }
}

/// The bank for `profile` to look into, or why it is closed.
fn closed(profile: u64, reason: &'static str) -> View {
    View {
        profile,
        closed: Some(reason),
        ..View::default()
    }
}

/// Write one transfer. `check`: the character's own refusals against the bank
/// as it now is.
pub(crate) fn transfer(
    root: &Path,
    profile: u64,
    key: Key,
    count: i32,
    known: Known,
    check: impl FnOnce(&Bank) -> bool,
) -> Result<(Bank, Op), &'static str> {
    locked(root, || {
        let (revision, mut bank) = load(root)?;
        let last = known.into_iter().max().unwrap_or(0);
        if !check(&bank) {
            return Err("The account bank has changed; select it again");
        }
        let op = bank.apply(profile, key, count, last).ok_or(UNWRITTEN)?;
        if !store(root, &bank, revision + 1) {
            return Err(UNWRITTEN);
        }
        Ok((bank, op))
    })
}

/// What settling a character moves.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Settled {
    /// In the bank already: to be taken off the character.
    pub taken: Vec<(Key, u32)>,
    /// Out of the bank, but not on the character: back in it.
    pub returned: Vec<(Key, u32)>,
}

/// Read the bank and settle what `known` does not know of.
pub(crate) fn settle(root: &Path, profile: u64, known: Known) -> (View, Settled) {
    let mut out = Settled::default();
    // Nothing to write: no lock, and no file where there never was a bank.
    let (bank, moved) = match load(root) {
        Ok((_, bank)) if known == world_core::account_bank::NEW => (bank, Vec::new()),
        Ok((_, bank)) => {
            let moved = bank.unknown_to(profile, known);
            (bank, moved)
        }
        Err(reason) => return (closed(profile, reason), out),
    };
    for (key, n) in &moved {
        if *n > 0 {
            out.taken.push((*key, n.unsigned_abs()));
        } else {
            out.returned.push((*key, n.unsigned_abs()));
        }
    }
    if out.returned.is_empty() {
        return (view(bank, profile), out);
    }
    let written = locked(root, || {
        let (revision, mut bank) = load(root)?;
        let last = known.into_iter().max().unwrap_or(0);
        for (key, n) in &out.returned {
            let n = i32::try_from(*n).map_err(|_| UNWRITTEN)?;
            bank.apply(profile, *key, n, last).ok_or(UNWRITTEN)?;
        }
        if store(root, &bank, revision + 1) {
            Ok(bank)
        } else {
            Err(UNWRITTEN)
        }
    });
    match written {
        Ok(bank) => (view(bank, profile), out),
        // Nothing is settled; the next opening tries again.
        Err(reason) => (closed(profile, reason), Settled::default()),
    }
}

/// One remembered write of a save.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Seen {
    size: u64,
    print: u64,
    revision: u64,
    known: Known,
}

/// The file beside `main` (its name plus `.bank`).
pub fn path(main: &Path) -> PathBuf {
    let mut name = main.file_name().unwrap_or_default().to_os_string();
    name.push(".bank");
    main.with_file_name(name)
}

/// A journal's revision (0 for another save).
fn revision(main: &[u8]) -> u64 {
    crate::journal::revision_of(main).unwrap_or(0)
}

fn seen(main: &Path) -> Vec<Seen> {
    let Ok(b) = fs::read(path(main)) else {
        return Vec::new();
    };
    let good = b.len() >= 16
        && &b[..8] == SEEN_MAGIC
        && (b.len() - 16) % SEEN == 0
        && fingerprint(&b[..b.len() - 8]).to_le_bytes() == b[b.len() - 8..];
    if !good {
        log::warn!("Ignoring {}: damaged", path(main).display());
        return Vec::new();
    }
    b[8..b.len() - 8]
        .as_chunks::<SEEN>()
        .0
        .iter()
        .map(|c| {
            let long = |o: usize| u64::from_le_bytes(c[o..o + 8].try_into().unwrap());
            let int = |o: usize| u32::from_le_bytes(c[o..o + 4].try_into().unwrap());
            Seen {
                size: long(0),
                print: long(8),
                revision: long(16),
                known: [int(24), int(28), int(32)],
            }
        })
        .collect()
}

/// Before `main` and its other files are replaced by `bytes`: remember what
/// they know of the bank. Nothing is written for a character that has never
/// used it.
pub fn write<'a>(main: &Path, bytes: &[u8], records: impl Iterator<Item = &'a Snapshot>) {
    let known = records
        .map(|r| r.mog_room.bank)
        .fold([0; 3], |a: Known, b| {
            std::array::from_fn(|i| a[i].max(b[i]))
        });
    if known == [0; 3] && !path(main).exists() {
        return;
    }
    let mut all = seen(main);
    let entry = Seen {
        size: bytes.len() as u64,
        print: fingerprint(bytes),
        revision: revision(bytes),
        known,
    };
    if all.last() == Some(&entry) {
        return;
    }
    // The save it follows, where that one was written before the bank was
    // first used: its bytes knew nothing.
    if all.is_empty() {
        if let Ok(old) = fs::read(main) {
            all.push(Seen {
                size: old.len() as u64,
                print: fingerprint(&old),
                revision: revision(&old),
                known: [0; 3],
            });
        }
    }
    all.push(entry);
    let over = all.len().saturating_sub(KEPT);
    let mut out = SEEN_MAGIC.to_vec();
    for s in &all[over..] {
        for v in [s.size, s.print, s.revision] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        for v in s.known {
            out.extend_from_slice(&v.to_le_bytes());
        }
    }
    let check = fingerprint(&out);
    out.extend_from_slice(&check.to_le_bytes());
    if let Err(error) = replace(path(main), &out) {
        log::warn!(
            "What {} knows of the account bank was not kept: {error}",
            main.display()
        );
    }
}

/// After `main`'s `bytes` and its other files were read into `records`: what
/// they know of the bank.
pub fn apply<'a>(main: &Path, bytes: &[u8], records: impl Iterator<Item = &'a mut Snapshot>) {
    let all = seen(main);
    if all.is_empty() {
        return;
    }
    let exact = |size: u64, print: u64| {
        all.iter()
            .rev()
            .find(|s| s.size == size && s.print == print)
            .map(|s| s.known)
    };
    let own = exact(bytes.len() as u64, fingerprint(bytes)).unwrap_or_else(|| {
        let at = revision(bytes);
        all.iter()
            .rev()
            .find(|s| s.revision <= at)
            .map_or([0; 3], |s| s.known)
    });
    // The satchel's files say which save they were written with.
    let side = |file: PathBuf, part: usize| {
        let written = fs::read(file).ok().and_then(|b| {
            let long = |o: usize| Some(u64::from_le_bytes(b.get(o..o + 8)?.try_into().unwrap()));
            exact(long(12)?, long(20)?)
        });
        written.map_or(own[part], |k| k[part])
    };
    let known = [
        own[0],
        side(crate::crafts::path(main), 1),
        side(crate::craft_extras::path(main), 2),
    ];
    for record in records {
        record.data_mut().mog_room.bank = known;
    }
}

impl crate::Host {
    pub(crate) fn bank_owner(&self) -> Option<(PathBuf, u64)> {
        self.state().career.campaign()?;
        let (root, name) = self.companion_root()?;
        Some((root, fingerprint(name.as_bytes())))
    }
    /// Open the bank for a character that has just come into the world or
    /// whose save does not know every transfer.
    pub(crate) fn tend_bank(&mut self) {
        let Some(character) = &self.character else {
            return;
        };
        let state = self.state();
        let (view, known) = (&state.bank, state.mog_room.bank);
        let same = view.profile == fingerprint(character.profile().name.as_bytes());
        let settled =
            known != world_core::account_bank::NEW && known.iter().all(|k| *k >= view.head);
        // A closed bank is tried again when the player asks for it.
        if !(same && (view.closed.is_some() || settled)) {
            self.open_bank();
        }
    }
    /// Read the bank and settle the character with it.
    pub(crate) fn open_bank(&mut self) {
        let Some((root, profile)) = self.bank_owner() else {
            return;
        };
        let (mut view, settled) = settle(&root, profile, self.state().mog_room.bank);
        let old = self.state().bank.note.clone();
        if view.closed.is_some() {
            view.note = old;
            self.authority.set_bank(view);
            return;
        }
        let gone = self.authority.settle_bank(&settled.taken, view.head);
        view.note = note(&gone, &settled.returned)
            .map(|text| (old.as_ref().map_or(0, |n| n.0) + 1, text))
            .or(old);
        self.authority.set_bank(view);
    }
    /// Before the authority hears of a transfer: write it in the bank's file.
    pub(crate) fn write_bank(&mut self, key: Key, count: u16, expected: u16, deposit: bool) {
        let Some((root, profile)) = self.bank_owner() else {
            return;
        };
        self.tend_bank();
        let state = self.state();
        if state.bank_blocker(key, count, expected, deposit).is_some() {
            return;
        }
        let signed = i32::from(count) * if deposit { 1 } else { -1 };
        let note = state.bank.note.clone();
        let done = transfer(&root, profile, key, signed, state.mog_room.bank, |bank| {
            if deposit {
                bank.fits(key, count)
            } else {
                bank.count(key) >= u32::from(count)
            }
        });
        let next = match done {
            Ok((bank, op)) => View {
                written: Some(op),
                note,
                ..view(bank, profile)
            },
            Err(reason) => {
                // Show the bank as it is; the refusal is the player's to read.
                let mut now = match load(&root) {
                    Ok((_, bank)) => view(bank, profile),
                    Err(reason) => closed(profile, reason),
                };
                now.note = Some((note.map_or(0, |n| n.0) + 1, format!("{reason}.")));
                now
            }
        };
        self.authority.set_bank(next);
    }
}

fn note(taken: &[(Key, u32)], returned: &[(Key, u32)]) -> Option<String> {
    let list = |rows: &[(Key, u32)]| {
        rows.iter()
            .map(|(key, n)| {
                let name = match key {
                    Key::Item(item) => item.label().to_owned(),
                    Key::Satchel(id) => world_core::crafting::item_name(*id),
                };
                if *n > 1 {
                    format!("{name} x{n}")
                } else {
                    name
                }
            })
            .collect::<Vec<_>>()
            .join(", ")
    };
    let mut out = Vec::new();
    if !taken.is_empty() {
        out.push(format!("Already in the account bank: {}.", list(taken)));
    }
    if !returned.is_empty() {
        out.push(format!("Back in the account bank: {}.", list(returned)));
    }
    (!out.is_empty()).then(|| out.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;
    use world_core::inventory::Item;

    const SALVE: Key = Key::Item(Item::TrainingSalve);

    fn folder(tag: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "ffxi-bank-{tag}-{}-{}",
            std::process::id(),
            crate::test_dir_serial()
        ));
        fs::create_dir(&root).unwrap();
        root
    }
    fn put(root: &Path, who: u64, n: i32) -> Op {
        transfer(root, who, SALVE, n, [0; 3], |_| true).unwrap().1
    }

    #[test]
    fn a_failed_write_moves_nothing() {
        let root = folder("failed");
        put(&root, 1, 5);
        // A folder where the file is renamed to: the write fails.
        fs::remove_file(main_path(&root)).unwrap();
        fs::create_dir(main_path(&root)).unwrap();
        assert!(transfer(&root, 1, SALVE, 3, [0; 3], |_| true).is_err());
        fs::remove_dir(main_path(&root)).unwrap();
        assert_eq!(load(&root).unwrap().1.count(SALVE), 5, "the second copy");
        // A refused check writes nothing either.
        assert!(transfer(&root, 1, SALVE, 3, [0; 3], |_| false).is_err());
        assert!(transfer(&root, 1, SALVE, -6, [0; 3], |_| true).is_err());
        assert_eq!(load(&root).unwrap().1.count(SALVE), 5);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_damaged_file_gives_way_to_the_second_copy() {
        let root = folder("damaged");
        put(&root, 1, 5);
        put(&root, 1, 2);
        let mut bytes = fs::read(main_path(&root)).unwrap();
        bytes[30] ^= 1;
        fs::write(main_path(&root), &bytes).unwrap();
        assert_eq!(load(&root).unwrap().1.count(SALVE), 7);
        put(&root, 1, 1);
        assert_eq!(load(&root).unwrap().1.count(SALVE), 8);
        let kept = root.join(format!("{NAME}.damaged-{:016x}", fingerprint(&bytes)));
        assert_eq!(fs::read(kept).unwrap(), bytes);
        // Both damaged: closed, and left as they are.
        for p in [main_path(&root), copy_path(&root)] {
            fs::write(p, b"no bank").unwrap();
        }
        let (view, settled) = settle(&root, 1, [0; 3]);
        assert_eq!(view.closed, Some(DAMAGED));
        assert_eq!(settled, Settled::default());
        assert!(transfer(&root, 1, SALVE, 1, [0; 3], |_| true).is_err());
        assert_eq!(fs::read(main_path(&root)).unwrap(), b"no bank");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_newer_builds_bank_is_not_written_over() {
        let root = folder("newer");
        put(&root, 1, 5);
        let mut b = fs::read(main_path(&root)).unwrap();
        b[8] = 2;
        let end = b.len() - 8;
        let check = fingerprint(&b[..end]);
        b[end..].copy_from_slice(&check.to_le_bytes());
        fs::write(main_path(&root), &b).unwrap();
        assert!(transfer(&root, 1, SALVE, 1, [0; 3], |_| true).is_err());
        assert_eq!(fs::read(main_path(&root)).unwrap(), b);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn settling_twice_settles_once() {
        let root = folder("settle");
        let first = put(&root, 1, 9);
        put(&root, 1, -4);
        put(&root, 2, 1);
        // Knows the deposit, not the withdrawal: the four go back.
        let (view, s) = settle(&root, 1, [first.id; 3]);
        assert_eq!(s.returned, [(SALVE, 4)]);
        assert_eq!(view.bank.count(SALVE), 10);
        // A crash before the character was saved: nothing more to do.
        let (again, s) = settle(&root, 1, [first.id; 3]);
        assert_eq!(s, Settled::default());
        assert_eq!(again.bank, view.bank);
        // Knows nothing: the nine are in the bank.
        let (_, s) = settle(&root, 1, [0; 3]);
        assert_eq!(s.taken, [(SALVE, 9)]);
        // Another character, and a new one of the same name, are not asked.
        assert_eq!(settle(&root, 3, [0; 3]).1, Settled::default());
        let new = world_core::account_bank::NEW;
        assert_eq!(settle(&root, 1, new).1, Settled::default());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_save_put_back_knows_what_it_knew() {
        let root = folder("seen");
        let main = root.join("character-0001.journeys");
        let plain = crate::save::tests::wave_a_sample();
        let knowing = |n: u32| {
            let mut s = plain.clone();
            s.data_mut().mog_room.bank = [n; 3];
            s
        };
        let read = |bytes: &[u8]| {
            let mut r = [plain.clone()];
            crate::mission_progress::apply(&main, bytes, r.iter_mut());
            r[0].mog_room.bank
        };
        // Never used: no file.
        crate::mission_progress::write(&main, b"zero", [&plain].into_iter());
        assert!(!path(&main).exists());
        fs::write(&main, b"zero").unwrap();
        for (bytes, n) in [(b"one!", 4), (b"two!", 9)] {
            crate::mission_progress::write(&main, bytes, [&knowing(n)].into_iter());
        }
        assert_eq!(read(b"two!"), [9; 3]);
        assert_eq!(read(b"one!"), [4; 3], "crash before the save, or put back");
        assert_eq!(read(b"zero"), [0; 3]);
        assert_eq!(read(b"by an older build"), [9; 3]);
        // The satchel's file was written, the save was not.
        let mut crafter = knowing(12);
        let id = (1..u16::MAX)
            .find(|i| world_core::crafting::legacy_satchel_item(*i))
            .unwrap();
        assert!(crafter.data_mut().crafts.satchel.add(id, 1));
        crate::mission_progress::write(&main, b"six!", [&crafter].into_iter());
        assert_eq!(read(b"two!"), [9, 12, 9]);
        let _ = fs::remove_dir_all(&root);
    }
}
