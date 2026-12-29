//! re846: the items and titles kept beside a save or journal, not in it.
//!
//! v117 and v118 check every inventory id of a save (an unknown one refuses
//! the whole save) and keep no titles. So the story rewards they do not
//! know (`world_core::inventory::Item::kept_beside`: the Elixir, the
//! Fullmetal Bullet, the Adaman Ingot, the Jeunoan Flag) are held in the bag
//! in play but written into the main file as empty slots, and they ride,
//! with the earned titles, in a sidecar `<file>.extras`:
//!
//! - magic `FFXIEXT1`, version u32 (1), the main file's length (u64) and
//!   fingerprint (u64): it applies only to exactly those bytes;
//! - the record count (u16), then per record its index in file order (u16),
//!   a presence byte (1 items, 2 titles, re847: 4 equipped, 8 claimed), then
//!   when present the items (a count u8, per stack its bag slot u8, item id
//!   u32 and count u16), the titles (`world_core::titles::Titles::encode`),
//!   re847: the equipped kept items (a count u8, per item its equipment
//!   slot u8 and item id u32), the item rewards claimed
//!   (`world_core::item_awards::Claimed`, u64) and (presence 16) the story
//!   bytes v118/v119 refuse in their own records and sidecars
//!   ([`STORY_SIZE`]: The Price of Valor and Bonds That Never Die,
//!   `world_core::crystal_war::Log::valor_story`; a WotG mission past
//!   Crossroads of Time, `world_core::wotg::Progress::later_story`; Seekers
//!   of Adoulin 2-5-1 past status 0 or a later mission,
//!   `world_core::soa::Record::later_story`), each applied only onto the
//!   record as the older readers left it and only when valid;
//! - re855: after every record's entry, a *later-story entry* per record
//!   whose story is past what v120/v121 read in its story bytes: index
//!   [`LATER`] + the record's index, presence 16 only, and story bytes
//!   whose Crystal War part is zero and whose WotG and SoA parts hold the
//!   true mission and status (`world_core::wotg::Progress::latest_story`:
//!   a mission past Northland Exposure; `world_core::soa::Record::
//!   latest_story`: a mission past 2-5-2, or 2-5-2 past status 0). The
//!   record's own entry then holds Northland Exposure / 2-5-2 at status 0,
//!   which v120/v121 validate. Their reader decodes the later entry (its
//!   presence and bytes are version 2's) and, having no record of that
//!   index, never applies it; this build applies it onto exactly the record
//!   the older story left, and only when valid. The format and version (2)
//!   are unchanged;
//! - re861: a later-story entry's first [`DEEPER`] bytes (its Crystal War
//!   part, zero as re855 wrote it and never read by v122/v123, whose
//!   reader applies only its WotG and SoA parts) hold the *deeper* story:
//!   the WotG mission and status (`world_core::wotg::Progress::
//!   deepest_story`: a mission past Traitor in the Midst, or that one past
//!   status 0) and the SoA mission, status, later flags and `Timer` day
//!   (`world_core::soa::Record::deepest_story`: a mission past Behind the
//!   Sluices, or that one past status 0 or with its crank), the last byte
//!   zero. The entry's WotG and SoA parts then hold Traitor in the Midst /
//!   Behind the Sluices at status 0, which v122/v123 validate and apply;
//!   this build applies the deeper bytes onto exactly the record those
//!   parts left, and only when valid. An entry whose deeper bytes are
//!   zero (re855's) reads as before. Format and version unchanged;
//! - re870: after every later-story entry, a *wings entry* per record
//!   whose WotG progress is past what v124/v125 read in the deeper bytes
//!   (`world_core::wotg::Progress::wings_story`: a mission past Proof of
//!   Valor, or that one with its petition's signatures): index [`WINGS`] +
//!   the record's index, presence 16 only, and story bytes holding the
//!   mission, status, variables and petition bits. The deeper bytes then
//!   hold Proof of Valor at status 0, which v124/v125 validate and apply;
//!   their reader (and v121-v123's) decodes the entry and, having no
//!   record of that index, never applies it; this build applies it onto
//!   exactly the progress the deeper bytes left, and only when valid.
//!   Format and version unchanged;
//! - re871: after every wings entry, a *further story entry* per record
//!   whose Seekers of Adoulin story is past what v124/v125 read in the
//!   deeper bytes: index [`FURTHER`] (0xB000) + the record's index,
//!   presence 16 only, story bytes whose first five hold the SoA mission,
//!   status, chapter-3 flags and `Timer` day (`world_core::soa::Record::
//!   further_story`: a mission past A Curse from the Past, or that one past
//!   status 0 or with a flag), the rest zero. The deeper bytes then hold A
//!   Curse from the Past at status 0, which v124/v125 validate and apply.
//!   v121-v125 (and re870's reader, which takes only `WINGS` + a record's
//!   index there) decode the entry and never apply it; this build applies
//!   it onto exactly the record the deeper bytes left, and only when valid.
//!   The index ranges: a record's own entry below [`LATER`] (0x8000), its
//!   later-story entry at `LATER` +, its wings entry at [`WINGS`] (0xA000)
//!   +, its further story entry at `FURTHER` +, each range holding fewer
//!   records than its width. Format and version unchanged;
//! - re907: after every further story entry, a *furthest story entry* per
//!   record whose Seekers of Adoulin story is past what v127-v133 read in
//!   the further story entry: index [`FURTHEST`] (0xC000) + the record's
//!   index, presence 16 only, story bytes whose first five hold the SoA
//!   mission, status (To the Victor's `Status`), late flags and a zero day
//!   (`world_core::soa::Record::furthest_story`: a mission past The Man in
//!   Black), the rest zero. The further story entry then holds The Man in
//!   Black at status 0, which v127-v133 validate and apply. Their reader
//!   (which takes only `FURTHER` + a record's index from the 0xB000 range
//!   on) and v121-v126's decode the entry and never apply it; this build
//!   applies it onto exactly the record the further story entry left, and
//!   only when valid. Format and version unchanged;
//! - re906: after every furthest story entry (re907's), a *nation entry* per record
//!   whose WotG progress is past what v127-v133 read in the wings entry, or
//!   whose Crystal War log holds the quests no older record holds
//!   (`world_core::wotg::Progress::nation_story`: a mission past Prelude to
//!   a Storm or that one past status 0, in bytes 0-3; the Bastok route
//!   after Light in the Darkness, Knot Quite There and Beans Ahoy, in bytes
//!   4-11): index [`NATION`] (0xD000; first written at 0xC000 on this branch,
//!   moved before anything shipped as re907 took 0xC000) + the record's index, presence 16
//!   only. The wings entry then holds Prelude to a Storm at status 0,
//!   which v127-v133 validate and apply. Every earlier reader decodes the
//!   entry (presence and size are version 2's, indices still increase)
//!   and, taking only its own ranges' indices, never applies it; this
//!   build applies it last, onto exactly the record the other entries
//!   left, and only when valid (with or without the record's own entry:
//!   the Bastok route can be under way while nothing else rides here).
//!   Format and version unchanged;
//! - after every nation entry, a *dusk entry* per record whose WotG or
//!   Seekers of Adoulin story is past what the builds before it read in the
//!   nation and furthest story entries: index [`DUSK`] (0xE000) + the
//!   record's index, presence 16 only, story bytes holding the WotG
//!   mission, status and variables in bytes 0-3
//!   (`world_core::wotg::Progress::dusk_story`: a mission past Darkness
//!   Descends, or that one past status 0) and the SoA mission, status,
//!   late flags and a day in bytes 4-8 (zero, or the `Timer` day of 3-6-5
//!   and 4-1-5; `world_core::soa::Record::dusk_story`: a mission past 3-6-3
//!   Stonewalled, or that one past status 0), the rest zero. The nation
//!   entry then holds Darkness Descends at status 0 and the furthest story
//!   entry 3-6-3 at status 0, which the earlier builds validate and apply.
//!   Every earlier reader decodes the entry (presence and size are version
//!   2's, indices still increase) and, taking only its own ranges'
//!   indices, never applies it; this build applies it last, onto exactly
//!   the record the other entries left, and only when valid. Format and
//!   version unchanged;
//! - after every dusk entry, a *main weapon entry* per record whose main
//!   hand holds a kept weapon (`world_core::kept_gear`: the Assault and
//!   Vigil weapons; [`weapon`]): index [`WEAPON`] (0xF000) + the record's
//!   index, presence 16 only, story bytes holding the weapon's item id
//!   (u32) in bytes 0-3, the rest zero. The main file's weapon field holds
//!   the empty hand (the record's equipped kept items refuse the main
//!   slot, which the builds before it check) and the weapon's stack rides
//!   in the record's own entry. Every earlier reader decodes the entry
//!   (presence and size are version 2's, indices still increase) and,
//!   taking only its own ranges' indices, never applies it; this build
//!   applies it last, into the hand of exactly the bag the other entries
//!   left, when the bag holds the weapon, the hand is empty and the career
//!   may wield it. Format and version unchanged;
//! - the stacks in the bag slots the Gobbiebag quests add (30 to 79) ride
//!   in the items of the record's own entry, whatever they are; an older
//!   build finds no such record (its main file names a larger bag, which
//!   that build refuses);
//! - a fingerprint (u64) of everything before it.
//!
//! Written atomically with the other sidecars before the main file, removed
//! when no record holds anything. A missing, stale or damaged sidecar leaves
//! the records as the main file has them: the kept items are gone (an older
//! build that rewrote the save never saw them; content that awarded them is
//! recorded by the older readers' own fields as not yet completed, the
//! `.coalition` story being stale too, so it can be done and rewarded
//! again) and the titles are earned again from the completed content
//! (`world_core::titles::award` on restore), only the current title's choice
//! falling back. It never blocks loading or saving. Builds before re846
//! never open it; a character deletion moves it with the journal (it shares
//! the journal's stem).

