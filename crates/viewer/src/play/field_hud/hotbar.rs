//! re820: the Modern interface's hotbar: ten slots on keys 1..9 and 0,
//! each holding an entry of the field action lists (spells, songs, job
//! abilities, weapon skills, pet commands, emotes, Trust) or an item.
//! re826: four sets of ten (Ctrl+1..4, Right Trigger + Left Trigger, or the
//! set shield on the bar), live readiness and recasts on every slot, and the
//! pointer (a click on a slot is its digit).
//!
//! **No new gameplay.** Running a slot replays exactly what the player
//! would do by hand: an action slot opens its list, chooses the row and
//! confirms it through [`PlayState::field_list_key`] (so the same
//! readiness, recast, cost and sub-target rules apply and the same sounds
//! play); an item slot chooses the item and uses it through the item
//! window's own path. An empty slot leaves its digit to its Classic meaning.
//! The readiness drawn (dimmed when the engine would refuse, the recast
//! pie) reads the same blockers and timers the lists show.
//!
//! Assigning: while a field action list or the item window is open, a
//! digit places the highlighted entry on that slot of the shown set; the
//! same entry on the same slot again clears it. A right click on a row of
//! those lists places it on the first empty slot, and a right click on a
//! slot clears it. While the bar is locked ([`PlayState::hotbar_toggle_lock`],
//! the padlock beside the set) none of this changes a slot.
//!
//! **Per job.** Every main job has its own bar ([`job_path`]): its file
//! stands beside the character's own. A job seen for the first time starts
//! with a copy of the character's own bar (the one every job shared before).
//!
//! **Classic (ENGINE-AUTHORED).** The same bar, sets and file serve the
//! Classic interface while its "Classic hotbar" setting is on (the
//! default), drawn on the client's window theme (`ui::game`). There the
//! digits behave as in Modern; the sets switch with Shift+Up/Down or the
//! bar's set arrows, because Ctrl+1..0 are the macros' Ctrl row in Classic.
//! An empty slot still leaves its digit to the fixed action keys (1 Salve,
//! 2 Cure...), so nothing a Classic player pressed before changes until a
//! slot is filled.
//!
//! **Storage (viewer-side, per character).** The slots are presentation
//! preference, not progress, so they live beside `settings.toml` in the
//! save root as `character-<id>.hotbar` (`<id>` the FNV-1a hash of the
//! character's name, as the launcher's field-spawn markers), a small text
//! file written only when the player changes a slot or the set and only by
//! launches that save settings. No save record, journal or verifier fixture
//! reads it; a missing, unreadable or invalid file gives an empty bar.
//! Version 2 (re826) adds `set = N` (the shown set) and `S.D` keys for sets
//! 2..4; set 1 keeps re820's plain `D` keys, so a version 1 file reads as
//! set 1 unchanged. (An re820 build reading a version 2 file ignores it and
//! shows an empty bar.) A locked bar's file has the comment line
//! `#! locked`, which older builds skip.
use super::*;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Slots on the bar.
pub const SLOTS: usize = 10;
/// re826: hotbar sets.
pub const SETS: usize = 4;
/// Ticks the "Hotbar N: ..." line stays after a change.
const HINT_TICKS: u64 = 300;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    List {
        list: ListKind,
        id: u16,
    },
    Item(u32),
    /// One shot, as Abilities > Ranged Attack and `/ra`.
    Ranged,
}
/// What the ranged attack's slot is called.
const RANGED: &str = "Ranged Attack";

/// One set of ten slots.
pub type Set = [Option<(Slot, String)>; SLOTS];

/// re826: every set and the one shown.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bar {
    pub sets: [Set; SETS],
    /// The Ctrl and the Alt row over the bar (Modern): their own slots,
    /// the same under every set.
    pub rows: [Set; 2],
    pub shown: usize,
    /// No slot is placed or cleared until the lock is opened.
    pub locked: bool,
    /// The slots of set 1 emptied by the player: their digit's fixed action
    /// neither shows nor runs.
    pub blank: [bool; SLOTS],
}

/// The Ctrl and the Alt row's lines in the file (`#! ctrl.1 = "..."`):
/// comments to older builds.
const ROW_LINES: [&str; 2] = ["#! ctrl.", "#! alt."];
/// Every slot of the bar: the shown set's ten, the Ctrl row's (10..20) and
/// the Alt row's (20..30).
pub const ALL_SLOTS: usize = 3 * SLOTS;

/// The line of a locked bar's file.
const LOCKED: &str = "#! locked";
/// The line of an emptied slot of set 1 (`#! blank.1`): a comment to older
/// builds.
const BLANK: &str = "#! blank.";

#[derive(Default)]
pub struct Hotbar {
    /// The bar answers keys and is drawn: Modern, or Classic with its
    /// setting on.
    pub(in crate::play) enabled: bool,
    /// re820: the Modern interface is on.
    modern: bool,
    /// The Classic hotbar setting (only read while Classic is on).
    classic: bool,
    /// The Ctrl and Alt rows are drawn and answer their keys (Modern only).
    rows: bool,
    bar: Bar,
    /// Slots filled and emptied since the start (the guided tutorial).
    pub(in crate::play) changes: (u32, u32),
    /// The character's own file, and the main job whose bar is shown.
    store: Option<PathBuf>,
    job: Option<u8>,
    loaded: Option<(Option<PathBuf>, Option<u8>)>,
    hint: Option<(String, u64)>,
    /// The longest recast seen per slot of the shown set (the pie's full
    /// turn).
    peak: Cell<[u32; ALL_SLOTS]>,
    /// re826: the same for the open list's rows, by row id.
    list_peak: RefCell<HashMap<u16, u32>>,
}

fn list_id(list: ListKind) -> &'static str {
    match list {
        ListKind::White => "white",
        ListKind::Black => "black",
        ListKind::Songs => "songs",
        ListKind::Summoning => "summoning",
        ListKind::Ninjutsu => "ninjutsu",
        ListKind::Blue => "blue",
        ListKind::Emotes => "emotes",
        ListKind::JobAbilities => "abilities",
        ListKind::WeaponSkills => "weaponskills",
        ListKind::Pet => "pet",
        ListKind::Trust => "trust",
        ListKind::Geomancy => "geomancy",
    }
}
const LISTS: [ListKind; 12] = [
    ListKind::White,
    ListKind::Black,
    ListKind::Songs,
    ListKind::Summoning,
    ListKind::Ninjutsu,
    ListKind::Blue,
    ListKind::Emotes,
    ListKind::JobAbilities,
    ListKind::WeaponSkills,
    ListKind::Pet,
    ListKind::Trust,
    ListKind::Geomancy,
];
fn list_title(list: ListKind) -> &'static str {
    match list {
        ListKind::White => "White Magic",
        ListKind::Black => "Black Magic",
        ListKind::Songs => "Songs",
        ListKind::Summoning => "Summoning Magic",
        ListKind::Ninjutsu => "Ninjutsu",
        ListKind::Blue => "Blue Magic",
        ListKind::Emotes => "Emotes",
        ListKind::JobAbilities => "Job Abilities",
        ListKind::WeaponSkills => "Weapon Skills",
        ListKind::Pet => "Pet Commands",
        ListKind::Trust => "Trust",
        ListKind::Geomancy => "Geomancy",
    }
}
/// The command menu entry that opens a list (its parent for Escape).
fn list_parent(list: ListKind) -> (MenuKind, usize) {
    match list {
        ListKind::White => (MenuKind::Magic, 1),
        ListKind::Black => (MenuKind::Magic, 2),
        ListKind::Songs => (MenuKind::Magic, 3),
        ListKind::Ninjutsu => (MenuKind::Magic, 4),
        ListKind::Summoning => (MenuKind::Magic, 5),
        ListKind::Blue => (MenuKind::Magic, 6),
        ListKind::JobAbilities => (MenuKind::Abilities, 2),
        ListKind::WeaponSkills => (MenuKind::Abilities, 3),
        ListKind::Pet => (MenuKind::Abilities, 6),
        ListKind::Emotes => (MenuKind::Social, 9),
        ListKind::Trust => (MenuKind::Magic, 8),
        ListKind::Geomancy => (MenuKind::Magic, 7),
    }
}

