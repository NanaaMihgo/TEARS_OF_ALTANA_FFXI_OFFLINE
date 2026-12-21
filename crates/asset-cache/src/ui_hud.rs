//! Small private in-game HUD cache (`FFXIUIHD`, front end S4f; S4g adds the
//! social menu, the help window, the `pname` job labels and the menu help
//! strings), converted from four explicitly chosen owned containers:
//! - the English in-game menu set `ROM/119/51.DAT`;
//! - window theme 1 `ROM/0/14.DAT` (the `newtex`/`hfr1`/`vfr1`/`corner`
//!   textures the window sprites name);
//! - a status icon container: `ROM/178/46.DAT` (32 px) or `ROM/287/82.DAT`
//!   (16 px);
//! - the English menu help strings `ROM/165/75.DAT` (a `d_msg` table).
//!
//! The cache holds the owned 0x30 records named in [`MENUS`], the 0x31 sheets
//! they reference plus the text sheet [`TEXT_SHEET`] and the job-label sprites
//! [`JOB_SPRITES`] of [`JOB_SHEET`], all copied byte for byte and re-parsed
//! strictly on load; the decoded RGBA of exactly the textures those sprites
//! draw from; the decoded icons of [`STATUS_IDS`]; and, for every help id a
//! cached record names (an element's first string), that row's text bytes.
//!
//! Decoded client behaviour (HUD study): an English client resolves a sprite
//! reference to the sheet `frames` through the sheet `framesus` ([`sheet_for`]).
//! Resolution order beyond that is engine policy: sheets come from the menu
//! set; textures by case-insensitive 16-byte name from the sheet's own
//! container, then the menu set, then the theme.
//!
//! No owned bytes are embedded here.
use crate::ui_lobby::{lower16, Reader, Sheet, Texture};
use formats::{
    menu_layout::{self, name_str, MenuLayout, SpriteSheet},
    status_icon,
};
use std::{collections::BTreeMap, fs::File, io::Read, path::Path};
use world_core::area::fingerprint;