use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

use world_core::{inventory::Item, item_awards::Claimed, loadout::Slot, titles::Titles};

use crate::save::{fingerprint, SaveStore, Snapshot};

const MAGIC: &[u8; 8] = b"FFXIEXT1";
/// re847: version 2 adds the equipped kept items and the claimed rewards
/// (re846's version 1, never packaged, still reads).
const VERSION: u32 = 2;
const HEADER: usize = 8 + 4 + 8 + 8 + 2;
const MAX_BYTES: usize = 1 << 20;
const ITEMS: u8 = 1;
const TITLES: u8 = 2;
const EQUIPPED: u8 = 4;
const CLAIMED: u8 = 8;
const STORY: u8 = 16;
/// re847: the story bytes per record.
pub const STORY_SIZE: usize = world_core::crystal_war::VALOR_STORY_SIZE + 4;
/// re855: the index offset of a record's later-story entry (no save or
/// journal holds this many records).
pub const LATER: usize = 0x8000;
/// re861: the deeper story bytes at the start of a later-story entry (its
/// Crystal War part).
pub const DEEPER: usize = world_core::crystal_war::VALOR_STORY_SIZE;
/// re870: the index offset of a record's wings entry (after the later-story
/// entries; no save or journal holds `WINGS - LATER` records).
pub const WINGS: usize = 0xa000;
/// re871: the index offset of a record's further story entry (after the
/// wings entries; no save or journal holds `FURTHER - WINGS` records).
pub const FURTHER: usize = 0xb000;
/// re907: the index offset of a record's furthest story entry (after the
/// further story entries; no save or journal holds `FURTHEST - FURTHER`
/// records).
pub const FURTHEST: usize = 0xc000;