/// The slot a digit key stands for (1..9, then 0 as the tenth).
pub fn digit_slot(key: KeyCode) -> Option<usize> {
    Some(match key {
        KeyCode::Digit1 => 0,
        KeyCode::Digit2 => 1,
        KeyCode::Digit3 => 2,
        KeyCode::Digit4 => 3,
        KeyCode::Digit5 => 4,
        KeyCode::Digit6 => 5,
        KeyCode::Digit7 => 6,
        KeyCode::Digit8 => 7,
        KeyCode::Digit9 => 8,
        KeyCode::Digit0 => 9,
        _ => return None,
    })
}

/// The digit key of a slot (0 -> 1, .., 9 -> 0).
pub fn slot_digit(index: usize) -> Option<KeyCode> {
    [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
        KeyCode::Digit8,
        KeyCode::Digit9,
        KeyCode::Digit0,
    ]
    .get(index)
    .copied()
}

/// The hotbar file of a character in a save root.
pub fn store_path(root: &Path, name: &str) -> PathBuf {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in name.bytes() {
        h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    }
    root.join(format!("character-{h:016x}.hotbar"))
}

/// The hotbar file of main job `job` beside the character's own `store`.
pub fn job_path(store: &Path, job: u8) -> PathBuf {
    store.with_extension(format!("job{job:02}.hotbar"))
}

fn entry_text(slot: &Slot, label: &str) -> String {
    let label: String = label
        .chars()
        .filter(|c| !c.is_control() && *c != '"')
        .take(48)
        .collect();
    match slot {
        Slot::List { list, id } => format!("{} {id} {label}", list_id(*list)),
        Slot::Item(id) => format!("item {id} {label}"),
        Slot::Ranged => format!("ranged 0 {label}"),
    }
}

/// The file's text for these sets (version 2).
pub fn serialize(bar: &Bar) -> String {
    let mut out = String::from(
        "# Tears of Altana Offline Modern hotbar: presentation preference, never part of a save.\nversion = 2\n",
    );
    if bar.locked {
        out.push_str(LOCKED);
        out.push('\n');
    }
    out.push_str(&format!("set = {}\n", bar.shown.min(SETS - 1) + 1));
    for (tag, row) in ROW_LINES.iter().zip(&bar.rows) {
        for (i, slot) in row.iter().enumerate() {
            if let Some((slot, label)) = slot {
                out.push_str(&format!(
                    "{tag}{} = \"{}\"\n",
                    (i + 1) % SLOTS,
                    entry_text(slot, label)
                ));
            }
        }
    }
    for (i, _) in bar.blank.iter().enumerate().filter(|(_, b)| **b) {
        out.push_str(&format!("{BLANK}{}\n", (i + 1) % SLOTS));
    }
    for (k, set) in bar.sets.iter().enumerate() {
        for (i, slot) in set.iter().enumerate() {
            let Some((slot, label)) = slot else {
                continue;
            };
            let value = entry_text(slot, label);
            let digit = (i + 1) % SLOTS;
            if k == 0 {
                out.push_str(&format!("{digit} = \"{value}\"\n"));
            } else {
                out.push_str(&format!("{}.{digit} = \"{value}\"\n", k + 1));
            }
        }
    }
    out
}

/// A slot's value in the file (`"white 1 Cure"`).
fn entry(value: &str) -> Option<(Slot, String)> {
    let value = value.strip_prefix('"')?.strip_suffix('"')?;
    let mut parts = value.splitn(3, ' ');
    let kind = parts.next()?;
    let id = parts.next()?;
    let label = parts.next().unwrap_or("").to_string();
    let slot = if kind == "item" {
        Slot::Item(id.parse().ok()?)
    } else if kind == "ranged" {
        Slot::Ranged
    } else {
        let id = id.parse().ok()?;
        let list = LISTS.into_iter().find(|l| list_id(*l) == kind)?;
        // Geomancy stood in the White Magic list before it had its own.
        let geomancy = super::super::admitted_jobs::magic_category(id) == Some(7);
        Slot::List {
            list: match list {
                ListKind::White if geomancy => ListKind::Geomancy,
                list => list,
            },
            id,
        }
    };
    Some((slot, label))
}

/// The slot index of a digit in the file (1..9, 0 the tenth).
fn digit_index(digit: &str) -> Option<usize> {
    let digit: usize = digit.parse().ok().filter(|d| *d <= 9)?;
    Some((digit + SLOTS - 1) % SLOTS)
}

/// The sets from a file's text (version 1 or 2); any malformed line voids
/// the file.
pub fn parse(text: &str) -> Result<Bar, String> {
    let mut bar = Bar::default();
    let mut version = None;
    let mut entries = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line == LOCKED {
            bar.locked = true;
        }
        if let Some(index) = line.strip_prefix(BLANK).and_then(digit_index) {
            bar.blank[index] = true;
        }
        // The Ctrl and Alt rows' slots; a damaged one is left empty.
        if let Some((row, rest)) = ROW_LINES
            .iter()
            .enumerate()
            .find_map(|(row, tag)| Some((row, line.strip_prefix(tag)?)))
        {
            if let Some((digit, value)) = rest.split_once('=') {
                if let Some(index) = digit_index(digit.trim()) {
                    bar.rows[row][index] = entry(value.trim());
                }
            }
        }
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let bad = || format!("line {}: unreadable", n + 1);
        let (key, value) = line.split_once('=').ok_or_else(bad)?;
        let (key, value) = (key.trim(), value.trim());
        if key == "version" {
            if value != "1" && value != "2" {
                return Err(format!("version {value} is not supported"));
            }
            version = Some(value == "2");
            continue;
        }
        entries.push((n, key.to_string(), value.to_string()));
    }
    let Some(v2) = version else {
        return Err("no version line".into());
    };
    for (n, key, value) in entries {
        let bad = || format!("line {}: unreadable", n + 1);
        if key == "set" && v2 {
            let set: usize = value.parse().map_err(|_| bad())?;
            if !(1..=SETS).contains(&set) {
                return Err(bad());
            }
            bar.shown = set - 1;
            continue;
        }
        let (set, digit) = match key.split_once('.') {
            Some((s, d)) if v2 => {
                let s: usize = s.parse().map_err(|_| bad())?;
                if !(1..=SETS).contains(&s) {
                    return Err(bad());
                }
                (s - 1, d)
            }
            Some(_) => return Err(bad()),
            None => (0, key.as_str()),
        };
        let digit: usize = digit.parse().map_err(|_| bad())?;
        if digit > 9 {
            return Err(bad());
        }
        let index = (digit + SLOTS - 1) % SLOTS;
        bar.sets[set][index] = Some(entry(&value).ok_or_else(bad)?);
    }
    Ok(bar)
}

/// "Ready in 12s" in an engine detail line, in ticks.
fn ready_in(details: &[String]) -> u32 {
    details
        .iter()
        .find_map(|d| {
            let at = d.find("Ready in ")? + "Ready in ".len();
            let digits: String = d[at..].chars().take_while(char::is_ascii_digit).collect();
            digits.parse::<u32>().ok()
        })
        // An SP ability waits an hour of the two its older record writes.
        .map_or(0, |s| world_core::ability_wait::special_left(s * 60))
}

/// The seconds left beside the name of every row not ready yet.
pub(super) fn name_recasts(play: &PlayState, kind: ListKind, rows: &mut [ui::field::ActionRow]) {
    let probe = Probe::new(play);
    for row in rows {
        let (left, _) = probe.ready(kind, row.id);
        if left > 0 {
            row.label = format!("{} ({}s)", row.label, left.div_ceil(60));
        }
    }
}