/// The HUD records, in cache order. All live in the in-game menu set.
const LEGACY_MENUS: [&str; 19] = [
    "ptw0", "ptw1", "ptw2", "ptw3", "ptw4", "ptw5", "ptw6", "targetwi", "logwindo", "fulllog",
    "menuwind", "normalmo", "battlemo", "attackmo", "buff", "casttime", "gaugewin", "socialme",
    "helpwind",
];
/// S5 includes the owned category menus and twelve-row action-list frames.
const V3_MENUS: [&str; 23] = [
    "ptw0", "ptw1", "ptw2", "ptw3", "ptw4", "ptw5", "ptw6", "targetwi", "logwindo", "fulllog",
    "menuwind", "normalmo", "battlemo", "attackmo", "buff", "casttime", "gaugewin", "socialme",
    "helpwind", "mgcmenu", "abimenu", "magic", "ability",
];
/// re732 adds the item and equipment windows: the item list `inventor`, the
/// item help panels for 3..=12 lines (`iteminfo`, `item4inf`..`item12in`),
/// the equipment grid `equip`, the item command menu `iuse`, the sort menu
/// `itmsortw`, the quantity spinner `itemctrl` and the yes/no menu `yesno`.
pub const ITEM_MENUS: [&str; 16] = [
    "inventor", "iteminfo", "item4inf", "item5inf", "item6inf", "item7inf", "item8inf", "item9inf",
    "item10in", "item11in", "item12in", "equip", "iuse", "itmsortw", "itemctrl", "yesno",
];
/// Every record of a current cache, in cache order.
pub const MENUS: [&str; 39] = [
    "ptw0", "ptw1", "ptw2", "ptw3", "ptw4", "ptw5", "ptw6", "targetwi", "logwindo", "fulllog",
    "menuwind", "normalmo", "battlemo", "attackmo", "buff", "casttime", "gaugewin", "socialme",
    "helpwind", "mgcmenu", "abimenu", "magic", "ability", "inventor", "iteminfo", "item4inf",
    "item5inf", "item6inf", "item7inf", "item8inf", "item9inf", "item10in", "item11in", "item12in",
    "equip", "iuse", "itmsortw", "itemctrl", "yesno",
];
/// Version 6: the retail windows the Classic interface draws besides the
/// field, each kept when the menu set has it (an older client may lack a
/// newer one, and its window then keeps the engine's drawing). In cache
/// order after [`MENUS`]:
/// - shops: `shopmain` (Buy/Sell), `shopbuy`/`shopsell` (confirm),
///   `shop` (the ten-row list), `guildsho`, `money` (gil), `moneyctr`;
/// - storage and delivery: `mogcont`, `bank`, `bankmenu`, `mnstorag`,
///   `delivery`, `post`, `post1`, `post2`, `mogpost`, `sortyn`;
/// - talk and prompts: `comyn`, `confyn`, `query`, `trade`, `handover`,
///   `eventlog`, `evitem`, `centerwi`, `subwindo`;
/// - status, logs and jobs: `statuswi`, `statcom`, `statcom2`, `quest00`,
///   `quest01`, `quset`, `missionm`, `miss00`, `missiton`, `merit1`..
///   `merit3`, `meritcat`, `meritinf`, `merityn`, `merithel`, `merit2ca`,
///   `merit2in`, `jobchang`, `joblevel`, `jobskill`, `btlskill`,
///   `mgcskill`, `jbpcat`, `partywin`;
/// - config and other menus: `configwi`, the `conf*` windows, `conftxtc`,
///   `emote`, `emosortw`, `maplist`, `region`, `arealist`;
/// - `levelsyn` (Level Sync) and `evitem01` (an event's item list);
/// - and last the Auction House: `auc1` (Bid, Sell, Sales Status), `auclist`
///   (the listing) and `aucyn` (its confirmation).
pub const WINDOW_MENUS: [&str; 78] = [
    "shopmain", "shopbuy", "shopsell", "shop", "guildsho", "money", "moneyctr", "mogcont", "bank",
    "bankmenu", "mnstorag", "delivery", "post", "post1", "post2", "mogpost", "sortyn", "comyn",
    "confyn", "query", "trade", "handover", "eventlog", "evitem", "centerwi", "subwindo",
    "statuswi", "statcom", "statcom2", "quest00", "quest01", "quset", "missionm", "miss00",
    "missiton", "merit1", "merit2", "merit3", "meritcat", "meritinf", "merityn", "merithel",
    "merit2ca", "merit2in", "jobchang", "joblevel", "jobskill", "btlskill", "mgcskill", "jbpcat",
    "partywin", "configwi", "conf1us", "conf2win", "conf3win", "conf4", "conf5win", "conf5m",
    "conf5w1", "conf5w2", "conf6win", "conf7", "conf11l", "conf11m", "conf11s", "conf12wi",
    "conf13wi", "conftxtc", "emote", "emosortw", "maplist", "region", "arealist", "levelsyn",
    "evitem01", "auc1", "auclist", "aucyn",
];
/// Version 7: the macro palette's two rows, `mcr1pall` (the Ctrl row) and
/// `mcr2pall` (the Alt row): a 480x42 window of ten 40x32 cells, each
/// with its key's label sprite. Kept after the [`WINDOW_MENUS`] when the
/// menu set has them, in this order.
pub const MACRO_MENUS: [&str; 2] = ["mcr1pall", "mcr2pall"];
/// Version 8: the countdown window `cnttime` the client opens while a
/// battlefield's time limit runs (a 128x24 window under the gauges, its
/// frame sprite drawn with the time left). Kept after the [`MACRO_MENUS`]
/// when the menu set has it.
pub const COUNTDOWN_MENUS: [&str; 1] = ["cnttime"];
/// The hourglass the client draws at the countdown window's (4, 4): this
/// sprite of the `frames` sheet (from the client's countdown drawing; the
/// record itself names only its background). Kept with [`COUNTDOWN_MENUS`]
/// when the sheet has it.
pub const COUNTDOWN_ICON: u16 = 197;
/// The text sheet: glyph sprite = character - 0x20 (HUD study §4.3).
pub const TEXT_SHEET: &str = "fontshp";
/// The party list's job/level label sheet (UI resource slot 3).
pub const JOB_SHEET: &str = "pname";
/// The `pname` sprites the cache keeps: the bracket frame (0), the job
/// labels by job id (1..=22) and the digits 0..9 (30..=39).
pub const JOB_SPRITES: [std::ops::RangeInclusive<u16>; 2] = [0..=22, 30..=39];
/// Status ids whose icons the cache holds. The selection is engine-authored:
/// only effects the engine models. Each id's meaning was checked against the
/// description text in its own owned record:
/// - 2 sleep, 3 poison, 4 paralysis, 5 blindness, 6 silence,
///   7 petrification, 8 disease (the engine's Virus), 12 weight (Gravity),
///   13 slow;
/// - 33 haste, 36 blink (one shadow), 39 aquaveil, 40 protect, 41 shell,
///   42 regen, 43 refresh, 66 copy image (Utsusemi shadows), 76 hide;
/// - 94..=99 the six enspells and 277..=282 the six enspell II effects, in
///   the order fire, ice, wind, earth, thunder, water.
pub const STATUS_IDS: [u16; 30] = [
    2, 3, 4, 5, 6, 7, 8, 12, 13, 33, 36, 39, 40, 41, 42, 43, 66, 76, 94, 95, 96, 97, 98, 99, 277,
    278, 279, 280, 281, 282,
];
/// Source roles, in the order the bake takes them.
pub const SOURCES: [&str; 4] = ["menu", "theme", "icons", "help"];
const MENU: usize = 0;
const THEME: usize = 1;
const ICONS: usize = 2;
const HELP: usize = 3;
/// Longest kept help string, in bytes.
pub const MAX_HELP: usize = 512;
/// Largest accepted owned source container.
pub const MAX_SOURCE: usize = 8 * 1024 * 1024;
/// Largest accepted cache file.
pub const MAX_BYTES: usize = 16 * 1024 * 1024;
const MAX_SIDE: u32 = 1024;
/// re768: version 5 adds the icons of the monster TP move statuses after
/// [`STATUS_IDS`] (each id's meaning checked against its owned status name
/// row, slot 55725, and its icon record's description): 10 stun, 11 bind,
/// 136..=142 STR, DEX, VIT, AGI, INT, MND and CHR Down, 147 Attack Down,
/// 148 Evasion Down, 149 Defense Down.
pub const MOVE_STATUS_IDS: [u16; 12] = [10, 11, 136, 137, 138, 139, 140, 141, 142, 147, 148, 149];
/// re768: [`STATUS_IDS`] then [`MOVE_STATUS_IDS`] (a version 5 cache).
pub fn status_ids_v5() -> Vec<u16> {
    STATUS_IDS.iter().chain(&MOVE_STATUS_IDS).copied().collect()
}
/// Version 9: the icons of the helpful statuses
/// (`world_core::status_icons::BUFFS`), each kept when the container has it,
/// in id order after [`status_ids_v5`].
const VERSION: u32 = 9;

fn legacy_rules() -> u64 {
    fingerprint(b"owned-hud-v2:menus-119-51:frames-as-framesus:text-fontshp:pname-0-22-30-39:sheets-menu:textures-own-then-menu-theme-nocase:raw-0x30-0x31:rgba:status-icons-0x1800-records:help-165-75-first-string-ids")
}

fn v3_rules() -> u64 {
    fingerprint(b"owned-hud-v3:owned-hud-v2-plus-mgcmenu-abimenu-magic-ability")
}

fn v4_rules() -> u64 {
    fingerprint(b"owned-hud-v4:owned-hud-v3-plus-item-equipment-windows-re732")
}

fn v5_rules() -> u64 {
    fingerprint(b"owned-hud-v5:owned-hud-v4-plus-move-status-icons-10-11-136-142-147-149-re768")
}

fn v6_rules() -> u64 {
    fingerprint(b"owned-hud-v6:owned-hud-v5-plus-present-window-menus-in-order")
}

fn v7_rules() -> u64 {
    fingerprint(b"owned-hud-v7:owned-hud-v6-plus-present-macro-palette-menus-in-order")
}

fn v8_rules() -> u64 {
    fingerprint(b"owned-hud-v8:owned-hud-v7-plus-present-countdown-menu-in-order")
}

fn rules() -> u64 {
    fingerprint(b"owned-hud-v9:owned-hud-v8-plus-present-buff-icons-in-id-order")
}

