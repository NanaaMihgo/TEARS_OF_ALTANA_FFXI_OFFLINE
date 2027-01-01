//! The macro palette in play (ENGINE-AUTHORED; see `crate::macros` for the
//! commands and the file): running a macro from its key, the chat line's
//! action commands, and the macro window (Social > Macros, or `/macros`).
//!
//! **No new gameplay.** A command replays what the player would do by hand
//! through the Modern hotbar's own paths: a list command opens the action
//! list, chooses the named row and confirms it
//! ([`PlayState::run_hotbar_list`]), so the same readiness, recast, cost and
//! sub-target rules apply; `/item` uses the item through the item window's
//! path; `/attack` and `/heal` are the C and H keys; `/ta <bt>` selects
//! through the ordinary target command. Names are looked up in the rows the
//! player's own lists show (their names come from the engine's tables and
//! the player's install at run time).
//!
//! **Keys.** Alt+1..0 run the shown set's Alt row in either interface.
//! The Ctrl row runs on Ctrl+1..0 in Classic and on Ctrl+Shift+1..0 in
//! either interface (Modern keeps Ctrl+1..4 for its hotbar sets).
//!
//! **Window.** A list of the shown set's twenty macros (Up/Down, Enter to
//! edit, Delete to clear, Left/Right the set, Page Up/Down the book, Esc to
//! close) and, for one macro, its title and six lines: Enter types in a
//! row (the chat line's text entry), Enter keeps the text and Esc undoes
//! it; Save keeps the macro. It is the `Modal::Warp` list window, so both
//! interfaces draw it and the pointer can pick its rows.
use super::field_hud::ListKind;
use super::sub_target::{Candidate, SubTarget};
use super::*;
use crate::macros::{self, Act, Kind, Macro, Palette, Runner, Token, LINES, ROW, SLOTS};
use asset_cache::ui_sounds::UiSound;
use std::path::PathBuf;
use ui::game::{Hit, Modal, ServiceChoice};