impl Hotbar {
    fn load(&mut self) {
        let wanted = (self.store.clone(), self.job);
        if self.loaded.as_ref() == Some(&wanted) {
            return;
        }
        // Without a file the bar of a launch that saves nothing stays.
        let first = self.loaded.is_none();
        self.loaded = Some(wanted);
        self.peak.set([0; ALL_SLOTS]);
        let Some(store) = &self.store else {
            if first {
                self.bar = Bar::default();
            }
            return;
        };
        let own = self.job.map(|job| job_path(store, job));
        // The job's own bar, else (its first time) the character's.
        self.bar = own
            .iter()
            .chain([store])
            .find_map(|path| match std::fs::read_to_string(path) {
                Ok(text) => match parse(&text) {
                    Ok(bar) => Some(bar),
                    Err(e) => {
                        log::warn!("hotbar {} ignored: {e}", path.display());
                        Some(Bar::default())
                    }
                },
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
                Err(e) => {
                    log::warn!("hotbar {} unreadable: {e}", path.display());
                    Some(Bar::default())
                }
            })
            .unwrap_or_default();
    }
    /// The file the shown bar is kept in.
    fn file(&self) -> Option<PathBuf> {
        let store = self.store.as_ref()?;
        Some(
            self.job
                .map_or_else(|| store.clone(), |job| job_path(store, job)),
        )
    }
    fn save(&self) {
        let Some(path) = self.file() else {
            return;
        };
        let temp = path.with_extension("hotbar.tmp");
        let result = std::fs::write(&temp, serialize(&self.bar))
            .and_then(|()| std::fs::rename(&temp, &path));
        if let Err(e) = result {
            log::warn!("hotbar not saved to {}: {e}", path.display());
        }
    }
    fn shown(&self) -> &Set {
        &self.bar.sets[self.bar.shown.min(SETS - 1)]
    }
    fn shown_mut(&mut self) -> &mut Set {
        &mut self.bar.sets[self.bar.shown.min(SETS - 1)]
    }
    /// Whether the Ctrl and Alt rows are up.
    fn rows_up(&self) -> bool {
        self.rows && self.modern
    }
    /// Slot `index` of [`ALL_SLOTS`].
    fn slot(&self, index: usize) -> Option<&(Slot, String)> {
        match index {
            0..SLOTS => self.shown()[index].as_ref(),
            SLOTS..ALL_SLOTS => self.bar.rows[index / SLOTS - 1][index % SLOTS].as_ref(),
            _ => None,
        }
    }
    fn slot_mut(&mut self, index: usize) -> &mut Option<(Slot, String)> {
        if index < SLOTS {
            &mut self.shown_mut()[index]
        } else {
            &mut self.bar.rows[index / SLOTS - 1][index % SLOTS]
        }
    }
    /// How a hint names a slot: "Hotbar 2-1", "Ctrl+1", "Alt+1".
    fn slot_name(&self, index: usize) -> String {
        let key = (index + 1) % SLOTS;
        match index / SLOTS {
            0 => format!("Hotbar {}-{key}", self.bar.shown + 1),
            1 => format!("Ctrl+{key}"),
            _ => format!("Alt+{key}"),
        }
    }
}

/// re826: the readiness of list entries, the expensive lists built once
/// per frame (the same rows the lists show).
struct Probe<'a> {
    play: &'a PlayState,
    abilities: std::cell::OnceCell<Vec<ui::game::AbilityChoice>>,
    admitted: std::cell::OnceCell<Vec<ui::game::AbilityChoice>>,
    weapon_skills: std::cell::OnceCell<Vec<ui::game::WeaponSkillChoice>>,
    trust: std::cell::OnceCell<Vec<ui::field::ActionRow>>,
}

impl<'a> Probe<'a> {
    fn new(play: &'a PlayState) -> Self {
        Self {
            play,
            abilities: Default::default(),
            admitted: Default::default(),
            weapon_skills: Default::default(),
            trust: Default::default(),
        }
    }
    /// Remaining recast in ticks and whether the engine refuses it now.
    fn ready(&self, list: ListKind, id: u16) -> (u32, bool) {
        let play = self.play;
        match list {
            ListKind::Emotes => (0, false),
            ListKind::White | ListKind::Black => {
                if let Ok(spell) = world_core::spellbook::Spell::decode(id) {
                    let friend = if spell.friendly() {
                        play.magic_friend()
                    } else {
                        None
                    };
                    let blocked =
                        !play.online() || play.real_spell_blocker_for(spell, friend).is_some();
                    (u32::from(play.effective_spell_recast(spell)), blocked)
                } else {
                    let rows = self.admitted.get_or_init(|| play.admitted_job_rows());
                    rows.iter()
                        .find(|r| r.id == id)
                        .map_or((0, false), |r| (ready_in(&r.details), r.blocker.is_some()))
                }
            }
            ListKind::WeaponSkills => {
                let rows =
                    self.weapon_skills.get_or_init(
                        || match world_core::weapon_skills::Id::from_id(id) {
                            Ok(first) => match play.weapon_skills_modal_for(first) {
                                ui::game::Modal::WeaponSkills { rows, .. } => rows,
                                _ => Vec::new(),
                            },
                            Err(_) => Vec::new(),
                        },
                    );
                rows.iter()
                    .find(|r| r.id == id)
                    .map_or((0, false), |r| (0, r.blocker.is_some()))
            }
            ListKind::Trust => {
                let rows = self.trust.get_or_init(|| play.trust_action_list().rows);
                rows.iter().find(|r| r.id == id).map_or((0, false), |r| {
                    (0, r.blocker.is_some() && !r.label.ends_with("(in party)"))
                })
            }
            _ => {
                let rows = self
                    .abilities
                    .get_or_init(|| match play.abilities_modal_for(id) {
                        ui::game::Modal::Abilities { rows, .. } => rows,
                        _ => Vec::new(),
                    });
                let ability = world_core::job_abilities::Ability::EVERY
                    .into_iter()
                    .find(|a| *a as u16 == id);
                rows.iter().find(|r| r.id == id).map_or((0, false), |r| {
                    let remaining = ability.map_or_else(
                        || ready_in(&r.details),
                        |a| u32::from(play.tactical.abilities.recast(0, a)),
                    );
                    (remaining, r.blocker.is_some())
                })
            }
        }
    }
}

impl PlayState {
    /// The spell or ability of that name in the player's own lists, and how
    /// long it still takes (ticks).
    pub(in crate::play) fn action_recast(&mut self, wanted: &str) -> Option<(String, u32)> {
        for list in LISTS {
            if matches!(list, ListKind::Emotes | ListKind::WeaponSkills) {
                continue;
            }
            let rows = self.macro_rows(list);
            let row = rows
                .into_iter()
                .find(|r| crate::macros::label_matches(&r.label, wanted));
            if let Some(row) = row {
                let left = Probe::new(self).ready(list, row.id).0;
                return Some((row.label, left));
            }
        }
        None
    }
    /// re820: the Modern interface is on (`store`: this character's hotbar
    /// file, `None` when this launch saves no settings).
    pub fn set_modern_ui(&mut self, enabled: bool, store: Option<PathBuf>) {
        self.hotbar.modern = enabled;
        self.hotbar.enabled = enabled || self.hotbar.classic;
        if self.hotbar.store != store {
            self.hotbar.store = store;
        }
        self.hotbar.job = self.career.main().map(|job| job as u8);
        self.hotbar.load();
    }
    pub fn modern_ui(&self) -> bool {
        self.hotbar.modern
    }
    /// The Classic interface's hotbar setting (the same bar and file as
    /// Modern's; ignored while Modern is on, which always has its bar).
    pub fn set_classic_hotbar(&mut self, on: bool) {
        self.hotbar.classic = on;
        self.hotbar.enabled = self.hotbar.modern || on;
    }
    /// Whether the bar's slots are locked.
    pub fn hotbar_locked(&self) -> bool {
        self.hotbar.bar.locked
    }
    /// The padlock beside the bar: lock or unlock its slots (kept with the
    /// job's bar).
    pub fn hotbar_toggle_lock(&mut self) {
        self.hotbar.bar.locked = !self.hotbar.bar.locked;
        self.hotbar.save();
        self.hotbar.hint = Some((
            if self.hotbar.bar.locked {
                "Hotbar locked"
            } else {
                "Hotbar unlocked"
            }
            .into(),
            self.clock.ticks(),
        ));
        self.hud_nav.sounds.push(UiSound::Confirm);
    }
    /// Says why a locked bar keeps its slots; false when it is open.
    fn hotbar_refuses(&mut self) -> bool {
        if !self.hotbar.bar.locked {
            return false;
        }
        self.hotbar.hint = Some((
            "The hotbar is locked: click its padlock to change it".into(),
            self.clock.ticks(),
        ));
        self.hud_nav.sounds.push(UiSound::Error);
        true
    }
    /// Whether slot `index` is one of set 1's, whose digits have a fixed
    /// action.
    fn hotbar_fixed(&self, index: usize) -> bool {
        self.hotbar.bar.shown == 0 && index < SLOTS
    }
    /// Whether the player emptied slot `index` (of set 1, shown).
    fn hotbar_blank(&self, index: usize) -> bool {
        self.hotbar_fixed(index)
            && self.hotbar.bar.blank[index]
            && self.hotbar.slot(index).is_none()
    }
    /// A right click on a slot: empty it, its digit's fixed action included;
    /// on a slot of set 1 emptied before, the fixed action comes back.
    /// False for another empty slot.
    pub fn hotbar_clear_slot(&mut self, index: usize) -> bool {
        if !self.hotbar.enabled {
            return false;
        }
        let Some((slot, label)) = self.hotbar.slot(index).cloned() else {
            if !self.hotbar_fixed(index) {
                return false;
            }
            if self.hotbar_refuses() {
                return true;
            }
            let blank = !self.hotbar.bar.blank[index];
            self.hotbar.bar.blank[index] = blank;
            if blank {
                self.hotbar.changes.1 += 1;
            }
            let name = self.hotbar.slot_name(index);
            let told = if blank {
                "cleared (right click again brings its usual action back)"
            } else {
                "its usual action is back"
            };
            self.hotbar.hint = Some((format!("{name}: {told}"), self.clock.ticks()));
            self.hotbar.save();
            self.hud_nav.sounds.push(UiSound::Confirm);
            return true;
        };
        // The entry on its own slot again clears it.
        self.assign_hotbar(index, slot, label);
        true
    }
    fn assign_hotbar(&mut self, index: usize, slot: Slot, label: String) {
        if self.hotbar_refuses() {
            return;
        }
        let now = self.clock.ticks();
        let name = self.hotbar.slot_name(index);
        let fixed = self.hotbar_fixed(index);
        let place = self.hotbar.slot_mut(index);
        let told = if place.as_ref().is_some_and(|s| s.0 == slot) {
            *place = None;
            format!("{name}: cleared")
        } else {
            *place = Some((slot, label.clone()));
            format!("{name}: {label}")
        };
        if self.hotbar.slot(index).is_some() {
            self.hotbar.changes.0 += 1;
        } else {
            self.hotbar.changes.1 += 1;
        }
        if fixed {
            self.hotbar.bar.blank[index] = self.hotbar.bar.sets[0][index].is_none();
        }
        self.hotbar.hint = Some((told, now));
        let mut peak = self.hotbar.peak.get();
        peak[index] = 0;
        self.hotbar.peak.set(peak);
        self.hotbar.save();
        self.hud_nav.sounds.push(UiSound::Confirm);
    }