/// Whether `names` is [`MENUS`] then some of [`WINDOW_MENUS`] (at least
/// one), in order.
fn v6_names(names: &[&str]) -> bool {
    let Some(rest) = names.strip_prefix(&MENUS[..]) else {
        return false;
    };
    let mut want = WINDOW_MENUS.iter();
    !rest.is_empty() && rest.iter().all(|n| want.any(|w| w == n))
}

/// Whether the cache holds any of the [`MACRO_MENUS`] (a version 7 cache).
fn has_macro_menus(names: &[&str]) -> bool {
    names.iter().any(|n| MACRO_MENUS.contains(n))
}

/// Whether the cache holds any of the [`COUNTDOWN_MENUS`] (a version 8
/// cache).
fn has_countdown_menus(names: &[&str]) -> bool {
    names.iter().any(|n| COUNTDOWN_MENUS.contains(n))
}

/// Whether every name of `names` is one of `group`, in the group's order.
fn in_order(names: &[&str], group: &[&str]) -> bool {
    let mut want = group.iter();
    names.iter().all(|n| want.any(|w| w == n))
}

/// Whether `names` is [`MENUS`], then some of [`WINDOW_MENUS`], then some
/// of [`MACRO_MENUS`] (at least one), each in order.
fn v7_names(names: &[&str]) -> bool {
    let Some(rest) = names.strip_prefix(&MENUS[..]) else {
        return false;
    };
    let split = rest
        .iter()
        .position(|n| MACRO_MENUS.contains(n))
        .unwrap_or(rest.len());
    let (windows, macros) = rest.split_at(split);
    in_order(windows, &WINDOW_MENUS) && !macros.is_empty() && in_order(macros, &MACRO_MENUS)
}

/// Whether `names` is [`MENUS`], then some of [`WINDOW_MENUS`], then some
/// of [`MACRO_MENUS`], then some of [`COUNTDOWN_MENUS`] (at least one),
/// each in order.
fn v8_names(names: &[&str]) -> bool {
    let Some(rest) = names.strip_prefix(&MENUS[..]) else {
        return false;
    };
    let split = rest
        .iter()
        .position(|n| COUNTDOWN_MENUS.contains(n))
        .unwrap_or(rest.len());
    let (before, countdown) = rest.split_at(split);
    let split = before
        .iter()
        .position(|n| MACRO_MENUS.contains(n))
        .unwrap_or(before.len());
    let (windows, macros) = before.split_at(split);
    in_order(windows, &WINDOW_MENUS)
        && in_order(macros, &MACRO_MENUS)
        && !countdown.is_empty()
        && in_order(countdown, &COUNTDOWN_MENUS)
}

