//! The quest log: fame, the status of LandSandBoat's quests, the key items
//! they hand out and the quests the engine carries as data.
//!
//! **Data.** `content/lsb/quests.tsv` (LandSandBoat, GPL-3.0-or-later, a
//! data copy with its source commit in the header) holds the quests of one
//! shape: talking to one resident begins the quest, and handing one resident
//! a fixed set of items completes it. Each row carries LandSandBoat's quest
//! log and id, so the residents' own rules (`crate::lsb_talk`: `(quest LOG
//! ID)`, `(quest_done LOG ID)`, `(fame AREA)`, `(fame_points AREA)`) read
//! this ledger.
//!
//! **Fame** follows LandSandBoat's behaviour (read as a reference; no code
//! copied): fifteen pools of points; an area's fame is its pool, except
//! Jeuno (its own pool plus a third of the three nations'), Selbina and
//! Rabao (half of San d'Oria's and Bastok's together, and a gain there goes
//! to both) and Norg (its own pool). Levels 2 to 9 begin at 50, 125, 225,
//! 325, 425, 488, 550 and 613 points.
//!
//! **ENGINE-AUTHORED.**
//! - There is no trade window: talking to the quest's resident while
//!   holding the items hands them over.
//! - The event that begins a quest is played and the quest is accepted,
//!   whatever is answered in it.
//! - A quest's experience reward is not given.
//! - A traded item the engine has no item for (a monster drop used by
//!   nothing else) is kept in the ledger's pouch, filled by field drops
//!   (`crate::field_drops`) while its quest is accepted.
//! - A repeatable quest gives its fame and gil each time, as LandSandBoat's
//!   does; its title and items once.
//!
//! Kept beside the save (`world_host::quest_log`), like the meal.
use std::sync::OnceLock;

/// The LandSandBoat-derived table (data only).
pub const SOURCE: &str = include_str!("../content/lsb/quests.tsv");

pub const LOGS: usize = 11;
pub const QUESTS: usize = 256;
pub const AREAS: usize = 16;
pub const POOLS: usize = 15;
pub const MAX_KEY_ITEM: u16 = 4095;
pub const POUCH: usize = 16;
pub const POUCH_STACK: u16 = 99;
pub const MAX_FAME: u16 = 30_000;
const STATUS_BYTES: usize = LOGS * QUESTS / 4;
const KEY_BYTES: usize = (MAX_KEY_ITEM as usize + 1) / 8;
pub const RECORD_SIZE: usize = 2 + STATUS_BYTES + POOLS * 2 + KEY_BYTES + POUCH * 4;
const VERSION: u8 = 1;

/// The points at which fame levels 2 to 9 begin.
pub const FAME_LEVELS: [u16; 8] = [50, 125, 225, 325, 425, 488, 550, 613];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Status {
    Available = 0,
    Accepted = 1,
    Completed = 2,
}

/// One carried quest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Quest {
    pub log: u8,
    pub id: u16,
    pub name: String,
    /// The zone, resident and event that begin it.
    pub begin: (u16, String, u16),
    /// The zone, resident and event that complete it.
    pub end: (u16, String, u16),
    /// The fame (area, level) and main job level it needs.
    pub fame: Option<(u8, u8)>,
    pub level: u8,
    /// The items handed over (item, count).
    pub trade: Vec<(u16, u16)>,
    pub repeatable: bool,
    pub gil: u32,
    pub fame_gain: Option<(u8, u16)>,
    /// Not given (see the module's notes).
    pub exp: u32,
    pub title: Option<u16>,
    pub item: Option<u16>,
    pub key_item: Option<u16>,
    /// Quests that must be completed first.
    pub after: Vec<(u8, u16)>,
}

impl Quest {
    /// The id its battle log lines carry (`battle::Kind::QuestAccepted`).
    pub fn code(&self) -> u32 {
        CODE | u32::from(self.log) << 16 | u32::from(self.id)
    }
}

const CODE: u32 = 0x5100_0000;

