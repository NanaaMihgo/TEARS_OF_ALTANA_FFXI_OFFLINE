//! re732: the owned item data the item windows draw (names, descriptions,
//! Rare/Ex, equipment words, 32x32 icons), and the help panel's lines.
//!
//! The caller converts the private `asset_cache::ui_items` cache into an
//! [`ItemArt`]. Without it the item windows draw the engine's own labels and
//! detail lines and no icons.
//!
//! Help panel lines (engine-authored layout modelled on the original
//! client's item help, public screenshots used only as a visual reference):
//! - equipment: the slot (armor, in brackets) or weapon skill (in
//!   parentheses) and the races, then the owned description, then
//!   "Lv.N" and the jobs ("All Jobs" when every job may equip it);
//! - anything else: the owned description;
//! - the owned description keeps its own line breaks; long lines wrap.
use crate::layout::Image;
use std::collections::HashMap;

/// The owned table an item record came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemKind {
    General,
    Usable,
    Armor,
    Weapon,
}

/// One engine item's owned record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemEntry {
    pub owned: u32,
    pub kind: ItemKind,
    pub name: String,
    pub description: String,
    pub rare: bool,
    pub ex: bool,
    pub stack: u16,
    pub level: u16,
    pub slots: u16,
    pub races: u16,
    pub jobs: u32,
    pub skill: u8,
    /// 32x32 straight RGBA.
    pub icon: Image,
}

/// The owned item records by engine item id.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ItemArt {
    entries: HashMap<u32, ItemEntry>,
}

/// Icon side in pixels.
pub const ICON: u32 = 32;

impl ItemArt {
    pub fn new(entries: HashMap<u32, ItemEntry>) -> Result<Self, String> {
        if entries.values().any(|e| {
            e.icon.width != ICON
                || e.icon.height != ICON
                || e.icon.rgba.len() != (ICON * ICON * 4) as usize
        }) {
            return Err("Item icons must be 32x32 RGBA.".into());
        }
        Ok(Self { entries })
    }
    pub fn get(&self, item: u32) -> Option<&ItemEntry> {
        self.entries.get(&item)
    }
    pub fn len(&self) -> usize {
        self.entries.len()
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
    /// The name the windows show: the owned name, else the engine label.
    pub fn name<'a>(&'a self, item: u32, label: &'a str) -> &'a str {
        self.get(item).map_or(label, |e| e.name.as_str())
    }
    /// The auto-sort key: the owned id, else the engine id.
    pub fn sort_key(&self, item: u32) -> u32 {
        self.get(item).map_or(item, |e| e.owned)
    }
}

/// Job abbreviations by job id (bit n of the job word = job n).
pub const JOBS: [&str; 22] = [
    "WAR", "MNK", "WHM", "BLM", "RDM", "THF", "PLD", "DRK", "BST", "BRD", "RNG", "SAM", "NIN",
    "DRG", "SMN", "BLU", "COR", "PUP", "DNC", "SCH", "GEO", "RUN",
];
const ALL_JOBS: u32 = 0x7f_fffe;
const ALL_RACES: u16 = 0x1fe;

/// Equipment slot names by slot bit.
const SLOTS: [&str; 16] = [
    "Main", "Sub", "Range", "Ammo", "Head", "Body", "Hands", "Legs", "Feet", "Neck", "Waist",
    "Ear", "Ear", "Ring", "Ring", "Back",
];

/// Weapon skill names by the owned skill byte.
pub fn skill_name(skill: u8) -> Option<&'static str> {
    Some(match skill {
        1 => "Hand-to-Hand",
        2 => "Dagger",
        3 => "Sword",
        4 => "Great Sword",
        5 => "Axe",
        6 => "Great Axe",
        7 => "Scythe",
        8 => "Polearm",
        9 => "Katana",
        10 => "Great Katana",
        11 => "Club",
        12 => "Staff",
        25 => "Archery",
        26 => "Marksmanship",
        27 => "Throwing",
        41 => "String Instrument",
        42 => "Wind Instrument",
        45 => "Handbell",
        48 => "Fishing",
        _ => return None,
    })
}

/// The races line: "All Races", or the races (and genders) that may wear it.
pub fn races(bits: u16) -> String {
    if bits & ALL_RACES == ALL_RACES {
        return "All Races".into();
    }
    let mut out = Vec::new();
    for (pair, name) in [(1, "Hume"), (3, "Elvaan"), (5, "Tarutaru")] {
        let (m, f) = (bits & (1 << pair) != 0, bits & (1 << (pair + 1)) != 0);
        match (m, f) {
            (true, true) => out.push(name.to_string()),
            (true, false) => out.push(format!("{name} M")),
            (false, true) => out.push(format!("{name} F")),
            _ => {}
        }
    }
    if bits & (1 << 7) != 0 {
        out.push("Mithra".into());
    }
    if bits & (1 << 8) != 0 {
        out.push("Galka".into());
    }
    out.join(" ")
}