/// The help id an element names: its first string as a non-negative
/// decimal number ("-1" and anything else name none).
pub fn help_id(strings: &[Vec<u8>; 2]) -> Option<u16> {
    let s = std::str::from_utf8(&strings[0]).ok()?;
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

/// Every help id the records name, sorted and unique.
fn help_ids(menus: &[(Vec<u8>, MenuLayout)]) -> Vec<u16> {
    let mut ids: Vec<u16> = menus
        .iter()
        .flat_map(|(_, m)| m.elements.iter().filter_map(|e| help_id(&e.strings)))
        .collect();
    ids.sort();
    ids.dedup();
    ids
}

/// The sheet an English client draws a reference to `name` from.
pub fn sheet_for(name: &str) -> &str {
    match name {
        "frames" => "framesus",
        n => n,
    }
}

/// One decoded status icon.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Icon {
    pub id: u16,
    /// The owned icon name after `sts_icon`.
    pub name: [u8; 8],
    /// `side * side * 4` straight RGBA bytes.
    pub rgba: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hud {
    /// Fingerprints of the four owned source containers, in [`SOURCES`] order.
    pub sources: [u64; 4],
    /// Owned 0x30 payloads in [`MENUS`] order, with their strict parses.
    pub menus: Vec<(Vec<u8>, MenuLayout)>,
    /// Referenced sheets, sorted by name.
    pub sheets: Vec<Sheet>,
    /// Referenced textures, sorted by name.
    pub textures: Vec<Texture>,
    /// Icon side in pixels: 32 or 16.
    pub icon_side: u32,
    /// Icons in [`STATUS_IDS`] order.
    pub icons: Vec<Icon>,
    /// Help strings by id (client encoding), sorted by id: exactly the ids
    /// the records name.
    pub help: Vec<(u16, Vec<u8>)>,
}

impl Hud {
    pub fn menu(&self, name: &str) -> Option<&MenuLayout> {
        self.menus
            .iter()
            .map(|(_, m)| m)
            .find(|m| name_str(&m.name) == name)
    }
    /// A sheet by its stored name (callers apply [`sheet_for`]).
    pub fn sheet(&self, name: &str) -> Option<&SpriteSheet> {
        self.sheets
            .iter()
            .map(|s| &s.sheet)
            .find(|s| name_str(&s.name) == name)
    }
    pub fn texture(&self, name: &[u8; 16]) -> Option<&Texture> {
        let n = lower16(name);
        self.textures.iter().find(|t| t.name == n)
    }
    pub fn icon(&self, id: u16) -> Option<&Icon> {
        self.icons.iter().find(|i| i.id == id)
    }
    pub fn help(&self, id: u16) -> Option<&[u8]> {
        self.help
            .iter()
            .find(|(i, _)| *i == id)
            .map(|(_, t)| t.as_slice())
    }

    fn legacy_icons(&self) -> bool {
        self.icons.iter().map(|i| i.id).eq(STATUS_IDS)
    }
    fn v5_icons(&self) -> bool {
        self.icons.iter().map(|i| i.id).eq(status_ids_v5())
    }
    /// The version 9 set: the version 5 icons, then some helpful statuses.
    fn buff_icons(&self) -> bool {
        let base = status_ids_v5();
        let ids: Vec<_> = self.icons.iter().map(|i| i.id).collect();
        ids.strip_prefix(&base[..]).is_some_and(|rest| {
            let mut table = world_core::status_icons::BUFFS.iter().map(|b| b.0);
            !rest.is_empty() && rest.iter().all(|id| table.any(|t| t == *id))
        })
    }

    fn validate(&self) -> Result<(), String> {
        if self.sources.contains(&0) {
            return Err("Invalid HUD source fingerprints.".into());
        }
        let names: Vec<_> = self.menus.iter().map(|(_, m)| name_str(&m.name)).collect();
        if names != MENUS
            && names != V3_MENUS
            && names != LEGACY_MENUS
            && !v6_names(&names)
            && !v7_names(&names)
            && !v8_names(&names)
        {
            return Err("HUD menus are not exactly the selected set in order.".into());
        }
        for (raw, m) in &self.menus {
            if menu_layout::parse_menu(raw).map_err(|e| e.to_string())? != *m {
                return Err("HUD menu parse does not match its owned bytes.".into());
            }
        }
        let mut sheet_names = Vec::new();
        for s in &self.sheets {
            if s.source as usize != MENU
                || menu_layout::parse_sheet(&s.raw).map_err(|e| e.to_string())? != s.sheet
            {
                return Err("HUD sheet source or parse does not match its owned bytes.".into());
            }
            sheet_names.push(s.sheet.name);
        }
        if !sheet_names.windows(2).all(|w| w[0] < w[1]) {
            return Err("HUD sheets are not unique and sorted.".into());
        }
        let tex_names: Vec<_> = self.textures.iter().map(|t| t.name).collect();
        if !tex_names.windows(2).all(|w| w[0] < w[1]) {
            return Err("HUD textures are not unique and sorted.".into());
        }
        for t in &self.textures {
            if t.name != lower16(&t.name)
                || t.source as usize > THEME
                || !(1..=MAX_SIDE).contains(&t.width)
                || !(1..=MAX_SIDE).contains(&t.height)
                || t.rgba.len() != (t.width * t.height * 4) as usize
            {
                return Err("Invalid HUD texture identity or size.".into());
            }
        }
        let (used_sheets, used_tex) = closure(&self.menus, |n| self.sheet(n))?;
        if used_sheets.len() != self.sheets.len() {
            return Err("HUD cache holds an unreferenced sheet.".into());
        }
        for n in &used_tex {
            if self.texture(n).is_none() {
                return Err(format!(
                    "HUD sprite texture {:?} is not cached.",
                    String::from_utf8_lossy(n)
                ));
            }
        }
        if used_tex.len() != self.textures.len() {
            return Err("HUD cache holds an unreferenced texture.".into());
        }
        if !matches!(self.icon_side, 16 | 32)
            || !self.legacy_icons() && !self.v5_icons() && !self.buff_icons()
            // re768: the move status icons ride only with the re732 windows.
            || !self.legacy_icons() && self.menus.len() < MENUS.len()
            || self
                .icons
                .iter()
                .any(|i| i.rgba.len() != (self.icon_side * self.icon_side * 4) as usize)
        {
            return Err("HUD status icons are not exactly the selected set.".into());
        }
        if self.help.iter().map(|(id, _)| *id).collect::<Vec<_>>() != help_ids(&self.menus)
            || self
                .help
                .iter()
                .any(|(_, t)| t.is_empty() || t.len() > MAX_HELP || t.contains(&0))
        {
            return Err("HUD help strings are not exactly the named ids.".into());
        }
        Ok(())
    }

    pub fn encode(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        // A cache without the re732 windows keeps its v3 form byte for byte,
        // one without the re768 move status icons its v4 form.
        // One without the macro palette keeps its v6 form, one without the
        // countdown window its v7 form.
        let names: Vec<_> = self.menus.iter().map(|(_, m)| name_str(&m.name)).collect();
        let (version, rules) = if self.buff_icons() {
            (VERSION, rules())
        } else if has_countdown_menus(&names) {
            (8, v8_rules())
        } else if has_macro_menus(&names) {
            (7, v7_rules())
        } else if self.menus.len() > MENUS.len() {
            (6, v6_rules())
        } else if self.v5_icons() {
            (5, v5_rules())
        } else if self.menus.len() == MENUS.len() {
            (4, v4_rules())
        } else {
            (3, v3_rules())
        };
        let mut b = Vec::new();
        b.extend(b"FFXIUIHD");
        b.extend(version.to_le_bytes());
        b.extend((SOURCES.len() as u32).to_le_bytes());
        for s in self.sources {
            b.extend(s.to_le_bytes());
        }
        b.extend(rules.to_le_bytes());
        b.extend((self.menus.len() as u32).to_le_bytes());
        for (raw, _) in &self.menus {
            b.extend((raw.len() as u32).to_le_bytes());
            b.extend(raw);
        }
        b.extend((self.sheets.len() as u32).to_le_bytes());
        for s in &self.sheets {
            b.push(s.source);
            b.extend((s.raw.len() as u32).to_le_bytes());
            b.extend(&s.raw);
        }
        b.extend((self.textures.len() as u32).to_le_bytes());
        for t in &self.textures {
            b.extend(t.name);
            b.extend((t.width as u16).to_le_bytes());
            b.extend((t.height as u16).to_le_bytes());
            b.push(t.source);
            b.extend(&t.rgba);
        }
        b.extend(self.icon_side.to_le_bytes());
        b.extend((self.icons.len() as u32).to_le_bytes());
        for i in &self.icons {
            b.extend(i.id.to_le_bytes());
            b.extend(i.name);
            b.extend(&i.rgba);
        }
        b.extend((self.help.len() as u32).to_le_bytes());
        for (id, t) in &self.help {
            b.extend(id.to_le_bytes());
            b.extend((t.len() as u16).to_le_bytes());
            b.extend(t);
        }
        b.extend(fingerprint(&b).to_le_bytes());
        if b.len() > MAX_BYTES {
            return Err("HUD cache exceeds its size bound.".into());
        }
        Ok(b)
    }

    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let bad = || "Invalid HUD cache extent/header/rules/checksum.".to_string();
        if b.len() > MAX_BYTES || b.len() < 8 {
            return Err(bad());
        }
        let (body, sum) = b.split_at(b.len() - 8);
        if fingerprint(body).to_le_bytes() != sum {
            return Err(bad());
        }
        let mut r = Reader { b: body, o: 0 };
        if r.take(8)? != b"FFXIUIHD" {
            return Err(bad());
        }
        let version = r.u32()?;
        if !matches!(version, 2..=VERSION) || r.u32()? != SOURCES.len() as u32 {
            return Err(bad());
        }
        let mut sources = [0u64; 4];
        for s in &mut sources {
            *s = r.u64()?;
        }
        if r.u64()?
            != match version {
                2 => legacy_rules(),
                3 => v3_rules(),
                4 => v4_rules(),
                5 => v5_rules(),
                6 => v6_rules(),
                7 => v7_rules(),
                8 => v8_rules(),
                _ => rules(),
            }
        {
            return Err(bad());
        }
        let mut menus = Vec::new();
        for _ in 0..r
            .count(MENUS.len() + WINDOW_MENUS.len() + MACRO_MENUS.len() + COUNTDOWN_MENUS.len())?
        {
            let n = r.u32()? as usize;
            let raw = r.take(n)?.to_vec();
            let m = menu_layout::parse_menu(&raw).map_err(|e| e.to_string())?;
            menus.push((raw, m));
        }
        let mut sheets = Vec::new();
        for _ in 0..r.count(64)? {
            let source = r.u8()?;
            let n = r.u32()? as usize;
            let raw = r.take(n)?.to_vec();
            let sheet = menu_layout::parse_sheet(&raw).map_err(|e| e.to_string())?;
            sheets.push(Sheet { source, raw, sheet });
        }
        let mut textures = Vec::new();
        for _ in 0..r.count(256)? {
            let name: [u8; 16] = r.take(16)?.try_into().unwrap();
            let width = r.u16()? as u32;
            let height = r.u16()? as u32;
            let source = r.u8()?;
            if !(1..=MAX_SIDE).contains(&width) || !(1..=MAX_SIDE).contains(&height) {
                return Err("Invalid HUD texture size.".into());
            }
            let rgba = r.take((width * height * 4) as usize)?.to_vec();
            textures.push(Texture {
                name,
                width,
                height,
                source,
                rgba,
            });
        }
        let icon_side = r.u32()?;
        if !matches!(icon_side, 16 | 32) {
            return Err(bad());
        }
        let mut icons = Vec::new();
        for _ in 0..r.count(
            MOVE_STATUS_IDS.len() + STATUS_IDS.len() + world_core::status_icons::BUFFS.len(),
        )? {
            let id = r.u16()?;
            let name: [u8; 8] = r.take(8)?.try_into().unwrap();
            let rgba = r.take((icon_side * icon_side * 4) as usize)?.to_vec();
            icons.push(Icon { id, name, rgba });
        }
        let mut help = Vec::new();
        for _ in 0..r.count(4096)? {
            let id = r.u16()?;
            let n = r.u16()? as usize;
            if n > MAX_HELP {
                return Err(bad());
            }
            help.push((id, r.take(n)?.to_vec()));
        }
        if r.o != body.len() {
            return Err(bad());
        }
        // Version 8 exactly when the countdown window is held; version 7
        // exactly when the macro palette's records are held without it.
        let names: Vec<_> = menus.iter().map(|(_, m)| name_str(&m.name)).collect();
        // (either under any version once the buff icons are held).
        if version < 9
            && ((version == 8) != has_countdown_menus(&names)
                || (version == 7) != (has_macro_menus(&names) && !has_countdown_menus(&names)))
        {
            return Err(bad());
        }
        let hud = Self {
            sources,
            menus,
            sheets,
            textures,
            icon_side,
            icons,
            help,
        };
        hud.validate()?;
        if (version == 9) != hud.buff_icons() {
            return Err(bad());
        }
        Ok(hud)
    }
}

