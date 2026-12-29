//! Front end S4f: the engine state the owned field HUD shows, and the keys
//! of its menus (`menuwind`, `normalmo`, `battlemo`, `attackmo`) and log.
//! Gate S4g adds the social page (`socialme`, Left/Right from the main
//! menu), the main-menu open sound 0014, the focus-cycle sound 0013 on
//! Numpad +, the press afterimage and cursor frames, the `pname` job/level
//! blocks and the engine hotkeys of the hidden action bar after the focused
//! entry's help string.
//!
//! The menus move along the owned records' nav links and play the original
//! cursor/confirm/cancel/error sounds. Every confirmed entry is wired to an
//! existing engine action by replaying that action's existing key through
//! the ordinary key path, so the menus add no new gameplay; entries the
//! engine has no action for are drawn dimmed and answer with the error sound.
//!
//! Keys (all existing keys keep their meaning):
//! - Numpad - opens/closes the main menu (the original menu key);
//! - Enter in the field, when it does not talk to someone, opens the command
//!   menu for the context: engaged, hostile target, or none;
//! - Numpad + focuses the log; Enter then opens the full log; Escape closes;
//! - Left/Right on the main menu turn to the social page and back.
//!
//! Status ids are the owned icon records' ids; the engine-effect to id
//! mapping in [`PlayState::field_statuses`] is engine-authored (see
//! `asset_cache::ui_hud::STATUS_IDS` for each id's checked meaning).
use super::*;
use asset_cache::ui_sounds::UiSound;
use ui::field::{FieldArt, FieldState, JobLevel, Member, MenuKind, MenuView, Status};
use world_core::authority::Action;

pub(super) mod hotbar;
mod statuses;

const TICKS: u32 = 60;
/// Rows of the full log (the record is 384 px tall at 16 px per line).
const FULL_LOG_ROWS: usize = 22;

#[derive(Default)]
pub(super) struct HudNav {
    art: Option<Arc<FieldArt>>,
    pub(super) menu: Option<(MenuKind, usize)>,
    pub(super) parents: Vec<(MenuKind, usize)>,
    pub(super) list: Option<ListKind>,
    pub(super) list_selected: Option<u16>,
    pub(super) emote_choice: Option<u16>,
    /// re823: the Trust list's character companions (read when it opens)
    /// and the role preset picked per roster row.
    pub(super) trust_companions: Vec<world_host::alter_egos::Companion>,
    pub(super) trust_presets: Vec<(u8, world_core::gambit::Preset)>,
    /// The companion (roster row) whose jobs the Trust list shows, and which
    /// of them is being chosen (`true`: the support job).
    pub(super) trust_jobs: Option<(u8, Option<bool>)>,
    sub_target_return: Option<(ListKind, u16)>,
    log_focus: bool,
    full_log: bool,
    replay: Vec<KeyCode>,
    pub(super) sounds: Vec<UiSound>,
    /// Clock tick of the last focus change (help line scroll).
    focus_tick: u64,
    /// The confirmed entry and the tick it was pressed (drawn pressed for
    /// `ui::field::PRESS_TICKS` after its menu closed).
    pressed: Option<(MenuKind, usize, u64)>,
    /// re837: the retail log window's open rows.
    log_collapse: ui::field::LogCollapse,
    /// Wheel notches over an open action list not yet turned into a row step.
    list_wheel: f32,
}

/// What a menu entry does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Entry {
    /// Replay these existing keys in order.
    Keys(&'static [KeyCode]),
    /// Report the target's difficulty (the engine's own wording).
    Check,
    Menu(MenuKind),
    List(ListKind),
    Traits,
    Ranged,
    Storage,
    /// re876: the Synthesis menu.
    Synthesis,
    /// The trade window.
    Trade,
    /// The treasure pool window.
    Treasure,
    /// re878: the Fishing menu.
    Fish,
    Config,
    ReturnTitle,
    /// Asks, then leaves the game.
    Shutdown,
    /// Report the Vana'diel time (the engine's clock label).
    Clock,
    /// The macro window (`play::macro_play`).
    Macros,
    /// The large map (`crate::area_map`); F2 shows and hides the round one.
    Map,
    /// The journal, at a part of it.
    Journal(JournalAt),
    /// A list window (`play::books`).
    Book(crate::macros::Book),
    /// The chat line, ready for `/itemsearch`.
    ItemSearch,
    /// No engine action: drawn dimmed, confirm plays the error sound.
    None,
}

/// Where the journal opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum JournalAt {
    Missions,
    Quests,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ListKind {
    White,
    Black,
    Songs,
    Summoning,
    Ninjutsu,
    Blue,
    Emotes,
    /// re823: the Magic menu's Trust category (alter egos and companions).
    Trust,
    JobAbilities,
    WeaponSkills,
    Pet,
    Geomancy,
}

const STATUS: &[KeyCode] = &[KeyCode::KeyK];
const EQUIPMENT: &[KeyCode] = &[KeyCode::KeyI];
const MAGIC: &[KeyCode] = &[KeyCode::KeyK];
const ITEMS: &[KeyCode] = &[KeyCode::KeyI, KeyCode::KeyO];
const ABILITIES: &[KeyCode] = &[KeyCode::KeyK, KeyCode::KeyA];
const PARTY: &[KeyCode] = &[KeyCode::KeyN];
const CHAT: &[KeyCode] = &[KeyCode::KeyT];
const ENGAGE: &[KeyCode] = &[KeyCode::KeyC];
const SWITCH: &[KeyCode] = &[KeyCode::Tab];