    /// re826: show hotbar set `set` (0-based); false while no hotbar is
    /// shown.
    pub fn hotbar_select_set(&mut self, set: usize) -> bool {
        if !self.hotbar.enabled || set >= SETS {
            return false;
        }
        if self.hotbar.bar.shown != set {
            self.hotbar.bar.shown = set;
            let mut peak = self.hotbar.peak.get();
            peak[..SLOTS].fill(0);
            self.hotbar.peak.set(peak);
            self.hotbar.save();
            self.hud_nav.sounds.push(UiSound::Cursor);
        }
        self.hotbar.hint = Some((format!("Hotbar set {}", set + 1), self.clock.ticks()));
        true
    }
    /// re826: the next (or previous) hotbar set.
    pub fn hotbar_cycle_set(&mut self, forward: bool) -> bool {
        let at = self.hotbar.bar.shown;
        let next = if forward {
            (at + 1) % SETS
        } else {
            (at + SETS - 1) % SETS
        };
        self.hotbar_select_set(next)
    }
    pub fn hotbar_set(&self) -> usize {
        self.hotbar.bar.shown
    }

    /// Digits while the hotbar is shown (Modern, or Classic with its
    /// setting): assign from an open list or the item window, or run a
    /// slot in the field. `None` leaves the key to its usual meaning (an
    /// empty slot keeps the Classic action key).
    pub(in crate::play) fn hotbar_key(&mut self, key: KeyCode) -> Option<KeyAction> {
        if !self.hotbar.enabled || self.chat.open() || self.pause_menu.is_some() {
            return None;
        }
        self.hotbar_press(digit_slot(key)?)
    }
    /// The Ctrl and Alt rows (Modern): drawn over the bar, their slots on
    /// Ctrl+1..0 and Alt+1..0.
    pub fn set_hotbar_rows(&mut self, on: bool) {
        self.hotbar.rows = on;
    }
    /// Ctrl+digit or Alt+digit while the rows are up: assign or run that
    /// row's slot. False leaves the keys to what they do without the rows
    /// (an empty slot does too): the hotbar sets and the macros.
    pub fn hotbar_row_key(&mut self, alt: bool, key: KeyCode) -> bool {
        digit_slot(key).is_some_and(|i| self.hotbar_row_press((1 + usize::from(alt)) * SLOTS + i))
    }
    /// The same for a click on that slot.
    pub fn hotbar_row_press(&mut self, index: usize) -> bool {
        self.hotbar.enabled
            && self.hotbar.rows_up()
            && (SLOTS..ALL_SLOTS).contains(&index)
            && !self.chat.open()
            && self.pause_menu.is_none()
            && self.hotbar_press(index).is_some()
    }
    /// Slot `index` pressed: assign from an open list or the item window,
    /// or run it in the field.
    fn hotbar_press(&mut self, index: usize) -> Option<KeyAction> {
        if let Some(list) = self.hud_nav.list {
            if let Some(row) = self
                .field_action_list()
                .and_then(|l| l.rows.get(l.selected).cloned())
            {
                self.assign_hotbar(index, Slot::List { list, id: row.id }, row.label);
            }
            return Some(KeyAction::Handled);
        }
        if self.inventory_open && self.items.is_some() {
            if let Some(entry) = self.selected_entry() {
                let label = self.hotbar_item_label(entry);
                self.assign_hotbar(index, Slot::Item(entry.item_id()), label);
            }
            return Some(KeyAction::Handled);
        }
        // The command menu's Ranged Attack row is placed as a list's row is.
        if self.on_ranged_row() {
            self.assign_hotbar(index, Slot::Ranged, RANGED.into());
            return Some(KeyAction::Handled);
        }
        if self.sub_target.is_some()
            || self.hud_context() != HudContext::World
            || self.game_modal().is_some()
        {
            return None;
        }
        if self.hotbar_blank(index) {
            return Some(KeyAction::Handled);
        }
        let (slot, label) = self.hotbar.slot(index).cloned()?;
        self.hud_nav.menu = None;
        match slot {
            Slot::List { list, id } => {
                self.run_hotbar_list(list, id, &label);
                self.use_on_target();
            }
            Slot::Item(id) => self.run_hotbar_item(id, &label),
            Slot::Ranged => {
                self.hud_nav.parents.clear();
                if !self.fire_ranged_request() {
                    self.hud_nav.sounds.push(UiSound::Error);
                }
            }
        }
        Some(KeyAction::Handled)
    }
    /// Whether the command menu's cursor is on Ranged Attack.
    fn on_ranged_row(&self) -> bool {
        self.hud_nav
            .menu
            .is_some_and(|(kind, focus)| super::entry(kind, focus) == super::Entry::Ranged)
    }
    /// A right click on a row of the command menu: Ranged Attack goes on the
    /// first empty slot. False for the other rows.
    pub fn hotbar_add_menu(&mut self, kind: MenuKind, element: usize) -> bool {
        if !self.hotbar.enabled || super::entry(kind, element) != super::Entry::Ranged {
            return false;
        }
        self.hotbar_place(Slot::Ranged, RANGED.into());
        true
    }
    /// How long until the next shot (ticks), and whether one is refused now.
    fn ranged_ready(&self) -> (u32, bool) {
        let left = if self.projectile.idle() {
            0
        } else {
            u32::from(self.projectile.remaining())
        };
        (left, self.fire_ranged_blocker().is_some())
    }

    /// Also the macros' list commands (`play::macro_play`).
    pub(in crate::play) fn run_hotbar_list(&mut self, list: ListKind, id: u16, label: &str) {
        if !self.owned_hud() {
            self.set_notice(Some(format!("{label}: the command menus are not loaded.")));
            self.hud_nav.sounds.push(UiSound::Error);
            return;
        }
        let (parent, focus) = list_parent(list);
        self.open_field_list(list, parent, focus);
        let row = self
            .field_action_list()
            .and_then(|l| l.rows.into_iter().find(|r| r.id == id));
        match row {
            Some(row) => {
                if let Some(shown) = self.game_modal() {
                    self.modal_input_with_storage(&shown, row.choose, None);
                }
                // re823: the Trust list has no modal; its row is the
                // selection itself.
                if list == ListKind::Trust {
                    self.hud_nav.list_selected = Some(row.id);
                }
                self.field_list_key(KeyCode::Enter);
            }
            None => {
                self.set_notice(Some(format!("{label} is not available now.")));
                self.hud_nav.sounds.push(UiSound::Error);
            }
        }
        // Back to the field: no list, menu or Escape return remains.
        if self.hud_nav.list.is_some() {
            self.close_field_list();
        }
        self.hud_nav.menu = None;
        self.hud_nav.parents.clear();
        self.hud_nav.pressed = None;
        self.hud_nav.sub_target_return = None;
    }

