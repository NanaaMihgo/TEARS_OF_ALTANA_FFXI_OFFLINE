//! The list windows the menus and text commands open: Currencies, Key
//! Items, Equipment Sets, Region Info, Log Filters, Map Markers and the item
//! search. ENGINE layout, the list window both interfaces draw
//! (`Modal::Warp`), so the keys, the pad and the pointer work in each alike.
//!
//! What the player chooses in them (log filters, map markers, the key items
//! already looked at) is presentation preference: it stands beside the macro
//! file as `character-<id>.pages`, never in a save.
use super::*;
use crate::macros::{self, Book, GEAR_SETS};
use asset_cache::ui_sounds::UiSound;
use std::collections::BTreeSet;
use std::path::PathBuf;
use ui::game::{Hit, JournalKind, Modal, ServiceChoice};
use viewer::log_colours::Tone;
use world_core::{inventory::Item, loadout::Slot};

/// Rows a list window can name.
const ROWS: usize = 256;
/// Markers kept in one area, and the letters of a marker's note.
const MARKERS: usize = 50;
const NOTE_MAX: usize = 24;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Page {
    /// The list of these windows ([`INDEX`]).
    Index,
    Currencies,
    /// The key item categories.
    Categories,
    /// One category's key items (the client's category; [`OTHER`]).
    KeyItems(u8),
    /// One key item, by its place in that list.
    KeyItem(u8, u8),
    Sets,
    Set(u8),
    Region,
    Filters,
    Markers,
    /// `/itemsearch`: what was found.
    Items(String, Vec<String>),
}
/// The windows of the index, in its order.
const INDEX: [(Book, &str); 6] = [
    (Book::Currencies, "Currencies"),
    (Book::KeyItems, "Key Items"),
    (Book::EquipmentSets, "Equipment Sets"),
    (Book::Region, "Region Info"),
    (Book::MapMarkers, "Map Markers"),
    (Book::LogFilters, "Log Filters"),
];
/// The category of a key item the client's table does not name.
const OTHER: u8 = u8::MAX;
/// A set's rows.
const WEAR: u8 = 0;
const KEEP: u8 = 1;
const NAME: u8 = 2;
const LOOK: u8 = 3;
const CLEAR: u8 = 4;

#[derive(Clone, Debug)]
struct Window {
    page: Page,
    selected: u8,
    status: Option<String>,
    /// The text being typed (a set's name, a marker's note).
    draft: Option<String>,
}

/// A place the player marked on the large map.
#[derive(Clone, Debug, PartialEq)]
pub struct Marker {
    pub zone: u16,
    pub at: Vec3,
    pub note: String,
}

#[derive(Default)]
pub struct Books {
    window: Option<Window>,
    store: Option<PathBuf>,
    loaded: Option<Option<PathBuf>>,
    locked: bool,
    /// Kinds of log line that are left out ([`Tone::id`]).
    muted: BTreeSet<&'static str>,
    markers: Vec<Marker>,
    /// Key items looked at (`macros::name_key`); `None` until the window
    /// first opens, which counts everything held then as looked at.
    seen: Option<BTreeSet<String>>,
    /// `/lockstyle`: the armor the body is drawn in (head, body, hands,
    /// legs, feet), until it is turned off or the main job changes.
    look: Option<(Option<world_core::jobs::Job>, [Option<Item>; 5])>,
}

/// One key item held.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Held {
    category: u8,
    /// Its place in the client's table.
    order: usize,
    name: String,
    text: String,
}

const ARMOR: [Slot; 5] = [Slot::Head, Slot::Body, Slot::Hands, Slot::Legs, Slot::Feet];
const HEADER: &str =
    "# Tears of Altana Offline windows: presentation preference, never part of a save.\n";