/// re907: a record's furthest story entry bytes (the SoA story past what
/// v127-v133 read in the further story entry: bytes 0-4; the rest zero),
/// `None` when it is not past.
pub fn furthest(record: &Snapshot) -> Option<[u8; STORY_SIZE]> {
    let soa = record.soa.furthest_story()?;
    let mut b = [0; STORY_SIZE];
    b[..5].copy_from_slice(&soa);
    Some(b)
}

/// re907: a furthest story entry applied onto the record as the further
/// story entry left it (and only when valid; bytes past the SoA part must
/// be zero).
fn apply_furthest(record: &mut Snapshot, s: [u8; STORY_SIZE]) {
    if s[5..].iter().any(|b| *b != 0) {
        return;
    }
    let soa = record.soa.with_furthest_story(s[..5].try_into().unwrap());
    record.data_mut().soa = soa;
}
/// re906: the index offset of a record's nation entry (after re907's
/// furthest story entries; no save or journal holds `NATION - FURTHEST`
/// records).
pub const NATION: usize = 0xd000;
/// The index offset of a record's dusk entry (after the nation entries; no
/// save or journal holds `DUSK - NATION` records).
pub const DUSK: usize = 0xe000;
/// The index offset of a record's main weapon entry (after the dusk
/// entries; no save or journal holds `WEAPON - DUSK` records).
pub const WEAPON: usize = 0xf000;

/// A record's main weapon entry bytes (the kept weapon in its main hand,
/// its item id in bytes 0-3; the rest zero), `None` when the main hand
/// holds none.
pub fn weapon(record: &Snapshot) -> Option<[u8; STORY_SIZE]> {
    let item = record.inventory.beside_weapon()?;
    let mut s = [0; STORY_SIZE];
    s[..4].copy_from_slice(&(item as u32).to_le_bytes());
    Some(s)
}

/// Whether bag slot `slot` is past the main file's 30: a stack there rides
/// in the items, whatever it is.
fn beyond_main(slot: u8) -> bool {
    usize::from(slot) >= world_core::inventory::CAPACITY
}

/// The kept weapon a main weapon entry names, back in the main hand when
/// the bag holds it, the hand is empty and the career may wield it.
/// `grip` is what the record's own entry held in Sub.
fn apply_weapon(record: &mut Snapshot, s: [u8; STORY_SIZE], grip: Option<Item>) {
    if s[4..].iter().any(|b| *b != 0) {
        return;
    }
    let Ok(item) = Item::decode(u32::from_le_bytes(s[..4].try_into().unwrap())) else {
        return;
    };
    let mut bag = record.inventory;
    if bag.restore_beside_weapon(item, record.career, record.journey) {
        // A grip asks for the two-handed weapon it was held under.
        if let Some(grip) = grip.filter(|_| bag.equipped(Slot::Sub).is_none()) {
            let mut trial = bag;
            if trial.equip_slot(Slot::Sub, Some(grip), record.career)
                && trial.loadout.validate(trial, record.career).is_ok()
            {
                bag = trial;
            }
        }
        record.data_mut().inventory = bag;
        record.lower_mana();
    }
}

/// A record's dusk entry bytes (the WotG story past Darkness Descends at
/// status 0 in bytes 0-3, the SoA story past 3-6-3 at status 0 in bytes
/// 4-8; the rest zero), `None` when neither is past.
pub fn dusk(record: &Snapshot) -> Option<[u8; STORY_SIZE]> {
    let wotg = record.wotg.dusk_story();
    let soa = record.soa.dusk_story();
    if wotg.is_none() && soa.is_none() {
        return None;
    }
    let mut b = [0; STORY_SIZE];
    if let Some(w) = wotg {
        b[..4].copy_from_slice(&w);
    }
    if let Some(s) = soa {
        b[4..9].copy_from_slice(&s);
    }
    Some(b)
}

/// A dusk entry applied onto the record as the other entries left it (each
/// part only when valid; bytes past the two parts must be zero).
fn apply_dusk(record: &mut Snapshot, s: [u8; STORY_SIZE]) {
    if s[9..].iter().any(|b| *b != 0) {
        return;
    }
    let keys = record.key_items;
    let wotg = record
        .wotg
        .with_dusk_story(s[..4].try_into().unwrap(), &keys);
    let soa = record.soa.with_dusk_story(s[4..9].try_into().unwrap());
    let data = record.data_mut();
    data.wotg = wotg;
    data.soa = soa;
}

/// re871: a record's further story entry bytes (the SoA story past what
/// v124/v125 read in the deeper bytes: bytes 0-4; the rest zero), `None`
/// when it is not past.
pub fn further(record: &Snapshot) -> Option<[u8; STORY_SIZE]> {
    let soa = record.soa.further_story()?;
    let mut b = [0; STORY_SIZE];
    b[..5].copy_from_slice(&soa);
    Some(b)
}

/// re871: a further story entry applied onto the record as the later-story
/// entry left it (and only when valid; bytes past the SoA part must be
/// zero).
fn apply_further(record: &mut Snapshot, s: [u8; STORY_SIZE]) {
    if s[5..].iter().any(|b| *b != 0) {
        return;
    }
    let soa = record.soa.with_further_story(s[..5].try_into().unwrap());
    record.data_mut().soa = soa;
}

/// One record's kept items and titles.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    pub index: usize,
    pub items: Vec<(u8, Item, u16)>,
    pub titles: Option<Titles>,
    /// re847: the equipment slots of kept items.
    pub equipped: Vec<(Slot, Item)>,
    /// re847: the item rewards given.
    pub claimed: Claimed,
    /// re847: the story bytes.
    pub story: Option<[u8; STORY_SIZE]>,
}