/// The jobs line after the level: "All Jobs" or the abbreviations.
pub fn jobs(bits: u32) -> String {
    if bits & ALL_JOBS == ALL_JOBS {
        return "All Jobs".into();
    }
    JOBS.iter()
        .enumerate()
        .filter(|(i, _)| bits & (1 << (i + 1)) != 0)
        .map(|(_, j)| *j)
        .collect::<Vec<_>>()
        .join("/")
}

/// The first line of an equipment item: slot or skill, then races.
pub fn equipment_head(e: &ItemEntry) -> Option<String> {
    let kind = match e.kind {
        ItemKind::Weapon => match skill_name(e.skill) {
            Some(skill) if e.slots & 0b11 != 0 || e.slots & 0b100 != 0 => format!("({skill})"),
            _ => format!("[{}]", slot_name(e.slots)?),
        },
        ItemKind::Armor if e.slots == 0b10 => "(Shield)".into(),
        ItemKind::Armor => format!("[{}]", slot_name(e.slots)?),
        _ => return None,
    };
    Some(format!("{kind} {}", races(e.races)))
}

fn slot_name(slots: u16) -> Option<&'static str> {
    (0..16)
        .find(|b| slots & (1 << b) != 0)
        .map(|b| SLOTS[b as usize])
}

/// The help panel's text lines after the name, before wrapping.
pub fn help_lines(e: &ItemEntry) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(head) = equipment_head(e) {
        out.push(head);
    }
    out.extend(
        e.description
            .trim_end_matches('\n')
            .split('\n')
            .map(|l| l.trim_end().to_string())
            .filter(|l| !l.is_empty()),
    );
    if matches!(e.kind, ItemKind::Armor | ItemKind::Weapon) && e.level > 0 {
        out.push(format!("Lv.{} {}", e.level, jobs(e.jobs)));
    }
    out
}

/// Wrap one line to `width` pixels: breaks after a space or a '/' (job
/// lists), a token wider than the line breaks between characters.
pub fn wrap(text: &str, width: i32, advance: impl Fn(char) -> i32) -> Vec<String> {
    let mut tokens: Vec<String> = Vec::new();
    let mut token = String::new();
    for c in text.chars() {
        token.push(c);
        if c == ' ' || c == '/' {
            tokens.push(std::mem::take(&mut token));
        }
    }
    if !token.is_empty() {
        tokens.push(token);
    }
    let measure = |s: &str| s.chars().map(&advance).sum::<i32>();
    let mut lines = Vec::new();
    let mut line = String::new();
    for token in tokens {
        if !line.is_empty() && measure(&line) + measure(token.trim_end()) > width {
            lines.push(line.trim_end().to_string());
            line.clear();
        }
        if line.is_empty() && measure(token.trim_end()) > width {
            for c in token.chars() {
                if !line.is_empty() && measure(&line) + advance(c) > width {
                    lines.push(std::mem::take(&mut line));
                }
                line.push(c);
            }
            continue;
        }
        line.push_str(&token);
    }
    let line = line.trim_end().to_string();
    if !line.is_empty() || lines.is_empty() {
        lines.push(line);
    }
    lines
}

/// Wrap the help lines to `width`, keeping each source line's own break.
pub fn wrap_lines(lines: &[String], width: i32, advance: impl Fn(char) -> i32) -> Vec<String> {
    lines
        .iter()
        .flat_map(|l| wrap(l, width, &advance))
        .collect()
}

/// The owned help record for a help panel of `lines` text lines (the name
/// line included): `iteminfo` for up to 3, then `item4inf`..`item12in`.
pub fn info_record(lines: usize) -> &'static str {
    match lines {
        0..=3 => "iteminfo",
        4 => "item4inf",
        5 => "item5inf",
        6 => "item6inf",
        7 => "item7inf",
        8 => "item8inf",
        9 => "item9inf",
        10 => "item10in",
        11 => "item11in",
        _ => "item12in",
    }
}

/// Most text lines the largest help record holds.
pub const INFO_LINES: usize = 12;