impl Books {
    fn serialize(&self) -> String {
        let mut out = format!("{HEADER}version = 1\n");
        for id in &self.muted {
            out.push_str(&format!("mute = {id}\n"));
        }
        for m in &self.markers {
            out.push_str(&format!(
                "marker = {} {:.1} {:.1} {:.1} {}\n",
                m.zone, m.at.x, m.at.y, m.at.z, m.note
            ));
        }
        if let Some(seen) = &self.seen {
            out.push_str("looked = at key items\n");
            for name in seen {
                out.push_str(&format!("seen = {name}\n"));
            }
        }
        out
    }
    /// Reads the file's text; a line this version does not know is skipped.
    fn read(&mut self, text: &str) -> Result<(), String> {
        let mut lines = text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'));
        if lines.next() != Some("version = 1") {
            return Err("unknown version".into());
        }
        for line in lines {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let value = value.trim();
            match key.trim() {
                "mute" => self
                    .muted
                    .extend(Tone::ALL.iter().map(|t| t.id()).find(|id| *id == value)),
                "marker" => {
                    let mut f = value.splitn(5, ' ');
                    let zone = f.next().and_then(|z| z.parse().ok());
                    let mut n = || f.next().and_then(|v| v.parse::<f32>().ok());
                    let at = (n(), n(), n());
                    if let (Some(zone), (Some(x), Some(y), Some(z))) = (zone, at) {
                        let at = Vec3::new(x, y, z);
                        if at.is_finite() {
                            self.markers.push(Marker {
                                zone,
                                at,
                                note: macros::clean(f.next().unwrap_or(""), NOTE_MAX),
                            });
                        }
                    }
                }
                "looked" => {
                    self.seen.get_or_insert_default();
                }
                "seen" => {
                    self.seen.get_or_insert_default().insert(value.into());
                }
                _ => {}
            }
        }
        Ok(())
    }
    fn set_store(&mut self, store: Option<PathBuf>) {
        if self.loaded.as_ref() == Some(&store) {
            return;
        }
        self.loaded = Some(store.clone());
        let window = self.window.take();
        *self = Self {
            window,
            store,
            loaded: self.loaded.take(),
            ..Self::default()
        };
        let Some(path) = self.store.clone() else {
            return;
        };
        let read = match std::fs::read_to_string(&path) {
            Ok(text) => self.read(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.to_string()),
        };
        if let Err(e) = read {
            log::warn!("{} ignored and kept: {e}", path.display());
            self.locked = true;
        }
    }
    fn save(&self) {
        let Some(path) = self.store.as_ref().filter(|_| !self.locked) else {
            return;
        };
        let temp = path.with_extension("pages.tmp");
        if let Err(e) =
            std::fs::write(&temp, self.serialize()).and_then(|()| std::fs::rename(&temp, path))
        {
            log::warn!("not saved to {}: {e}", path.display());
        }
    }
    pub fn open(&self) -> bool {
        self.window.is_some()
    }
}

/// A number with its thousands apart.
fn grouped(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn nation(owner: u8) -> &'static str {
    match owner {
        0 => "San d'Oria",
        1 => "Bastok",
        2 => "Windurst",
        world_core::conquest::BEASTMEN => "Beastmen",
        _ => "no one",
    }
}

impl PlayState {
    pub fn set_books_store(&mut self, store: Option<PathBuf>) {
        self.books.set_store(store);
    }
    /// Whether log lines of this kind are left out.
    pub(super) fn log_muted(&self, tone: Tone) -> bool {
        self.books.muted.contains(tone.id())
    }
    pub(super) fn log_kind_muted(&self, kind: &world_core::battle::Kind) -> bool {
        !self.books.muted.is_empty() && Tone::of(kind).is_some_and(|t| self.log_muted(t))
    }
    /// Whether a window that takes typed text is open: every key is its own.
    pub fn typing_window_open(&self) -> bool {
        self.macro_window_open() || self.books_open()
    }
    /// The markers of the area the player is in (`crate::area_map` draws
    /// them).
    pub fn markers_here(&self) -> impl Iterator<Item = &Marker> {
        let here = world_core::quest_guide::here(self);
        self.books
            .markers
            .iter()
            .filter(move |m| Some(m.zone) == here)
    }

    /// The armor the body is drawn in: what is worn, or the locked style.
    pub fn drawn_armor(&self) -> [Option<Item>; 5] {
        match self.books.look {
            Some((job, look)) if job == self.career.main() => look,
            _ => ARMOR.map(|s| self.inventory.equipped(s)),
        }
    }
    /// `/lockstyle [on|off]`. ENGINE: weapons are always drawn as held, and
    /// the style ends with a job change or the session.
    pub(super) fn lock_style(&mut self, on: Option<bool>) {
        let on = on.unwrap_or(self.books.look.is_none());
        self.books.look = on.then(|| {
            let worn = ARMOR.map(|s| self.inventory.equipped(s));
            (self.career.main(), worn)
        });
        self.set_notice(Some(
            if on {
                "Style lock on: you keep this look whatever armor you change to."
            } else {
                "Style lock off."
            }
            .into(),
        ));
    }
    pub(super) fn lock_style_set(&mut self, n: u8) -> Result<(), String> {
        let set = self
            .gear_sets
            .sets
            .get(&n)
            .ok_or_else(|| format!("Equipment set {} is empty.", n + 1))?;
        let look = ARMOR.map(|s| set.worn[s as usize]);
        self.books.look = Some((self.career.main(), look));
        self.set_notice(Some(format!(
            "Style lock on: the look of {}.",
            self.gear_set_label(n)
        )));
        Ok(())
    }