/// re847: a record's story bytes, `None` when every part is unused.
pub fn story(record: &Snapshot) -> Option<[u8; STORY_SIZE]> {
    let valor = record.wotg.quests().valor_story();
    let wings = record.wotg.later_story();
    let adoulin = record.soa.later_story();
    if valor.is_none() && wings.is_none() && adoulin.is_none() {
        return None;
    }
    let mut b = [0; STORY_SIZE];
    let v = world_core::crystal_war::VALOR_STORY_SIZE;
    if let Some(x) = valor {
        b[..v].copy_from_slice(&x);
    }
    if let Some(x) = wings {
        b[v..v + 2].copy_from_slice(&x);
    }
    if let Some(x) = adoulin {
        b[v + 2..v + 4].copy_from_slice(&x);
    }
    Some(b)
}

/// re855: a record's later-story entry bytes (the WotG and SoA parts past
/// what v120/v121 read; the Crystal War part zero), `None` when neither is.
pub fn latest(record: &Snapshot) -> Option<[u8; STORY_SIZE]> {
    let wings = record.wotg.latest_story();
    let adoulin = record.soa.latest_story();
    if wings.is_none() && adoulin.is_none() {
        return None;
    }
    let mut b = [0; STORY_SIZE];
    // re861: the deeper story (wings 0-1, Adoulin 2-6, byte 7 zero).
    if let Some(x) = record.wotg.deepest_story() {
        b[..2].copy_from_slice(&x);
    }
    if let Some(x) = record.soa.deepest_story() {
        b[2..7].copy_from_slice(&x);
    }
    let v = world_core::crystal_war::VALOR_STORY_SIZE;
    if let Some(x) = wings {
        b[v..v + 2].copy_from_slice(&x);
    }
    if let Some(x) = adoulin {
        b[v + 2..v + 4].copy_from_slice(&x);
    }
    Some(b)
}

/// re855: one record's later-story entry applied (each part only onto the
/// record as its story bytes left it, and only when valid).
fn apply_latest(record: &mut Snapshot, s: [u8; STORY_SIZE]) {
    let keys = record.key_items;
    let v = world_core::crystal_war::VALOR_STORY_SIZE;
    let wotg = if s[v..v + 2] != [0, 0] {
        record.wotg.with_latest_story([s[v], s[v + 1]], &keys)
    } else {
        record.wotg
    };
    let mut soa = if s[v + 2..v + 4] != [0, 0] {
        record.soa.with_latest_story([s[v + 2], s[v + 3]])
    } else {
        record.soa
    };
    // re861: the deeper story, onto the record as the entry's own parts
    // left it.
    let wotg = if s[..2] != [0, 0] {
        wotg.with_deepest_story([s[0], s[1]], &keys)
    } else {
        wotg
    };
    if s[2..7] != [0; 5] {
        soa = soa.with_deepest_story(s[2..7].try_into().unwrap());
    }
    let data = record.data_mut();
    data.wotg = wotg;
    data.soa = soa;
}

/// re847: one record's story bytes applied (each part only onto the record
/// as the older readers left it, and only when valid).
fn apply_story(record: &mut Snapshot, s: [u8; STORY_SIZE]) {
    let keys = record.key_items;
    let v = world_core::crystal_war::VALOR_STORY_SIZE;
    let mut wotg = record.wotg;
    let valor: [u8; world_core::crystal_war::VALOR_STORY_SIZE] = s[..v].try_into().unwrap();
    if valor.iter().any(|b| *b != 0) {
        let log = wotg.quests().with_valor_story(valor);
        let mut with = wotg;
        *with.quests_mut() = log;
        if with.validate(&keys).is_ok() {
            wotg = with;
        }
    }
    if s[v..v + 2] != [0, 0] {
        wotg = wotg.with_later_story([s[v], s[v + 1]], &keys);
    }
    let soa = if s[v + 2..v + 4] != [0, 0] {
        record.soa.with_later_story([s[v + 2], s[v + 3]])
    } else {
        record.soa
    };
    let data = record.data_mut();
    data.wotg = wotg;
    data.soa = soa;
}

/// The sidecar of `main` (its file name plus `.extras`).
pub fn path(main: &Path) -> PathBuf {
    let mut name = main.file_name().unwrap_or_default().to_os_string();
    name.push(".extras");
    main.with_file_name(name)
}