/// The carried quest of a battle log id.
pub fn by_code(code: u32) -> Option<&'static Quest> {
    if code & 0xff00_0000 != CODE {
        return None;
    }
    quest(((code >> 16) & 0xff) as u8, (code & 0xffff) as u16)
}

pub fn parse(source: &str) -> Result<Vec<Quest>, String> {
    let mut out: Vec<Quest> = Vec::new();
    for (n, line) in source.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let at = |what: &str| format!("quests.tsv line {}: {what}", n + 1);
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() != 21 {
            return Err(at("21 columns"));
        }
        let num = |s: &str| s.parse::<u32>().map_err(|_| at("number"));
        let opt = |s: &str| -> Result<Option<u32>, String> {
            if s == "-" {
                Ok(None)
            } else {
                num(s).map(Some)
            }
        };
        let small = |v: u32, max: u32| {
            if v <= max {
                Ok(v)
            } else {
                Err(at("range"))
            }
        };
        let pairs = |s: &str, sep: char| -> Result<Vec<(u32, u32)>, String> {
            if s == "-" {
                return Ok(Vec::new());
            }
            s.split(' ')
                .map(|p| {
                    let (a, b) = p.split_once(sep).ok_or_else(|| at("pair"))?;
                    Ok((num(a)?, num(b)?))
                })
                .collect()
        };
        let log = small(num(f[0])?, LOGS as u32 - 1)? as u8;
        let id = small(num(f[1])?, QUESTS as u32 - 1)? as u16;
        let name = |s: &str| {
            if s.is_empty() || s.contains(' ') {
                Err(at("NPC name"))
            } else {
                Ok(s.replace('_', " "))
            }
        };
        let fame = pairs(f[9], ':')?;
        if fame.len() > 1 {
            return Err(at("one fame condition"));
        }
        let fame = match fame.first() {
            Some(&(a, l)) => Some((small(a, AREAS as u32 - 1)? as u8, small(l, 9)? as u8)),
            None => None,
        };
        let trade = pairs(f[11], 'x')?
            .into_iter()
            .map(|(i, c)| Ok((small(i, 65535)? as u16, small(c, 99)?.max(1) as u16)))
            .collect::<Result<Vec<_>, String>>()?;
        if trade.is_empty() || f[2].is_empty() {
            return Err(at("a name and a trade"));
        }
        let fame_gain = match opt(f[14])? {
            Some(a) => Some((
                small(a, AREAS as u32 - 1)? as u8,
                small(num(f[15])?, 1000)? as u16,
            )),
            None => None,
        };
        let key_item = match opt(f[19])? {
            Some(k) => Some(small(k, u32::from(MAX_KEY_ITEM))? as u16),
            None => None,
        };
        let quest = Quest {
            log,
            id,
            name: f[2].to_string(),
            begin: (
                small(num(f[3])?, 65535)? as u16,
                name(f[4])?,
                small(num(f[5])?, 65535)? as u16,
            ),
            end: (
                small(num(f[6])?, 65535)? as u16,
                name(f[7])?,
                small(num(f[8])?, 65535)? as u16,
            ),
            fame,
            level: small(num(f[10])?, 99)? as u8,
            trade,
            repeatable: match f[12] {
                "0" => false,
                "1" => true,
                _ => return Err(at("repeatable")),
            },
            gil: small(num(f[13])?, crate::currency::MAX_GIL)?,
            fame_gain,
            exp: num(f[16])?,
            title: opt(f[17])?
                .map(|t| small(t, 65535).map(|t| t as u16))
                .transpose()?,
            item: opt(f[18])?
                .map(|t| small(t, 65535).map(|t| t as u16))
                .transpose()?,
            key_item,
            after: pairs(f[20], ':')?
                .into_iter()
                .map(|(l, q)| {
                    Ok((
                        small(l, LOGS as u32 - 1)? as u8,
                        small(q, QUESTS as u32 - 1)? as u16,
                    ))
                })
                .collect::<Result<Vec<_>, String>>()?,
        };
        if out
            .last()
            .is_some_and(|p| (p.log, p.id) >= (quest.log, quest.id))
        {
            return Err(at("rows in log and id order"));
        }
        out.push(quest);
    }
    for q in &out {
        if q.after
            .iter()
            .any(|a| !out.iter().any(|p| (p.log, p.id) == *a))
        {
            return Err(format!("quests.tsv: {} needs a quest not carried", q.name));
        }
        // A rewarded item must be one the engine can hand over.
        if q.item.is_some_and(|i| crate::crafting::item(i).is_none()) {
            return Err(format!("quests.tsv: {} rewards an unknown item", q.name));
        }
    }
    Ok(out)
}