    pub(super) fn open_book(&mut self, book: Book) {
        self.hud_nav.menu = None;
        let page = match book {
            Book::Index => Page::Index,
            Book::Currencies => Page::Currencies,
            Book::KeyItems => {
                if self.books.seen.is_none() {
                    let held = self.held_key_items();
                    self.books.seen =
                        Some(held.iter().map(|h| macros::name_key(&h.name)).collect());
                    self.books.save();
                }
                Page::Categories
            }
            Book::EquipmentSets => Page::Sets,
            Book::Region => Page::Region,
            Book::LogFilters => Page::Filters,
            Book::MapMarkers => Page::Markers,
        };
        self.show_page(page, 0);
    }
    pub(super) fn open_item_search(&mut self, name: &str) {
        let found = self.find_items(name);
        self.show_page(Page::Items(name.into(), found), 0);
    }
    fn show_page(&mut self, page: Page, selected: u8) {
        self.books.window = Some(Window {
            page,
            selected,
            status: None,
            draft: None,
        });
    }
    pub(super) fn books_open(&self) -> bool {
        self.books.open()
    }

    /// Every balance the engine keeps for the character.
    fn currencies(&self) -> Vec<(String, u32)> {
        let mut out = Vec::new();
        let mut add = |name: &str, n: u32| out.push((name.to_owned(), n));
        add("Gil", self.wallet.gil());
        for n in 0..3 {
            let points = self.conquest.points(n);
            add(&format!("Conquest points ({})", nation(n)), points);
        }
        add("Sparks of Eminence", self.roe.sparks());
        // The seals and crests are items here (Shami takes no deposit),
        // wherever they are kept.
        for id in [1126, 1127, 2955, 2956, 2957] {
            let Ok(item) = Item::decode(id) else { continue };
            let carried: u16 = (0..world_core::mog_bags::BAGS)
                .map(|b| self.mog_room.bags.count(b, item))
                .sum();
            let kept =
                self.mog_house.safe.count(item) + std::ops::Deref::deref(self).storage.count(item);
            let n = self.inventory.count(item) + carried + kept;
            add(self.item_name(item), n.into());
        }
        for area in (0..world_core::assault::AREAS as u8).filter_map(world_core::assault::area_of) {
            add(
                &format!("Assault points ({})", area.name),
                self.assault.points(area.index),
            );
        }
        add("Nyzul Isle tokens", self.nyzul.tokens());
        add("Traverser Stones", self.abyssea.stones().into());
        add("Cruor", self.abyssea.cruor());
        add("Bayld", self.soa.bayld());
        add("Zeni", self.side.znm.zeni);
        add("Valor tabs", self.side.tabs.held);
        add("Ancient Beastcoins (stored)", self.side.coins.stored);
        add("Domain points", self.side.domain);
        for craft in world_core::crafting::Craft::ALL {
            let points = self.side.guild.held[craft.index()];
            if points > 0 {
                add(&format!("Guild points ({})", craft.label()), points);
            }
        }
        out
    }