/// The sidecar bytes for `main` and its records in file order, or `None`
/// when no record holds a kept item or a title.
pub fn encode<'a>(main: &[u8], records: impl Iterator<Item = &'a Snapshot>) -> Option<Vec<u8>> {
    let records: Vec<&Snapshot> = records.collect();
    if records.len() >= WINGS - LATER {
        return None;
    }
    let mut body = Vec::new();
    let mut count = 0u16;
    for (index, record) in records.iter().copied().enumerate() {
        let items = record.inventory.split_beside().1;
        let titles = (!record.titles.is_empty()).then_some(record.titles);
        let equipped = record.inventory.beside_equipped();
        let claimed = record.claimed;
        let tale = story(record);
        if items.is_empty() && titles.is_none() && claimed.is_empty() && tale.is_none() {
            continue;
        }
        body.extend_from_slice(&u16::try_from(index).ok()?.to_le_bytes());
        body.push(
            (u8::from(!items.is_empty()) * ITEMS)
                | (u8::from(titles.is_some()) * TITLES)
                | (u8::from(!equipped.is_empty()) * EQUIPPED)
                | (u8::from(!claimed.is_empty()) * CLAIMED)
                | (u8::from(tale.is_some()) * STORY),
        );
        if !items.is_empty() {
            body.push(u8::try_from(items.len()).ok()?);
            for (slot, item, n) in &items {
                body.push(*slot);
                body.extend_from_slice(&(*item as u32).to_le_bytes());
                body.extend_from_slice(&n.to_le_bytes());
            }
        }
        if let Some(t) = titles {
            body.extend_from_slice(&t.encode());
        }
        if !equipped.is_empty() {
            body.push(u8::try_from(equipped.len()).ok()?);
            for (slot, item) in &equipped {
                body.push(*slot as u8);
                body.extend_from_slice(&(*item as u32).to_le_bytes());
            }
        }
        if !claimed.is_empty() {
            body.extend_from_slice(&claimed.bits().to_le_bytes());
        }
        if let Some(t) = tale {
            body.extend_from_slice(&t);
        }
        count = count.checked_add(1)?;
    }
    // re855: the later-story entries, after every record's own entry.
    for (index, record) in records.iter().copied().enumerate() {
        let Some(t) = latest(record) else {
            continue;
        };
        body.extend_from_slice(&u16::try_from(LATER + index).ok()?.to_le_bytes());
        body.push(STORY);
        body.extend_from_slice(&t);
        count = count.checked_add(1)?;
    }
    // re870: the wings entries, after every later-story entry.
    for (index, record) in records.iter().copied().enumerate() {
        let Some(t) = record.wotg.wings_story() else {
            continue;
        };
        body.extend_from_slice(&u16::try_from(WINGS + index).ok()?.to_le_bytes());
        body.push(STORY);
        body.extend_from_slice(&t);
        count = count.checked_add(1)?;
    }
    // re871: the further story entries, after every wings entry.
    if records.len() >= FURTHER - WINGS {
        return None;
    }
    for (index, record) in records.iter().copied().enumerate() {
        let Some(t) = further(record) else {
            continue;
        };
        body.extend_from_slice(&u16::try_from(FURTHER + index).ok()?.to_le_bytes());
        body.push(STORY);
        body.extend_from_slice(&t);
        count = count.checked_add(1)?;
    }
    // re907: the furthest story entries, after every further story entry.
    if records.len() >= FURTHEST - FURTHER {
        return None;
    }
    for (index, record) in records.iter().copied().enumerate() {
        let Some(t) = furthest(record) else {
            continue;
        };
        body.extend_from_slice(&u16::try_from(FURTHEST + index).ok()?.to_le_bytes());
        body.push(STORY);
        body.extend_from_slice(&t);
        count = count.checked_add(1)?;
    }
    // re906: the nation entries, after every furthest story entry.
    if records.len() >= NATION - FURTHEST {
        return None;
    }
    for (index, record) in records.iter().copied().enumerate() {
        let Some(t) = record.wotg.nation_story() else {
            continue;
        };
        body.extend_from_slice(&u16::try_from(NATION + index).ok()?.to_le_bytes());
        body.push(STORY);
        body.extend_from_slice(&t);
        count = count.checked_add(1)?;
    }
    // The dusk entries, after every nation entry.
    if records.len() >= DUSK - NATION {
        return None;
    }
    for (index, record) in records.iter().copied().enumerate() {
        let Some(t) = dusk(record) else {
            continue;
        };
        body.extend_from_slice(&u16::try_from(DUSK + index).ok()?.to_le_bytes());
        body.push(STORY);
        body.extend_from_slice(&t);
        count = count.checked_add(1)?;
    }
    // The main weapon entries, after every dusk entry.
    if records.len() >= WEAPON - DUSK {
        return None;
    }
    for (index, record) in records.iter().copied().enumerate() {
        let Some(t) = weapon(record) else {
            continue;
        };
        body.extend_from_slice(&u16::try_from(WEAPON + index).ok()?.to_le_bytes());
        body.push(STORY);
        body.extend_from_slice(&t);
        count = count.checked_add(1)?;
    }
    if count == 0 {
        return None;
    }
    let mut out = Vec::with_capacity(HEADER + body.len() + 8);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&VERSION.to_le_bytes());
    out.extend_from_slice(&(main.len() as u64).to_le_bytes());
    out.extend_from_slice(&fingerprint(main).to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&body);
    let check = fingerprint(&out);
    out.extend_from_slice(&check.to_le_bytes());
    Some(out)
}