type Closure = (Vec<[u8; 8]>, Vec<[u8; 16]>);

/// Sprites the cache needs, keyed by resolved sheet name: every menu ref
/// (after [`sheet_for`]) and every sprite of [`TEXT_SHEET`].
fn wanted<'s>(
    menus: &[(Vec<u8>, MenuLayout)],
    sheet: &impl Fn(&str) -> Option<&'s SpriteSheet>,
) -> Result<BTreeMap<[u8; 8], Vec<u16>>, String> {
    let mut sprites: BTreeMap<[u8; 8], Vec<u16>> = BTreeMap::new();
    for (_, m) in menus {
        for r in m.elements.iter().flat_map(|e| &e.refs) {
            let name = menu_layout::name(sheet_for(name_str(&r.sheet)));
            sprites.entry(name).or_default().push(r.sprite);
        }
    }
    let text = sheet(TEXT_SHEET).ok_or("HUD text sheet is missing.")?;
    sprites
        .entry(menu_layout::name(TEXT_SHEET))
        .or_default()
        .extend(0..text.sprites.len() as u16);
    // The hourglass when the sheet has it (the window draws without).
    let frames = sheet_for("frames");
    if menus
        .iter()
        .any(|(_, m)| COUNTDOWN_MENUS.contains(&name_str(&m.name)))
        && sheet(frames).is_some_and(|s| s.sprites.len() > usize::from(COUNTDOWN_ICON))
    {
        sprites
            .entry(menu_layout::name(frames))
            .or_default()
            .push(COUNTDOWN_ICON);
    }
    sheet(JOB_SHEET).ok_or("HUD job label sheet is missing.")?;
    sprites
        .entry(menu_layout::name(JOB_SHEET))
        .or_default()
        .extend(JOB_SPRITES.iter().cloned().flatten());
    Ok(sprites)
}

/// The resolved sheet names and lowercased texture names the cache needs,
/// both sorted and unique. Fails when a ref names a missing sheet or sprite.
fn closure<'s>(
    menus: &[(Vec<u8>, MenuLayout)],
    sheet: impl Fn(&str) -> Option<&'s SpriteSheet>,
) -> Result<Closure, String> {
    let sprites = wanted(menus, &sheet)?;
    let mut tex = Vec::new();
    for (name, ids) in &sprites {
        let s = sheet(name_str(name))
            .ok_or_else(|| format!("HUD sheet {:?} is missing.", name_str(name)))?;
        for id in ids {
            let sp = s
                .sprites
                .get(*id as usize)
                .ok_or_else(|| format!("HUD sprite {}#{id} is out of range.", name_str(name)))?;
            tex.extend(sp.iter().map(|q| lower16(&q.texture)));
        }
    }
    tex.sort();
    tex.dedup();
    Ok((sprites.into_keys().collect(), tex))
}