/// The carried quests, in log and id order.
pub fn table() -> &'static [Quest] {
    static TABLE: OnceLock<Vec<Quest>> = OnceLock::new();
    TABLE.get_or_init(|| parse(SOURCE).expect("content/lsb/quests.tsv"))
}

pub fn quest(log: u8, id: u16) -> Option<&'static Quest> {
    let t = table();
    t.binary_search_by_key(&(log, id), |q| (q.log, q.id))
        .ok()
        .map(|i| &t[i])
}

/// Whether `item` is kept in the pouch: a carried quest takes it and the
/// engine has no item for it.
pub fn pouch_item(item: u16) -> bool {
    crate::crafting::item(item).is_none()
        && table()
            .iter()
            .any(|q| q.trade.iter().any(|(i, _)| *i == item))
}

/// The names of the pouch items and quest key items (data only).
pub const NAMES: &str = include_str!("../content/lsb/quest-names.tsv");

fn names() -> &'static [(bool, u16, &'static str)] {
    static TABLE: OnceLock<Vec<(bool, u16, &'static str)>> = OnceLock::new();
    TABLE.get_or_init(|| {
        NAMES
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .map(|l| {
                let f: Vec<&str> = l.split('\t').collect();
                assert!(
                    f.len() == 3 && matches!(f[0], "item" | "key"),
                    "quest-names.tsv"
                );
                (f[0] == "key", f[1].parse().expect("quest-names.tsv"), f[2])
            })
            .collect()
    })
}

/// The name of a traded or rewarded item.
pub fn item_name(item: u16) -> String {
    names()
        .iter()
        .find(|(key, id, _)| !key && *id == item)
        .map_or_else(|| crate::crafting::item_name(item), |n| n.2.to_string())
}

/// The name of a quest key item.
pub fn key_item_name(key: u16) -> String {
    names()
        .iter()
        .find(|(k, id, _)| *k && *id == key)
        .map_or_else(|| format!("key item {key}"), |n| n.2.to_string())
}

/// The fame areas with a name in the journal.
pub const FAME_AREAS: [(u8, &str); 6] = [
    (0, "San d'Oria"),
    (1, "Bastok"),
    (2, "Windurst"),
    (3, "Jeuno"),
    (4, "Selbina and Rabao"),
    (5, "Norg"),
];

/// The journal's pages: fame and key items, then each begun quest. `held`
/// counts a craft item in the bag or satchel.
pub fn pages(ledger: &Ledger, held: impl Fn(u16) -> u16) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let begun: Vec<&Quest> = table()
        .iter()
        .filter(|q| ledger.status(q.log, q.id) != Status::Available)
        .collect();
    if ledger.is_default() {
        return out;
    }
    let mut body = FAME_AREAS
        .iter()
        .map(|(a, name)| format!("{name}: level {}", ledger.fame_level(*a)))
        .collect::<Vec<_>>()
        .join("\n");
    let keys: Vec<String> = ledger.keys().map(key_item_name).collect();
    if !keys.is_empty() {
        body.push_str(&format!("\n\nKey items: {}", keys.join(", ")));
    }
    out.push(("Fame".to_string(), body));
    for q in begun {
        let done = ledger.status(q.log, q.id) == Status::Completed;
        let mut body = if done && !q.repeatable {
            "Completed".to_string()
        } else {
            let wants = q
                .trade
                .iter()
                .map(|(i, c)| {
                    let have = if pouch_item(*i) {
                        ledger.pouch(*i)
                    } else {
                        held(*i)
                    };
                    format!("{} {} / {c}", item_name(*i), have.min(*c))
                })
                .collect::<Vec<_>>()
                .join(", ");
            format!(
                "{}\n\nBring {} in {}: {wants}. E talks and hands them over.",
                if done {
                    "Completed; can be repeated"
                } else {
                    "Active"
                },
                q.end.1,
                crate::warp_network::area_name(q.end.0).unwrap_or("its area"),
            )
        };
        if !done || q.repeatable {
            let mut rewards = Vec::new();
            if q.gil > 0 {
                rewards.push(format!("{} gil", q.gil));
            }
            if let Some(i) = q.item.filter(|_| !done) {
                rewards.push(item_name(i));
            }
            if let Some(k) = q.key_item.filter(|_| !done) {
                rewards.push(key_item_name(k));
            }
            if !rewards.is_empty() {
                body.push_str(&format!(" Reward: {}.", rewards.join(", ")));
            }
        }
        out.push((q.name.clone(), body));
    }
    out
}