/// What the sidecar `bytes` holds for `main`, per record index.
pub fn decode(bytes: &[u8], main: &[u8]) -> Result<Vec<Kept>, String> {
    if bytes.len() < HEADER + 8 || bytes.len() > MAX_BYTES || &bytes[..8] != MAGIC {
        return Err("invalid extras sidecar".into());
    }
    let (data, check) = bytes.split_at(bytes.len() - 8);
    if fingerprint(data).to_le_bytes() != check {
        return Err("damaged extras sidecar".into());
    }
    let u64_at = |o: usize| u64::from_le_bytes(data[o..o + 8].try_into().unwrap());
    let version = u32::from_le_bytes(data[8..12].try_into().unwrap());
    if !(1..=VERSION).contains(&version) {
        return Err("unknown extras sidecar version".into());
    }
    let known = if version == 1 {
        ITEMS | TITLES
    } else {
        ITEMS | TITLES | EQUIPPED | CLAIMED | STORY
    };
    if u64_at(12) != main.len() as u64 || u64_at(20) != fingerprint(main) {
        return Err("extras sidecar belongs to other save bytes".into());
    }
    let count = usize::from(u16::from_le_bytes([data[28], data[29]]));
    let mut at = HEADER;
    let mut out: Vec<Kept> = Vec::with_capacity(count);
    let extent = || "extras sidecar extent".to_string();
    for _ in 0..count {
        let head = data.get(at..at + 3).ok_or_else(extent)?;
        at += 3;
        let index = usize::from(u16::from_le_bytes([head[0], head[1]]));
        let present = head[2];
        if present == 0 || present & !known != 0 || out.last().is_some_and(|k| k.index >= index) {
            return Err("invalid extras sidecar record".into());
        }
        // re855: a later-story entry holds the story bytes only.
        if index >= LATER && (version == 1 || present != STORY) {
            return Err("invalid extras sidecar later story".into());
        }
        let mut items = Vec::new();
        if present & ITEMS != 0 {
            let n = usize::from(*data.get(at).ok_or_else(extent)?);
            at += 1;
            if n == 0 {
                return Err("invalid extras sidecar items".into());
            }
            for _ in 0..n {
                let e = data.get(at..at + 7).ok_or_else(extent)?;
                at += 7;
                let item = Item::decode(u32::from_le_bytes(e[1..5].try_into().unwrap()))?;
                let count = u16::from_le_bytes([e[5], e[6]]);
                // A slot a Gobbiebag added holds any item.
                if (!item.kept_beside() && !beyond_main(e[0])) || count == 0 {
                    return Err("invalid extras sidecar item".into());
                }
                items.push((e[0], item, count));
            }
        }
        let titles = if present & TITLES != 0 {
            let (t, used) = Titles::decode(data.get(at..).ok_or_else(extent)?)?;
            at += used;
            Some(t)
        } else {
            None
        };
        let mut equipped = Vec::new();
        if present & EQUIPPED != 0 {
            let n = usize::from(*data.get(at).ok_or_else(extent)?);
            at += 1;
            if n == 0 {
                return Err("invalid extras sidecar equipment".into());
            }
            for _ in 0..n {
                let e = data.get(at..at + 5).ok_or_else(extent)?;
                at += 5;
                let slot = Slot::decode(e[0])?;
                let item = Item::decode(u32::from_le_bytes(e[1..5].try_into().unwrap()))?;
                if slot == Slot::Main
                    || !items
                        .iter()
                        .any(|k| k.1 == item && (item.kept_beside() || beyond_main(k.0)))
                {
                    return Err("invalid extras sidecar equipped item".into());
                }
                equipped.push((slot, item));
            }
        }
        let claimed = if present & CLAIMED != 0 {
            let b = data.get(at..at + 8).ok_or_else(extent)?;
            at += 8;
            let bits = u64::from_le_bytes(b.try_into().unwrap());
            if bits == 0 {
                return Err("invalid extras sidecar claims".into());
            }
            Claimed::from_bits(bits)
        } else {
            Claimed::default()
        };
        let story = if present & STORY != 0 {
            let b: [u8; STORY_SIZE] = data
                .get(at..at + STORY_SIZE)
                .ok_or_else(extent)?
                .try_into()
                .unwrap();
            at += STORY_SIZE;
            if b == [0; STORY_SIZE] {
                return Err("invalid extras sidecar story".into());
            }
            Some(b)
        } else {
            None
        };
        out.push(Kept {
            index,
            items,
            titles,
            equipped,
            claimed,
            story,
        });
    }
    if at != data.len() {
        return Err(extent());
    }
    Ok(out)
}

/// Before `main` is replaced by `bytes`: write (atomically) or remove its
/// sidecar. A failure is logged, never fatal.
pub fn write<'a>(main: &Path, bytes: &[u8], records: impl Iterator<Item = &'a Snapshot>) {
    let side = path(main);
    let result = match encode(bytes, records) {
        Some(sidecar) => SaveStore {
            zone: 0,
            path: side.clone(),
        }
        .replace_with(|file| file.write_all(&sidecar)),
        None => match fs::remove_file(&side) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                Err(format!("remove extras sidecar: {e}"))
            }
            _ => Ok(()),
        },
    };
    if let Err(error) = result {
        log::warn!(
            "Kept items and titles not kept beside {}: {error}",
            main.display()
        );
    }
}

/// After `main`'s `bytes` decoded into `records` (file order): give each
/// record the items and titles its sidecar keeps. An absent, stale or
/// damaged sidecar leaves the records as they are.
pub fn apply<'a>(main: &Path, bytes: &[u8], records: impl Iterator<Item = &'a mut Snapshot>) {
    let side = path(main);
    let Ok(file) = fs::File::open(&side) else {
        return;
    };
    let mut sidecar = Vec::new();
    if file
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut sidecar)
        .is_err()
    {
        return;
    }
    let kept = match decode(&sidecar, bytes) {
        Ok(kept) => kept,
        Err(error) => {
            log::info!("Ignoring {}: {error}", side.display());
            return;
        }
    };
    // re855: the later-story entries, by their record's index (re870: and
    // the wings entries).
    let (kept, later): (Vec<Kept>, Vec<Kept>) = kept.into_iter().partition(|k| k.index < LATER);
    let (later, wings): (Vec<Kept>, Vec<Kept>) = later.into_iter().partition(|k| k.index < WINGS);
    // re871: and the further story entries.
    let (wings, further): (Vec<Kept>, Vec<Kept>) =
        wings.into_iter().partition(|k| k.index < FURTHER);
    // re907: and the furthest story entries.
    let (further, beyond): (Vec<Kept>, Vec<Kept>) =
        further.into_iter().partition(|k| k.index < FURTHEST);
    // re906: and the nation entries (after the furthest story entries).
    let (beyond, nation): (Vec<Kept>, Vec<Kept>) =
        beyond.into_iter().partition(|k| k.index < NATION);
    // And the dusk entries (after the nation entries).
    let (nation, dusk): (Vec<Kept>, Vec<Kept>) = nation.into_iter().partition(|k| k.index < DUSK);
    // And the main weapon entries (after the dusk entries).
    let (dusk, weapons): (Vec<Kept>, Vec<Kept>) = dusk.into_iter().partition(|k| k.index < WEAPON);
    let mut weapons = weapons.into_iter().peekable();
    let mut dusk = dusk.into_iter().peekable();
    let mut kept = kept.into_iter().peekable();
    let mut later = later.into_iter().peekable();
    let mut wings = wings.into_iter().peekable();
    let mut further = further.into_iter().peekable();
    let mut beyond = beyond.into_iter().peekable();
    let mut nation = nation.into_iter().peekable();
    for (index, record) in records.enumerate() {
        let nations = nation
            .next_if(|k| k.index == NATION + index)
            .and_then(|k| k.story);
        let dusks = dusk
            .next_if(|k| k.index == DUSK + index)
            .and_then(|k| k.story);
        let held = weapons
            .next_if(|k| k.index == WEAPON + index)
            .and_then(|k| k.story);
        let grip = kept.peek().filter(|k| k.index == index).and_then(|k| {
            k.equipped
                .iter()
                .find(|(s, i)| *s == Slot::Sub && world_core::drop_gear::is_grip(*i))
                .map(|(_, i)| *i)
        });
        apply_record(
            record,
            index,
            &mut kept,
            &mut later,
            &mut wings,
            &mut further,
            &mut beyond,
        );
        // re906: the nation entry last, onto the record the others left.
        if let Some(n) = nations {
            let keys = record.key_items;
            let wotg = record.wotg.with_nation_story(n, &keys);
            record.data_mut().wotg = wotg;
        }
        // The dusk entry after the nation entry.
        if let Some(d) = dusks {
            apply_dusk(record, d);
        }
        // The main weapon entry last of all, into the hand of the bag the
        // record's own entry filled.
        if let Some(w) = held {
            apply_weapon(record, w, grip);
        }
    }
}