/// Convert the four explicitly selected owned containers, in [`SOURCES`] order.
pub fn convert(sources: [&[u8]; 4]) -> Result<Hud, String> {
    for (i, b) in sources.iter().enumerate() {
        if b.len() > MAX_SOURCE {
            return Err(format!("The {} source exceeds its size bound.", SOURCES[i]));
        }
    }
    let mut menu_records = Vec::new();
    let mut all_sheets: Vec<Sheet> = Vec::new();
    for r in formats::rom::walk_chunks_raw_tags(sources[MENU]).map_err(|e| e.to_string())? {
        let kind = r.declared & 0x7f;
        let p = &sources[MENU][r.payload_at()..r.offset + r.region()];
        if kind == menu_layout::MENU_TYPE {
            menu_records.push(p.to_vec());
        } else if kind == menu_layout::SHEET_TYPE {
            let sheet = menu_layout::parse_sheet(p).map_err(|e| e.to_string())?;
            if !all_sheets.iter().any(|s| s.sheet.name == sheet.name) {
                all_sheets.push(Sheet {
                    source: MENU as u8,
                    raw: p.to_vec(),
                    sheet,
                });
            }
        }
    }
    let mut menus = Vec::new();
    for want in MENUS {
        let mut hits = menu_records
            .iter()
            .filter(|p| p.get(8..16) == Some(&menu_layout::name(want)[..]));
        let raw = hits
            .next()
            .ok_or_else(|| format!("The menu source has no menu {want:?}."))?
            .clone();
        if hits.next().is_some() {
            return Err(format!("The menu source has two menus named {want:?}."));
        }
        let m = menu_layout::parse_menu(&raw).map_err(|e| e.to_string())?;
        menus.push((raw, m));
    }
    // Version 6: the retail windows this menu set has, in order.
    for want in WINDOW_MENUS {
        let mut hits = menu_records
            .iter()
            .filter(|p| p.get(8..16) == Some(&menu_layout::name(want)[..]));
        let Some(raw) = hits.next().cloned() else {
            continue;
        };
        if hits.next().is_some() {
            return Err(format!("The menu source has two menus named {want:?}."));
        }
        let m = menu_layout::parse_menu(&raw).map_err(|e| e.to_string())?;
        menus.push((raw, m));
    }
    // Version 7: the macro palette's rows this menu set has, in order;
    // version 8: then the countdown window.
    for want in MACRO_MENUS.iter().chain(&COUNTDOWN_MENUS) {
        let mut hits = menu_records
            .iter()
            .filter(|p| p.get(8..16) == Some(&menu_layout::name(want)[..]));
        let Some(raw) = hits.next().cloned() else {
            continue;
        };
        if hits.next().is_some() {
            return Err(format!("The menu source has two menus named {want:?}."));
        }
        let m = menu_layout::parse_menu(&raw).map_err(|e| e.to_string())?;
        menus.push((raw, m));
    }
    let lookup = |n: &str| {
        all_sheets
            .iter()
            .find(|s| name_str(&s.sheet.name) == n)
            .map(|s| &s.sheet)
    };
    let (used_sheets, _) = closure(&menus, lookup)?;
    let sheets: Vec<Sheet> = used_sheets
        .iter()
        .map(|n| {
            all_sheets
                .iter()
                .find(|s| s.sheet.name == *n)
                .unwrap()
                .clone()
        })
        .collect();
    let decoded: Vec<Vec<formats::texture::Texture>> = sources[..ICONS]
        .iter()
        .map(|b| formats::texture::textures(b).map_err(|e| e.to_string()))
        .collect::<Result<_, _>>()?;
    let sprites = wanted(&menus, &lookup)?;
    let mut textures: BTreeMap<[u8; 16], Texture> = BTreeMap::new();
    for s in &sheets {
        let ids = &sprites[&s.sheet.name];
        let mut want: Vec<[u8; 16]> = ids
            .iter()
            .flat_map(|id| s.sheet.sprites[*id as usize].iter())
            .map(|q| lower16(&q.texture))
            .collect();
        want.sort();
        want.dedup();
        for want in want {
            if textures.contains_key(&want) {
                continue;
            }
            let hit = [MENU, THEME].iter().find_map(|&i| {
                decoded[i]
                    .iter()
                    .find(|t| lower16(&t.name) == want)
                    .map(|t| (i, t))
            });
            let (i, t) = hit.ok_or_else(|| {
                format!(
                    "No owned texture {:?} for sheet {}.",
                    String::from_utf8_lossy(&want),
                    name_str(&s.sheet.name)
                )
            })?;
            textures.insert(
                want,
                Texture {
                    name: want,
                    width: t.width,
                    height: t.height,
                    source: i as u8,
                    rgba: t.decode_rgba(),
                },
            );
        }
    }
    let mut icons = Vec::new();
    let mut side = None;
    for id in status_ids_v5() {
        let icon =
            status_icon::icon(sources[ICONS], id).map_err(|e| format!("status {id}: {e}"))?;
        if icon.width != icon.height || !matches!(icon.width, 16 | 32) {
            return Err(format!("Status icon {id} is not a 16 or 32 px square."));
        }
        if *side.get_or_insert(icon.width) != icon.width {
            return Err("Status icons differ in size.".into());
        }
        icons.push(Icon {
            id,
            name: icon.name,
            rgba: icon.rgba,
        });
    }
    // A client without one of these keeps the interface's letters for it.
    for (id, _) in world_core::status_icons::BUFFS {
        if let Ok(icon) = status_icon::icon(sources[ICONS], *id) {
            if Some(icon.width) == side && icon.width == icon.height {
                icons.push(Icon {
                    id: *id,
                    name: icon.name,
                    rgba: icon.rgba,
                });
            }
        }
    }
    let table = formats::message::MessageTable::decode(sources[HELP])
        .map_err(|e| format!("help strings: {e}"))?;
    let help = help_ids(&menus)
        .into_iter()
        .map(|id| {
            let text = table
                .single_string_bytes(id as usize)
                .filter(|t| !t.is_empty() && t.len() <= MAX_HELP)
                .ok_or_else(|| format!("Help string {id} is not a bounded one-string row."))?;
            Ok((id, text.to_vec()))
        })
        .collect::<Result<_, String>>()?;
    let hud = Hud {
        sources: sources.map(fingerprint),
        menus,
        sheets,
        textures: textures.into_values().collect(),
        icon_side: side.unwrap_or(0),
        icons,
        help,
    };
    hud.validate()?;
    Ok(hud)
}

pub fn read(path: &Path) -> Result<Hud, String> {
    let mut b = Vec::new();
    File::open(path)
        .map_err(|e| format!("Open HUD cache: {e}"))?
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut b)
        .map_err(|e| format!("Read bounded HUD cache: {e}"))?;
    Hud::decode(&b)
}