/// Palette page rows after the twenty slots.
const NEXT_SET: u8 = SLOTS as u8;
const PREVIOUS_SET: u8 = NEXT_SET + 1;
const NEXT_BOOK: u8 = NEXT_SET + 2;
const PREVIOUS_BOOK: u8 = NEXT_SET + 3;
const PALETTE_ROWS: u8 = NEXT_SET + 4;
/// Edit page rows: the title, the lines, then the buttons.
const SAVE: u8 = 1 + LINES as u8;
const CLEAR: u8 = SAVE + 1;
const BACK: u8 = SAVE + 2;
const EDIT_ROWS: u8 = SAVE + 3;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Page {
    Palette,
    Edit {
        slot: usize,
        work: Macro,
        /// The row being typed in and its text.
        draft: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Window {
    page: Page,
    selected: u8,
    status: Option<String>,
}

/// The character's macros, the running one and the open window.
#[derive(Default)]
pub struct Macros {
    palette: Palette,
    store: Option<PathBuf>,
    /// The store the palette was read from (`None`: not read yet).
    loaded: Option<Option<PathBuf>>,
    /// The file could not be read: it is never written over.
    locked: bool,
    runner: Runner,
    window: Option<Window>,
}

impl Macros {
    fn load(&mut self) {
        if self.loaded.as_ref() == Some(&self.store) {
            return;
        }
        self.loaded = Some(self.store.clone());
        self.palette = Palette::default();
        self.locked = false;
        let Some(path) = &self.store else {
            return;
        };
        match std::fs::read_to_string(path) {
            Ok(text) => match macros::parse(&text) {
                Ok((palette, warnings)) => {
                    for w in warnings {
                        log::warn!("macros {}: {w} (skipped)", path.display());
                    }
                    self.palette = palette;
                }
                Err(e) => {
                    log::warn!("macros {} ignored and kept: {e}", path.display());
                    self.locked = true;
                }
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                log::warn!("macros {} unreadable and kept: {e}", path.display());
                self.locked = true;
            }
        }
    }
    /// Writes the file; `Some` is why the change lasts only until quitting.
    fn save(&self) -> Option<String> {
        let Some(path) = &self.store else {
            return Some("This launch keeps no settings: the change lasts until you quit.".into());
        };
        if self.locked {
            return Some(
                "The macro file could not be read, so it is left as it is: the change lasts until you quit."
                    .into(),
            );
        }
        let temp = path.with_extension("macros.tmp");
        let result = std::fs::write(&temp, macros::serialize(&self.palette))
            .and_then(|()| std::fs::rename(&temp, path));
        match result {
            Ok(()) => None,
            Err(e) => {
                log::warn!("macros not saved to {}: {e}", path.display());
                Some(format!("The macros could not be saved: {e}"))
            }
        }
    }
    fn place(&self) -> (usize, usize) {
        (self.palette.book, self.palette.set)
    }
    fn status(&mut self, text: impl Into<String>) {
        if let Some(w) = &mut self.window {
            w.status = Some(text.into());
        }
    }
    /// Saves, telling the window when the change is not kept.
    fn save_and_say(&mut self, done: String) {
        let note = self.save();
        self.status(match note {
            Some(note) => format!("{done} {note}"),
            None => done,
        });
    }
    fn step_set(&mut self, forward: bool) {
        let p = &mut self.palette;
        p.set = if forward {
            (p.set + 1) % macros::SETS
        } else {
            (p.set + macros::SETS - 1) % macros::SETS
        };
        let (b, s) = self.place();
        self.save_and_say(format!("Book {}, set {}.", b + 1, s + 1));
    }
    fn step_book(&mut self, forward: bool) {
        let p = &mut self.palette;
        p.book = if forward {
            (p.book + 1) % macros::BOOKS
        } else {
            (p.book + macros::BOOKS - 1) % macros::BOOKS
        };
        let (b, s) = self.place();
        self.save_and_say(format!("Book {}, set {}.", b + 1, s + 1));
    }

    /// Confirms the selected row (Enter, or a click on it).
    fn confirm(&mut self) -> Option<UiSound> {
        let w = self.window.as_ref()?;
        let selected = w.selected;
        match w.page.clone() {
            Page::Palette => match selected {
                NEXT_SET | PREVIOUS_SET => self.step_set(selected == NEXT_SET),
                NEXT_BOOK | PREVIOUS_BOOK => self.step_book(selected == NEXT_BOOK),
                slot => {
                    let slot = usize::from(slot).min(SLOTS - 1);
                    let work = self.palette.shown(slot).cloned().unwrap_or_default();
                    let w = self.window.as_mut()?;
                    w.page = Page::Edit {
                        slot,
                        work,
                        draft: None,
                    };
                    w.selected = 0;
                    w.status = None;
                }
            },
            Page::Edit { slot, work, .. } => match selected {
                0 => self.set_draft(work.title),
                r if usize::from(r) <= LINES => {
                    self.set_draft(work.lines[usize::from(r) - 1].clone())
                }
                SAVE | CLEAR => {
                    let work = if selected == SAVE {
                        work
                    } else {
                        Macro::default()
                    };
                    let (b, s) = self.place();
                    self.palette.put(b, s, slot, work);
                    let w = self.window.as_mut()?;
                    w.page = Page::Palette;
                    w.selected = slot as u8;
                    let name = macros::slot_name(slot);
                    self.save_and_say(if selected == SAVE {
                        format!("{name} saved.")
                    } else {
                        format!("{name} cleared.")
                    });
                }
                _ => {
                    let w = self.window.as_mut()?;
                    w.page = Page::Palette;
                    w.selected = slot as u8;
                    w.status = Some("Not saved.".into());
                    return Some(UiSound::Cancel);
                }
            },
        }
        Some(UiSound::Confirm)
    }
    fn set_draft(&mut self, text: String) {
        if let Some(Window {
            page: Page::Edit { draft, .. },
            ..
        }) = &mut self.window
        {
            *draft = Some(text);
        }
    }

    /// Ends typing in a row: `keep` stores the text in the macro.
    fn end_draft(&mut self, keep: bool) {
        let Some(Window {
            page: Page::Edit { work, draft, .. },
            selected,
            ..
        }) = &mut self.window
        else {
            return;
        };
        let Some(text) = draft.take() else {
            return;
        };
        if keep {
            match *selected {
                0 => work.title = macros::clean(&text, macros::TITLE_MAX),
                r if usize::from(r) <= LINES => {
                    work.lines[usize::from(r) - 1] = macros::clean(&text, macros::LINE_MAX)
                }
                _ => {}
            }
        }
    }
    fn typing(&self) -> bool {
        matches!(
            self.window,
            Some(Window {
                page: Page::Edit { draft: Some(_), .. },
                ..
            })
        )
    }
    fn rows(&self) -> u8 {
        match self.window.as_ref().map(|w| &w.page) {
            Some(Page::Edit { .. }) => EDIT_ROWS,
            _ => PALETTE_ROWS,
        }
    }

    /// A key while the window is open (every key is the window's); the
    /// sound to play.
    fn key(&mut self, key: Option<KeyCode>, repeat: bool, text: Option<&str>) -> Option<UiSound> {
        self.window.as_ref()?;
        if self.typing() {
            match key {
                Some(KeyCode::Escape) if !repeat => {
                    self.end_draft(false);
                    return None;
                }
                Some(KeyCode::Enter | KeyCode::NumpadEnter) if !repeat => {
                    self.end_draft(true);
                    return Some(UiSound::Confirm);
                }
                Some(KeyCode::ArrowUp | KeyCode::ArrowDown) => {
                    self.end_draft(true);
                    let w = self.window.as_mut()?;
                    w.selected = if key == Some(KeyCode::ArrowUp) {
                        w.selected.saturating_sub(1)
                    } else {
                        (w.selected + 1).min(EDIT_ROWS - 1)
                    };
                    return Some(UiSound::Cursor);
                }
                _ => {}
            }
            let Some(Window {
                page: Page::Edit {
                    draft: Some(draft), ..
                },
                selected,
                ..
            }) = &mut self.window
            else {
                return None;
            };
            if key == Some(KeyCode::Backspace) {
                draft.pop();
            } else {
                let max = if *selected == 0 {
                    macros::TITLE_MAX
                } else {
                    macros::LINE_MAX
                };
                for c in text.unwrap_or("").chars().filter(|c| !c.is_control()) {
                    if draft.chars().count() < max {
                        draft.push(c);
                    }
                }
            }
            return None;
        }
        let rows = self.rows();
        let w = self.window.as_mut()?;
        let palette = matches!(w.page, Page::Palette);
        match key? {
            KeyCode::ArrowUp | KeyCode::ArrowDown => {
                let next = if key == Some(KeyCode::ArrowUp) {
                    w.selected.saturating_sub(1)
                } else {
                    (w.selected + 1).min(rows - 1)
                };
                if next != w.selected {
                    w.selected = next;
                    return Some(UiSound::Cursor);
                }
            }
            KeyCode::Home => w.selected = 0,
            KeyCode::End => w.selected = rows - 1,
            KeyCode::ArrowLeft | KeyCode::ArrowRight if palette && !repeat => {
                self.step_set(key == Some(KeyCode::ArrowRight));
                return Some(UiSound::Cursor);
            }
            KeyCode::PageUp | KeyCode::PageDown if palette && !repeat => {
                self.step_book(key == Some(KeyCode::PageDown));
                return Some(UiSound::Cursor);
            }
            KeyCode::Enter | KeyCode::NumpadEnter if !repeat => return self.confirm(),
            KeyCode::Delete | KeyCode::Backspace if !repeat => {
                let selected = w.selected;
                match &mut w.page {
                    Page::Palette if usize::from(selected) < SLOTS => {
                        let slot = usize::from(selected);
                        if self.palette.shown(slot).is_some() {
                            let (b, s) = self.place();
                            self.palette.put(b, s, slot, Macro::default());
                            self.save_and_say(format!("{} cleared.", macros::slot_name(slot)));
                            return Some(UiSound::Cancel);
                        }
                    }
                    Page::Edit { work, .. } => match selected {
                        0 => work.title.clear(),
                        r if usize::from(r) <= LINES => work.lines[usize::from(r) - 1].clear(),
                        _ => {}
                    },
                    _ => {}
                }
            }
            KeyCode::Escape if !repeat => {
                if let Page::Edit { slot, .. } = w.page {
                    w.page = Page::Palette;
                    w.selected = slot as u8;
                    w.status = Some("Not saved.".into());
                } else {
                    self.window = None;
                }
                return Some(UiSound::Cancel);
            }
            _ => {}
        }
        None
    }

    /// The window as the list window both interfaces draw.
    fn modal(&self, modern: bool) -> Option<Modal> {
        let w = self.window.as_ref()?;
        let (b, s) = self.place();
        let row = |id: u8, label: String| ServiceChoice {
            item: None,
            id,
            label,
            blocker: None,
        };
        Some(match &w.page {
            Page::Palette => {
                let mut rows: Vec<ServiceChoice> = (0..SLOTS)
                    .map(|slot| {
                        let summary = match self.palette.shown(slot) {
                            None => "(empty)".to_string(),
                            Some(m) => {
                                let first = m.lines.iter().find(|l| !l.is_empty());
                                match (m.title.is_empty(), first) {
                                    (false, Some(l)) => format!("{}  {l}", m.title),
                                    (false, None) => m.title.clone(),
                                    (true, Some(l)) => l.clone(),
                                    (true, None) => String::new(),
                                }
                            }
                        };
                        row(
                            slot as u8,
                            format!("{}  {summary}", macros::slot_name(slot)),
                        )
                    })
                    .collect();
                rows.push(row(NEXT_SET, "Next set".into()));
                rows.push(row(PREVIOUS_SET, "Previous set".into()));
                rows.push(row(NEXT_BOOK, "Next book".into()));
                rows.push(row(PREVIOUS_BOOK, "Previous book".into()));
                let keys = if modern {
                    "Run: Ctrl+Shift+1..0 (Ctrl row), Alt+1..0 (Alt row)"
                } else {
                    "Run: Ctrl+1..0 (Ctrl row), Alt+1..0 (Alt row)"
                };
                Modal::Warp {
                    title: format!("Macros | Book {}, Set {}", b + 1, s + 1),
                    lines: vec![
                        w.status.clone().unwrap_or_else(|| {
                            "Enter edit | Delete clear | Left/Right set | PgUp/PgDn book | Esc close"
                                .into()
                        }),
                        keys.into(),
                    ],
                    rows,
                    selected: u16::from(w.selected),
                }
            }
            Page::Edit { slot, work, draft } => {
                let shown = |id: u8, text: &str| match draft {
                    Some(d) if w.selected == id => format!("{d}_"),
                    _ => text.to_string(),
                };
                let mut rows = vec![row(0, format!("Title: {}", shown(0, &work.title)))];
                for (i, line) in work.lines.iter().enumerate() {
                    let id = i as u8 + 1;
                    rows.push(row(id, format!("Line {id}: {}", shown(id, line))));
                }
                rows.push(row(SAVE, "Save".into()));
                rows.push(row(CLEAR, "Clear this macro".into()));
                rows.push(row(BACK, "Back without saving".into()));
                Modal::Warp {
                    title: format!(
                        "Macro {} | Book {}, Set {}",
                        macros::slot_name(*slot),
                        b + 1,
                        s + 1
                    ),
                    lines: vec![
                        if draft.is_some() {
                            "Typing: Enter keeps the text, Esc undoes it, Up/Down keeps it and moves"
                                .into()
                        } else {
                            "Enter types in a row | Delete empties it | Save keeps the macro | Esc back"
                                .into()
                        },
                        "/ma /ja /ws /pet /item \"Name\" <t|me|bt|st>, /attack, /ta <bt>, /heal, \
                         /wait N, /echo text; other lines go to the chat line"
                            .into(),
                    ],
                    rows,
                    selected: u16::from(w.selected),
                }
            }
        })
    }
}

/// A palette cell's text: the macro's title, or (untitled) the first word
/// of its first line, kept to a title's length.
fn macro_cell_title(m: &Macro) -> String {
    if !m.title.trim().is_empty() {
        return m.title.clone();
    }
    m.lines
        .iter()
        .find_map(|l| l.split_whitespace().next())
        .map(|w| w.chars().take(macros::TITLE_MAX).collect())
        .unwrap_or_default()
}

impl PlayState {
    /// This character's macro file (`None`: this launch saves no settings).
    pub fn set_macro_store(&mut self, store: Option<PathBuf>) {
        if self.macros.store != store {
            self.macros.store = store;
        }
        self.macros.load();
    }
    /// Opens the macro window (Social > Macros, `/macros`).
    pub(super) fn open_macros(&mut self) {
        self.macros.load();
        self.hud_nav.menu = None;
        self.macros.window = Some(Window {
            page: Page::Palette,
            selected: 0,
            status: None,
        });
    }
    pub fn macro_window_open(&self) -> bool {
        self.macros.window.is_some()
    }
    pub(super) fn macro_modal(&self) -> Option<Modal> {
        self.macros.modal(self.modern_ui())
    }
    /// Every key while the macro window is open (from the chat-line path,
    /// which receives typed text).
    pub(super) fn macro_window_key(
        &mut self,
        key: Option<KeyCode>,
        repeat: bool,
        text: Option<&str>,
    ) -> KeyAction {
        if let Some(sound) = self.macros.key(key, repeat, text) {
            self.hud_nav.sounds.push(sound);
        }
        KeyAction::Handled
    }
    /// A click on the macro window.
    pub(super) fn macro_hit(&mut self, hit: Hit) -> bool {
        match hit {
            Hit::PassageAction(id) if id < self.macros.rows() => {
                self.macros.end_draft(true);
                if let Some(w) = &mut self.macros.window {
                    w.selected = id;
                }
                if let Some(sound) = self.macros.confirm() {
                    self.hud_nav.sounds.push(sound);
                }
                true
            }
            Hit::PassageClose => {
                if self.macros.typing() {
                    self.macros.end_draft(false);
                }
                self.macro_window_key(Some(KeyCode::Escape), false, None);
                true
            }
            _ => false,
        }
    }

    /// Whether a macro can start now from its keys, the palette or a
    /// click (not over a window, a list, a conversation or the sub-target
    /// cursor).
    fn macros_ready(&self) -> bool {
        self.macros.window.is_none()
            && !self.editing()
            && self.online()
            && !self.dialogue_open()
            && self.sub_target.is_none()
            && self.game_modal().is_none()
            && self.hud_context() == HudContext::World
    }
    /// Ctrl/Alt with a digit: runs that macro of the shown set (`alt`: the
    /// Alt row). False when macros cannot start now (the key keeps its
    /// other meaning).
    pub fn run_macro_key(&mut self, alt: bool, key: KeyCode) -> bool {
        let Some(index) = macros::digit_index(key) else {
            return false;
        };
        if !self.macros_ready() {
            return false;
        }
        self.run_macro(index + if alt { ROW } else { 0 });
        true
    }
    /// A click on a palette cell: runs the shown set's `slot` (0..20).
    /// False when macros cannot start now.
    pub fn run_macro_slot(&mut self, slot: usize) -> bool {
        if slot >= SLOTS || !self.macros_ready() {
            return false;
        }
        self.run_macro(slot);
        true
    }
    /// The macro palette to show while the row's keys (`keys`, "Ctrl",
    /// "Alt", "Ctrl+Shift") are held: the shown book and set and the
    /// row's ten titles (`alt`: the Alt row). `None` when no macro can
    /// start now, so the palette never shows over a window or a list. A
    /// macro without a title shows its first line's command.
    pub fn macro_palette(&self, alt: bool, keys: &str) -> Option<ui::field::MacroPalette> {
        if !self.macros_ready() {
            return None;
        }
        let (book, set) = self.macros.place();
        let base = if alt { ROW } else { 0 };
        let titles = (0..ROW)
            .map(|i| {
                self.macros
                    .palette
                    .get(book, set, base + i)
                    .map(macro_cell_title)
                    .unwrap_or_default()
            })
            .collect();
        Some(ui::field::MacroPalette {
            book: book as u8,
            set: set as u8,
            alt,
            keys: keys.into(),
            titles,
        })
    }
    /// Runs the shown set's macro `slot` (a running macro stops).
    pub(super) fn run_macro(&mut self, slot: usize) {
        self.macros.load();
        let name = macros::slot_name(slot);
        let (b, s) = self.macros.place();
        let Some(m) = self.macros.palette.shown(slot).cloned() else {
            self.set_notice(Some(format!(
                "{name}: no macro in book {}, set {}. Social > Macros (or /macros) makes one.",
                b + 1,
                s + 1
            )));
            return;
        };
        let label = if m.title.is_empty() {
            name
        } else {
            m.title.clone()
        };
        self.macros
            .runner
            .start(macros::macro_steps(&m), self.clock.ticks(), label);
        self.macro_tick();
    }
    /// Each frame after the host step: the running macro's next line. It
    /// waits while a sub-target is chosen or text is typed, and stops when
    /// a window opens.
    pub(super) fn macro_tick(&mut self) {
        if !self.macros.runner.running()
            || self.sub_target.is_some()
            || self.chat.open()
            || self.macros.window.is_some()
        {
            return;
        }
        if self.editing() || self.game_modal().is_some() || !self.online() || self.dialogue_open() {
            let label = self.macros.runner.label().to_string();
            self.macros.runner.cancel();
            self.set_notice(Some(format!("Macro {label} stopped.")));
            return;
        }
        if let Some(act) = self.macros.runner.next(self.clock.ticks()) {
            self.run_macro_act(act);
        }
    }
    /// Runs one command; a refusal goes to the log with the error sound.
    pub(super) fn run_macro_act(&mut self, act: Act) {
        let result = match act {
            Act::List { kind, name, target } => self.macro_list(kind, &name, target),
            Act::Item { name, target } => self.macro_item(&name, target),
            Act::Attack(target) => self.macro_pretarget(target).map(|()| {
                self.key(KeyCode::KeyC, false);
            }),
            Act::Target(target) => self.macro_target(target),
            Act::Heal => {
                self.key(KeyCode::KeyH, false);
                Ok(())
            }
            // Its result, or why not, is in the log.
            Act::LastSynth => {
                self.repeat_synthesis();
                Ok(())
            }
            Act::Follow(aim) => self.start_follow(&aim),
            Act::Assist(aim) => self.assist(&aim),
            Act::LockOn => self.lock_on(),
            Act::Echo(text) => {
                if !text.is_empty() {
                    self.set_notice(Some(self.fill_words(&text)));
                }
                Ok(())
            }
            Act::Say(text) => self.authority.chat(self.fill_words(&text)),
            Act::Skip => Ok(()),
            Act::Chat(text) => self.macro_chat_line(&text),
            Act::OpenWindow => {
                self.open_macros();
                Ok(())
            }
            Act::OpenTutorial => {
                self.open_tutorial();
                Ok(())
            }
            Act::OpenTracker => {
                self.open_tracker_list();
                Ok(())
            }
            Act::OpenMap => {
                self.area_map_open = !self.area_map_open;
                Ok(())
            }
            Act::Eminence => {
                self.open_objectives();
                Ok(())
            }
            Act::OpenTreasure => {
                self.open_treasure();
                Ok(())
            }
            Act::OpenCraftingSatchel => {
                self.open_crafting_satchel();
                Ok(())
            }
            Act::OpenBag(bag) => {
                self.open_mog_bag(bag);
                Ok(())
            }
            Act::OpenWideScan => {
                let shown = self.area_map_open && self.wide_scan_open;
                self.area_map_open = !shown;
                self.wide_scan_open = !shown;
                Ok(())
            }
            Act::Invalid(e) => Err(e),
            // The rest answer in the log or open a list window.
            act => self
                .run_text_command(act)
                .unwrap_or_else(|_| Err("That command does nothing here.".into())),
        };
        if let Err(e) = result {
            self.set_notice(Some(e));
            self.hud_nav.sounds.push(UiSound::Error);
        }
    }
    fn macro_chat_line(&mut self, text: &str) -> Result<(), String> {
        let filled = self.fill_words(text);
        let text = if text.starts_with('/') { text } else { &filled };
        let result = self.chat.run_line(&mut self.authority, text);
        if self.chat.take_fish() {
            self.fish_cast();
        }
        if let Some(area) = self.chat.take_warp() {
            self.debug_warp = Some(area);
        }
        // Never a macro command (those never reach the chat line here).
        self.chat.take_action();
        result
    }
    /// The enemy being fought (`<bt>`).
    pub(super) fn battle_target(&self) -> Option<u32> {
        self.auto_attack
            .as_ref()
            .map(|o| o.npc_id())
            .or_else(|| self.combat_target())
    }
    /// Selects `id` through the ordinary target command (as Tab does).
    pub(super) fn macro_select(&mut self, id: u32) -> Result<(), String> {
        if self.selected_target == Some(id) {
            return Ok(());
        }
        if self.command(Command::SelectTarget(Some(id))) {
            self.camera_lock = Some(id);
            self.refresh_camera_lock();
            Ok(())
        } else {
            Err(self
                .target_selection_blocker(Some(id))
                .unwrap_or("That target cannot be selected now.")
                .into())
        }
    }
    /// `<bt>` targets the battle target before the action runs, and
    /// `<lastst>` an enemy last chosen with the sub-target cursor; `<pN>`
    /// must name a party row.
    pub(super) fn macro_pretarget(&mut self, target: Token) -> Result<(), String> {
        match target {
            Token::Battle | Token::Help | Token::Focus => match self.stands_for(target)? {
                Candidate::Npc(id) => self.macro_select(id),
                _ => Ok(()),
            },
            Token::LastSub => match self
                .last_sub_target()
                .ok_or("No sub-target has been chosen yet (<lastst>).")?
            {
                Candidate::Npc(id) => self.macro_select(id),
                _ => Ok(()),
            },
            Token::Party(n) => self.party_token(n).map(|_| ()),
            _ => Ok(()),
        }
    }
    fn macro_target(&mut self, target: Token) -> Result<(), String> {
        match target {
            Token::Battle | Token::Help => self.macro_pretarget(target),
            Token::Me | Token::Party(_) | Token::LastSub | Token::Focus => {
                match self.stands_for(target)? {
                    Candidate::Npc(id) => self.macro_select(id),
                    who => self.select_friend(who),
                }
            }
            Token::SubParty => self.next_friend(),
            Token::Sub | Token::SubNpc => {
                self.cycle_target(false, false);
                Ok(())
            }
            Token::Target | Token::Default => Ok(()),
        }
    }
    /// The rows a list would show now, read without leaving it open (the
    /// selection state is put back as it was).
    pub(super) fn macro_rows(&mut self, list: ListKind) -> Vec<ui::field::ActionRow> {
        let saved = (
            self.hud_nav.list,
            self.hud_nav.list_selected,
            self.career_choice,
            self.ability_choice,
            self.weapon_skill_choice,
            self.notice.clone(),
            std::mem::take(&mut self.hud_nav.trust_companions),
        );
        self.hud_nav.list = Some(list);
        self.hud_nav.list_selected = None;
        self.career_choice = None;
        self.ability_choice = None;
        self.weapon_skill_choice = None;
        match list {
            ListKind::White | ListKind::Black => self.career_choice = Some(0),
            ListKind::WeaponSkills => {
                let family = world_core::melee_skills::weapon(self.inventory);
                self.weapon_skill_choice = Some(
                    world_core::weapon_skills::first_for_family(family)
                        .unwrap_or(world_core::weapon_skills::Id::ALL[0]),
                );
            }
            ListKind::Trust => self.open_trust_list(),
            ListKind::Emotes => {}
            _ => self.ability_choice = Some(0),
        }
        let rows = self.field_action_list().map(|l| l.rows).unwrap_or_default();
        (
            self.hud_nav.list,
            self.hud_nav.list_selected,
            self.career_choice,
            self.ability_choice,
            self.weapon_skill_choice,
            self.notice,
            self.hud_nav.trust_companions,
        ) = saved;
        rows
    }
    fn macro_list(&mut self, kind: Kind, name: &str, target: Token) -> Result<(), String> {
        let lists: &[ListKind] = match kind {
            Kind::Magic => &[
                ListKind::White,
                ListKind::Black,
                ListKind::Songs,
                ListKind::Ninjutsu,
                ListKind::Summoning,
                ListKind::Blue,
                ListKind::Trust,
            ],
            Kind::Ability => &[ListKind::JobAbilities],
            Kind::WeaponSkill => &[ListKind::WeaponSkills],
            Kind::Pet => &[ListKind::Pet],
        };
        let wanted = macros::name_key(name);
        let found = lists.iter().find_map(|&list| {
            self.macro_rows(list)
                .into_iter()
                .find(|r| macros::label_matches(&r.label, &wanted))
                .map(|r| (list, r))
        });
        let Some((list, row)) = found else {
            return Err(format!(
                "No {} named \"{name}\" is available to you.",
                kind.noun()
            ));
        };
        self.macro_pretarget(target)?;
        self.run_hotbar_list(list, row.id, &row.label);
        self.macro_sub_target(target, &row.label)
    }
    /// A sub-target the action opened: `<me>`, `<t>`, `<bt>`, `<lastst>`
    /// and `<p0>`..`<p5>` choose it and confirm; `<st>` (and no target) leave it to the player.
    fn macro_sub_target(&mut self, target: Token, label: &str) -> Result<(), String> {
        let Some(sub) = self.sub_target else {
            return Ok(());
        };
        let candidate = match target {
            Token::Default | Token::Sub => return Ok(()),
            Token::SubNpc | Token::SubParty => return self.narrow_sub_target(target, label),
            token => self.stands_for(token).ok(),
        };
        match candidate.filter(|c| self.sub_candidates(sub.action).contains(c)) {
            Some(candidate) => {
                self.sub_target = Some(SubTarget {
                    action: sub.action,
                    candidate,
                });
                self.confirm_sub_target();
                Ok(())
            }
            None => {
                self.cancel_sub_target();
                Err(format!("{label}: that target cannot be chosen now."))
            }
        }
    }
    /// `<stnpc>` and `<stpc>`: the cursor steps through one kind only.
    fn narrow_sub_target(&mut self, target: Token, label: &str) -> Result<(), String> {
        use super::follow::SubKind;
        self.targets.sub_kind = Some(if target == Token::SubNpc {
            SubKind::Npcs
        } else {
            SubKind::Party
        });
        let Some(sub) = self.sub_target else {
            return Ok(());
        };
        let list = self.sub_candidates(sub.action);
        if list.is_empty() {
            self.cancel_sub_target();
            return Err(format!("{label}: no such target is near."));
        }
        if !list.contains(&sub.candidate) {
            self.cycle_sub_target(false);
        }
        Ok(())
    }
    fn macro_item(&mut self, name: &str, target: Token) -> Result<(), String> {
        let wanted = macros::name_key(name);
        let found = self.item_choices().into_iter().find_map(|entry| {
            let id = entry.item_id();
            let engine = entry.label();
            let label = self
                .item_art
                .as_ref()
                .map_or(engine.as_str(), |a| a.name(id, &engine))
                .to_string();
            // The list's name, or the engine's own.
            let own = world_core::inventory::Item::decode(id).map_or("", |i| i.label());
            [label.as_str(), own]
                .iter()
                .any(|l| macros::label_matches(l, &wanted))
                .then_some((id, label))
        });
        let Some((id, label)) = found else {
            return Err(format!("You have no item named \"{name}\"."));
        };
        self.macro_pretarget(target)?;
        self.run_hotbar_item(id, &label);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use world_core::jobs::Job;

    fn store(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("macros-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("character-test.macros")
    }
    fn type_text(play: &mut PlayState, text: &str) {
        play.chat_key(None, false, Some(text));
    }
    fn press(play: &mut PlayState, key: KeyCode) {
        play.chat_key(Some(key), false, None);
    }
    fn rows(play: &PlayState) -> (String, Vec<String>) {
        match play.game_modal() {
            Some(Modal::Warp { title, rows, .. }) => {
                (title, rows.into_iter().map(|r| r.label).collect())
            }
            other => panic!("no macro window: {other:?}"),
        }
    }

    /// `<stpc>` and `<stnpc>` leave the cursor one kind; a friendly target
    /// is `<t>` for a helpful spell.
    #[test]
    fn the_cursor_keeps_to_the_kind_asked_for() {
        use super::super::sub_target::SubAction;
        use world_core::spellbook::Spell;
        let mut play = super::super::tests::menu_play(Job::WhiteMage);
        play.begin_sub_target(SubAction::Spell(Spell::Cure));
        assert!(play.sub_target.is_some());
        assert!(play.narrow_sub_target(Token::SubParty, "Cure").is_ok());
        assert!(play.sub_target.is_some());
        assert!(play.narrow_sub_target(Token::SubNpc, "Cure").is_err());
        assert!(play.sub_target.is_none(), "Cure has no enemy to choose");
        // The next cursor is free again.
        play.begin_sub_target(SubAction::Spell(Spell::Cure));
        assert_eq!(play.sub_target.map(|s| s.candidate), Some(Candidate::Own));
        play.cancel_sub_target();
    }

    /// Ranged Attack shoots: without a bow it says why, and opens no page.
    #[test]
    fn the_ranged_attack_row_and_command_shoot() {
        use ui::field::MenuKind;
        let mut play = super::super::tests::menu_play(Job::Ranger);
        play.set_field_art(Some(super::super::tests::field_art()));
        let why = play.fire_ranged_blocker().map(str::to_owned);
        play.hud_nav.menu = Some((MenuKind::Abilities, 4));
        play.key(KeyCode::Enter, false);
        assert!(!play.skills_open);
        assert!(play.notice.is_some());
        if why.is_some() {
            assert_eq!(play.notice, why);
        }
        play.set_notice(None);
        play.run_macro_act(crate::macros::parse_chat("/ra").unwrap().unwrap());
        assert!(play.notice.is_some());
    }

    #[test]
    fn the_social_menu_opens_the_editor_which_types_saves_and_reloads() {
        use ui::field::MenuKind;
        let file = store("editor");
        let mut play = super::super::tests::menu_play(Job::WhiteMage);
        play.set_field_art(Some(super::super::tests::field_art()));
        play.set_macro_store(Some(file.clone()));
        // Social page, Macros (element 6) is no longer dimmed.
        play.key(KeyCode::NumpadSubtract, false);
        play.key(KeyCode::ArrowRight, false);
        assert_eq!(play.hud_menu(), Some((MenuKind::Social, 1)));
        assert!(!play.field_hud("Tester").menu.unwrap().disabled.contains(&6));
        assert!(play.modern_menu_pick(MenuKind::Social, 6));
        play.key(KeyCode::Enter, false);
        assert!(play.macro_window_open());
        let (title, labels) = rows(&play);
        assert_eq!(title, "Macros | Book 1, Set 1");
        assert_eq!(labels.len(), usize::from(PALETTE_ROWS));
        assert_eq!(labels[0], "Ctrl+1  (empty)");
        assert_eq!(labels[10], "Alt+1  (empty)");
        // Edit Ctrl+2: title, then two lines; WASD and digits are text.
        press(&mut play, KeyCode::ArrowDown);
        press(&mut play, KeyCode::Enter);
        assert!(rows(&play).0.starts_with("Macro Ctrl+2"));
        press(&mut play, KeyCode::Enter);
        type_text(&mut play, "HealerPlus");
        assert!(rows(&play).1[0].ends_with("HealerPl_"), "title is 8 chars");
        press(&mut play, KeyCode::Enter);
        press(&mut play, KeyCode::ArrowDown);
        press(&mut play, KeyCode::Enter);
        type_text(&mut play, "/ma \"Cure\" <me>");
        press(&mut play, KeyCode::ArrowDown);
        press(&mut play, KeyCode::Enter);
        type_text(&mut play, "/echo wasd 123");
        press(&mut play, KeyCode::Backspace);
        press(&mut play, KeyCode::Enter);
        // A typed row undone with Escape keeps its old text.
        press(&mut play, KeyCode::Enter);
        type_text(&mut play, "junk");
        press(&mut play, KeyCode::Escape);
        assert_eq!(rows(&play).1[2], "Line 2: /echo wasd 12");
        // Save.
        for _ in 0..5 {
            press(&mut play, KeyCode::ArrowDown);
        }
        press(&mut play, KeyCode::Enter);
        let (_, labels) = rows(&play);
        assert_eq!(labels[1], "Ctrl+2  HealerPl  /ma \"Cure\" <me>");
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("1.1.c2.title = HealerPl\n"), "{text}");
        assert!(text.contains("1.1.c2.2 = /echo wasd 12\n"), "{text}");
        // Another set is empty; the shown set is kept in the file.
        press(&mut play, KeyCode::ArrowRight);
        assert_eq!(rows(&play).0, "Macros | Book 1, Set 2");
        assert_eq!(rows(&play).1[1], "Ctrl+2  (empty)");
        press(&mut play, KeyCode::ArrowLeft);
        press(&mut play, KeyCode::Escape);
        assert!(!play.macro_window_open());
        // A new launch reads the file back.
        let mut again = super::super::tests::menu_play(Job::WhiteMage);
        again.set_macro_store(Some(file.clone()));
        let m = again.macros.palette.shown(1).unwrap();
        assert_eq!(m.title, "HealerPl");
        assert_eq!(m.lines[0], "/ma \"Cure\" <me>");
        // Delete on the palette clears it.
        again.open_macros();
        press(&mut again, KeyCode::ArrowDown);
        press(&mut again, KeyCode::Delete);
        assert!(again.macros.palette.shown(1).is_none());
        assert!(!std::fs::read_to_string(&file).unwrap().contains("c2"));
        std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
    }

    /// The palette holds the shown book and set and the held row's ten
    /// titles (an untitled macro its first command), and shows only
    /// while a macro can start; a click on a cell runs that slot.
    #[test]
    fn the_palette_shows_the_held_rows_titles_while_a_macro_can_start() {
        let file = store("palette");
        std::fs::write(
            &file,
            "version = 1\nbook = 3\nset = 5\n3.5.c1.title = Cure\n3.5.c1.1 = /echo one\n\
             3.5.c10.1 = /echo ten\n3.5.a2.title = Provoke\n3.5.a2.1 = /echo two\n\
             3.4.c2.title = Other\n3.4.c2.1 = /echo other\n",
        )
        .unwrap();
        let mut play = super::super::tests::menu_play(Job::Warrior);
        play.set_macro_store(Some(file.clone()));
        let ctrl = play.macro_palette(false, "Ctrl").unwrap();
        assert_eq!(
            (ctrl.book, ctrl.set, ctrl.alt, ctrl.keys.as_str()),
            (2, 4, false, "Ctrl")
        );
        assert_eq!(ctrl.titles.len(), ROW);
        assert_eq!(ctrl.titles[0], "Cure");
        assert_eq!(ctrl.titles[9], "/echo");
        assert!(ctrl.titles[1..9].iter().all(String::is_empty), "{ctrl:?}");
        assert_eq!(ctrl.heading(), "Ctrl  Book 3  Set 5");
        let alt = play.macro_palette(true, "Alt").unwrap();
        assert!(alt.alt);
        assert_eq!(alt.titles[1], "Provoke");
        assert_eq!(alt.slot(1), 11);
        assert!(alt.titles[0].is_empty());
        // Not over the macro window (nor any other window or list).
        play.open_macros();
        assert!(play.macro_palette(false, "Ctrl").is_none());
        assert!(!play.run_macro_slot(0));
        press(&mut play, KeyCode::Escape);
        assert!(!play.macro_window_open());
        assert!(play.macro_palette(false, "Ctrl").is_some());
        // A click on a cell runs that slot of the shown set.
        assert!(!play.run_macro_slot(SLOTS));
        assert!(play.run_macro_slot(0));
        assert_eq!(play.notice.as_deref(), Some("one"));
        assert!(play.run_macro_slot(11));
        assert_eq!(play.notice.as_deref(), Some("two"));
        std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_damaged_file_loads_what_it_can_and_a_newer_one_is_never_overwritten() {
        let file = store("damaged");
        std::fs::write(&file, "version = 1\nnonsense\n1.1.a3.1 = /heal\n").unwrap();
        let mut play = super::super::tests::menu_play(Job::Warrior);
        play.set_macro_store(Some(file.clone()));
        assert_eq!(play.macros.palette.shown(12).unwrap().lines[0], "/heal");
        std::fs::write(&file, "version = 9\n").unwrap();
        let mut play = super::super::tests::menu_play(Job::Warrior);
        play.set_macro_store(Some(file.clone()));
        assert_eq!(play.macros.palette.len(), 0);
        play.open_macros();
        press(&mut play, KeyCode::Enter);
        press(&mut play, KeyCode::Enter);
        type_text(&mut play, "X");
        press(&mut play, KeyCode::Enter);
        for _ in 0..SAVE {
            press(&mut play, KeyCode::ArrowDown);
        }
        press(&mut play, KeyCode::Enter);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "version = 9\n");
        assert!(play
            .macros
            .window
            .as_ref()
            .unwrap()
            .status
            .as_ref()
            .unwrap()
            .contains("left as it is"));
        std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
    }

    /// Tester report 0.142.0-rc17: with auto-run on R, neither Q nor R
    /// could be typed in the macro editor.
    #[test]
    fn the_macro_window_takes_letters_not_field_actions() {
        let mut play = super::super::tests::menu_play(Job::WhiteMage);
        play.set_macro_store(None);
        assert!(play.takes_field_keys());
        play.open_macros();
        assert!(play.macro_window_open() && !play.takes_field_keys());
    }

    #[test]
    fn a_macro_casts_through_the_menus_then_waits_before_its_next_line() {
        use world_core::spellbook::{Scroll, Spell};
        let mut play = super::super::tests::menu_play(Job::WhiteMage);
        assert!(play.command(Command::LearnRealScroll(Scroll::Cure)));
        let mut saved = play.snapshot(42);
        saved.health.hp = 1;
        play.restore(saved, 42).unwrap();
        play.set_field_art(Some(super::super::tests::field_art()));
        play.set_macro_store(None);
        let cure = play
            .macro_rows(ListKind::White)
            .into_iter()
            .find(|r| r.id == 1)
            .expect("the Cure row")
            .label;
        let mut m = Macro {
            title: "Heal".into(),
            ..Default::default()
        };
        m.lines[0] = format!("/ma \"{}\" <me>", cure.to_uppercase());
        m.lines[1] = "/wait 2".into();
        m.lines[2] = "/echo second line".into();
        play.macros.palette.put(0, 0, 0, m);
        // Modern's Ctrl row needs Shift (main.rs); the play state runs it.
        assert!(play.run_macro_key(false, KeyCode::Digit1));
        assert_eq!(play.real_magic.cast().unwrap().spell, Spell::Cure);
        assert!(play.sub_target().is_none(), "<me> confirmed the cursor");
        assert!(
            play.field_hud("Tester").actions.is_none(),
            "no list stays open"
        );
        // The echo waits two seconds of host ticks.
        let start = play.clock.ticks();
        let mut echoed = None;
        for _ in 0..200 {
            play.update(Vec2::ZERO, 1. / 60.);
            if play.notice.as_deref() == Some("second line") {
                echoed = Some(play.clock.ticks() - start);
                break;
            }
        }
        let echoed = echoed.expect("the echo line ran");
        assert!((119..=122).contains(&echoed), "after {echoed} ticks");
        assert!(!play.macros.runner.running());
        // An empty key says how to make one; an unknown name is refused.
        assert!(play.run_macro_key(true, KeyCode::Digit0));
        assert!(play
            .notice
            .as_deref()
            .unwrap()
            .starts_with("Alt+0: no macro"));
        play.run_macro_act(Act::List {
            kind: Kind::Magic,
            name: "Nothing Such".into(),
            target: Token::Me,
        });
        assert!(play.notice.as_deref().unwrap().contains("No spell"));
        // The window and the chat line keep the keys from the runner.
        play.open_macros();
        assert!(!play.run_macro_key(false, KeyCode::Digit1));
    }

    #[test]
    fn the_chat_line_runs_action_commands_and_reports_errors() {
        let mut play = super::super::tests::menu_play(Job::Warrior);
        play.chat_key(Some(KeyCode::KeyT), false, Some("t"));
        play.chat_key(None, false, Some("/echo hello"));
        play.chat_key(Some(KeyCode::Enter), false, None);
        assert_eq!(play.notice.as_deref(), Some("hello"));
        assert!(!play.chat.open());
        // A parse error keeps the line open with its reason.
        play.chat_key(Some(KeyCode::KeyT), false, Some("t"));
        play.chat_key(None, false, Some("/wait 1"));
        play.chat_key(Some(KeyCode::Enter), false, None);
        assert!(play.chat.open());
        play.chat_key(Some(KeyCode::Escape), false, None);
        // /item with an unknown name: a log line, the line closes.
        play.chat_key(Some(KeyCode::KeyT), false, Some("t"));
        play.chat_key(None, false, Some("/item \"No Such Thing\" <me>"));
        play.chat_key(Some(KeyCode::Enter), false, None);
        assert!(play.notice.as_deref().unwrap().contains("no item named"));
        // /macros opens the window.
        play.chat_key(Some(KeyCode::KeyT), false, Some("t"));
        play.chat_key(None, false, Some("/macros"));
        play.chat_key(Some(KeyCode::Enter), false, None);
        assert!(play.macro_window_open());
        // Emotes still go through a macro's chat line.
        press(&mut play, KeyCode::Escape);
        play.run_macro_act(Act::Chat("/cheer".into()));
        assert_eq!(
            play.emote.map(|e| e.kind),
            Some(world_core::emote::Kind::Cheer)
        );
    }

    #[test]
    fn heal_rests_and_items_use_the_item_path() {
        let mut play = super::super::tests::menu_play(Job::Warrior);
        let mut saved = play.snapshot(42);
        saved.health.hp = 1;
        play.restore(saved, 42).unwrap();
        play.run_macro_act(Act::Heal);
        assert!(play.notice.as_deref().unwrap().starts_with("Rest toggled"));
        play.run_macro_act(Act::Heal);
        let salve = world_core::inventory::Item::TrainingSalve;
        let before = play.inventory.count(salve);
        play.run_macro_act(Act::Item {
            name: salve.label().to_uppercase(),
            target: Token::Me,
        });
        let notice = play.notice.clone().unwrap_or_default();
        assert!(!notice.contains("no item named"), "{notice}");
        assert!(before == 0 || play.inventory.count(salve) < before || !notice.is_empty());
    }
}