type Entries = std::iter::Peekable<std::vec::IntoIter<Kept>>;

/// One record's own, later-story, wings, further and furthest story entries.
fn apply_record(
    record: &mut Snapshot,
    index: usize,
    kept: &mut Entries,
    later: &mut Entries,
    wings: &mut Entries,
    further: &mut Entries,
    beyond: &mut Entries,
) {
    {
        let latest = later
            .next_if(|k| k.index == LATER + index)
            .and_then(|k| k.story);
        let wing = wings
            .next_if(|k| k.index == WINGS + index)
            .and_then(|k| k.story);
        let furthest = further
            .next_if(|k| k.index == FURTHER + index)
            .and_then(|k| k.story);
        let farthest = beyond
            .next_if(|k| k.index == FURTHEST + index)
            .and_then(|k| k.story);
        let Some(k) = kept.next_if(|k| k.index == index) else {
            return;
        };
        if !k.items.is_empty() {
            // A grip asks for the two-handed weapon a wardrobe gave.
            crate::mog_room::wear(record, &[Slot::Main]);
            let journey = record.journey;
            let career = record.career;
            let mut bag = record.inventory;
            bag.merge_beside(&k.items, journey);
            // re847: equipped kept items go back into their slots (when the
            // slot is free and the career may wear them).
            for (slot, item) in &k.equipped {
                if bag.equipped(*slot).is_none() {
                    let mut trial = bag;
                    if trial.equip_slot(*slot, Some(*item), career)
                        && trial.loadout.validate(trial, career).is_ok()
                    {
                        bag = trial;
                    }
                }
            }
            record.data_mut().inventory = bag;
            record.lower_mana();
        }
        if let Some(t) = k.titles {
            record.data_mut().titles = t;
        }
        record.data_mut().claimed = k.claimed;
        if let Some(s) = k.story {
            apply_story(record, s);
            if let Some(l) = latest {
                apply_latest(record, l);
                // re870: the wings entry, onto the progress the deeper
                // bytes left.
                if let Some(w) = wing {
                    let keys = record.key_items;
                    let wotg = record.wotg.with_wings_story(w, &keys);
                    record.data_mut().wotg = wotg;
                }
                // re871: the further story entry, onto the record the
                // deeper bytes left.
                if let Some(f) = furthest {
                    apply_further(record, f);
                    // re907: the furthest story entry, onto the record the
                    // further story entry left.
                    if let Some(f) = farthest {
                        apply_furthest(record, f);
                    }
                }
            }
        }
    }
}