fn entry(kind: MenuKind, element: usize) -> Entry {
    use Entry::*;
    match (kind, element) {
        // menuwind: 1 Status, 2 Equipment, 3 Magic, 4 Items, 10 Synthesis,
        // 5 Abilities, 6 Party, 7 Trade, 8 Search, 9 Linkshell, 11 Region
        // Info, 12 Map (labels are the record's own sprites).
        (MenuKind::Main, 1) => Keys(STATUS),
        (MenuKind::Main, 2) => Keys(EQUIPMENT),
        (MenuKind::Main, 3) => Menu(MenuKind::Magic),
        (MenuKind::Main, 4) => Keys(ITEMS),
        (MenuKind::Main, 5) => Menu(MenuKind::Abilities),
        (MenuKind::Main, 6) => Keys(PARTY),
        (MenuKind::Main, 7) => Trade,
        (MenuKind::Main, 10) => Synthesis,
        (MenuKind::Main, 11) => Book(crate::macros::Book::Region),
        (MenuKind::Main, 12) => Map,
        // Search finds what you carry; there is no one else to find.
        (MenuKind::Main, 8) => ItemSearch,
        // normalmo: Chat, Abilities, Magic, Items, Treasure, Fish.
        (MenuKind::Normal, 1) => Keys(CHAT),
        (MenuKind::Normal | MenuKind::Battle, 5) | (MenuKind::Attack, 6) => Treasure,
        // re878: Fish.
        (MenuKind::Normal, 6) => Fish,
        // battlemo: Attack, Abilities, Magic, Items, Treasure, Check.
        (MenuKind::Battle, 1) => Keys(ENGAGE),
        (MenuKind::Battle, 6) => Check,
        // attackmo: Switch target, Abilities, Magic, Items, Disengage,
        // Treasure, Check.
        (MenuKind::Attack, 1) => Keys(SWITCH),
        (MenuKind::Attack, 5) => Keys(ENGAGE),
        (MenuKind::Attack, 7) => Check,
        (MenuKind::Normal | MenuKind::Battle | MenuKind::Attack, 2) => Menu(MenuKind::Abilities),
        (MenuKind::Normal | MenuKind::Battle | MenuKind::Attack, 3) => Menu(MenuKind::Magic),
        (MenuKind::Normal | MenuKind::Battle | MenuKind::Attack, 4) => Keys(ITEMS),
        // socialme: 1 Missions, 2 Quests, 3 Key Items (the engine journal),
        // 4 storage, 5 bazaar, 6 macros, 7 Config,
        // 8 help desk, 9 friends/emotes, 10 Clock, 11 shut down, 12 log out.
        (MenuKind::Social, 1) => Journal(JournalAt::Missions),
        (MenuKind::Social, 2) => Journal(JournalAt::Quests),
        (MenuKind::Social, 3) => Book(crate::macros::Book::KeyItems),
        (MenuKind::Social, 4) => Storage,
        (MenuKind::Social, 6) => Macros,
        (MenuKind::Social, 7) => Config,
        // ENGINE: with no help desk to call, its row lists the windows the
        // client's menus have no row for.
        (MenuKind::Social, 8) => Book(crate::macros::Book::Index),
        // Logging out goes to the title.
        (MenuKind::Social, 11) => Shutdown,
        (MenuKind::Social, 12) => ReturnTitle,
        (MenuKind::Social, 9) => List(ListKind::Emotes),
        (MenuKind::Social, 10) => Clock,
        (MenuKind::Magic, 1) => List(ListKind::White),
        (MenuKind::Magic, 2) => List(ListKind::Black),
        (MenuKind::Magic, 3) => List(ListKind::Songs),
        (MenuKind::Magic, 4) => List(ListKind::Ninjutsu),
        (MenuKind::Magic, 5) => List(ListKind::Summoning),
        (MenuKind::Magic, 6) => List(ListKind::Blue),
        // re823: the owned record's eighth entry (after Geomancy) is Trust.
        (MenuKind::Magic, 7) => List(ListKind::Geomancy),
        (MenuKind::Magic, 8) => List(ListKind::Trust),
        (MenuKind::Abilities, 1) => Traits,
        (MenuKind::Abilities, 2) => List(ListKind::JobAbilities),
        (MenuKind::Abilities, 3) => List(ListKind::WeaponSkills),
        (MenuKind::Abilities, 4) => Ranged,
        (MenuKind::Abilities, 6) => List(ListKind::Pet),
        _ => None,
    }
}

/// Why a row of the client's own menus leads nowhere here.
fn absent(kind: MenuKind, element: usize) -> Option<&'static str> {
    match (kind, element) {
        (MenuKind::Main, 9) => Some("There are no linkshells: you are the only player here."),
        (MenuKind::Social, 5) => Some("There is no bazaar: no one else is here to buy."),
        _ => None,
    }
}

/// Which hidden action-bar actions an entry's help line lists (authored).
fn hotkey_group(kind: MenuKind, element: usize) -> &'static [Action] {
    use Action::*;
    const FIGHT: &[Action] = &[Engage, Disengage, Strike];
    const ABILITY: &[Action] = &[
        Brace,
        Benediction,
        Manafont,
        FastBlade,
        HeavySwing,
        WaspSting,
        Combo,
        Rest,
    ];
    const MAGIC: &[Action] = &[Restore, Mend, Cure, Spark, Ember, Stone];
    const ITEM: &[Action] = &[Salve];
    match (kind, element) {
        (MenuKind::Main, 3) => MAGIC,
        (MenuKind::Main, 4) => ITEM,
        (MenuKind::Main, 5) => ABILITY,
        (MenuKind::Battle, 1) | (MenuKind::Attack, 1 | 5) => FIGHT,
        (MenuKind::Normal | MenuKind::Battle | MenuKind::Attack, 2) => ABILITY,
        (MenuKind::Normal | MenuKind::Battle | MenuKind::Attack, 3) => MAGIC,
        (MenuKind::Normal | MenuKind::Battle | MenuKind::Attack, 4) => ITEM,
        _ => &[],
    }
}

pub(crate) fn append_field_companions(
    rows: &mut Vec<Member>,
    career: world_core::jobs::Career,
    party_battle: world_core::party_battle::State,
) {
    use world_core::{party::Member as Companion, party_battle as battle};
    if party_battle.used() {
        let party = career.party();
        for m in Companion::ALL.into_iter().filter(|m| party.is_active(*m)) {
            let actor = party_battle.actor(m);
            let cap = party_battle.member_caps(m);
            rows.push(Member {
                name: battle::label(m).into(),
                // re823: a seated alter ego shows its own job and support job.
                job: Some(JobLevel {
                    job: party_battle.seat_job(m) as u8,
                    level: party_battle.level(),
                }),
                sub: party_battle.seat(m).sub.map(|s| JobLevel {
                    job: s as u8,
                    level: (party_battle.level() / 2).max(1),
                }),
                hp: (u32::from(actor.hp), u32::from(cap.hp)),
                mp: (u32::from(actor.mp), u32::from(cap.mp)),
                tp: u32::from(actor.tp),
                statuses: Vec::new(),
            });
        }
    } else if career.party().is_active(Companion::SanDoriaHealer) {
        // Before the optional actor pack, only the healer's legacy MP is known.
        rows.push(Member {
            name: battle::label(Companion::SanDoriaHealer).into(),
            job: None,
            sub: None,
            hp: (0, 0),
            mp: (
                u32::from(career.healer_companion_mp()),
                u32::from(world_core::party::HEALER_MP_CAP),
            ),
            tp: 0,
            statuses: Vec::new(),
        });
    }
}