/// The character's quest ledger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ledger {
    status: [u8; STATUS_BYTES],
    fame: [u16; POOLS],
    keys: [u8; KEY_BYTES],
    pouch: [(u16, u16); POUCH],
}

impl Default for Ledger {
    fn default() -> Self {
        Self {
            status: [0; STATUS_BYTES],
            fame: [0; POOLS],
            keys: [0; KEY_BYTES],
            pouch: [(0, 0); POUCH],
        }
    }
}

/// The pools an area's fame reads (each with its divisor) and the pools a
/// gain there goes to.
fn pools(area: u8) -> (&'static [usize], u16, &'static [usize]) {
    match area {
        0..=2 => {
            const P: [[usize; 1]; 3] = [[0], [1], [2]];
            (&P[area as usize], 1, &P[area as usize])
        }
        3 => (&[0, 1, 2], 3, &[4]),
        4 => (&[0, 1], 2, &[0, 1]),
        5 => (&[3], 1, &[3]),
        6..=14 => {
            const P: [[usize; 1]; 9] = [[5], [6], [7], [8], [9], [10], [11], [12], [13]];
            (&P[area as usize - 6], 1, &P[area as usize - 6])
        }
        _ => (&[14], 1, &[14]),
    }
}

impl Ledger {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
    pub fn status(&self, log: u8, id: u16) -> Status {
        let (log, id) = (usize::from(log), usize::from(id));
        if log >= LOGS || id >= QUESTS {
            return Status::Available;
        }
        let bit = (log * QUESTS + id) * 2;
        match self.status[bit / 8] >> (bit % 8) & 3 {
            1 => Status::Accepted,
            2 => Status::Completed,
            _ => Status::Available,
        }
    }
    fn set_status(&mut self, log: u8, id: u16, status: Status) {
        let bit = (usize::from(log) * QUESTS + usize::from(id)) * 2;
        let byte = &mut self.status[bit / 8];
        *byte = *byte & !(3 << (bit % 8)) | (status as u8) << (bit % 8);
    }
    /// The fame points of LandSandBoat fame area `area`.
    pub fn fame_points(&self, area: u8) -> u16 {
        if usize::from(area) >= AREAS {
            return 0;
        }
        let (read, divisor, _) = pools(area);
        let sum: u32 = read.iter().map(|p| u32::from(self.fame[*p])).sum();
        let own = if area == 3 {
            u32::from(self.fame[4])
        } else {
            0
        };
        (own + sum / u32::from(divisor)).min(u32::from(u16::MAX)) as u16
    }
    /// The fame level (1-9) of `area`.
    pub fn fame_level(&self, area: u8) -> u8 {
        let points = self.fame_points(area);
        1 + FAME_LEVELS.iter().filter(|t| points >= **t).count() as u8
    }
    pub fn add_fame(&mut self, area: u8, points: u16) {
        if usize::from(area) >= AREAS {
            return;
        }
        for p in pools(area).2 {
            self.fame[*p] = self.fame[*p].saturating_add(points).min(MAX_FAME);
        }
    }
    pub fn has_key(&self, key: u16) -> bool {
        key <= MAX_KEY_ITEM && self.keys[usize::from(key / 8)] >> (key % 8) & 1 == 1
    }
    fn grant_key(&mut self, key: u16) {
        if key <= MAX_KEY_ITEM {
            self.keys[usize::from(key / 8)] |= 1 << (key % 8);
        }
    }
    /// The key items held (LandSandBoat numbers).
    pub fn keys(&self) -> impl Iterator<Item = u16> + '_ {
        (0..=MAX_KEY_ITEM).filter(|k| self.has_key(*k))
    }
    /// How many of pouch item `item` are held.
    pub fn pouch(&self, item: u16) -> u16 {
        self.pouch
            .iter()
            .find(|(i, c)| *i == item && *c > 0)
            .map_or(0, |(_, c)| *c)
    }
    /// The pouch's items (item, count).
    pub fn pouch_items(&self) -> impl Iterator<Item = (u16, u16)> + '_ {
        self.pouch.iter().copied().filter(|(_, c)| *c > 0)
    }
    /// Whether an open quest (accepted, or repeatable and done) still
    /// wants pouch item `item`.
    pub fn wants(&self, item: u16) -> bool {
        pouch_item(item)
            && table().iter().any(|q| {
                self.open(q)
                    && q.trade
                        .iter()
                        .any(|(i, c)| *i == item && self.pouch(item) < *c)
            })
    }
    /// Put one `item` in the pouch; `false` when it is full.
    pub fn collect(&mut self, item: u16) -> bool {
        if item == 0 {
            return false;
        }
        let slot = match self.pouch.iter().position(|(i, c)| *i == item && *c > 0) {
            Some(i) => Some(i),
            None => self.pouch.iter().position(|(_, c)| *c == 0),
        };
        match slot {
            Some(i) if self.pouch[i].1 < POUCH_STACK || self.pouch[i].0 != item => {
                let count = if self.pouch[i].0 == item {
                    self.pouch[i].1
                } else {
                    0
                };
                self.pouch[i] = (item, count + 1);
                true
            }
            _ => false,
        }
    }
    fn spend(&mut self, item: u16, count: u16) {
        if let Some(slot) = self
            .pouch
            .iter_mut()
            .find(|(i, c)| *i == item && *c >= count)
        {
            slot.1 -= count;
            if slot.1 == 0 {
                *slot = (0, 0);
            }
        }
    }
    /// Why `quest` cannot begin for a character of main job level `level`.
    pub fn begin_blocker(&self, quest: &Quest, level: u8) -> Option<&'static str> {
        if self.status(quest.log, quest.id) != Status::Available {
            return Some("already begun");
        }
        if quest
            .fame
            .is_some_and(|(area, needed)| self.fame_level(area) < needed)
        {
            return Some("fame");
        }
        if level < quest.level {
            return Some("level");
        }
        if quest
            .after
            .iter()
            .any(|(l, q)| self.status(*l, *q) != Status::Completed)
        {
            return Some("an earlier quest");
        }
        None
    }
    pub fn accept(&mut self, quest: &Quest) {
        self.set_status(quest.log, quest.id, Status::Accepted);
    }
    /// Whether `quest` can be handed in now (accepted, or repeatable and
    /// done before).
    pub fn open(&self, quest: &Quest) -> bool {
        match self.status(quest.log, quest.id) {
            Status::Accepted => true,
            Status::Completed => quest.repeatable,
            Status::Available => false,
        }
    }
    /// Complete `quest`: its status, fame and key item. Returns whether it
    /// was completed for the first time. The caller takes the items and
    /// gives the gil, title and item.
    pub fn complete(&mut self, quest: &Quest) -> bool {
        let first = self.status(quest.log, quest.id) != Status::Completed;
        self.set_status(quest.log, quest.id, Status::Completed);
        if let Some((area, points)) = quest.fame_gain {
            self.add_fame(area, points);
        }
        if let Some(key) = quest.key_item.filter(|_| first) {
            self.grant_key(key);
        }
        for (item, count) in &quest.trade {
            if pouch_item(*item) {
                self.spend(*item, *count);
            }
        }
        first
    }
    pub fn validate(&self) -> Result<(), String> {
        let bad_status = (0..LOGS * QUESTS).any(|i| self.status[i / 4] >> (i % 4 * 2) & 3 == 3);
        let bad_pouch = self.pouch.iter().enumerate().any(|(n, (i, c))| {
            (*c == 0) != (*i == 0)
                || *c > POUCH_STACK
                || (*c > 0 && self.pouch[..n].iter().any(|(p, _)| p == i))
        });
        if bad_status || bad_pouch || self.fame.iter().any(|f| *f > MAX_FAME) {
            Err("Invalid quest ledger".into())
        } else {
            Ok(())
        }
    }
    pub fn encode(&self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        b[0] = VERSION;
        let mut at = 2;
        b[at..at + STATUS_BYTES].copy_from_slice(&self.status);
        at += STATUS_BYTES;
        for f in self.fame {
            b[at..at + 2].copy_from_slice(&f.to_le_bytes());
            at += 2;
        }
        b[at..at + KEY_BYTES].copy_from_slice(&self.keys);
        at += KEY_BYTES;
        for (i, c) in self.pouch {
            b[at..at + 2].copy_from_slice(&i.to_le_bytes());
            b[at + 2..at + 4].copy_from_slice(&c.to_le_bytes());
            at += 4;
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE || b[0] != VERSION || b[1] != 0 {
            return Err("Unknown quest ledger record".into());
        }
        let mut out = Self::default();
        let mut at = 2;
        out.status.copy_from_slice(&b[at..at + STATUS_BYTES]);
        at += STATUS_BYTES;
        for f in &mut out.fame {
            *f = u16::from_le_bytes([b[at], b[at + 1]]);
            at += 2;
        }
        out.keys.copy_from_slice(&b[at..at + KEY_BYTES]);
        at += KEY_BYTES;
        for slot in &mut out.pouch {
            *slot = (
                u16::from_le_bytes([b[at], b[at + 1]]),
                u16::from_le_bytes([b[at + 2], b[at + 3]]),
            );
            at += 4;
        }
        out.validate()?;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_parses_and_names_residents_of_the_npc_list() {
        let t = table();
        assert_eq!(t.len(), 12);
        for q in t {
            for (zone, npc, _) in [&q.begin, &q.end] {
                assert!(
                    crate::lsb_npcs::rows()
                        .iter()
                        .any(|r| r.zone == *zone && r.name == *npc),
                    "{} {npc}",
                    q.name
                );
            }
            assert_eq!(by_code(q.code()), Some(q));
            for (item, _) in &q.trade {
                assert!(crate::crafting::item(*item).is_some() || pouch_item(*item));
            }
        }
        // Minesweeper (Bastok 39): three pinches of soot, repeatable.
        let q = quest(1, 39).unwrap();
        assert_eq!((q.name.as_str(), q.repeatable), ("Minesweeper", true));
        assert_eq!(q.trade, vec![(560, 3)]);
        assert!(pouch_item(560) && !pouch_item(880));
        assert!(by_code(7).is_none());
        // A row out of order, or with a missing column, is refused.
        let rows: Vec<&str> = SOURCE.lines().filter(|l| !l.starts_with('#')).collect();
        assert!(parse(&format!("{}\n{}\n", rows[1], rows[0])).is_err());
        assert!(parse(rows[0].rsplit_once('\t').unwrap().0).is_err());
    }

    #[test]
    fn fame_pools_follow_the_areas() {
        let mut l = Ledger::default();
        assert_eq!((l.fame_points(1), l.fame_level(1)), (0, 1));
        l.add_fame(1, 120);
        assert_eq!((l.fame_points(1), l.fame_level(1)), (120, 2));
        // Selbina and Rabao read half of San d'Oria's and Bastok's; Jeuno a
        // third of the three nations' plus its own.
        assert_eq!(l.fame_points(4), 60);
        assert_eq!(l.fame_points(3), 40);
        l.add_fame(3, 10);
        assert_eq!(l.fame_points(3), 50);
        l.add_fame(4, 30);
        assert_eq!((l.fame_points(0), l.fame_points(1)), (30, 150));
        l.add_fame(5, 613);
        assert_eq!(l.fame_level(5), 9);
        assert_eq!(l.fame_points(16), 0);
        for _ in 0..100 {
            l.add_fame(2, 1000);
        }
        assert_eq!(l.fame_points(2), MAX_FAME);
        l.validate().unwrap();
    }

    #[test]
    fn a_quest_begins_fills_its_pouch_and_completes() {
        let q = quest(1, 39).unwrap();
        let mut l = Ledger::default();
        assert_eq!(l.begin_blocker(q, 1), None);
        assert!(!l.wants(560), "not accepted yet");
        l.accept(q);
        assert_eq!(l.begin_blocker(q, 1), Some("already begun"));
        assert!(l.open(q) && l.wants(560));
        for _ in 0..3 {
            assert!(l.collect(560));
        }
        assert!(!l.wants(560));
        assert_eq!(l.pouch(560), 3);
        assert!(l.complete(q), "the first time");
        assert_eq!(l.status(1, 39), Status::Completed);
        assert_eq!((l.pouch(560), l.fame_points(1)), (0, 8));
        assert!(l.open(q), "repeatable");
        assert!(!l.complete(q));
        assert_eq!(l.fame_points(1), 16);
        // Rivals needs Bastok fame 3.
        let rivals = quest(1, 20).unwrap();
        assert_eq!(l.begin_blocker(rivals, 75), Some("fame"));
        l.add_fame(1, 225);
        assert_eq!(l.begin_blocker(rivals, 75), None);
        // The Bare Bones hands out its key item once.
        let bones = quest(1, 38).unwrap();
        l.accept(bones);
        assert!(l.complete(bones) && l.has_key(392) && !l.open(bones));
        assert_eq!(l.keys().collect::<Vec<_>>(), vec![392]);
    }

    #[test]
    fn the_journal_lists_fame_and_begun_quests() {
        let mut l = Ledger::default();
        assert!(pages(&l, |_| 0).is_empty());
        let q = quest(1, 39).unwrap();
        l.accept(q);
        l.collect(560);
        let p = pages(&l, |_| 0);
        assert_eq!(p.len(), 2);
        assert_eq!(p[0].0, "Fame");
        assert!(p[0].1.contains("Bastok: level 1"));
        assert_eq!(p[1].0, "Minesweeper");
        assert!(p[1].1.contains("Zeruhn Soot 1 / 3"), "{}", p[1].1);
        assert!(
            p[1].1.contains("Bring Gerbaum in Bastok Mines"),
            "{}",
            p[1].1
        );
        assert!(p[1].1.contains("Reward: 150 gil."));
        let bones = quest(1, 38).unwrap();
        l.accept(bones);
        l.complete(bones);
        let p = pages(&l, |_| 0);
        assert!(p[0].1.contains("Key items: Map of the Dangruf Wadi"));
        assert!(p
            .iter()
            .any(|(t, b)| t == "The Bare Bones" && b == "Completed"));
    }

    #[test]
    fn the_record_round_trips_and_refuses_damage() {
        let mut l = Ledger::default();
        assert!(l.is_default());
        l.accept(quest(1, 39).unwrap());
        l.collect(560);
        l.add_fame(0, 77);
        l.grant_key(4095);
        let bytes = l.encode();
        assert_eq!(Ledger::decode(&bytes).unwrap(), l);
        let mut bad = bytes;
        bad[0] = 9;
        assert!(Ledger::decode(&bad).is_err());
        let mut bad = bytes;
        bad[2] = 0xff;
        assert!(Ledger::decode(&bad).is_err(), "status 3");
        assert!(Ledger::decode(&bytes[1..]).is_err());
        // The pouch holds sixteen kinds.
        let mut full = Ledger::default();
        for i in 1..=16 {
            assert!(full.collect(i));
        }
        assert!(!full.collect(17) && full.collect(3));
        full.validate().unwrap();
    }
}