    /// Every key item held, in the client's categories and order.
    fn held_key_items(&self) -> Vec<Held> {
        let mut names: Vec<(Option<u16>, String)> = self
            .key_items_held()
            .into_iter()
            .map(|n| (None, n))
            .collect();
        names.extend(
            self.quest_log
                .keys()
                .map(|k| (Some(k), world_core::quest_log::key_item_name(k))),
        );
        names.extend(
            self.acp
                .keys()
                .map(|k| (Some(k), world_core::acp::key_item_name(k).to_owned())),
        );
        let story = self.wotg.mission_key_items(&self.key_items);
        names.extend(
            story
                .into_iter()
                .chain(self.soa.mission_key_items())
                .map(|n| (None, n.to_owned())),
        );
        let mut out: Vec<Held> = Vec::new();
        for (id, name) in names {
            let held = match crate::key_item_names::find(id, &name) {
                Some((order, e)) => Held {
                    category: e.category,
                    order,
                    name: e.name.clone(),
                    text: e.text.clone(),
                },
                None => Held {
                    category: OTHER,
                    order: usize::MAX,
                    name,
                    text: String::new(),
                },
            };
            let key = macros::name_key(&held.name);
            if !out.iter().any(|h| macros::name_key(&h.name) == key) {
                out.push(held);
            }
        }
        out.sort_by(|a, b| (a.category, a.order, &a.name).cmp(&(b.category, b.order, &b.name)));
        out
    }
    fn is_new(&self, held: &Held) -> bool {
        let seen = self.books.seen.as_ref();
        seen.is_some_and(|s| !s.contains(&macros::name_key(&held.name)))
    }
    /// The categories that hold something: which, its name, how many, and
    /// whether one is new.
    fn key_categories(&self) -> Vec<(u8, String, usize, bool)> {
        let mut out: Vec<(u8, String, usize, bool)> = Vec::new();
        for held in self.held_key_items() {
            let new = self.is_new(&held);
            match out.iter_mut().find(|c| c.0 == held.category) {
                Some(c) => {
                    c.2 += 1;
                    c.3 |= new;
                }
                None => {
                    let name = crate::key_item_names::categories()
                        .get(usize::from(held.category))
                        .map_or("Other Key Items", |c| c);
                    out.push((held.category, name.to_owned(), 1, new));
                }
            }
        }
        out
    }
    fn key_items_of(&self, category: u8) -> Vec<Held> {
        let mut held = self.held_key_items();
        held.retain(|h| h.category == category);
        held
    }