impl PlayState {
    /// Front end S4f: the owned HUD art, when the cache is loaded; its menus
    /// and keys exist only then.
    pub fn set_field_art(&mut self, art: Option<Arc<FieldArt>>) {
        let same = match (&self.hud_nav.art, &art) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.hud_nav = HudNav {
                art,
                ..HudNav::default()
            };
        }
    }
    fn owned_hud(&self) -> bool {
        self.hud_nav.art.is_some() && self.gameplay_presentation()
    }
    /// re732: the owned item records for the item windows.
    pub fn set_item_art(&mut self, art: Option<Arc<ui::items::ItemArt>>) {
        let same = match (&self.item_art, &art) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.item_art = art;
        }
    }
    /// re732: the item and equipment screens use the owned windows (the
    /// HUD cache holds `inventor` and `equip`).
    pub(super) fn owned_items(&self) -> bool {
        self.owned_hud()
            && self
                .hud_nav
                .art
                .as_ref()
                .is_some_and(|a| a.menu("inventor").is_some() && a.menu("equip").is_some())
    }
    /// An owned record of the HUD cache.
    pub(super) fn hud_record(&self, name: &str) -> Option<ui::layout::Menu> {
        self.hud_nav.art.as_ref()?.menu(name).cloned()
    }
    /// The owned help string of `record` element `element`.
    pub(super) fn hud_help(&self, record: &str, element: usize) -> Option<String> {
        self.hud_nav
            .art
            .as_ref()?
            .help(record, element)
            .map(str::to_owned)
    }
    pub(super) fn ui_sound(&mut self, sound: UiSound) {
        self.hud_nav.sounds.push(sound);
    }
    /// The owned item windows' view this frame, when they are open.
    fn field_items(&self) -> Option<ui::field::ItemView> {
        if !self.owned_items() || !self.inventory_open || self.storage_menu.is_some() {
            return None;
        }
        match self.game_modal()? {
            ui::game::Modal::Items { .. } => Some(self.items_view()),
            ui::game::Modal::Equipment { .. } => Some(self.gear_view()),
            _ => None,
        }
    }
    /// Gate S4g: the owned field HUD is drawn; its command menus take over
    /// the engine-authored action bar's purpose (its keys keep working).
    pub fn owned_field_hud(&self) -> bool {
        self.owned_hud()
    }
    /// Existing keys a confirmed menu entry replays, oldest first.
    pub fn take_hud_replay(&mut self) -> Vec<KeyCode> {
        std::mem::take(&mut self.hud_nav.replay)
    }
    /// Interface sounds the HUD menus asked for.
    pub fn take_ui_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.hud_nav.sounds)
    }
    /// A HUD menu or the full log is open.
    /// The wheel while an action list (spells, abilities, weapon skills,
    /// emotes, Trust) is open: each notch steps the selection one row, as
    /// the arrow keys do, so every row can be reached with the mouse. True
    /// when a list took the wheel (the camera does not zoom then).
    pub fn list_wheel(&mut self, amount: f32) -> bool {
        // The storage window's list may be hundreds of rows long.
        if self.inventory_open && self.storage_menu.is_some() && amount.is_finite() {
            self.hud_nav.list_wheel += amount;
            while self.hud_nav.list_wheel.abs() >= 1. {
                let up = self.hud_nav.list_wheel > 0.;
                self.hud_nav.list_wheel -= self.hud_nav.list_wheel.signum();
                self.storage_key(if up {
                    KeyCode::ArrowUp
                } else {
                    KeyCode::ArrowDown
                });
            }
            return true;
        }
        if self.hud_nav.list.is_none() || !amount.is_finite() {
            self.hud_nav.list_wheel = 0.;
            return false;
        }
        self.hud_nav.list_wheel += amount;
        while self.hud_nav.list_wheel.abs() >= 1. && self.hud_nav.list.is_some() {
            let up = self.hud_nav.list_wheel > 0.;
            self.hud_nav.list_wheel -= self.hud_nav.list_wheel.signum();
            self.field_list_key(if up {
                KeyCode::ArrowUp
            } else {
                KeyCode::ArrowDown
            });
        }
        true
    }
    pub fn hud_menu_open(&self) -> bool {
        self.owned_hud()
            && (self.hud_nav.menu.is_some() || self.hud_nav.list.is_some() || self.hud_nav.full_log)
    }
    #[cfg(test)]
    pub(super) fn hud_menu(&self) -> Option<(MenuKind, usize)> {
        self.hud_nav.menu
    }

    fn entry_available(&self, e: Entry) -> bool {
        match e {
            Entry::None => false,
            Entry::Check => self.selected_target.is_some(),
            Entry::Clock | Entry::Traits | Entry::Ranged | Entry::Config | Entry::Macros => true,
            Entry::Book(_) | Entry::ItemSearch => true,
            Entry::ReturnTitle | Entry::Shutdown => {
                self.career.campaign().is_some() && self.online()
            }
            Entry::Storage => self.career.campaign().is_some() && self.online(),
            Entry::Synthesis => self.career.campaign().is_some(),
            Entry::Trade => self.career.campaign().is_some() && self.online(),
            Entry::Fish | Entry::Treasure => self.career.campaign().is_some(),
            Entry::List(ListKind::Emotes) => self
                .hud_nav
                .art
                .as_ref()
                .is_some_and(|a| a.menu("emote").is_some() || a.menu("ability").is_some()),
            Entry::Menu(_) | Entry::List(_) | Entry::Map => true,
            Entry::Keys(keys) if keys == PARTY => self.career.campaign().is_some(),
            Entry::Keys(_) | Entry::Journal(_) => true,
        }
    }
    fn disabled(&self, kind: MenuKind) -> Vec<usize> {
        let count = self
            .hud_nav
            .art
            .as_ref()
            .and_then(|a| a.menu(kind.record()))
            .map_or(0, |m| m.elements.len());
        (1..count)
            .filter(|&i| {
                let focusable = self
                    .hud_nav
                    .art
                    .as_ref()
                    .and_then(|a| a.menu(kind.record()))
                    .is_some_and(|m| m.focusable(i));
                focusable && !self.entry_available(entry(kind, i))
            })
            .collect()
    }
    fn open_hud_menu(&mut self, kind: MenuKind) -> bool {
        let Some(first) = self
            .hud_nav
            .art
            .as_ref()
            .and_then(|a| a.menu(kind.record()))
            .and_then(|m| m.first_focus())
        else {
            return false;
        };
        if kind == MenuKind::Main {
            self.hud_nav.parents.clear();
        }
        self.hud_nav.menu = Some((kind, first));
        self.hud_nav.log_focus = false;
        self.hud_nav.focus_tick = self.clock.ticks();
        true
    }
    // No menu stops an engaged fight: the main menu and the command menus
    // leave auto-attack running, as the original client does.
    fn command_menu_kind(&self) -> MenuKind {
        let hostile = self.selected_target.is_some_and(|id| {
            self.area.as_ref().is_some_and(|a| {
                a.actor(id)
                    .is_some_and(|a| a.role == world_core::area::Role::Hostile)
            })
        });
        if self.auto_attack.is_some() {
            MenuKind::Attack
        } else if hostile {
            MenuKind::Battle
        } else {
            MenuKind::Normal
        }
    }

    /// Keys while a HUD menu or the log has focus, and the keys that open
    /// them. `None` leaves the key to the ordinary handling.
    pub(super) fn hud_key(&mut self, key: KeyCode) -> Option<KeyAction> {
        if !self.owned_hud() {
            self.hud_nav.menu = None;
            self.hud_nav.log_focus = false;
            self.hud_nav.full_log = false;
            return None;
        }
        if self.skills_open
            && !self.hud_nav.parents.is_empty()
            && matches!(key, KeyCode::Escape | KeyCode::F8)
        {
            self.skills_open = false;
            self.hud_nav.menu = self.hud_nav.parents.pop();
            self.hud_nav.sounds.push(UiSound::Cancel);
            return Some(KeyAction::Handled);
        }
        if self.hud_nav.list.is_some() {
            return Some(self.field_list_key(key));
        }
        if let Some((kind, focus)) = self.hud_nav.menu {
            // The main menu's two pages: Left/Right turn between them.
            if matches!(kind, MenuKind::Main | MenuKind::Social)
                && matches!(key, KeyCode::ArrowLeft | KeyCode::ArrowRight)
            {
                let other = if kind == MenuKind::Main {
                    MenuKind::Social
                } else {
                    MenuKind::Main
                };
                let page = self
                    .hud_nav
                    .art
                    .as_ref()
                    .and_then(|a| a.menu(other.record()));
                if let Some(m) = page {
                    let focus = if m.focusable(focus) {
                        focus
                    } else {
                        m.first_focus().unwrap_or(focus)
                    };
                    self.hud_nav.menu = Some((other, focus));
                    self.hud_nav.focus_tick = self.clock.ticks();
                    self.hud_nav.sounds.push(UiSound::Cursor);
                }
                return Some(KeyAction::Handled);
            }
            let dir = match key {
                KeyCode::ArrowUp => Some(ui::layout::Dir::Up),
                KeyCode::ArrowDown => Some(ui::layout::Dir::Down),
                KeyCode::ArrowLeft => Some(ui::layout::Dir::Left),
                KeyCode::ArrowRight => Some(ui::layout::Dir::Right),
                _ => None,
            };
            if let Some(dir) = dir {
                let next = self
                    .hud_nav
                    .art
                    .as_ref()
                    .and_then(|a| a.menu(kind.record()))
                    .map_or(focus, |m| m.step(focus, dir));
                if next != focus {
                    self.hud_nav.menu = Some((kind, next));
                    self.hud_nav.focus_tick = self.clock.ticks();
                    self.hud_nav.sounds.push(UiSound::Cursor);
                }
                return Some(KeyAction::Handled);
            }
            match key {
                KeyCode::Enter | KeyCode::NumpadEnter => {
                    let e = entry(kind, focus);
                    if !self.entry_available(e) {
                        if let Some(why) = absent(kind, focus) {
                            self.set_notice(Some(why.into()));
                        }
                        self.hud_nav.sounds.push(UiSound::Error);
                        return Some(KeyAction::Handled);
                    }
                    self.hud_nav.sounds.push(UiSound::Confirm);
                    self.hud_nav.menu = None;
                    self.hud_nav.pressed = Some((kind, focus, self.clock.ticks()));
                    match e {
                        Entry::Keys(keys) => self.hud_nav.replay.extend_from_slice(keys),
                        Entry::Check => self.check_target(),
                        Entry::Clock => self.set_notice(Some(self.clock.label())),
                        Entry::Menu(next) => {
                            self.hud_nav.parents.push((kind, focus));
                            if !self.open_hud_menu(next) {
                                // v2 caches retain their established controls.
                                self.hud_nav
                                    .replay
                                    .extend_from_slice(if next == MenuKind::Magic {
                                        MAGIC
                                    } else {
                                        ABILITIES
                                    });
                            }
                        }
                        Entry::List(list) => self.open_field_list(list, kind, focus),
                        Entry::Storage => {
                            self.inventory_open = true;
                            self.open_storage();
                        }
                        Entry::Journal(at) => self.open_journal(at),
                        Entry::Synthesis => self.open_synthesis(),
                        Entry::Trade => self.open_trade(),
                        Entry::Treasure => self.open_treasure(),
                        Entry::Map => self.area_map_open = true,
                        Entry::Fish => self.open_fishing(),
                        Entry::Config => self.open_preferences(),
                        Entry::Macros => self.open_macros(),
                        Entry::ReturnTitle => self.open_return_title(),
                        Entry::Shutdown => self.open_shutdown(),
                        Entry::Traits => {
                            self.hud_nav.parents.push((kind, focus));
                            self.skills_open = true;
                            self.skills_page = 4;
                        }
                        Entry::Ranged => {
                            self.hud_nav.parents.clear();
                            self.fire_ranged_request();
                        }
                        Entry::Book(book) => self.open_book(book),
                        Entry::ItemSearch => self.open_search_line(),
                        Entry::None => {}
                    }
                    return Some(KeyAction::Handled);
                }
                KeyCode::Escape => {
                    self.hud_nav.sounds.push(UiSound::Cancel);
                    self.hud_nav.menu = if matches!(kind, MenuKind::Magic | MenuKind::Abilities) {
                        self.hud_nav.parents.pop()
                    } else {
                        None
                    };
                    return Some(KeyAction::Handled);
                }
                KeyCode::NumpadSubtract if matches!(kind, MenuKind::Main | MenuKind::Social) => {
                    self.hud_nav.sounds.push(UiSound::Cancel);
                    self.hud_nav.menu = None;
                    return Some(KeyAction::Handled);
                }
                // Any other key closes a command menu and keeps its meaning.
                _ => {
                    self.hud_nav.menu = None;
                    return None;
                }
            }
        }
        if self.hud_nav.log_focus {
            match key {
                KeyCode::Enter | KeyCode::NumpadEnter if !self.hud_nav.full_log => {
                    self.hud_nav.full_log = true;
                    self.hud_nav.sounds.push(UiSound::Confirm);
                    return Some(KeyAction::Handled);
                }
                KeyCode::Escape => {
                    self.hud_nav.full_log = false;
                    self.hud_nav.log_focus = false;
                    self.hud_nav.sounds.push(UiSound::Cancel);
                    return Some(KeyAction::Handled);
                }
                // The focus cycle moves on (here back to the field).
                KeyCode::NumpadAdd => {
                    self.hud_nav.full_log = false;
                    self.hud_nav.log_focus = false;
                    self.hud_nav.sounds.push(UiSound::FocusCycle);
                    return Some(KeyAction::Handled);
                }
                KeyCode::Enter | KeyCode::NumpadEnter => return Some(KeyAction::Handled),
                _ => {}
            }
        }
        if !matches!(key, KeyCode::NumpadSubtract | KeyCode::NumpadAdd)
            || self.hud_context() != HudContext::World
            || self.chat.open()
            || self.game_modal().is_some()
        {
            return None;
        }
        match key {
            KeyCode::NumpadSubtract => {
                // The main menu plays 0014 as it opens.
                if self.open_hud_menu(MenuKind::Main) {
                    self.hud_nav.sounds.push(UiSound::MenuOpen);
                }
                Some(KeyAction::Handled)
            }
            KeyCode::NumpadAdd => {
                self.hud_nav.log_focus = true;
                self.hud_nav.sounds.push(UiSound::FocusCycle);
                Some(KeyAction::Handled)
            }
            _ => None,
        }
    }
    /// Enter in the field when it did not talk to anyone.
    pub(super) fn open_command_menu(&mut self) -> bool {
        if !self.owned_hud()
            || self.hud_context() != HudContext::World
            || self.game_modal().is_some()
        {
            return false;
        }
        let kind = self.command_menu_kind();
        self.open_hud_menu(kind)
    }
    pub(super) fn check_target(&mut self) {
        let Some(id) = self.selected_target else {
            return;
        };
        let name = self
            .npcs
            .iter()
            .find(|n| n.id == id)
            .map_or_else(|| "Target".to_string(), |n| n.name.clone());
        self.set_notice(Some(match self.enemy_difficulty(id) {
            Some(difficulty) => match self.enemy_examined(id).map(|e| e.label()) {
                Some(told) if !told.is_empty() => format!("{name}: {difficulty}, {told}."),
                _ => format!("{name}: {difficulty}."),
            },
            None => format!("{name}: nothing to check."),
        }));
    }

    pub(super) fn open_field_list(&mut self, list: ListKind, parent: MenuKind, focus: usize) {
        // The child list has replaced this category. Its old nine-tick press
        // afterimage must not reappear when the list closes for target choice.
        self.hud_nav.pressed = None;
        self.hud_nav.parents.push((parent, focus));
        self.hud_nav.list = Some(list);
        self.hud_nav.list_selected = None;
        match list {
            ListKind::White | ListKind::Black => self.career_choice = Some(0),
            ListKind::WeaponSkills => self.open_weapon_skills(),
            ListKind::Emotes => self.hud_nav.emote_choice = self.emote_rows().first().map(|r| r.id),
            ListKind::Trust => self.open_trust_list(),
            _ => self.open_abilities(),
        }
        if let Some(row) = self
            .field_action_list()
            .and_then(|l| l.rows.first().cloned())
        {
            if let Some(shown) = self.game_modal() {
                self.modal_input_with_storage(&shown, row.choose, None);
            }
        }
    }
    fn close_field_list(&mut self) {
        self.hud_nav.list = None;
        self.hud_nav.emote_choice = None;
        self.career_choice = None;
        self.ability_choice = None;
        self.weapon_skill_choice = None;
    }
    pub(super) fn field_list_key(&mut self, key: KeyCode) -> KeyAction {
        let Some(list) = self.field_action_list() else {
            self.close_field_list();
            return KeyAction::Handled;
        };
        if key == KeyCode::Escape && self.trust_jobs_back() {
            self.hud_nav.sounds.push(UiSound::Cancel);
            return KeyAction::Handled;
        }
        if key == KeyCode::Escape {
            self.close_field_list();
            self.hud_nav.menu = self.hud_nav.parents.pop();
            self.hud_nav.sounds.push(UiSound::Cancel);
            return KeyAction::Handled;
        }
        if self.hud_nav.list == Some(ListKind::Trust) {
            return self.trust_list_key(key);
        }
        if key == KeyCode::Tab {
            let saved = (
                self.career_choice.take(),
                self.ability_choice.take(),
                self.weapon_skill_choice.take(),
                self.hud_nav.list.take(),
            );
            self.cycle_target(false, false);
            self.career_choice = saved.0;
            self.ability_choice = saved.1;
            self.weapon_skill_choice = saved.2;
            self.hud_nav.list = saved.3;
            return KeyAction::Handled;
        }
        let Some(shown) = self.game_modal() else {
            return KeyAction::Handled;
        };
        let count = list.rows.len();
        if count == 0 {
            return KeyAction::Handled;
        }
        let selected = list.selected.min(count - 1);
        let next = match key {
            KeyCode::ArrowUp => Some(selected.saturating_sub(1)),
            KeyCode::ArrowDown => Some((selected + 1).min(count - 1)),
            KeyCode::PageUp => Some(selected.saturating_sub(12)),
            KeyCode::PageDown => Some((selected + 12).min(count - 1)),
            KeyCode::Home => Some(0),
            KeyCode::End => Some(count - 1),
            _ => None,
        };
        if let Some(next) = next {
            self.modal_input_with_storage(&shown, list.rows[next].choose, None);
            self.hud_nav.sounds.push(UiSound::Cursor);
        } else if matches!(key, KeyCode::Enter | KeyCode::NumpadEnter) {
            let row = &list.rows[selected];
            if let Some(Command::UsePartyAbility { ability, .. }) =
                super::admitted_jobs::menu_command(row.id)
            {
                self.hud_nav.sub_target_return = self.hud_nav.list.map(|kind| (kind, row.id));
                self.close_field_list();
                self.begin_sub_target(super::sub_target::SubAction::PartyAbility(ability));
                self.restore_failed_hud_sub_target();
                return KeyAction::Handled;
            }
            if let ui::game::Hit::CastSpell(id) = row.confirm {
                if let Ok(spell) = world_core::spellbook::Spell::decode(id) {
                    self.hud_nav.sub_target_return = self.hud_nav.list.map(|kind| (kind, row.id));
                    self.close_field_list();
                    self.begin_sub_target(super::sub_target::SubAction::Spell(spell));
                    self.restore_failed_hud_sub_target();
                    return KeyAction::Handled;
                }
            }
            if let Some(song) = super::bard::song_row(row.id)
                .filter(|_| matches!(self.hud_nav.list, Some(ListKind::Songs)))
            {
                if super::bard::for_the_party(song) {
                    self.close_field_list();
                    let accepted = self.sing_to_the_party(song);
                    self.hud_nav.sounds.push(if accepted {
                        UiSound::Confirm
                    } else {
                        UiSound::Error
                    });
                    return KeyAction::Handled;
                }
                self.hud_nav.sub_target_return = self.hud_nav.list.map(|kind| (kind, row.id));
                self.close_field_list();
                self.begin_sub_target(super::sub_target::SubAction::Song(song));
                self.restore_failed_hud_sub_target();
                return KeyAction::Handled;
            }
            let accepted = if matches!(self.hud_nav.list, Some(ListKind::White | ListKind::Black))
                && super::admitted_jobs::menu_command(row.id).is_some()
            {
                row.blocker.is_none()
                    && self.command(super::admitted_jobs::menu_command(row.id).unwrap())
            } else {
                self.modal_input_with_storage(&shown, row.confirm, None)
            };
            self.hud_nav.sounds.push(if accepted {
                UiSound::Confirm
            } else {
                UiSound::Error
            });
        } else if matches!(key, KeyCode::ArrowLeft | KeyCode::ArrowRight) {
            self.cycle_magic_target(key == KeyCode::ArrowRight);
        }
        KeyAction::Handled
    }
    fn restore_failed_hud_sub_target(&mut self) {
        if self.sub_target.is_none() {
            let notice = self.notice.clone();
            self.resume_hud_sub_target();
            self.notice = notice;
        }
    }
    pub(super) fn finish_hud_sub_target(&mut self) {
        self.hud_nav.sub_target_return = None;
    }
    pub(super) fn resume_hud_sub_target(&mut self) {
        let Some((kind, id)) = self.hud_nav.sub_target_return.take() else {
            return;
        };
        self.hud_nav.list = Some(kind);
        self.hud_nav.list_selected = None;
        match kind {
            ListKind::White | ListKind::Black => self.career_choice = Some(0),
            _ => self.open_abilities(),
        }
        let choose = self
            .field_action_list()
            .and_then(|list| list.rows.into_iter().find(|row| row.id == id))
            .map(|row| row.choose);
        if let (Some(shown), Some(hit)) = (self.game_modal(), choose) {
            self.modal_input_with_storage(&shown, hit, None);
        }
    }

    pub(super) fn field_action_list(&self) -> Option<ui::field::ActionList> {
        use ui::{
            field::{ActionList, ActionRow},
            game::{Hit, Modal},
        };
        let kind = self.hud_nav.list?;
        if kind == ListKind::Trust {
            return Some(self.trust_action_list());
        }
        let modal = self.game_modal()?;
        let (title, record, selected_id, rows) = match modal {
            Modal::Career {
                selected, spells, ..
            } => {
                let mut rows: Vec<ActionRow> = spells
                    .into_iter()
                    .filter(|r| {
                        r.learned
                            && match kind {
                                ListKind::White => r.id < 144,
                                ListKind::Black => r.id >= 144,
                                _ => false,
                            }
                    })
                    .map(|r| ActionRow {
                        id: r.id,
                        label: r.label,
                        details: r.details,
                        blocker: r.cast_blocker,
                        choose: Hit::ChooseSpell(r.id),
                        confirm: Hit::CastSpell(r.id),
                    })
                    .collect();
                rows.extend(
                    self.admitted_job_rows()
                        .into_iter()
                        .filter(|r| {
                            super::admitted_jobs::magic_category(r.id)
                                == Some(if kind == ListKind::White { 1 } else { 2 })
                        })
                        .map(|r| ActionRow {
                            id: r.id,
                            label: r.label,
                            details: r.details,
                            blocker: r.blocker,
                            choose: Hit::ChooseFieldAction(r.id),
                            confirm: Hit::UseAbility(r.id),
                        }),
                );
                (
                    if kind == ListKind::White {
                        "White Magic"
                    } else {
                        "Black Magic"
                    },
                    "magic",
                    selected,
                    rows,
                )
            }
            Modal::Emotes { selected, rows } => {
                let rows = rows
                    .into_iter()
                    .map(|r| ActionRow {
                        id: r.id,
                        label: r.label,
                        details: r.details,
                        blocker: r.blocker,
                        choose: Hit::ChooseEmote(r.id),
                        confirm: Hit::UseEmote(r.id),
                    })
                    .collect();
                // The client's own emote list where the menu set has it.
                let record = if self
                    .hud_nav
                    .art
                    .as_ref()
                    .is_some_and(|a| a.menu("emote").is_some())
                {
                    "emote"
                } else {
                    "ability"
                };
                ("Emotes", record, selected, rows)
            }
            Modal::Abilities { selected, rows } => {
                let rows = rows
                    .into_iter()
                    .filter(|r| match kind {
                        ListKind::Songs => super::bard::song_row(r.id).is_some(),
                    ListKind::Ninjutsu => super::admitted_jobs::magic_category(r.id) == Some(4) && super::admitted_jobs::menu_command(r.id).is_some_and(|c| matches!(c,Command::CastNinjutsu(n) if self.ninja_runtime.knows(n))),
                    ListKind::Blue => super::admitted_jobs::magic_category(r.id) == Some(6) && super::admitted_jobs::menu_command(r.id).is_some_and(|c| matches!(c,Command::CastBlueMagic(n) if self.blue_book.is_set(n))),
                        ListKind::Geomancy => super::admitted_jobs::magic_category(r.id) == Some(7),
                        ListKind::Summoning => matches!(
                            super::summoner::menu_command(r.id),
                            Some(Command::SummonAvatar(_))
                        ),
                        ListKind::Pet => self.field_pet_ability_visible(r.id),
                        ListKind::JobAbilities => {
                            !r.label.starts_with("Buy ")
                                && !r.label.starts_with("Learn ")
                                && !r.label.starts_with("Claim ")
                                && !r.label.starts_with("Adopt ")
                                && !r.label.starts_with("Group-")
                                && !r.label.starts_with("Respec ")
                                && super::bard::song_row(r.id).is_none()
                                && super::admitted_jobs::magic_category(r.id).is_none()
                                && self.field_battle_ability_visible(r.id)
                        }
                        _ => false,
                    })
                    .map(|r| ActionRow {
                        id: r.id,
                        label: r.label,
                        details: r.details,
                        blocker: r.blocker,
                        choose: Hit::ChooseAbility(r.id),
                        confirm: Hit::UseAbility(r.id),
                    })
                    .collect();
                (
                    match kind {
                        ListKind::Songs => "Songs",
                        ListKind::Ninjutsu => "Ninjutsu",
                        ListKind::Blue => "Blue Magic",
                        ListKind::Summoning => "Summoning Magic",
                        ListKind::Pet => "Pet Commands",
                        ListKind::Geomancy => "Geomancy",
                        _ => "Job Abilities",
                    },
                    "ability",
                    selected,
                    rows,
                )
            }
            Modal::WeaponSkills { selected, rows, .. } => {
                let family = world_core::melee_skills::weapon(self.inventory);
                let rows = rows
                    .into_iter()
                    .filter(|r| {
                        world_core::weapon_skills::Id::from_id(r.id)
                            .is_ok_and(|id| id.family() == family)
                    })
                    .map(|r| ActionRow {
                        id: r.id,
                        label: r.label,
                        details: r.details,
                        blocker: r.blocker,
                        choose: Hit::ChooseWeaponSkill(r.id),
                        confirm: Hit::UseWeaponSkill(r.id),
                    })
                    .collect();
                ("Weapon Skills", "ability", selected, rows)
            }
            _ => return None,
        };
        let mut rows: Vec<ActionRow> = rows;
        // Modern's rows draw the recast on the icon; Classic's have their
        // name for it.
        if !self.modern_ui() {
            hotbar::name_recasts(self, kind, &mut rows);
        }
        let selected = rows
            .iter()
            .position(|r| r.id == self.hud_nav.list_selected.unwrap_or(selected_id))
            .unwrap_or(0);
        let hostile_provoke =
            kind == ListKind::JobAbilities && rows.get(selected).is_some_and(|row| row.id == 8000);
        Some(ActionList {
            title: title.into(),
            record,
            selected,
            rows,
            // Provoke selects a hostile through its own sub-target flow; the
            // friendly magic selector must not present Self as its target.
            target: if kind == ListKind::Emotes || hostile_provoke {
                None
            } else {
                self.magic_targets()
                    .into_iter()
                    .find(|r| r.id == self.magic_target)
                    .map(|r| r.label)
            },
        })
    }

    /// The statuses the player carries, in the engine's fixed order, with
    /// their owned status ids (engine-authored mapping).
    pub(super) fn field_statuses(&self) -> Vec<Status> {
        use world_core::friendly_afflictions::Effect;
        let mut out: Vec<(u16, Option<u32>)> = Vec::new();
        let mut push = |id: u16, ticks: Option<u32>| {
            if ticks != Some(0) {
                out.push((id, ticks));
            }
        };
        if self.player_asleep() {
            push(2, None);
        }
        for (id, effect) in [
            (3, Effect::Poison),
            (4, Effect::Paralyze),
            (5, Effect::Blind),
            (6, Effect::Silence),
        ] {
            push(id, Some(u32::from(self.afflictions.remaining(0, effect))));
        }
        // re768: a monster TP move's statuses (session-only, host clock):
        // Disease beside the trait pack's Virus, then Stun, Bind and the
        // stat, attack, evasion and defense downs, by owned status id.
        // re778: Baleful Gaze's petrification beside the trait pack's.
        use world_core::monster_skills::Status as Move;
        let now = self.clock.ticks();
        let moved =
            |s: Move| u32::try_from(self.monster_statuses.remaining(0, s, now)).unwrap_or(u32::MAX);
        push(
            7,
            Some(
                u32::from(self.party_battle.traits_extra.petrify(0))
                    .max(moved(Move::Petrification)),
            ),
        );
        push(
            8,
            Some(u32::from(self.party_battle.traits.virus(0)).max(moved(Move::Disease))),
        );
        for status in Move::ALL {
            if status.session()
                && !matches!(status, Move::Sleep | Move::Disease | Move::Petrification)
                && !status.on_user()
            {
                push(status.id(), Some(moved(status)));
            }
        }
        push(
            12,
            Some(u32::from(self.party_battle.traits_extra.gravity(0))),
        );
        push(13, Some(u32::from(self.pet_effects.slow_remaining(0))));
        let buffs = self.real_magic.effects.at(0);
        for (slot, id) in [
            (0, 40),
            (1, 41),
            (2, 42),
            (3, 43),
            (4, 33),
            (5, 36),
            (6, 39),
        ] {
            if buffs[slot].spell.is_some() {
                push(id, Some(buffs[slot].remaining));
            }
        }
        if let Some(spell) = buffs[7].spell {
            use world_core::spellbook::Spell::*;
            let id = match spell {
                Enfire => Some(94),
                Enblizzard => Some(95),
                Enaero => Some(96),
                Enstone => Some(97),
                Enthunder => Some(98),
                Enwater => Some(99),
                EnfireII => Some(277),
                EnblizzardII => Some(278),
                EnaeroII => Some(279),
                EnstoneII => Some(280),
                EnthunderII => Some(281),
                EnwaterII => Some(282),
                _ => None,
            };
            if let Some(id) = id {
                push(id, Some(buffs[7].remaining));
            }
        }
        if self.ninja_shadows.shadows() > 0 {
            push(66, Some(self.ninja_shadows.remaining()));
        }
        if self.thf.hidden() {
            push(76, Some(u32::from(self.thf.hidden_ticks())));
        }
        // The helpful ones, each number once (its longest time).
        let mut buffs: Vec<(u16, Option<u32>)> = Vec::new();
        self.buffs(&mut |id, ticks| {
            if ticks == Some(0) {
                return;
            }
            match buffs.iter_mut().find(|b| b.0 == id) {
                Some(b) => b.1 = b.1.zip(ticks).map(|(a, b)| a.max(b)),
                None => buffs.push((id, ticks)),
            }
        });
        out.extend(buffs);
        out.into_iter()
            .map(|(id, ticks)| Status {
                id,
                mark: statuses::mark(id),
                seconds: ticks.map(|t| t.div_ceil(TICKS)),
                // Last 16 s: off for a quarter second in every half second.
                faded: ticks.is_some_and(|t| t < 16 * TICKS && (t / 15) % 2 == 1),
            })
            .collect()
    }

    fn field_cast(&self) -> Option<(String, u16)> {
        let progress = |done: u32, total: u32| (done.min(total) * 1000 / total.max(1)) as u16;
        if let Some(cast) = self.summoner.summon() {
            return Some((
                cast.summon.label().into(),
                progress(
                    u32::from(cast.windup - cast.remaining),
                    u32::from(cast.windup),
                ),
            ));
        }
        if let Some(cast) = self.dark_magic.cast() {
            let total = u32::from(cast.spell.definition().cast_ticks);
            return Some((
                cast.spell.label().into(),
                progress(total.saturating_sub(u32::from(cast.remaining)), total),
            ));
        }
        if self.medicine.busy(0) {
            let total = u32::from(world_core::medicine::ACTIVATION);
            return Some((
                self.medicine.current_item(0).label().into(),
                progress(
                    total.saturating_sub(u32::from(self.medicine.remaining(0))),
                    total,
                ),
            ));
        }
        if let Some(using) = self.item_run.using {
            return Some((
                world_core::item_uses::label(using.item),
                progress(using.total.saturating_sub(using.left), using.total),
            ));
        }
        if self.item_use.busy() {
            let total = u32::from(world_core::item_use::WARP_TICKS);
            return Some((
                "Instant Warp".into(),
                progress(
                    total.saturating_sub(u32::from(self.item_use.remaining())),
                    total,
                ),
            ));
        }
        if let Some(cast) = self.real_magic.cast() {
            return Some((
                cast.spell.definition().label.to_string(),
                progress(
                    u32::from(cast.elapsed),
                    u32::from(self.real_cast_ticks().unwrap_or(1)),
                ),
            ));
        }
        // Aiming a ranged attack.
        if self.projectile.aiming() {
            let left = u32::from(self.projectile.remaining());
            let total = self
                .ranger
                .channel()
                .map(|c| u32::from(c.aim))
                .or_else(|| {
                    let shot = self.projectile.pending()?.shot;
                    Some(u32::from(world_core::ranged_combat::aim_ticks(shot)))
                })
                .unwrap_or(left)
                .max(left);
            return Some((
                "Ranged Attack".into(),
                progress(total.saturating_sub(left), total),
            ));
        }
        // re824: a Trust spell being cast.
        if let Some((name, elapsed, total)) = self.trust_casting() {
            return Some((
                format!("Trust: {name}"),
                progress(u32::from(elapsed), u32::from(total)),
            ));
        }
        None
    }

    fn field_party(&self, name: &str) -> Vec<Member> {
        let caps = self.resource_caps();
        let level = self.career.main().and_then(|job| {
            self.career
                .progress(job, world_core::job_content::rules_for(self.career).ok()?)
                .ok()
                .map(|p| (job, p.level))
        });
        let sub = world_core::job_content::rules_for(self.career)
            .ok()
            .and_then(|rules| self.career.support_level_for_selected(rules).ok())
            .flatten()
            .map(|(job, level)| JobLevel {
                job: job as u8,
                level,
            });
        let mut rows = vec![Member {
            name: name.into(),
            job: level.map(|(job, level)| JobLevel {
                job: job as u8,
                level,
            }),
            sub,
            hp: (u32::from(self.shown_player_hp()), u32::from(caps.hp)),
            mp: (u32::from(self.magic.mana), u32::from(caps.mp)),
            tp: u32::from(self.tactical.amount()),
            statuses: Vec::new(),
        }];
        append_field_companions(&mut rows, self.career, self.party_battle);
        // re778: the companions' statuses beside their rows (the rows follow
        // the active companions in order).
        if self.party_battle.used() {
            let party = self.career.party();
            let members = world_core::party::Member::ALL
                .into_iter()
                .filter(|m| party.is_active(*m));
            for (row, member) in rows.iter_mut().skip(1).zip(members) {
                row.statuses = self.friendly_status_ids(member as u8);
            }
        }
        rows.truncate(6);
        rows
    }

    /// The log rows: the battle log or local chat, whichever view is active
    /// (F3); an empty chat view shows the battle log, as the original log
    /// carries both. A draft being typed shows as the newest row.
    fn field_log(&self, rows: usize) -> Vec<String> {
        let log = &self.authority.snapshot().chat;
        let mut lines = if (self.battle_view || log.messages.is_empty()) && !self.chat.open() {
            self.battle_rows(rows)
        } else {
            log.messages
                .iter()
                .skip(log.messages.len().saturating_sub(rows))
                .map(|m| {
                    self.log_colours.paint(
                        Some(viewer::log_colours::Tone::Chat),
                        format!("{}: {}", m.author, m.text),
                    )
                })
                .collect()
        };
        // Modern has a box of its own for the line being typed.
        if self.chat.open() && !self.modern_ui() {
            lines.extend(self.chat.lines(log).into_iter().skip(1));
        }
        lines
    }
    /// The Modern chat box while a line is typed.
    pub fn chat_box(&self) -> Option<ui::modern::ChatBox> {
        self.chat.entry().map(|(draft, error)| ui::modern::ChatBox {
            draft: draft.into(),
            after: self.chat.after_caret(),
            error: error.map(Into::into),
        })
    }
    /// Everything the owned field HUD shows this frame.
    pub fn field_hud(&self, name: &str) -> FieldState {
        if !self.owned_hud() {
            return FieldState::default();
        }
        let full = self.hud_nav.full_log;
        FieldState {
            party: self.field_party(name),
            statuses: self.field_statuses(),
            cast: self.field_cast(),
            log: self.field_log(if full {
                FULL_LOG_ROWS
            } else {
                ui::field::LOG_LINES
            }),
            full_log: full,
            menu: self.field_menu(),
            event: None,
            actions: self.field_action_list(),
            items: self.field_items(),
        }
    }

    /// re837: the retail Classic field for this frame's `field`: the log
    /// opens a row per new line (the notice counts as one) and collapses
    /// after the hold; the focused log, the chat line, a scrolled log and
    /// the full log keep every row open.
    /// re843: `log` is the player's log settings (most rows, hold ticks or
    /// `None` for always open).
    pub fn retail_field(
        &mut self,
        field: &FieldState,
        ui_percent: u16,
        log: (usize, Option<u64>),
    ) -> ui::field::RetailField {
        let mut lines = field.log.clone();
        lines.extend(self.field_notice());
        let hold =
            self.hud_nav.log_focus || field.full_log || self.chat.open() || self.battle_scroll > 0;
        let tick = self.clock.ticks();
        ui::field::RetailField {
            log_rows: self
                .hud_nav
                .log_collapse
                .update_with(&lines, tick, hold, log.0, log.1),
            ui_percent,
        }
    }

    /// The open menu, or the confirmed one while it shows pressed.
    fn field_menu(&self) -> Option<MenuView> {
        if self.hud_nav.list.is_some() {
            return None;
        }
        let now = self.clock.ticks();
        let (kind, focus, pressed) = match (self.hud_nav.menu, self.hud_nav.pressed) {
            (Some((kind, focus)), _) => (kind, focus, false),
            (None, Some((kind, focus, at))) if now.saturating_sub(at) < ui::field::PRESS_TICKS => {
                (kind, focus, true)
            }
            _ => return None,
        };
        let hotkeys = hotkey_group(kind, focus)
            .iter()
            .filter(|a| self.bar_actions().contains(a))
            .map(|&a| crate::action_bar::lines(self, a, true).join(": "))
            .collect::<Vec<_>>()
            .join("  ");
        Some(MenuView {
            kind,
            focus,
            disabled: self.disabled(kind),
            // The hand steps through its six frames every 4 ticks.
            frame: ((now / 4) % 6) as usize,
            pressed,
            hotkeys,
            focus_ticks: now
                .saturating_sub(self.hud_nav.focus_tick)
                .min(u64::from(u32::MAX)) as u32,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn earned_legacy_healer_is_visible_with_only_known_vitals() {
        use world_core::{jobs::Job, party::Member as Companion};
        let (play, _) =
            super::super::party_abilities::tests::fixture(Job::Warrior, false, false, false);
        let healer = Companion::SanDoriaHealer;
        assert!(!play.party_battle.used());
        assert_eq!(play.field_party("Tester").len(), 1);
        let mut career = play.career;
        career.recruit_companion(healer).unwrap();
        career.invite_companion(healer).unwrap();
        let mut rows = Vec::new();
        append_field_companions(&mut rows, career, play.party_battle);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].name, world_core::party_battle::label(healer));
        assert_eq!(rows[0].hp, (0, 0));
        assert_eq!(
            rows[0].mp,
            (
                u32::from(career.healer_companion_mp()),
                u32::from(world_core::party::HEALER_MP_CAP)
            )
        );
        assert!(rows[0].job.is_none());
        let pack = world_core::party_battle::State::adopt(career).unwrap();
        rows.clear();
        append_field_companions(&mut rows, career, pack);
        assert_eq!(rows.len(), 1);
        assert!(rows[0].hp.1 > 0);
        assert!(rows[0].job.is_some());
        career.dismiss_companion(healer).unwrap();
        rows.clear();
        append_field_companions(&mut rows, career, pack);
        assert!(rows.is_empty());
    }

    #[test]
    fn every_focusable_entry_is_wired_or_dimmed() {
        // Main menu: everything but Linkshell has an engine action.
        for (i, wired) in [
            (1, true),
            (2, true),
            (3, true),
            (4, true),
            (5, true),
            (6, true),
            // Trade.
            (7, true),
            // Search, among what you carry.
            (8, true),
            (9, false),
            // re876: Synthesis.
            (10, true),
            // Region Info.
            (11, true),
            (12, true),
        ] {
            assert_eq!(
                entry(MenuKind::Main, i) != Entry::None,
                wired,
                "menuwind {i}"
            );
        }
        assert_eq!(entry(MenuKind::Battle, 1), Entry::Keys(ENGAGE));
        assert_eq!(entry(MenuKind::Attack, 5), Entry::Keys(ENGAGE));
        assert_eq!(entry(MenuKind::Attack, 1), Entry::Keys(SWITCH));
        assert_eq!(entry(MenuKind::Battle, 6), Entry::Check);
        assert_eq!(entry(MenuKind::Normal, 5), Entry::Treasure, "treasure");
        // re878: Fish opens the Fishing menu.
        assert_eq!(entry(MenuKind::Normal, 6), Entry::Fish, "fish");
        assert_eq!(
            [1, 2].map(|i| entry(MenuKind::Social, i)),
            [JournalAt::Missions, JournalAt::Quests].map(Entry::Journal)
        );
        assert_eq!(
            [3, 8].map(|i| entry(MenuKind::Social, i)),
            [crate::macros::Book::KeyItems, crate::macros::Book::Index].map(Entry::Book)
        );
        assert_eq!(entry(MenuKind::Social, 7), Entry::Config);
        assert_eq!(entry(MenuKind::Social, 10), Entry::Clock);
        assert_eq!(entry(MenuKind::Social, 4), Entry::Storage);
        assert_eq!(entry(MenuKind::Social, 9), Entry::List(ListKind::Emotes));
        assert_eq!(entry(MenuKind::Social, 11), Entry::Shutdown);
        assert_eq!(entry(MenuKind::Social, 12), Entry::ReturnTitle);
        assert_eq!(entry(MenuKind::Social, 6), Entry::Macros);
        assert_eq!(entry(MenuKind::Social, 5), Entry::None, "bazaar");
        assert_eq!(
            hotkey_group(MenuKind::Normal, 3),
            hotkey_group(MenuKind::Main, 3)
        );
        assert!(hotkey_group(MenuKind::Attack, 5).contains(&Action::Disengage));
    }
}