    pub(in crate::play) fn run_hotbar_item(&mut self, id: u32, label: &str) {
        let Some(entry) = self.held_entry(id) else {
            self.set_notice(Some(format!("You have no {label}.")));
            self.hud_nav.sounds.push(UiSound::Error);
            return;
        };
        let saved = self.items.take();
        self.choose_item(entry);
        self.use_selected_item();
        self.items = saved;
    }

    /// re826: a click on a command menu row: focus that element; true when
    /// the caller should confirm it (Enter, through the ordinary key path).
    pub fn modern_menu_pick(&mut self, kind: MenuKind, element: usize) -> bool {
        match self.hud_nav.menu {
            Some((open, _)) if open == kind => {
                let focusable = self
                    .hud_nav
                    .art
                    .as_ref()
                    .and_then(|a| a.menu(kind.record()))
                    .is_none_or(|m| m.focusable(element));
                if !focusable {
                    return false;
                }
                self.hud_nav.menu = Some((kind, element));
                self.hud_nav.focus_tick = self.clock.ticks();
                true
            }
            _ => false,
        }
    }

    /// re826: a click on an action-list row: select it (true when it was
    /// already selected: the caller confirms it with Enter).
    /// A right click on a list row: the row goes on the first empty slot of
    /// the shown set (a row already on the bar stays where it is).
    pub fn hotbar_add_row(&mut self, id: u16) -> bool {
        let Some(list) = self.hud_nav.list.filter(|_| self.hotbar.enabled) else {
            return false;
        };
        let Some(row) = self
            .field_action_list()
            .and_then(|l| l.rows.into_iter().find(|r| r.id == id))
        else {
            return false;
        };
        self.hotbar_place(Slot::List { list, id: row.id }, row.label);
        true
    }
    fn hotbar_item_label(&self, entry: super::super::items::Entry) -> String {
        let engine = entry.label();
        self.item_art
            .as_ref()
            .map_or(engine.as_str(), |a| a.name(entry.item_id(), &engine))
            .to_string()
    }
    /// A right click on a row of the item window: the item goes on the first
    /// empty slot of the shown set, as a list's row does.
    pub fn hotbar_add_item(&mut self, id: u32) -> bool {
        let Some(entry) = self
            .chosen_entry(id)
            .filter(|_| self.hotbar.enabled && self.inventory_open && self.items.is_some())
        else {
            return false;
        };
        let label = self.hotbar_item_label(entry);
        self.hotbar_place(Slot::Item(entry.item_id()), label);
        true
    }
    /// Place an entry on the first empty slot of the shown set.
    fn hotbar_place(&mut self, slot: Slot, label: String) {
        if self.hotbar_refuses() {
            return;
        }
        let shown = self.hotbar.shown();
        if let Some(at) = shown
            .iter()
            .position(|s| s.as_ref().is_some_and(|s| s.0 == slot))
        {
            let set = self.hotbar.bar.shown + 1;
            self.hotbar.hint = Some((
                format!("Hotbar {set}-{}: {label} is already here", (at + 1) % SLOTS,),
                self.clock.ticks(),
            ));
            return;
        }
        let Some(free) = shown.iter().position(Option::is_none) else {
            self.hotbar.hint = Some((
                "This hotbar set is full: highlight the entry and press a slot's number".into(),
                self.clock.ticks(),
            ));
            self.hud_nav.sounds.push(UiSound::Error);
            return;
        };
        self.assign_hotbar(free, slot, label);
    }

    pub fn modern_list_pick(&mut self, id: u16) -> bool {
        let Some(list) = self.field_action_list() else {
            return false;
        };
        let Some(index) = list.rows.iter().position(|r| r.id == id) else {
            return false;
        };
        if index == list.selected {
            return true;
        }
        if self.hud_nav.list == Some(ListKind::Trust) {
            self.hud_nav.list_selected = Some(id);
        } else if let Some(shown) = self.game_modal() {
            self.modal_input_with_storage(&shown, list.rows[index].choose, None);
        }
        self.hud_nav.sounds.push(UiSound::Cursor);
        false
    }

    /// re826: whether the party window (N) is open.
    pub fn party_window_open(&self) -> bool {
        self.party_choice.is_some()
    }
    /// re826: whether an action list (Modern's Back target) is open.
    pub fn field_list_open(&self) -> bool {
        self.hud_nav.list.is_some()
    }

    /// re826: the open list's live recasts (row id, remaining, the longest
    /// seen), for the Modern list's pies.
    pub fn modern_list_recasts(&self) -> Vec<(u16, u32, u32)> {
        let Some(kind) = self.hud_nav.list else {
            self.hotbar.list_peak.borrow_mut().clear();
            return Vec::new();
        };
        let Some(list) = self.field_action_list() else {
            return Vec::new();
        };
        let probe = Probe::new(self);
        let mut peak = self.hotbar.list_peak.borrow_mut();
        list.rows
            .iter()
            .filter_map(|r| {
                let (left, _) = probe.ready(kind, r.id);
                if left == 0 {
                    peak.remove(&r.id);
                    return None;
                }
                let top = peak.entry(r.id).or_insert(0);
                *top = (*top).max(left);
                Some((r.id, left, *top))
            })
            .collect()
    }

    /// re826: the status window's summary lines: attributes and combat
    /// values when adopted, merits and the main job's job points when the
    /// retail merit rules are active (the engine's own pages' wording).
    pub fn modern_status_lines(&self) -> Vec<String> {
        let mut out = Vec::new();
        // re846: the current title.
        if let Some(title) = self.current_title() {
            out.push(format!("Title: {title}"));
        }
        if self.party_battle.attributes.enabled() {
            let v = self.player_attributes();
            out.push(
                world_core::attributes::Attribute::ALL
                    .into_iter()
                    .map(|a| format!("{} {}", a.label(), v.get(a)))
                    .collect::<Vec<_>>()
                    .join("  "),
            );
        }
        if self.party_battle.physical.enabled() {
            let f = world_core::physical::player(self);
            out.push(format!(
                "ATK {}  DEF {}  ACC {}  EVA {}",
                f.attack, f.defense, f.accuracy, f.evasion
            ));
        }
        if self.merits.retail.active() {
            out.push(self.merit_summary());
            if let Some(job) = self.career.main() {
                out.push(self.job_point_summary(job));
            }
        }
        out
    }