/// re906 (tests): the sidecar `bytes` of `main` as a build before re906
/// rewrites it: the nation entries (the last ones) dropped, the count and
/// fingerprint redone.
#[cfg(test)]
pub fn encode_without_nation(main: &[u8], bytes: &[u8]) -> Option<Vec<u8>> {
    let kept = decode(bytes, main).ok()?;
    let n = kept.iter().filter(|k| k.index >= NATION).count();
    let data = &bytes[..bytes.len() - 8];
    let mut out = data[..data.len() - n * (3 + STORY_SIZE)].to_vec();
    let count = u16::from_le_bytes([out[28], out[29]]).checked_sub(n as u16)?;
    out[28..30].copy_from_slice(&count.to_le_bytes());
    let check = fingerprint(&out);
    out.extend_from_slice(&check.to_le_bytes());
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extras_bind_to_the_exact_main_bytes_and_refuse_damage() {
        let main = b"main save bytes".to_vec();
        let mut a = crate::save::tests::wave_a_sample();
        let mut titles = Titles::default();
        titles.earn(601);
        a.data_mut().titles = titles;
        let b = crate::save::tests::wave_a_sample();
        assert!(encode(&main, [&b].into_iter()).is_none());
        let bytes = encode(&main, [&b, &a].into_iter()).unwrap();
        let kept = decode(&bytes, &main).unwrap();
        assert_eq!(
            kept,
            vec![Kept {
                index: 1,
                items: vec![],
                titles: Some(titles),
                equipped: vec![],
                claimed: Claimed::default(),
                story: None,
            }]
        );
        assert!(decode(&bytes, b"other bytes").is_err());
        for i in 0..bytes.len() {
            let mut bad = bytes.clone();
            bad[i] ^= 1;
            assert!(decode(&bad, &main).is_err(), "byte {i}");
        }
        assert!(decode(&bytes[..bytes.len() - 1], &main).is_err());
        assert_eq!(
            path(Path::new("/s/character-00ab.journeys")),
            Path::new("/s/character-00ab.journeys.extras")
        );
    }

    /// re855: a record past what v120/v121 read gets a later-story entry
    /// after every record's own entry; the record's own story bytes hold
    /// what those builds validate (WotG 17 and SoA 2-5-2 at status 0).
    /// Their reader (version 2's presence and bytes, entries applied by
    /// record index) decodes the file and never applies the entry; this
    /// build gives the whole story back from the older readers' view.
    #[test]
    fn later_story_entries_follow_the_records_and_older_readers_skip_them() {
        use world_core::{key_items::KeyItem, soa, wotg};
        let main = b"main save bytes".to_vec();
        let plain = crate::save::tests::wave_a_sample();
        let mut a = crate::save::tests::wave_a_sample();
        a.data_mut().key_items.grant(KeyItem::PureWhiteFeather);
        a.data_mut().wotg = wotg::Progress::wings_seed(wotg::TRAITOR_IN_THE_MIDST, 0).unwrap();
        a.data_mut().soa = soa::Record::adoulin_seed(soa::BEHIND_THE_SLUICES).unwrap();
        let bytes = encode(&main, [&plain, &a].into_iter()).unwrap();
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 2);
        let kept = decode(&bytes, &main).unwrap();
        assert_eq!(
            kept.iter().map(|k| k.index).collect::<Vec<_>>(),
            [1, LATER + 1]
        );
        let v = world_core::crystal_war::VALOR_STORY_SIZE;
        let own = kept[0].story.unwrap();
        assert_eq!(
            own[v..],
            [wotg::LAST_EXTRAS, 0, soa::LAST_EXTRAS, 0],
            "what v120/v121 read"
        );
        let entry = &kept[1];
        assert!(entry.items.is_empty() && entry.titles.is_none() && entry.equipped.is_empty());
        assert!(entry.claimed.is_empty());
        let later = entry.story.unwrap();
        assert_eq!(later[..v], [0; 8]);
        assert_eq!(
            later[v..],
            [wotg::TRAITOR_IN_THE_MIDST, 0, soa::BEHIND_THE_SLUICES, 0]
        );
        // The v120/v121 reader's rules: the presence bits are version 2's
        // and it applies entries by record index only (two records here).
        assert!(kept
            .iter()
            .all(|k| k.story.is_some() && k.story != Some([0; STORY_SIZE])));
        let older_applies: Vec<usize> = kept.iter().map(|k| k.index).filter(|i| *i < 2).collect();
        assert_eq!(older_applies, [1]);
        // From the older readers' view (`.coalition`: WotG 15, SoA 2-5-1):
        // the story bytes, then the entry, give everything back.
        let mut older = a.clone();
        older.data_mut().wotg = wotg::Progress::wings_seed(wotg::CROSSROADS_OF_TIME, 0).unwrap();
        older.data_mut().soa =
            soa::Record::adoulin_seed(soa::THE_CELENNIA_MEMORIAL_LIBRARY).unwrap();
        apply_story(&mut older, own);
        assert_eq!(
            older.wotg.mission(&older.key_items),
            wotg::NORTHLAND_EXPOSURE
        );
        assert_eq!(older.soa.mission(), soa::FOR_WHOM_DO_WE_TOIL);
        apply_latest(&mut older, later);
        assert_eq!((older.wotg, older.soa), (a.wotg, a.soa));
        // A damaged entry is refused with the file; a later-story entry
        // with any other presence is refused.
        let mut bad = bytes.clone();
        let at = bytes.len() - 8 - STORY_SIZE - 1;
        assert_eq!(bad[at], STORY);
        bad[at] = STORY | TITLES;
        let check = fingerprint(&bad[..bad.len() - 8]);
        let n = bad.len();
        bad[n - 8..].copy_from_slice(&check.to_le_bytes());
        assert!(decode(&bad, &main).is_err());
    }

    /// re855: the previous format (v120/v121's `.extras` version 2: a
    /// record's story bytes, no later-story entry) still reads and applies
    /// as before; this build writes those same bytes for such a record.
    #[test]
    fn version_two_story_bytes_without_a_later_entry_still_read() {
        use world_core::{key_items::KeyItem, soa, wotg};
        let main = b"main save bytes".to_vec();
        let mut body = Vec::new();
        body.extend_from_slice(MAGIC);
        body.extend_from_slice(&2u32.to_le_bytes());
        body.extend_from_slice(&(main.len() as u64).to_le_bytes());
        body.extend_from_slice(&fingerprint(&main).to_le_bytes());
        body.extend_from_slice(&1u16.to_le_bytes());
        body.extend_from_slice(&0u16.to_le_bytes());
        body.push(STORY);
        body.extend_from_slice(&[0; 8]);
        body.extend_from_slice(&[wotg::NORTHLAND_EXPOSURE, 0, soa::FOR_WHOM_DO_WE_TOIL, 0]);
        let check = fingerprint(&body);
        body.extend_from_slice(&check.to_le_bytes());
        let kept = decode(&body, &main).unwrap();
        assert_eq!(kept.len(), 1);
        let mut r = crate::save::tests::wave_a_sample();
        r.data_mut().key_items.grant(KeyItem::PureWhiteFeather);
        r.data_mut().wotg = wotg::Progress::wings_seed(wotg::CROSSROADS_OF_TIME, 0).unwrap();
        r.data_mut().soa = soa::Record::adoulin_seed(soa::THE_CELENNIA_MEMORIAL_LIBRARY).unwrap();
        apply_story(&mut r, kept[0].story.unwrap());
        assert_eq!(r.wotg.mission(&r.key_items), wotg::NORTHLAND_EXPOSURE);
        assert_eq!(
            (r.soa.mission(), r.soa.status()),
            (soa::FOR_WHOM_DO_WE_TOIL, 0)
        );
        assert_eq!(latest(&r), None);
        assert_eq!(encode(&main, [&r].into_iter()).unwrap(), body);
    }
}
