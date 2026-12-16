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
//! Assigning: while a field action list or the item window is open in
//! Modern, a digit places the highlighted entry on that slot of the shown
//! set; the same entry on the same slot again clears it.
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
//! shows an empty bar.)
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
    List { list: ListKind, id: u16 },
    Item(u32),
}

/// One set of ten slots.
pub type Set = [Option<(Slot, String)>; SLOTS];

/// re826: every set and the one shown.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bar {
    pub sets: [Set; SETS],
    pub shown: usize,
}

#[derive(Default)]
pub struct Hotbar {
    pub(in crate::play) enabled: bool,
    bar: Bar,
    store: Option<PathBuf>,
    loaded: Option<PathBuf>,
    hint: Option<(String, u64)>,
    /// The longest recast seen per slot of the shown set (the pie's full
    /// turn).
    peak: Cell<[u32; SLOTS]>,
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
    }
}
const LISTS: [ListKind; 11] = [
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

/// The file's text for these sets (version 2).
pub fn serialize(bar: &Bar) -> String {
    let mut out = String::from(
        "# Tears of Altana Offline Modern hotbar: presentation preference, never part of a save.\nversion = 2\n",
    );
    out.push_str(&format!("set = {}\n", bar.shown.min(SETS - 1) + 1));
    for (k, set) in bar.sets.iter().enumerate() {
        for (i, slot) in set.iter().enumerate() {
            let Some((slot, label)) = slot else {
                continue;
            };
            let label: String = label
                .chars()
                .filter(|c| !c.is_control() && *c != '"')
                .take(48)
                .collect();
            let value = match slot {
                Slot::List { list, id } => format!("{} {id} {label}", list_id(*list)),
                Slot::Item(id) => format!("item {id} {label}"),
            };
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

/// The sets from a file's text (version 1 or 2); any malformed line voids
/// the file.
pub fn parse(text: &str) -> Result<Bar, String> {
    let mut bar = Bar::default();
    let mut version = None;
    let mut entries = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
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
        let value = value
            .strip_prefix('"')
            .and_then(|v| v.strip_suffix('"'))
            .ok_or_else(bad)?;
        let mut parts = value.splitn(3, ' ');
        let kind = parts.next().ok_or_else(bad)?;
        let id = parts.next().ok_or_else(bad)?;
        let label = parts.next().unwrap_or("").to_string();
        let slot = if kind == "item" {
            Slot::Item(id.parse().map_err(|_| bad())?)
        } else {
            let list = LISTS
                .into_iter()
                .find(|l| list_id(*l) == kind)
                .ok_or_else(bad)?;
            Slot::List {
                list,
                id: id.parse().map_err(|_| bad())?,
            }
        };
        bar.sets[set][index] = Some((slot, label));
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
        .map_or(0, |s| s * 60)
}

impl Hotbar {
    fn load(&mut self) {
        if self.loaded == self.store {
            return;
        }
        self.loaded.clone_from(&self.store);
        self.bar = Bar::default();
        self.peak.set([0; SLOTS]);
        let Some(path) = &self.store else {
            return;
        };
        match std::fs::read_to_string(path) {
            Ok(text) => match parse(&text) {
                Ok(bar) => self.bar = bar,
                Err(e) => log::warn!("hotbar {} ignored: {e}", path.display()),
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => log::warn!("hotbar {} unreadable: {e}", path.display()),
        }
    }
    fn save(&self) {
        let Some(path) = &self.store else {
            return;
        };
        let temp = path.with_extension("hotbar.tmp");
        let result =
            std::fs::write(&temp, serialize(&self.bar)).and_then(|()| std::fs::rename(&temp, path));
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
    /// re820: the Modern interface is on (`store`: this character's hotbar
    /// file, `None` when this launch saves no settings).
    pub fn set_modern_ui(&mut self, enabled: bool, store: Option<PathBuf>) {
        self.hotbar.enabled = enabled;
        if self.hotbar.store != store {
            self.hotbar.store = store;
        }
        self.hotbar.load();
    }
    pub fn modern_ui(&self) -> bool {
        self.hotbar.enabled
    }
    fn assign_hotbar(&mut self, index: usize, slot: Slot, label: String) {
        let now = self.clock.ticks();
        let key = (index + 1) % SLOTS;
        let set = self.hotbar.bar.shown + 1;
        let slots = self.hotbar.shown_mut();
        if slots[index].as_ref().is_some_and(|s| s.0 == slot) {
            slots[index] = None;
            self.hotbar.hint = Some((format!("Hotbar {set}-{key}: cleared"), now));
        } else {
            slots[index] = Some((slot, label.clone()));
            self.hotbar.hint = Some((format!("Hotbar {set}-{key}: {label}"), now));
        }
        let mut peak = self.hotbar.peak.get();
        peak[index] = 0;
        self.hotbar.peak.set(peak);
        self.hotbar.save();
        self.hud_nav.sounds.push(UiSound::Confirm);
    }

    /// re826: show hotbar set `set` (0-based); false outside Modern.
    pub fn hotbar_select_set(&mut self, set: usize) -> bool {
        if !self.hotbar.enabled || set >= SETS {
            return false;
        }
        if self.hotbar.bar.shown != set {
            self.hotbar.bar.shown = set;
            self.hotbar.peak.set([0; SLOTS]);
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

    /// Digits in Modern: assign from an open list or the item window, or
    /// run a slot in the field. `None` leaves the key to its usual meaning.
    pub(in crate::play) fn hotbar_key(&mut self, key: KeyCode) -> Option<KeyAction> {
        if !self.hotbar.enabled || self.chat.open() || self.pause_menu.is_some() {
            return None;
        }
        let index = digit_slot(key)?;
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
            if let Some(item) = self.selected_item() {
                let id = item as u32;
                let label = self
                    .item_art
                    .as_ref()
                    .map_or(item.label(), |a| a.name(id, item.label()))
                    .to_string();
                self.assign_hotbar(index, Slot::Item(id), label);
            }
            return Some(KeyAction::Handled);
        }
        if self.sub_target.is_some()
            || self.hud_context() != HudContext::World
            || self.game_modal().is_some()
        {
            return None;
        }
        let (slot, label) = self.hotbar.shown()[index].clone()?;
        self.hud_nav.menu = None;
        match slot {
            Slot::List { list, id } => self.run_hotbar_list(list, id, &label),
            Slot::Item(id) => self.run_hotbar_item(id, &label),
        }
        Some(KeyAction::Handled)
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
        let Ok(item) = world_core::inventory::Item::decode(id) else {
            self.set_notice(Some(format!("{label}: unknown item.")));
            self.hud_nav.sounds.push(UiSound::Error);
            return;
        };
        if self.inventory.count(item) == 0 {
            self.set_notice(Some(format!("You have no {label}.")));
            self.hud_nav.sounds.push(UiSound::Error);
            return;
        }
        let saved = self.items.take();
        self.choose_item(item);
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
        let slot = Slot::List { list, id: row.id };
        let shown = self.hotbar.shown();
        if let Some(at) = shown
            .iter()
            .position(|s| s.as_ref().is_some_and(|s| s.0 == slot))
        {
            let set = self.hotbar.bar.shown + 1;
            self.hotbar.hint = Some((
                format!(
                    "Hotbar {set}-{}: {} is already here",
                    (at + 1) % SLOTS,
                    row.label
                ),
                self.clock.ticks(),
            ));
            return true;
        }
        let Some(free) = shown.iter().position(Option::is_none) else {
            self.hotbar.hint = Some((
                "This hotbar set is full: highlight the entry and press a slot's number".into(),
                self.clock.ticks(),
            ));
            self.hud_nav.sounds.push(UiSound::Error);
            return true;
        };
        self.assign_hotbar(free, slot, row.label);
        true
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
        let shown = self.hotbar.shown();
        let slots = (0..SLOTS)
            .map(|i| match &shown[i] {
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
                None if self.hotbar.bar.shown == 0 => {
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
                            HotbarSlot {
                                label: name.to_string(),
                                icon: SlotIcon::Glyph {
                                    text: ui::modern::initials_of(name),
                                    hue: [96, 100, 116],
                                },
                                count,
                                recast: None,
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
        let hint =
            self.hotbar
                .hint
                .as_ref()
                .filter(|(_, at)| now.saturating_sub(*at) < HINT_TICKS)
                .map(|(h, _)| h.clone())
                .or_else(|| {
                    (self.hud_nav.list.is_some() || (self.inventory_open && self.items.is_some()))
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
                        .flatten()
                        .all(Option::is_none)
                        .then(|| {
                            "Hotbar empty: open a spell, ability or item list and press 1\u{2013}0"
                                .to_string()
                        })
                });
        (slots, hint)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
        play.open_field_list(ListKind::Emotes, super::super::MenuKind::Main, 0);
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
        assert!(!play.hotbar_select_set(1), "Classic has no sets");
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
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("2.1 = \"white 1 Cure\""), "{text}");
        assert!(text.contains(&format!("set = {SETS}")));
        let mut again = super::super::super::tests::menu_play(Job::Warrior);
        again.set_modern_ui(true, Some(file));
        assert_eq!(again.hotbar_set(), SETS - 1);
        assert!(again.hotbar_select_set(1));
        assert_eq!(again.modern_hotbar().0[0].label, "Cure");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