pub fn write(path: &Path, hud: &Hud) -> Result<(), String> {
    crate::area::write_payload(path, &hud.encode()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn owned() -> Option<Hud> {
        let root = owned_tests::reference()?;
        let read = |rel: &str| std::fs::read(Path::new(&root).join(rel)).unwrap();
        let b = [
            "ROM/119/51.DAT",
            "ROM/0/14.DAT",
            "ROM/178/46.DAT",
            "ROM/165/75.DAT",
        ]
        .map(read);
        Some(convert([&b[0], &b[1], &b[2], &b[3]]).unwrap())
    }

    /// Owned-data checks; run only with FFXI_DATA_DIR set.
    #[test]
    fn owned_hud_cache_is_closed_exact_and_sealed() {
        let Some(hud) = owned() else {
            return;
        };
        let b = hud.encode().unwrap();
        assert_eq!(Hud::decode(&b).unwrap(), hud);
        // English sheet substitution: `frames` refs resolve to `framesus`.
        assert!(hud.sheet("framesus").is_some() && hud.sheet("frames").is_none());
        assert_eq!(hud.sheet(TEXT_SHEET).unwrap().sprites.len(), 142);
        // Corner anchors live in the root index high byte.
        let corner = |n: &str| hud.menu(n).unwrap().root().index >> 8;
        assert_eq!(
            [
                corner("ptw1"),
                corner("targetwi"),
                corner("logwindo"),
                corner("menuwind"),
                corner("buff")
            ],
            [3, 3, 2, 1, 0]
        );
        assert_eq!(hud.icon_side, 32);
        assert_eq!(&hud.icon(2).unwrap().name, b"st02_32 ");
        assert_eq!(&hud.icon(40).unwrap().name, b"protes_3");
        // Help: `menuwind` element 1 names help 321.
        assert_eq!(
            help_id(&hud.menu("menuwind").unwrap().elements[1].strings),
            Some(321)
        );
        // A help line is a short printable sentence.
        let sentence = |id: u16| {
            let h = hud.help(id).unwrap();
            assert!(h.len() > 5 && h.ends_with(b"."), "{id}");
            assert!(h.iter().all(|b| (0x20..0x7f).contains(b)), "{id}");
            h
        };
        sentence(321);
        assert_eq!(hud.sheet(JOB_SHEET).unwrap().sprites.len(), 45);
        // re732: the item windows. `inventor`: ten 132x16 rows at
        // (3, 6 + 18k); `equip`: sixteen slots named by help 243..258.
        let inv = hud.menu("inventor").unwrap();
        assert_eq!(inv.elements.len(), 11);
        assert_eq!(
            (inv.elements[10].x, inv.elements[10].y, inv.elements[10].w),
            (3, 168, 132)
        );
        let equip = hud.menu("equip").unwrap();
        assert_eq!(
            equip.elements[1..]
                .iter()
                .map(|e| help_id(&e.strings).unwrap())
                .collect::<Vec<_>>(),
            (243..=258).collect::<Vec<_>>()
        );
        let item_helps: Vec<&[u8]> = [3, 26, 272, 269].map(sentence).into();
        assert!(item_helps.windows(2).all(|w| w[0] != w[1]));
        assert!(hud.sheet("anc_item").is_some() && hud.sheet("anc_equi").is_some());
        for (name, h) in [("iteminfo", 56), ("item4inf", 72), ("item12in", 200)] {
            assert_eq!(hud.menu(name).unwrap().elements[0].h, h, "{name}");
        }
        // Version 6: every retail window of this menu set, in order. The
        // shop list is ten 132x16 rows at (0, 5 + 18k); a Yes/No prompt is
        // the root and two choices.
        // Version 9: the helpful statuses' icons after the others.
        assert_eq!(u32::from_le_bytes(b[8..12].try_into().unwrap()), 9);
        assert!(hud.icons.len() > status_ids_v5().len());
        let mut unordered = hud.clone();
        let n = unordered.icons.len();
        unordered.icons.swap(n - 2, n - 1);
        assert!(unordered.encode().is_err(), "buff icon order");
        for end in (0..b.len()).step_by(100_003).chain([b.len() - 1]) {
            assert!(Hud::decode(&b[..end]).is_err());
        }
        // Without them the cache keeps its version 8 bytes and reads back;
        // the older versions below are cut from that one.
        let mut hud = hud;
        hud.icons.truncate(status_ids_v5().len());
        let b = hud.encode().unwrap();
        assert_eq!(Hud::decode(&b).unwrap(), hud);
        assert_eq!(u32::from_le_bytes(b[8..12].try_into().unwrap()), 8);
        assert_eq!(
            hud.menus.len(),
            MENUS.len() + WINDOW_MENUS.len() + MACRO_MENUS.len() + COUNTDOWN_MENUS.len()
        );
        // Version 8: the countdown window, 128x24 at the cast bar's corner
        // place, one frame sprite and no children.
        let count = hud.menu("cnttime").unwrap();
        assert_eq!(count.rect(0), Some((16, 94, 128, 24)));
        assert_eq!(count.elements.len(), 1);
        assert_eq!(count.root().index >> 8, 0);
        assert_eq!(count.root().refs.len(), 1);
        // Its hourglass sprite and that sprite's texture are kept too.
        let icon = &hud.sheet(sheet_for("frames")).unwrap().sprites[COUNTDOWN_ICON as usize];
        assert!(!icon.is_empty() && icon.iter().all(|q| hud.texture(&q.texture).is_some()));
        // Without it the cache keeps its version 7 bytes and reads back.
        let mut v7 = hud.clone();
        v7.menus
            .truncate(MENUS.len() + WINDOW_MENUS.len() + MACRO_MENUS.len());
        v7.help.retain(|(id, _)| help_ids(&v7.menus).contains(id));
        let (sheets, textures) = closure(&v7.menus, |n| hud.sheet(n)).unwrap();
        v7.sheets.retain(|s| sheets.contains(&s.sheet.name));
        v7.textures.retain(|t| textures.contains(&t.name));
        let v7_bytes = v7.encode().unwrap();
        assert_eq!(u32::from_le_bytes(v7_bytes[8..12].try_into().unwrap()), 7);
        assert_eq!(Hud::decode(&v7_bytes).unwrap(), v7);
        // The countdown window comes last.
        let mut early = hud.clone();
        let n = early.menus.len();
        early.menus.swap(n - 2, n - 1);
        assert!(early.encode().is_err(), "countdown order");
        // Version 7: the macro palette's rows, a 480x42 window of ten
        // 40x32 cells 48 apart, each with its key's label sprite.
        for name in MACRO_MENUS {
            let m = hud.menu(name).unwrap();
            assert_eq!(m.rect(0), Some((16, 48, 480, 42)), "{name}");
            assert_eq!(m.elements.len(), 11, "{name}");
            for k in 1..=10 {
                let (x, y, w, h) = m.rect(k).unwrap();
                assert_eq!(
                    (x, y, w, h),
                    (20 + 48 * (k as i32 - 1), 52, 40, 32),
                    "{name}"
                );
                assert!(!m.elements[k].refs.is_empty(), "{name} {k}");
            }
        }
        // Without them the cache keeps its version 6 bytes and reads back.
        let mut v6 = hud.clone();
        v6.menus.truncate(MENUS.len() + WINDOW_MENUS.len());
        v6.help.retain(|(id, _)| help_ids(&v6.menus).contains(id));
        let (sheets, textures) = closure(&v6.menus, |n| hud.sheet(n)).unwrap();
        v6.sheets.retain(|s| sheets.contains(&s.sheet.name));
        v6.textures.retain(|t| textures.contains(&t.name));
        let v6_bytes = v6.encode().unwrap();
        assert_eq!(u32::from_le_bytes(v6_bytes[8..12].try_into().unwrap()), 6);
        assert_eq!(Hud::decode(&v6_bytes).unwrap(), v6);
        // The palette's rows keep their order.
        let mut swapped = hud.clone();
        let n = swapped.menus.len();
        swapped.menus.swap(n - 3, n - 2);
        assert!(swapped.encode().is_err(), "palette order");
        let shop = hud.menu("shop").unwrap();
        assert_eq!(shop.elements.len(), 11);
        assert_eq!(
            (
                shop.elements[10].x,
                shop.elements[10].y,
                shop.elements[10].w
            ),
            (0, 167, 132)
        );
        assert_eq!(hud.menu("comyn").unwrap().elements.len(), 3);
        // Without them the cache keeps its version 5 bytes and reads back.
        let mut v5 = hud.clone();
        v5.menus.truncate(MENUS.len());
        v5.help.retain(|(id, _)| help_ids(&v5.menus).contains(id));
        let (sheets, textures) = closure(&v5.menus, |n| hud.sheet(n)).unwrap();
        v5.sheets.retain(|s| sheets.contains(&s.sheet.name));
        v5.textures.retain(|t| textures.contains(&t.name));
        let v5_bytes = v5.encode().unwrap();
        assert_eq!(u32::from_le_bytes(v5_bytes[8..12].try_into().unwrap()), 5);
        assert_eq!(Hud::decode(&v5_bytes).unwrap(), v5);
        // A client without some window keeps the others; order is fixed.
        let mut fewer = hud.clone();
        fewer.menus.remove(MENUS.len() + 1);
        fewer
            .help
            .retain(|(id, _)| help_ids(&fewer.menus).contains(id));
        let (sheets, textures) = closure(&fewer.menus, |n| hud.sheet(n)).unwrap();
        fewer.sheets.retain(|s| sheets.contains(&s.sheet.name));
        fewer.textures.retain(|t| textures.contains(&t.name));
        assert_eq!(Hud::decode(&fewer.encode().unwrap()).unwrap(), fewer);
        let mut swapped = hud.clone();
        swapped.menus.swap(MENUS.len(), MENUS.len() + 1);
        assert!(swapped.encode().is_err(), "window order");

        let mut no_help = hud.clone();
        no_help.help.pop();
        assert!(no_help.encode().is_err(), "missing help string");

        for end in (0..b.len()).step_by(100_003).chain([b.len() - 1]) {
            assert!(Hud::decode(&b[..end]).is_err());
        }
        let mut flipped = b.clone();
        flipped[b.len() / 2] ^= 1;
        assert!(Hud::decode(&flipped).is_err());
        let mut missing = hud.clone();
        missing.textures.pop();
        assert!(missing.encode().is_err(), "missing texture");
        let mut icons = hud.clone();
        icons.icons.swap(0, 1);
        assert!(icons.encode().is_err(), "icon order");
        let mut forged = hud;
        forged.menus[1].1.elements[1].x += 1;
        assert!(forged.encode().is_err(), "parse not bound to bytes");
    }

    /// Version 8 names: the countdown window after whatever windows and
    /// palette rows the menu set has; version 7 names stay version 7.
    #[test]
    fn version_eight_holds_the_countdown_window_last() {
        let with = |extra: &[&'static str]| -> Vec<&'static str> {
            MENUS.iter().chain(extra).copied().collect()
        };
        assert!(v8_names(&with(&[
            "shop", "mcr1pall", "mcr2pall", "cnttime"
        ])));
        assert!(v8_names(&with(&["cnttime"])));
        assert!(v8_names(&with(&["shop", "cnttime"])));
        assert!(!v8_names(&with(&["shop", "mcr1pall"])));
        assert!(!v8_names(&with(&["cnttime", "mcr1pall"])));
        assert!(!v8_names(&with(&["cnttime", "shop"])));
        assert!(v7_names(&with(&["shop", "mcr1pall"])));
        assert!(!v7_names(&with(&["mcr1pall", "cnttime"])));
        assert!(has_countdown_menus(&with(&["cnttime"])));
        assert!(!has_countdown_menus(&MENUS));
    }

    #[test]
    fn rejects_wrong_and_oversized_sources() {
        let empty: &[u8] = &[];
        assert!(convert([empty; 4]).is_err());
        let big = vec![0u8; MAX_SOURCE + 1];
        assert!(convert([&big, empty, empty, empty]).is_err());
        assert_eq!(help_id(&[b"321".to_vec(), b"81".to_vec()]), Some(321));
        assert_eq!(help_id(&[b"-1".to_vec(), vec![]]), None);
        assert_eq!(help_id(&[vec![], vec![]]), None);
        assert!(Hud::decode(b"FFXIUIHD").is_err());
        assert_eq!(sheet_for("frames"), "framesus");
        assert_eq!(sheet_for("windowps"), "windowps");
    }
}