    /// The bar as the Modern interface draws it, and the line over it.
    pub fn modern_hotbar(&self) -> (Vec<ui::modern::HotbarSlot>, Option<String>) {
        use ui::modern::{HotbarSlot, SlotIcon};
        let mut peak = self.hotbar.peak.get();
        let bar = self.bar_actions();
        let probe = Probe::new(self);
        let count = if self.hotbar.rows_up() {
            ALL_SLOTS
        } else {
            SLOTS
        };
        let slots = (0..count)
            .map(|i| match self.hotbar.slot(i) {
                Some((Slot::Item(id), label)) => {
                    let item = world_core::inventory::Item::decode(*id).ok();
                    let count = item.map_or(0, |it| self.inventory.count(it));
                    HotbarSlot {
                        label: label.clone(),
                        icon: SlotIcon::Item(*id),
                        count: Some(count),
                        recast: None,
                        blocked: count == 0
                            || item.is_none_or(|it| self.item_use_blocker(it).is_some()),
                    }
                }
                Some((Slot::List { list, id }, label)) => {
                    let (remaining, blocked) = probe.ready(*list, *id);
                    peak[i] = if remaining == 0 {
                        0
                    } else {
                        peak[i].max(remaining)
                    };
                    HotbarSlot {
                        label: label.clone(),
                        icon: SlotIcon::Glyph {
                            text: ui::modern::initials_of(label),
                            hue: ui::modern::list_hue(list_title(*list)),
                        },
                        count: None,
                        recast: (remaining > 0).then_some((remaining, peak[i])),
                        blocked,
                    }
                }
                Some((Slot::Ranged, label)) => {
                    let (remaining, blocked) = self.ranged_ready();
                    peak[i] = if remaining == 0 {
                        0
                    } else {
                        peak[i].max(remaining)
                    };
                    HotbarSlot {
                        label: label.clone(),
                        icon: SlotIcon::Glyph {
                            text: ui::modern::initials_of(label),
                            hue: ui::modern::list_hue(list_title(ListKind::WeaponSkills)),
                        },
                        count: self
                            .inventory
                            .equipped(world_core::loadout::Slot::Ammo)
                            .map(|ammo| self.inventory.count(ammo)),
                        recast: (remaining > 0).then_some((remaining, peak[i])),
                        blocked,
                    }
                }
                None if self.hotbar_fixed(i) && !self.hotbar_blank(i) => {
                    // An empty slot of set 1 keeps the Classic digit: show
                    // its action.
                    let digit = slot_digit(i).unwrap_or(KeyCode::Digit0);
                    match bar.iter().find(|a| crate::action_bar::key(**a) == digit) {
                        Some(action) => {
                            let title = crate::action_bar::lines(self, *action, true)
                                .into_iter()
                                .next()
                                .unwrap_or_default();
                            let name = title.split_once(' ').map_or(title.as_str(), |t| t.1);
                            // "Salve x3": the name and its count.
                            let (name, count) = match name.rsplit_once(" x") {
                                Some((n, c)) if c.parse::<u16>().is_ok() => (n, c.parse().ok()),
                                _ => (name, None),
                            };
                            let left = crate::action_bar::recast(self, *action);
                            peak[i] = if left == 0 { 0 } else { peak[i].max(left) };
                            HotbarSlot {
                                label: name.to_string(),
                                icon: SlotIcon::Glyph {
                                    text: ui::modern::initials_of(name),
                                    hue: [96, 100, 116],
                                },
                                count,
                                recast: (left > 0).then_some((left, peak[i])),
                                blocked: self.action_blocker(*action).is_some(),
                            }
                        }
                        None => HotbarSlot::empty(),
                    }
                }
                None => HotbarSlot::empty(),
            })
            .collect();
        self.hotbar.peak.set(peak);
        let now = self.clock.ticks();
        let hint = self
            .hotbar
            .hint
            .as_ref()
            .filter(|(_, at)| now.saturating_sub(*at) < HINT_TICKS)
            .map(|(h, _)| h.clone())
            .or_else(|| {
                (self.hud_nav.list.is_some()
                    || self.on_ranged_row()
                    || (self.inventory_open && self.items.is_some()))
                .then(|| {
                    "1\u{2013}0 or right click: place the highlighted entry on the hotbar"
                        .to_string()
                })
            })
            .or_else(|| {
                self.hotbar
                    .bar
                    .sets
                    .iter()
                    .chain(&self.hotbar.bar.rows)
                    .flatten()
                    .all(Option::is_none)
                    .then(|| {
                        "Hotbar empty: open a spell, ability or item list and press 1\u{2013}0"
                            .to_string()
                    })
            });
        (slots, hint)
    }

    /// The bar as the Classic interface draws it (`None` in Modern or with
    /// the Classic hotbar setting off): the Modern bar's slots with recasts
    /// in whole seconds, so the Classic field repaints at most once a
    /// second while one runs.
    pub fn classic_hotbar(&self) -> Option<ui::field::ClassicHotbar> {
        if !self.hotbar.enabled || self.hotbar.modern {
            return None;
        }
        let (slots, hint) = self.modern_hotbar();
        let shown = self.hotbar.shown();
        let slots = slots
            .into_iter()
            .enumerate()
            .map(|(i, s)| ui::field::HotbarSlot {
                item: match s.icon {
                    ui::modern::SlotIcon::Item(id) => Some(id),
                    _ => None,
                },
                count: s.count,
                recast: s
                    .recast
                    .map(|(left, total)| (left.div_ceil(60), total.div_ceil(60))),
                blocked: s.blocked,
                fallback: shown[i].is_none() && !s.label.is_empty(),
                label: s.label,
            })
            .collect();
        Some(ui::field::ClassicHotbar {
            set: self.hotbar.bar.shown.min(SETS - 1) as u8,
            sets: SETS as u8,
            locked: self.hotbar.bar.locked,
            slots,
            hint,
        })
    }

    /// The Classic hotbar should show whatever its setting says: a list
    /// (spells, abilities, items) is open for filling its slots, or a slot
    /// or set just changed (its line over the bar is fresh).
    pub fn classic_hotbar_wanted(&self) -> bool {
        let now = self.clock.ticks();
        self.hud_nav.list.is_some()
            || self.on_ranged_row()
            || (self.inventory_open && self.items.is_some())
            || self
                .hotbar
                .hint
                .as_ref()
                .is_some_and(|(_, at)| now.saturating_sub(*at) < HINT_TICKS)
    }