/// Downsample a 32x32 icon to 16x16 (2x2 box average, alpha-weighted) for
/// the item list's 16 px icon boxes.
pub fn half_icon(icon: &Image) -> Image {
    let mut rgba = vec![0u8; 16 * 16 * 4];
    for y in 0..16 {
        for x in 0..16 {
            let mut acc = [0u32; 4];
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let i = (((y * 2 + dy) * 32 + x * 2 + dx) * 4) as usize;
                let a = u32::from(icon.rgba[i + 3]);
                for (sum, v) in acc.iter_mut().zip(&icon.rgba[i..i + 3]) {
                    *sum += u32::from(*v) * a;
                }
                acc[3] += a;
            }
            let o = ((y * 16 + x) * 4) as usize;
            for (out, sum) in rgba[o..o + 3].iter_mut().zip(acc) {
                *out = sum.checked_div(acc[3]).unwrap_or(0) as u8;
            }
            rgba[o + 3] = (acc[3] / 4) as u8;
        }
    }
    Image {
        width: 16,
        height: 16,
        rgba,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(kind: ItemKind, description: &str) -> ItemEntry {
        ItemEntry {
            owned: 12448,
            kind,
            name: "Bronze Cap".into(),
            description: description.into(),
            rare: false,
            ex: false,
            stack: 1,
            level: 1,
            slots: 0x10,
            races: 0x1fe,
            jobs: 0x4b_77e6,
            skill: 0,
            icon: Image {
                width: 32,
                height: 32,
                rgba: vec![0; 4096],
            },
        }
    }

    /// The charges stand under the item's own help, and under the engine's
    /// lines when there is no record.
    #[test]
    fn an_items_note_follows_its_help() {
        let info = |note: Option<&str>| crate::field::ItemInfo {
            item: None,
            label: "Band".into(),
            lines: vec!["A ring.".into()],
            note: note.map(Into::into),
        };
        assert_eq!(info(None).help(None), ["A ring."]);
        assert_eq!(
            info(Some("Charges 2/3")).help(None),
            ["A ring.", "Charges 2/3"]
        );
    }

    #[test]
    fn equipment_help_has_slot_races_description_and_level_jobs() {
        let cap = entry(ItemKind::Armor, "DEF:2");
        assert_eq!(
            help_lines(&cap),
            [
                "[Head] All Races",
                "DEF:2",
                "Lv.1 WAR/MNK/RDM/THF/PLD/DRK/BST/BRD/SAM/NIN/DRG/BLU/COR/DNC/RUN"
            ]
        );
        let mut sword = entry(ItemKind::Weapon, "DMG:6 Delay:231");
        sword.slots = 0b11;
        sword.skill = 3;
        sword.jobs = ALL_JOBS;
        assert_eq!(
            help_lines(&sword),
            ["(Sword) All Races", "DMG:6 Delay:231", "Lv.1 All Jobs"]
        );
        let mut shield = entry(ItemKind::Armor, "DEF:3");
        shield.slots = 0b10;
        shield.races = 0b1_0000_0110;
        assert_eq!(help_lines(&shield)[0], "(Shield) Hume Galka");
        let mut ammo = entry(ItemKind::Weapon, "x");
        ammo.slots = 0b1000;
        assert_eq!(help_lines(&ammo)[0], "[Ammo] All Races");
        assert_eq!(races(0b10_1010), "Hume M Elvaan M Tarutaru M");
        assert_eq!(jobs(1 << 10), "BRD");
    }

    #[test]
    fn plain_items_keep_owned_breaks_and_wrap_long_lines() {
        let wing = entry(ItemKind::General, "A made-up line.\n");
        assert_eq!(help_lines(&wing), ["A made-up line."]);
        let scroll = entry(
            ItemKind::Usable,
            "BRD Lv.7 \nTeaches a made-up song.\nDoes made-up damage to enemies.",
        );
        let lines = help_lines(&scroll);
        assert_eq!(
            lines,
            [
                "BRD Lv.7",
                "Teaches a made-up song.",
                "Does made-up damage to enemies."
            ]
        );
        // A one-char-per-pixel wrap at 10 px breaks only the long lines.
        let wrapped = wrap_lines(&lines, 10, |_| 1);
        assert_eq!(wrapped[0], "BRD Lv.7");
        assert!(wrapped.len() > 3 && wrapped.iter().all(|l| l.chars().count() <= 10));
        // Job lists break after a '/', never inside an abbreviation.
        assert_eq!(
            wrap("Lv.1 WAR/MNK/WHM/BLM", 12, |_| 1),
            ["Lv.1 WAR/", "MNK/WHM/BLM"]
        );
        assert_eq!(wrap("abcdefgh", 3, |_| 1), ["abc", "def", "gh"]);
        assert_eq!(wrap("", 3, |_| 1), [""]);
    }

    #[test]
    fn help_record_grows_by_line_count_and_icons_halve() {
        assert_eq!(info_record(1), "iteminfo");
        assert_eq!(info_record(3), "iteminfo");
        assert_eq!(info_record(4), "item4inf");
        assert_eq!(info_record(9), "item9inf");
        assert_eq!(info_record(12), "item12in");
        assert_eq!(info_record(40), "item12in");
        let mut rgba = vec![0u8; 4096];
        // Top-left 2x2: one opaque red texel, three transparent.
        rgba[..4].copy_from_slice(&[200, 0, 0, 255]);
        let half = half_icon(&Image {
            width: 32,
            height: 32,
            rgba,
        });
        assert_eq!(&half.rgba[..4], &[200, 0, 0, 63]);
        assert_eq!(&half.rgba[4..8], &[0, 0, 0, 0]);
        let art = ItemArt::new(HashMap::from([(40001, entry(ItemKind::Armor, ""))])).unwrap();
        assert_eq!(art.name(40001, "Fighter's Mask"), "Bronze Cap");
        assert_eq!(art.name(2, "Salve"), "Salve");
        assert_eq!((art.sort_key(40001), art.sort_key(2)), (12448, 2));
        let mut bad = entry(ItemKind::Armor, "");
        bad.icon.width = 16;
        assert!(ItemArt::new(HashMap::from([(1, bad)])).is_err());
    }
}