    /// The page's title, its two lines and its rows.
    fn book_rows(&self, page: &Page) -> (String, Vec<String>, Vec<String>) {
        const CLOSE: &str = "Esc closes.";
        const BACK: &str = "Esc goes back.";
        let new = |n: bool| if n { "  (new)" } else { "" };
        match page {
            Page::Index => (
                "Help Desk".into(),
                vec![format!("Time played: {}", self.play_time()), CLOSE.into()],
                INDEX.iter().map(|(_, name)| (*name).into()).collect(),
            ),
            Page::Currencies => (
                "Currencies".into(),
                vec![CLOSE.into()],
                self.currencies()
                    .into_iter()
                    .map(|(name, n)| format!("{name}: {}", grouped(n)))
                    .collect(),
            ),
            Page::Categories => {
                let rows: Vec<String> = self
                    .key_categories()
                    .into_iter()
                    .map(|(_, name, n, is_new)| format!("{name} ({n}){}", new(is_new)))
                    .collect();
                let line = match rows.is_empty() {
                    true => "You hold no key items.",
                    false => "Enter opens a category.",
                };
                ("Key Items".into(), vec![line.into(), CLOSE.into()], rows)
            }
            Page::KeyItems(category) => (
                crate::key_item_names::categories()
                    .get(usize::from(*category))
                    .cloned()
                    .unwrap_or_else(|| "Other Key Items".into()),
                vec!["Enter reads about one.".into(), BACK.into()],
                self.key_items_of(*category)
                    .iter()
                    .map(|h| format!("{}{}", h.name, new(self.is_new(h))))
                    .collect(),
            ),
            Page::KeyItem(..) => Default::default(),
            Page::Sets => (
                "Equipment Sets".into(),
                vec![
                    "Enter opens a set. In a macro: /equipset and its number.".into(),
                    CLOSE.into(),
                ],
                (0..GEAR_SETS as u8)
                    .map(|n| match self.gear_sets.sets.get(&n) {
                        Some(s) => format!(
                            "{}  ({} pieces)",
                            self.gear_set_label(n),
                            s.worn.iter().flatten().count()
                        ),
                        None => format!("{}  (empty)", self.gear_set_label(n)),
                    })
                    .collect(),
            ),
            Page::Set(n) => {
                let worn = self.gear_sets.sets.get(n).map(|s| {
                    let names: Vec<&str> = s
                        .worn
                        .iter()
                        .flatten()
                        .map(|i| self.item_name(*i))
                        .collect();
                    names.join(", ")
                });
                (
                    self.gear_set_label(*n),
                    vec![worn.unwrap_or_else(|| "This set is empty.".into())],
                    vec![
                        "Wear it".into(),
                        "Keep what I wear now".into(),
                        "Name it".into(),
                        "Lock my look to it".into(),
                        "Empty it".into(),
                    ],
                )
            }
            Page::Region => {
                use world_core::conquest;
                let here = world_core::quest_guide::here(self).map(world_core::field_drops::region);
                let rows = conquest::CONTROL_SOURCE
                    .lines()
                    .filter(|l| !l.starts_with('#'))
                    .filter_map(|l| {
                        let mut f = l.split('\t');
                        let region: u8 = f.next()?.parse().ok()?;
                        let owner = nation(conquest::owner(region)?);
                        let mark = if here == Some(region) { "  (here)" } else { "" };
                        Some(format!("{}: {owner}{mark}", titled(f.next()?)))
                    })
                    .collect();
                let place = world_core::quest_guide::here(self)
                    .map(world_core::warp_network::zone_label)
                    .unwrap_or_default();
                let signet = match self.conquest.signet() {
                    true => format!("Signet: {} min left.", self.conquest.signet_left() / 3600),
                    false => "You have no Signet.".into(),
                };
                (
                    "Region Info".into(),
                    vec![format!("{place}. {signet}"), CLOSE.into()],
                    rows,
                )
            }
            Page::Filters => (
                "Log Filters".into(),
                vec!["Enter shows or hides a kind of line.".into(), CLOSE.into()],
                Tone::ALL
                    .iter()
                    .map(|t| {
                        let name = t.label().trim_start_matches("Log color: ");
                        let state = if self.log_muted(*t) {
                            "hidden"
                        } else {
                            "shown"
                        };
                        format!("{name}: {state}")
                    })
                    .collect(),
            ),
            Page::Markers => {
                let at = self.player.position;
                let mut rows = vec!["Mark where I stand".to_owned()];
                rows.extend(self.markers_here().map(|m| {
                    let note = if m.note.is_empty() { "Marker" } else { &m.note };
                    format!("{note}  ({:.0}m)", (m.at - at).with_y(0.).length())
                }));
                (
                    "Map Markers".into(),
                    vec![
                        "The large map shows them. Enter on one takes it away.".into(),
                        CLOSE.into(),
                    ],
                    rows,
                )
            }
            Page::Items(name, found) => (
                "Item Search".into(),
                vec![
                    match found.len() {
                        0 => format!("You have no \"{name}\"."),
                        n => format!("\"{name}\": {n} found."),
                    },
                    CLOSE.into(),
                ],
                found.clone(),
            ),
        }
    }
    pub(super) fn books_modal(&self) -> Option<Modal> {
        let w = self.books.window.as_ref()?;
        if let Page::KeyItem(category, at) = w.page {
            let held = self.key_items_of(category);
            let at = usize::from(at).min(held.len().checked_sub(1)?);
            let text = match held[at].text.as_str() {
                "" => "Nothing more is written about it.".into(),
                text => text.replace("\n\n", "\n \n"),
            };
            return Some(Modal::Journal {
                kind: JournalKind::KeyItem,
                page: at,
                pages: held.len(),
                title: held[at].name.clone(),
                body: text,
            });
        }
        let (title, mut lines, mut rows) = self.book_rows(&w.page);
        rows.truncate(ROWS);
        if let Some(status) = &w.status {
            lines.insert(0, status.clone());
        }
        if let Some(draft) = &w.draft {
            lines.insert(0, format!("{draft}_"));
            lines.insert(1, "Type, then Enter. Esc leaves it.".into());
        }
        Some(Modal::Warp {
            title,
            lines,
            selected: u16::from(w.selected).min(rows.len().saturating_sub(1) as u16),
            rows: rows
                .into_iter()
                .enumerate()
                .map(|(i, label)| ServiceChoice {
                    item: None,
                    id: i as u8,
                    label,
                    blocker: None,
                })
                .collect(),
        })
    }
    fn say_on_page(&mut self, text: String) {
        if let Some(w) = &mut self.books.window {
            w.status = Some(text);
        }
    }
    /// Enter on the selected row.
    fn choose_row(&mut self) -> Option<UiSound> {
        let w = self.books.window.clone()?;
        let at = w.selected;
        match w.page {
            Page::Index => self.open_book(INDEX.get(usize::from(at))?.0),
            Page::Categories => {
                let category = self.key_categories().get(usize::from(at))?.0;
                self.show_page(Page::KeyItems(category), 0);
            }
            Page::KeyItems(category) => self.read_key_item(category, at)?,
            Page::Sets => self.show_page(Page::Set(at), WEAR),
            Page::Set(n) => {
                let said = match at {
                    WEAR => match self.wear_gear_set(n) {
                        Ok(said) => said,
                        Err(why) => {
                            self.say_on_page(why);
                            return Some(UiSound::Error);
                        }
                    },
                    KEEP => self.keep_gear_set(n),
                    NAME => {
                        let name = self.gear_sets.sets.get(&n).map(|s| s.name.clone());
                        self.books.window.as_mut()?.draft = Some(name.unwrap_or_default());
                        return Some(UiSound::Confirm);
                    }
                    LOOK => match self.lock_style_set(n) {
                        Ok(()) => "Your look is locked to it: /lockstyle off ends that.".into(),
                        Err(why) => why,
                    },
                    CLEAR => self.clear_gear_set(n),
                    _ => return None,
                };
                self.say_on_page(said);
            }
            Page::Filters => {
                let tone = Tone::ALL.get(usize::from(at))?.id();
                if !self.books.muted.remove(tone) {
                    self.books.muted.insert(tone);
                }
                self.books.save();
            }
            Page::Markers => {
                let zone = world_core::quest_guide::here(self)?;
                let here: Vec<usize> = (0..self.books.markers.len())
                    .filter(|&i| self.books.markers[i].zone == zone)
                    .collect();
                match usize::from(at).checked_sub(1) {
                    None if here.len() >= MARKERS => {
                        self.say_on_page("This area's map is full of markers.".into());
                        return Some(UiSound::Error);
                    }
                    None => self.books.window.as_mut()?.draft = Some(String::new()),
                    Some(i) => {
                        self.books.markers.remove(*here.get(i)?);
                        self.books.save();
                    }
                }
            }
            Page::Currencies | Page::Region | Page::Items(..) | Page::KeyItem(..) => return None,
        }
        Some(UiSound::Confirm)
    }
    /// Opens a key item's description, which is no longer new then.
    fn read_key_item(&mut self, category: u8, at: u8) -> Option<()> {
        let held = self.key_items_of(category);
        let name = macros::name_key(&held.get(usize::from(at))?.name);
        if self.books.seen.get_or_insert_default().insert(name) {
            self.books.save();
        }
        self.show_page(Page::KeyItem(category, at), at);
        Some(())
    }
    /// Keeps or leaves the text being typed.
    fn end_page_draft(&mut self, keep: bool) {
        let Some(w) = &mut self.books.window else {
            return;
        };
        let Some(text) = w.draft.take().filter(|_| keep) else {
            return;
        };
        match w.page {
            Page::Set(n) => {
                let said = self.name_gear_set(n, &text);
                self.say_on_page(said);
            }
            Page::Markers => {
                if let Some(zone) = world_core::quest_guide::here(self) {
                    self.books.markers.push(Marker {
                        zone,
                        at: self.player.position,
                        note: macros::clean(&text, NOTE_MAX),
                    });
                    self.books.save();
                }
            }
            _ => {}
        }
    }
    /// Every key while one of these windows is open.
    pub(super) fn books_key(
        &mut self,
        key: Option<KeyCode>,
        repeat: bool,
        text: Option<&str>,
    ) -> KeyAction {
        if let Some(sound) = self.books_press(key, repeat, text) {
            self.hud_nav.sounds.push(sound);
        }
        KeyAction::Handled
    }
    fn books_press(
        &mut self,
        key: Option<KeyCode>,
        repeat: bool,
        text: Option<&str>,
    ) -> Option<UiSound> {
        let w = self.books.window.as_mut()?;
        if let Some(draft) = &mut w.draft {
            match key {
                Some(KeyCode::Enter | KeyCode::NumpadEnter) if !repeat => {
                    self.end_page_draft(true);
                    return Some(UiSound::Confirm);
                }
                Some(KeyCode::Escape) if !repeat => {
                    self.end_page_draft(false);
                    return Some(UiSound::Cancel);
                }
                Some(KeyCode::Backspace) => {
                    draft.pop();
                }
                _ => {
                    let max = match w.page {
                        Page::Set(_) => super::gear_sets::NAME_MAX,
                        _ => NOTE_MAX,
                    };
                    for c in text.unwrap_or("").chars().filter(|c| !c.is_control()) {
                        if draft.chars().count() < max {
                            draft.push(c);
                        }
                    }
                }
            }
            return None;
        }
        let page = w.page.clone();
        let selected = w.selected;
        if let Page::KeyItem(category, at) = page {
            return match key? {
                KeyCode::Escape if !repeat => {
                    self.show_page(Page::KeyItems(category), at);
                    Some(UiSound::Cancel)
                }
                KeyCode::ArrowLeft | KeyCode::PageUp => {
                    self.read_key_item(category, at.checked_sub(1)?)?;
                    Some(UiSound::Cursor)
                }
                KeyCode::ArrowRight | KeyCode::PageDown => {
                    self.read_key_item(category, at.checked_add(1)?)?;
                    Some(UiSound::Cursor)
                }
                _ => None,
            };
        }
        let count = self.book_rows(&page).2.len().min(ROWS);
        let last = count.saturating_sub(1) as u8;
        let selected = selected.min(last);
        let step = ui::game::WARP_ROWS as u8;
        let next = match key? {
            KeyCode::ArrowUp | KeyCode::KeyW => selected.saturating_sub(1),
            KeyCode::ArrowDown | KeyCode::KeyS => selected.saturating_add(1).min(last),
            KeyCode::PageUp => selected.saturating_sub(step),
            KeyCode::PageDown => selected.saturating_add(step).min(last),
            KeyCode::Home => 0,
            KeyCode::End => last,
            KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space | KeyCode::KeyE if !repeat => {
                self.books.window.as_mut()?.selected = selected;
                return self.choose_row();
            }
            KeyCode::Escape if !repeat => {
                match page {
                    Page::KeyItems(category) => {
                        let at = self.key_categories();
                        let at = at.iter().position(|c| c.0 == category).unwrap_or(0);
                        self.show_page(Page::Categories, at as u8);
                    }
                    Page::Set(n) => self.show_page(Page::Sets, n),
                    _ => self.books.window = None,
                }
                return Some(UiSound::Cancel);
            }
            _ => return None,
        };
        let w = self.books.window.as_mut()?;
        w.status = None;
        w.selected = next;
        (next != selected).then_some(UiSound::Cursor)
    }
    pub(super) fn books_hit(&mut self, hit: Hit) -> bool {
        let key = match hit {
            Hit::PassageAction(id) => {
                self.end_page_draft(true);
                if let Some(w) = &mut self.books.window {
                    w.selected = id;
                }
                KeyCode::Enter
            }
            Hit::PassageClose | Hit::JournalClose => KeyCode::Escape,
            Hit::JournalPage(true) => KeyCode::ArrowRight,
            Hit::JournalPage(false) => KeyCode::ArrowLeft,
            _ => return false,
        };
        self.books_key(Some(key), false, None);
        true
    }
}