    /// The action-list row a Classic field hit stands for (its choose or
    /// confirm target), for a right click that puts the row on the bar.
    pub fn classic_list_row(&self, hit: ui::game::Hit) -> Option<u16> {
        self.hud_nav.list?;
        let list = self.field_action_list()?;
        list.rows
            .iter()
            .find(|r| {
                r.choose == hit || r.confirm == hit || hit == ui::game::Hit::FieldMenuConfirm(r.id)
            })
            .map(|r| r.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_geomancy_slot_of_the_white_list_moves_to_its_own() {
        let list = |text: &str| match entry(text) {
            Some((Slot::List { list, .. }, _)) => list,
            other => panic!("{other:?}"),
        };
        assert_eq!(list("\"white 9001 Indi-Regen\""), ListKind::Geomancy);
        assert_eq!(list("\"geomancy 9001 Indi-Regen\""), ListKind::Geomancy);
        assert_eq!(list("\"white 1 Cure\""), ListKind::White);
    }
    #[test]
    fn files_round_trip_and_reject_damage() {
        let mut bar = Bar::default();
        bar.sets[0][0] = Some((
            Slot::List {
                list: ListKind::White,
                id: 1,
            },
            "Cure".into(),
        ));
        bar.sets[0][9] = Some((Slot::Item(846), "Insect \"Wing\"".into()));
        bar.sets[0][4] = Some((
            Slot::List {
                list: ListKind::WeaponSkills,
                id: 32,
            },
            "Fast Blade".into(),
        ));
        bar.sets[2][1] = Some((
            Slot::List {
                list: ListKind::Trust,
                id: 896,
            },
            "Shantotto".into(),
        ));
        bar.shown = 2;
        let text = serialize(&bar);
        assert!(text.contains("version = 2"));
        assert!(text.contains("set = 3"));
        assert!(text.contains("0 = \"item 846 Insect Wing\""));
        assert!(text.contains("3.2 = \"trust 896 Shantotto\""));
        let back = parse(&text).unwrap();
        assert_eq!(back.sets[0][0], bar.sets[0][0]);
        assert_eq!(back.sets[0][4], bar.sets[0][4]);
        assert_eq!(
            back.sets[0][9],
            Some((Slot::Item(846), "Insect Wing".into()))
        );
        assert_eq!(back.sets[2][1], bar.sets[2][1]);
        assert_eq!(back.shown, 2);
        assert!(parse("1 = \"white 1 Cure\"").is_err(), "no version");
        assert!(parse("version = 3").is_err());
        assert!(parse("version = 1\n1 = \"sword 1 X\"").is_err());
        assert!(parse("version = 1\n12 = \"item 1 X\"").is_err());
        assert!(parse("version = 2\n5.1 = \"item 1 X\"").is_err(), "set 5");
        assert!(parse("version = 2\nset = 0").is_err());
        let empty = parse("version = 1\n").unwrap();
        assert!(empty.sets.iter().flatten().all(Option::is_none));
        // The lock is a comment line to older builds.
        assert!(!back.locked && !text.contains(LOCKED));
        bar.locked = true;
        let locked = serialize(&bar);
        assert!(locked.lines().any(|l| l == LOCKED && l.starts_with('#')));
        assert!(parse(&locked).unwrap().locked);
    }
    #[test]
    fn every_job_has_its_own_bar_starting_from_the_shared_one() {
        let dir = std::env::temp_dir().join(format!("hotbar-jobs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let store = dir.join("character-test.hotbar");
        let cure = Some((
            Slot::List {
                list: ListKind::White,
                id: 1,
            },
            "Cure".to_string(),
        ));
        let mut shared = Bar::default();
        shared.sets[0][0] = cure.clone();
        std::fs::write(&store, serialize(&shared)).unwrap();
        let mut bar = Hotbar {
            store: Some(store.clone()),
            job: Some(1),
            ..Hotbar::default()
        };
        bar.load();
        assert_eq!(bar.bar.sets[0][0], cure, "a new job copies the shared bar");
        bar.bar.sets[0][0] = None;
        bar.bar.sets[0][1] = Some((Slot::Item(846), "Wing".into()));
        bar.save();
        // Another job still starts from the shared bar, and coming back
        // finds the first job's own.
        bar.job = Some(5);
        bar.load();
        assert_eq!(bar.bar.sets[0][0], cure);
        assert_eq!(bar.bar.sets[0][1], None);
        bar.bar.locked = true;
        bar.save();
        bar.job = Some(1);
        bar.load();
        assert_eq!(bar.bar.sets[0][0], None);
        assert!(bar.bar.sets[0][1].is_some() && !bar.bar.locked);
        assert_eq!(std::fs::read_to_string(&store).unwrap(), serialize(&shared));
        std::fs::remove_dir_all(&dir).unwrap();
    }
    #[test]
    fn version_one_files_read_as_set_one() {
        // re820's exact format.
        let v1 = "# Tears of Altana Offline Modern hotbar: presentation preference, never part of a save.\nversion = 1\n1 = \"white 1 Cure\"\n0 = \"item 846 Insect Wing\"\n";
        let bar = parse(v1).unwrap();
        assert_eq!(bar.shown, 0);
        assert_eq!(
            bar.sets[0][0],
            Some((
                Slot::List {
                    list: ListKind::White,
                    id: 1
                },
                "Cure".into()
            ))
        );
        assert_eq!(
            bar.sets[0][9],
            Some((Slot::Item(846), "Insect Wing".into()))
        );
        assert!(bar.sets[1..].iter().flatten().all(Option::is_none));
        // A version 1 file cannot carry set keys.
        assert!(parse("version = 1\n2.1 = \"item 1 X\"").is_err());
        assert!(parse("version = 1\nset = 2").is_err());
        // Re-saved, set 1 keeps the plain keys.
        assert!(serialize(&bar).contains("\n1 = \"white 1 Cure\"\n"));
    }
    /// The Ctrl and Alt rows: their own slots, kept as comment lines, on
    /// their own keys only while they are up and a slot is filled.
    #[test]
    fn the_ctrl_and_alt_rows_assign_run_and_leave_empty_keys_alone() {
        use world_core::jobs::Job;
        let mut play = super::super::super::tests::menu_play(Job::Warrior);
        play.set_modern_ui(true, None);
        assert_eq!(play.modern_hotbar().0.len(), SLOTS);
        assert!(!play.hotbar_row_key(false, KeyCode::Digit1), "rows hidden");
        play.set_hotbar_rows(true);
        assert_eq!(play.modern_hotbar().0.len(), ALL_SLOTS);
        assert!(!play.hotbar_row_key(true, KeyCode::Digit1), "empty slot");
        let cure = Slot::List {
            list: ListKind::White,
            id: 1,
        };
        play.assign_hotbar(SLOTS, cure, "Cure".into());
        assert_eq!(play.modern_hotbar().1.as_deref(), Some("Ctrl+1: Cure"));
        play.assign_hotbar(3 * SLOTS - 1, cure, "Cure".into());
        assert_eq!(play.modern_hotbar().1.as_deref(), Some("Alt+0: Cure"));
        for set in 0..SETS {
            play.hotbar_select_set(set);
            let slots = play.modern_hotbar().0;
            assert_eq!((&*slots[10].label, &*slots[29].label), ("Cure", "Cure"));
        }
        assert!(play.hotbar_row_key(false, KeyCode::Digit1));
        assert!(play.hotbar_row_key(true, KeyCode::Digit0));
        assert!(!play.hotbar_row_key(true, KeyCode::Digit1));
        let text = serialize(&play.hotbar.bar);
        assert!(text.contains("#! ctrl.1 = \"white 1 Cure\""), "{text}");
        assert!(text.contains("#! alt.0 = \"white 1 Cure\""), "{text}");
        assert_eq!(parse(&text).unwrap(), play.hotbar.bar);
        // Classic has no rows.
        play.set_classic_hotbar(true);
        play.set_modern_ui(false, None);
        assert_eq!(play.classic_hotbar().unwrap().slots.len(), SLOTS);
        assert!(!play.hotbar_row_key(false, KeyCode::Digit1));
    }

    #[test]
    fn digits_map_to_slots_and_files_follow_the_name() {
        assert_eq!(digit_slot(KeyCode::Digit1), Some(0));
        assert_eq!(digit_slot(KeyCode::Digit0), Some(9));
        assert_eq!(digit_slot(KeyCode::KeyA), None);
        for i in 0..SLOTS {
            assert_eq!(slot_digit(i).and_then(digit_slot), Some(i));
        }
        assert_eq!(slot_digit(10), None);
        let root = Path::new("/saves");
        assert_eq!(
            store_path(root, "Traveler"),
            store_path(root, "Traveler"),
            "stable"
        );
        assert_ne!(store_path(root, "Traveler"), store_path(root, "Vespera"));
        assert!(store_path(root, "A").to_string_lossy().ends_with(".hotbar"));
    }
    #[test]
    fn ready_in_reads_the_engine_detail_line() {
        assert_eq!(
            ready_in(&["Instant | Recast 60s".into(), "Ready in 12s".into()]),
            720
        );
        assert_eq!(ready_in(&["Learned true | Ready in 0s".into()]), 0);
        assert_eq!(ready_in(&[]), 0);
    }
    #[test]
    fn an_empty_bar_says_how_to_fill_it_and_a_right_click_fills_it() {
        use world_core::jobs::Job;
        let mut play = super::super::super::tests::menu_play(Job::WhiteMage);
        let dir = std::env::temp_dir().join(format!("hotbar-add-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        play.set_modern_ui(true, Some(dir.join("character-test.hotbar")));
        let (_, hint) = play.modern_hotbar();
        assert!(hint.unwrap().starts_with("Hotbar empty"));
        // The Classic bar held hidden shows only for a list to fill it
        // from or a fresh change, not for the "empty" line.
        assert!(!play.classic_hotbar_wanted());
        play.open_field_list(ListKind::Emotes, super::super::MenuKind::Main, 0);
        assert!(play.classic_hotbar_wanted(), "a list open to fill slots");
        let rows = play.field_action_list().expect("the emote list").rows;
        let id = rows.first().expect("an emote row").id;
        assert!(play.hotbar_add_row(id));
        let (slots, _) = play.modern_hotbar();
        assert_eq!(slots[0].label, rows[0].label);
        // The same row again stays in its one slot.
        assert!(play.hotbar_add_row(id));
        assert_ne!(play.modern_hotbar().0[1].label, rows[0].label);
        std::fs::remove_dir_all(dir).ok();
    }
    #[test]
    fn sets_switch_keep_their_slots_apart_and_slots_show_readiness() {
        use world_core::jobs::Job;
        let mut play = super::super::super::tests::menu_play(Job::Warrior);
        // No bar shown (Classic with its hotbar setting off): no sets.
        assert!(!play.hotbar_select_set(1), "no hotbar, no sets");
        let dir = std::env::temp_dir().join(format!("re826-hotbar-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("character-test.hotbar");
        play.set_modern_ui(true, Some(file.clone()));
        assert!(play.hotbar_select_set(1));
        assert_eq!(play.hotbar_set(), 1);
        // Cure on a Warrior: placed on set 2, drawn blocked (the list's own
        // spell blocker), and set 1 keeps its Classic fallbacks.
        play.assign_hotbar(
            0,
            Slot::List {
                list: ListKind::White,
                id: 1,
            },
            "Cure".into(),
        );
        let (slots, hint) = play.modern_hotbar();
        assert_eq!(slots[0].label, "Cure");
        assert!(slots[0].blocked, "a Warrior cannot cast Cure");
        assert_eq!(hint.as_deref(), Some("Hotbar 2-1: Cure"));
        assert!(play.hotbar_cycle_set(false));
        assert_eq!(play.hotbar_set(), 0);
        assert_ne!(play.modern_hotbar().0[0].label, "Cure");
        assert!(play.hotbar_cycle_set(false));
        assert_eq!(play.hotbar_set(), SETS - 1, "wraps");
        // The file holds both the slot and the shown set, and reloads.
        let text = std::fs::read_to_string(super::job_path(&file, Job::Warrior as u8)).unwrap();
        assert!(text.contains("2.1 = \"white 1 Cure\""), "{text}");
        assert!(text.contains(&format!("set = {SETS}")));
        let mut again = super::super::super::tests::menu_play(Job::Warrior);
        again.set_modern_ui(true, Some(file));
        assert_eq!(again.hotbar_set(), SETS - 1);
        assert!(again.hotbar_select_set(1));
        assert_eq!(again.modern_hotbar().0[0].label, "Cure");
        std::fs::remove_dir_all(&dir).unwrap();
    }
    #[test]
    fn classic_hotbar_shares_the_bar_assigns_runs_and_leaves_empty_digits_alone() {
        use world_core::jobs::Job;
        let mut play = super::super::super::tests::menu_play(Job::WhiteMage);
        let dir = std::env::temp_dir().join(format!("classic-hotbar-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("character-test.hotbar");
        // Classic with the setting off: no bar, the digits keep their keys.
        play.set_classic_hotbar(false);
        play.set_modern_ui(false, Some(file.clone()));
        assert!(play.classic_hotbar().is_none());
        assert_eq!(play.hotbar_key(KeyCode::Digit3), None);
        // On: a Classic bar of ten slots, set 1 of 4, not the Modern one.
        play.set_classic_hotbar(true);
        play.set_modern_ui(false, Some(file.clone()));
        assert!(!play.modern_ui(), "Classic stays Classic");
        let bar = play.classic_hotbar().expect("the Classic bar");
        assert_eq!((bar.set, bar.sets, bar.slots.len()), (0, SETS as u8, SLOTS));
        assert!(bar.hint.unwrap().starts_with("Hotbar empty"));
        // An empty slot shows the fixed key its digit keeps and leaves the
        // digit to it.
        for (i, slot) in bar.slots.iter().enumerate() {
            assert_eq!(slot.fallback, !slot.label.is_empty(), "slot {i}");
        }
        assert_eq!(play.hotbar_key(KeyCode::Digit3), None);
        // An open list: the digit places its highlighted row.
        play.open_field_list(ListKind::Emotes, super::super::MenuKind::Main, 0);
        let row = play
            .field_action_list()
            .expect("the emote list")
            .rows
            .first()
            .cloned()
            .expect("an emote row");
        assert_eq!(play.hotbar_key(KeyCode::Digit3), Some(KeyAction::Handled));
        play.close_field_list();
        play.hud_nav.menu = None;
        let bar = play.classic_hotbar().unwrap();
        assert_eq!(bar.slots[2].label, row.label);
        assert!(!bar.slots[2].fallback);
        // In the field a filled slot runs (and leaves no list open).
        assert_eq!(play.hotbar_key(KeyCode::Digit3), Some(KeyAction::Handled));
        assert!(!play.field_list_open());
        // Sets switch in Classic too (Shift+Up/Down and the bar's arrows).
        assert!(play.hotbar_cycle_set(true));
        assert_eq!(play.classic_hotbar().unwrap().set, 1);
        assert_eq!(play.classic_hotbar().unwrap().slots[2].label, "");
        assert!(play.hotbar_cycle_set(false));
        // Modern reads the same slots from the same file; Classic draws
        // none of its own there.
        play.set_modern_ui(true, Some(file.clone()));
        assert!(play.classic_hotbar().is_none());
        assert_eq!(play.modern_hotbar().0[2].label, row.label);
        let mut again = super::super::super::tests::menu_play(Job::WhiteMage);
        again.set_classic_hotbar(true);
        again.set_modern_ui(false, Some(file));
        assert_eq!(again.classic_hotbar().unwrap().slots[2].label, row.label);
        // Off again: the slot stays in the file, the digit is the fixed key.
        again.set_classic_hotbar(false);
        assert!(again.classic_hotbar().is_none());
        assert_eq!(again.hotbar_key(KeyCode::Digit3), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
    /// Tester report 0.142.0-rc17: a right click on a slot leaves it empty,
    /// also one showing its number's fixed action; another brings that back.
    #[test]
    fn a_right_click_empties_any_slot() {
        use world_core::jobs::Job;
        let mut play = super::super::super::tests::menu_play(Job::WhiteMage);
        play.set_modern_ui(true, None);
        let label = |play: &PlayState, i: usize| play.modern_hotbar().0[i].label.clone();
        let i = (0..SLOTS).find(|i| !label(&play, *i).is_empty()).unwrap();
        let fixed = label(&play, i);
        assert!(play.hotbar_clear_slot(i));
        assert_eq!(label(&play, i), "");
        // Its number does nothing now, and the file keeps that.
        assert_eq!(play.hotbar_press(i), Some(KeyAction::Handled));
        let kept = parse(&serialize(&play.hotbar.bar)).unwrap();
        assert_eq!(kept, play.hotbar.bar);
        assert!(play.hotbar_clear_slot(i));
        assert_eq!(label(&play, i), fixed);
        // A slot of the player's own is empty after one click.
        play.assign_hotbar(i, Slot::Item(1), "Thing".into());
        assert_eq!(label(&play, i), "Thing");
        assert!(play.hotbar_clear_slot(i));
        assert_eq!(label(&play, i), "");
        // A locked bar says so and keeps it.
        play.hotbar_toggle_lock();
        assert!(play.hotbar_clear_slot(i));
        assert_eq!(label(&play, i), "");
        // The other sets have no fixed actions.
        play.hotbar_select_set(1);
        assert!(!play.hotbar_clear_slot(i));
    }
    /// Tester report 0.142.0-rc22: Ranged Attack goes on the bar from its row
    /// in the Abilities menu, by a digit or a right click, and shoots.
    #[test]
    fn the_ranged_attack_goes_on_the_bar_and_shoots() {
        use world_core::jobs::Job;
        let mut play = super::super::super::tests::menu_play(Job::Ranger);
        play.set_field_art(Some(super::super::super::tests::field_art()));
        play.set_modern_ui(true, None);
        assert!(!play.hotbar_add_menu(MenuKind::Abilities, 2));
        assert!(play.hotbar_add_menu(MenuKind::Abilities, 4));
        play.hud_nav.menu = Some((MenuKind::Abilities, 4));
        assert_eq!(play.hotbar_key(KeyCode::Digit7), Some(KeyAction::Handled));
        play.hud_nav.menu = None;
        let slots = play.modern_hotbar().0;
        assert_eq!((&*slots[0].label, &*slots[6].label), (RANGED, RANGED));
        assert_eq!(
            parse(&serialize(&play.hotbar.bar)).unwrap(),
            play.hotbar.bar
        );
        // Without a bow the slot says why, as the menu's row does.
        let why = play.fire_ranged_blocker().map(str::to_owned);
        play.set_notice(None);
        assert_eq!(play.hotbar_key(KeyCode::Digit7), Some(KeyAction::Handled));
        assert!(play.notice.is_some());
        if why.is_some() {
            assert_eq!(play.notice, why);
            assert!(slots[0].blocked);
        }
    }
    /// A hotbar slot's spell goes to the target, or to yourself, at once.
    #[test]
    fn a_hotbar_spell_does_not_ask_for_its_target() {
        use world_core::jobs::Job;
        use world_core::spellbook::{Scroll, Spell};
        let mut play = super::super::super::tests::menu_play(Job::WhiteMage);
        assert!(play.command(Command::LearnRealScroll(Scroll::Cure)));
        let mut saved = play.snapshot(42);
        saved.health.hp = 1;
        play.restore(saved, 42).unwrap();
        play.set_field_art(Some(super::super::super::tests::field_art()));
        play.set_modern_ui(true, None);
        play.open_field_list(ListKind::White, super::super::MenuKind::Main, 0);
        assert!(play.hotbar_add_row(1));
        play.close_field_list();
        assert!(play.hotbar_key(KeyCode::Digit1).is_some());
        assert!(play.sub_target().is_none());
        assert_eq!(play.real_magic.cast().unwrap().spell, Spell::Cure);
    }
    #[test]
    fn a_classic_list_hit_names_its_row() {
        use world_core::jobs::Job;
        let mut play = super::super::super::tests::menu_play(Job::WhiteMage);
        play.set_classic_hotbar(true);
        play.set_modern_ui(false, None);
        assert_eq!(
            play.classic_list_row(ui::game::Hit::FieldMenuConfirm(1)),
            None
        );
        play.open_field_list(ListKind::Emotes, super::super::MenuKind::Main, 0);
        let rows = play.field_action_list().unwrap().rows;
        let row = rows.get(1).expect("two emote rows");
        assert_eq!(play.classic_list_row(row.choose), Some(row.id));
        assert_eq!(
            play.classic_list_row(ui::game::Hit::FieldMenuConfirm(row.id)),
            Some(row.id)
        );
        assert_eq!(play.classic_list_row(ui::game::Hit::JournalClose), None);
        // The right click's path: the row goes on the first empty slot.
        assert!(play.hotbar_add_row(row.id));
        assert_eq!(play.classic_hotbar().unwrap().slots[0].label, row.label);
    }
}