/// A table's name in capitals and underscores, as words.
fn titled(name: &str) -> String {
    name.split('_')
        .map(|w| {
            let mut c = w.chars();
            c.next().map_or(String::new(), |f| {
                format!("{f}{}", c.as_str().to_ascii_lowercase())
            })
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::super::tests::campaign_play;
    use super::*;
    use world_core::jobs::Job;

    /// The menu's Help Desk row leads to every window, by key and by click.
    #[test]
    fn the_help_desk_lists_the_windows() {
        let mut play = campaign_play(Job::Warrior, |_| {});
        for (at, (_, name)) in INDEX.iter().enumerate() {
            play.open_book(Book::Index);
            assert_eq!(shown(&play).1.len(), INDEX.len());
            assert!(play.books_hit(Hit::PassageAction(at as u8)));
            assert_eq!(shown(&play).0, *name);
            press(&mut play, KeyCode::Escape);
            assert!(!play.books_open());
        }
    }

    fn press(play: &mut PlayState, key: KeyCode) {
        play.chat_key(Some(key), false, None);
    }
    fn shown(play: &PlayState) -> (String, Vec<String>) {
        match play.game_modal() {
            Some(Modal::Warp { title, rows, .. }) => {
                (title, rows.into_iter().map(|r| r.label).collect())
            }
            other => panic!("no list window: {other:?}"),
        }
    }

    #[test]
    fn the_currencies_list_every_balance() {
        let mut play = campaign_play(Job::Warrior, |_| {});
        play.open_book(Book::Currencies);
        let (title, rows) = shown(&play);
        assert_eq!(title, "Currencies");
        let gil = format!("Gil: {}", grouped(play.wallet.gil()));
        assert_eq!(rows[0], gil);
        assert!(rows.iter().any(|r| r.starts_with("Cruor: ")));
        assert!(rows.iter().any(|r| r.starts_with("Bayld: ")));
        assert!(rows.iter().any(|r| r.starts_with("Zeni: ")));
        assert!(rows.iter().any(|r| r.starts_with("Valor tabs: ")));
        assert_eq!(grouped(1234567), "1,234,567");
        assert_eq!(grouped(100), "100");
        // The window has the keys to itself, and a click closes it.
        press(&mut play, KeyCode::KeyT);
        assert!(!play.chat_open());
        let modal = play.game_modal().unwrap();
        assert!(play.modal_input(&modal, Hit::PassageClose));
        assert!(play.game_modal().is_none());
    }

    #[test]
    fn a_key_item_got_later_is_new_until_it_is_read() {
        use world_core::key_items::KeyItem;
        let mut play = campaign_play(Job::Warrior, |cp| {
            cp.key_items.grant(KeyItem::BlueAcidityTester);
        });
        play.open_book(Book::KeyItems);
        assert!(!shown(&play).1[0].contains("new"), "held before");
        play.books.seen = Some(BTreeSet::new());
        assert!(shown(&play).1[0].contains("(new)"));
        press(&mut play, KeyCode::Enter);
        assert!(shown(&play).1[0].ends_with("(new)"));
        press(&mut play, KeyCode::Enter);
        assert!(matches!(
            play.game_modal(),
            Some(Modal::Journal {
                kind: JournalKind::KeyItem,
                pages: 1,
                ..
            })
        ));
        press(&mut play, KeyCode::Escape);
        assert!(!shown(&play).1[0].contains("new"));
        press(&mut play, KeyCode::Escape);
        press(&mut play, KeyCode::Escape);
        assert!(!play.books_open());
    }

    #[test]
    fn a_set_is_kept_named_and_emptied_in_the_window() {
        let mut play = campaign_play(Job::Warrior, |_| {});
        play.open_book(Book::EquipmentSets);
        assert_eq!(shown(&play).1.len(), GEAR_SETS);
        press(&mut play, KeyCode::ArrowDown);
        press(&mut play, KeyCode::Enter);
        press(&mut play, KeyCode::ArrowDown);
        press(&mut play, KeyCode::Enter);
        assert!(play.gear_sets.sets.contains_key(&1));
        press(&mut play, KeyCode::ArrowDown);
        press(&mut play, KeyCode::Enter);
        // Letters are text here, W and S too.
        for c in ["W", "a", "s"] {
            play.chat_key(Some(KeyCode::KeyW), false, Some(c));
        }
        press(&mut play, KeyCode::Enter);
        assert_eq!(shown(&play).0, "Set 2: Was");
        press(&mut play, KeyCode::End);
        press(&mut play, KeyCode::Enter);
        assert!(play.gear_sets.sets.is_empty());
        press(&mut play, KeyCode::Escape);
        assert_eq!(shown(&play).0, "Equipment Sets");
    }

    #[test]
    fn filters_and_markers_come_back_with_the_file() {
        let dir = std::env::temp_dir().join(format!("pages-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("character-test.pages");
        let mut play = campaign_play(Job::Warrior, |_| {});
        play.set_books_store(Some(file.clone()));
        play.log_speech(None, "Words of an event.");
        play.set_notice(Some("A notice.".into()));
        let said = |play: &PlayState| play.battle_rows(20).join("|");
        assert!(said(&play).contains("Words of an event."));
        play.open_book(Book::LogFilters);
        press(&mut play, KeyCode::Enter);
        assert!(play.log_muted(Tone::ALL[0]));
        assert!(!said(&play).contains("Words of an event."));
        play.open_book(Book::MapMarkers);
        press(&mut play, KeyCode::Enter);
        play.chat_key(None, false, Some("Good fishing"));
        press(&mut play, KeyCode::Enter);
        assert_eq!(play.markers_here().count(), 1);

        let mut again = campaign_play(Job::Warrior, |_| {});
        again.set_books_store(Some(file));
        assert!(again.log_muted(Tone::ALL[0]));
        let marker = again.markers_here().next().unwrap();
        assert_eq!(marker.note, "Good fishing");
        assert!(marker.at.distance(play.player.position) < 0.2);
        // Enter on it takes it away.
        again.open_book(Book::MapMarkers);
        press(&mut again, KeyCode::ArrowDown);
        press(&mut again, KeyCode::Enter);
        assert_eq!(again.markers_here().count(), 0);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_locked_style_keeps_the_look_until_it_is_turned_off() {
        let mut play = campaign_play(Job::Warrior, |_| {});
        let worn = play.drawn_armor();
        play.lock_style(Some(true));
        play.equip_named(Slot::Body, None).ok();
        play.equip_named(Slot::Head, None).ok();
        assert_eq!(play.drawn_armor(), worn);
        play.lock_style(None);
        assert_eq!(
            play.drawn_armor(),
            ARMOR.map(|s| play.inventory.equipped(s))
        );
    }

    #[test]
    fn the_region_page_names_every_region_and_its_nation() {
        let mut play = campaign_play(Job::Warrior, |_| {});
        play.open_book(Book::Region);
        let (_, rows) = shown(&play);
        assert_eq!(rows.len(), 19);
        assert!(rows[0].starts_with("Ronfaure: "), "{rows:?}");
        assert_eq!(titled("LITELOR_X"), "Litelor X");
    }
}
