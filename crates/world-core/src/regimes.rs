//! Fields and Grounds of Valor: the training regimes of the Field Manuals
//! and Grounds Tomes.
//!
//! **Data.** `content/lsb/regimes.tsv` (LandSandBoat, GPL-3.0-or-later, a
//! data copy with its source commit in the header): for each zone the
//! engine builds that has regimes, its books (the owned entity rows and
//! LandSandBoat's places), its pages (level range and reward) and each
//! page's slots: how many to defeat and which of the zone's monsters count.
//!
//! **Behaviour** (LandSandBoat's regime script read as a behaviour
//! reference; no code copied):
//! - Choosing a page sets it as the character's one training regime; a
//!   new page replaces the old one and its counts start again.
//! - A defeat counts toward the regime when the monster is one of a slot's
//!   names in the regime's zone, the slot is not yet full and the defeat gave
//!   experience (LandSandBoat's kill-credit rule: a monster too weak to give
//!   experience gives no credit). A full slot counts no more.
//! - When every slot is full the regime is complete and ends: it pays its
//!   reward in gil, and as much experience when the main job's level is no
//!   lower than [`EXP_THRESHOLD`] below the page's lowest level.
//!
//! **ENGINE-AUTHORED.**
//! - The book's pages are a menu of the warp-site kind (as the coalition
//!   desks' assignments), not the owned book event.
//! - The active regime is kept for the area only: it is not saved, and
//!   leaving the area ends it.
//! - The gil is paid at every completion (LandSandBoat's `REGIME_WAIT = 0`;
//!   retail pays it once a Vana'diel day).
//!
//! Tabs, the support they buy, repeating and the Grounds' prowesses are
//! `crate::side_systems::valor`.
//!
//! **Left out** (the table's header lists it too): the daily gil limit,
//! elite training, and the regime zones the engine does not build.
use std::sync::OnceLock;

/// The LandSandBoat-derived table (data only).
pub const SOURCE: &str = include_str!("../content/lsb/regimes.tsv");

/// LandSandBoat's `REGIME_REWARD_THRESHOLD`: no experience when the main
/// job is more than this many levels below the page's lowest level.
pub const EXP_THRESHOLD: u8 = 15;
/// The most pages a book holds (a Grounds Tome's ten).
pub const MAX_PAGES: u8 = 10;
/// The most slots a page has.
pub const MAX_SLOTS: usize = 4;
/// The menu code that ends the active regime (pages are 1 to
/// [`MAX_PAGES`]).
pub const CANCEL: u8 = 0;
/// ENGINE-AUTHORED: a book's page before a row is chosen.
pub const BOOK_PAGE: &str =
    "A book of training regimes for this area. Choose a page to take up its regime.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Fields,
    Grounds,
}

impl Kind {
    fn parse(s: &str) -> Option<Self> {
        match s {
            "fields" => Some(Self::Fields),
            "grounds" => Some(Self::Grounds),
            _ => None,
        }
    }
    /// The owned entity name of the book.
    pub fn book(self) -> &'static str {
        match self {
            Self::Fields => "Field Manual",
            Self::Grounds => "Grounds Tome",
        }
    }
}

/// One Field Manual or Grounds Tome.
#[derive(Clone, Debug, PartialEq)]
pub struct Book {
    pub zone: u16,
    pub kind: Kind,
    /// The owned entity row.
    pub id: u32,
    /// LandSandBoat's place (server frame: y is down) and facing.
    pub at: [f32; 3],
    pub rot: u8,
}

/// One slot of a page: how many to defeat and the monsters that count.
#[derive(Clone, Debug, PartialEq)]
pub struct Slot {
    pub count: u8,
    pub names: Vec<String>,
}

/// One page of a book.
#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    pub zone: u16,
    pub kind: Kind,
    /// Its number in the book (1 to [`MAX_PAGES`]).
    pub number: u8,
    /// LandSandBoat's regime id.
    pub regime: u16,
    pub low: u8,
    pub high: u8,
    /// Gil, and as much experience.
    pub reward: u32,
    pub slots: Vec<Slot>,
}

pub struct Table {
    pub books: Vec<Book>,
    pub pages: Vec<Page>,
}

pub fn parse(source: &str) -> Result<Table, String> {
    let mut books: Vec<Book> = Vec::new();
    let mut pages: Vec<Page> = Vec::new();
    for (n, line) in source.lines().enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let bad = |what: &str| format!("regimes.tsv line {}: {what}", n + 1);
        let f: Vec<&str> = line.split('\t').collect();
        match (f[0], f.len()) {
            ("book", 8) => {
                let zone: u16 = f[1].parse().map_err(|_| bad("zone"))?;
                let kind = Kind::parse(f[2]).ok_or_else(|| bad("kind"))?;
                let id = u32::from_str_radix(f[3], 16).map_err(|_| bad("id"))?;
                if (id >> 12) & 0xfff != u32::from(zone) || id >> 24 != 1 {
                    return Err(bad("id not of the zone"));
                }
                let mut at = [0f32; 3];
                for (v, s) in at.iter_mut().zip(&f[4..7]) {
                    *v = s
                        .parse()
                        .ok()
                        .filter(|v: &f32| v.is_finite())
                        .ok_or_else(|| bad("place"))?;
                }
                let rot: u8 = f[7].parse().map_err(|_| bad("rot"))?;
                if books.iter().any(|b| b.id == id) {
                    return Err(bad("a second row of this book"));
                }
                if books.iter().any(|b| b.zone == zone && b.kind != kind) {
                    return Err(bad("a zone with books of both kinds"));
                }
                if pages.iter().any(|p| p.zone == zone) {
                    return Err(bad("a book after its zone's pages"));
                }
                books.push(Book {
                    zone,
                    kind,
                    id,
                    at,
                    rot,
                });
            }
            ("page", 7) => {
                let zone: u16 = f[1].parse().map_err(|_| bad("zone"))?;
                let kind = books
                    .iter()
                    .find(|b| b.zone == zone)
                    .map(|b| b.kind)
                    .ok_or_else(|| bad("a page before its zone's books"))?;
                let number: u8 = f[2].parse().map_err(|_| bad("page"))?;
                let regime: u16 = f[3].parse().map_err(|_| bad("regime"))?;
                let low: u8 = f[4].parse().map_err(|_| bad("low"))?;
                let high: u8 = f[5].parse().map_err(|_| bad("high"))?;
                let reward: u32 = f[6].parse().map_err(|_| bad("reward"))?;
                if !(1..=MAX_PAGES).contains(&number)
                    || pages.iter().any(|p| p.zone == zone && p.number >= number)
                {
                    return Err(bad("page number"));
                }
                if regime == 0 || pages.iter().any(|p| p.regime == regime) {
                    return Err(bad("regime id"));
                }
                if low == 0 || low > high || high > 99 {
                    return Err(bad("level range"));
                }
                if !(1..=100_000).contains(&reward) {
                    return Err(bad("reward"));
                }
                pages.push(Page {
                    zone,
                    kind,
                    number,
                    regime,
                    low,
                    high,
                    reward,
                    slots: Vec::new(),
                });
            }
            ("target", 4) => {
                let regime: u16 = f[1].parse().map_err(|_| bad("regime"))?;
                let page = pages
                    .last_mut()
                    .filter(|p| p.regime == regime)
                    .ok_or_else(|| bad("a target outside its page"))?;
                let count: u8 = f[2].parse().map_err(|_| bad("count"))?;
                if count == 0 || count > 20 {
                    return Err(bad("count"));
                }
                let names: Vec<String> = f[3].split('|').map(str::to_owned).collect();
                if names.iter().any(|n| n.is_empty() || n.trim() != n)
                    || names
                        .iter()
                        .enumerate()
                        .any(|(i, n)| names[..i].contains(n))
                {
                    return Err(bad("names"));
                }
                if page.slots.len() == MAX_SLOTS {
                    return Err(bad("a fifth slot"));
                }
                page.slots.push(Slot { count, names });
            }
            _ => return Err(bad("row")),
        }
    }
    for p in &pages {
        if p.slots.is_empty() {
            return Err(format!("regimes.tsv: regime {} has no targets", p.regime));
        }
    }
    for b in &books {
        if !pages.iter().any(|p| p.zone == b.zone) {
            return Err(format!(
                "regimes.tsv: zone {} has a book and no pages",
                b.zone
            ));
        }
    }
    Ok(Table { books, pages })
}

/// The whole table.
pub fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| parse(SOURCE).expect("content/lsb/regimes.tsv"))
}

/// Every book, in table order.
pub fn books() -> &'static [Book] {
    &table().books
}

/// The book of `zone` at entity `id`.
pub fn book(zone: u16, id: u32) -> Option<&'static Book> {
    books().iter().find(|b| b.zone == zone && b.id == id)
}

/// The pages of `zone`'s books, in order.
pub fn pages(zone: u16) -> impl Iterator<Item = &'static Page> {
    table().pages.iter().filter(move |p| p.zone == zone)
}

/// Page `number` of `zone`'s books.
pub fn page(zone: u16, number: u8) -> Option<&'static Page> {
    pages(zone).find(|p| p.number == number)
}

/// The page of regime `regime`.
pub fn regime(regime: u16) -> Option<&'static Page> {
    table().pages.iter().find(|p| p.regime == regime)
}

impl Slot {
    /// "6 Carrion Worm or Tunnel Worm", "4 Orcish Fodder or 2 others".
    pub fn label(&self) -> String {
        let first = &self.names[0];
        match self.names.len() {
            1 => format!("{} {first}", self.count),
            2 => format!("{} {first} or {}", self.count, self.names[1]),
            n => format!("{} {first} or {} others", self.count, n - 1),
        }
    }
}

impl Page {
    /// The menu row: the targets, level range and reward.
    pub fn label(&self) -> String {
        format!(
            "Page {}: {} | Lv. {}-{} | {} gil",
            self.number,
            self.slots
                .iter()
                .map(Slot::label)
                .collect::<Vec<_>>()
                .join(", "),
            self.low,
            self.high,
            self.reward
        )
    }
    /// The experience the page pays a main job of `level` (none more than
    /// [`EXP_THRESHOLD`] levels below its lowest level).
    pub fn exp(&self, level: u8) -> u32 {
        if level >= self.low.saturating_sub(EXP_THRESHOLD).max(1) {
            self.reward
        } else {
            0
        }
    }
}

/// The character's training regime under way (transient, never saved).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Active {
    pub regime: u16,
    pub killed: [u8; MAX_SLOTS],
}

/// What a defeat did to the active regime.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Counted {
    /// A slot counted it: its new count and what it needs.
    Slot { killed: u8, needed: u8 },
    /// It filled the last slot: the regime is complete.
    Complete { killed: u8, needed: u8 },
}

impl Active {
    pub fn new(page: &Page) -> Self {
        Self {
            regime: page.regime,
            killed: [0; MAX_SLOTS],
        }
    }
    pub fn page(&self) -> Option<&'static Page> {
        regime(self.regime)
    }
    /// A monster named `name` fell in `zone` (with experience when
    /// `gives_exp`): count it toward the first slot that names it and is
    /// not full.
    pub fn count(&mut self, zone: u16, name: &str, gives_exp: bool) -> Option<Counted> {
        let page = self.page()?;
        if !gives_exp || page.zone != zone {
            return None;
        }
        let (i, slot) = page
            .slots
            .iter()
            .enumerate()
            .find(|(i, s)| self.killed[*i] < s.count && s.names.iter().any(|n| n == name))?;
        self.killed[i] += 1;
        let (killed, needed) = (self.killed[i], slot.count);
        let done = page
            .slots
            .iter()
            .enumerate()
            .all(|(i, s)| self.killed[i] >= s.count);
        Some(if done {
            Counted::Complete { killed, needed }
        } else {
            Counted::Slot { killed, needed }
        })
    }
    /// The progress line: each slot's count.
    pub fn progress(&self) -> String {
        let Some(page) = self.page() else {
            return String::new();
        };
        format!(
            "Page {} under way: {}.",
            page.number,
            page.slots
                .iter()
                .enumerate()
                .map(|(i, s)| format!("{} {}/{}", s.names[0], self.killed[i], s.count))
                .collect::<Vec<_>>()
                .join(", ")
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_parses_and_holds_the_built_zones_only() {
        let t = table();
        assert_eq!(t.pages.len(), 212);
        assert_eq!(t.books.len(), 118);
        let zones: std::collections::BTreeSet<u16> = t.books.iter().map(|b| b.zone).collect();
        assert_eq!(zones.len(), 42);
        let fields: std::collections::BTreeSet<u16> = t
            .books
            .iter()
            .filter(|b| b.kind == Kind::Fields)
            .map(|b| b.zone)
            .collect();
        assert_eq!(fields.len(), 26);
        for b in &t.books {
            assert!(crate::warp_network::carried(b.zone), "{}", b.zone);
        }
        for p in &t.pages {
            // Every name a slot counts is a field monster of the zone.
            for s in &p.slots {
                for name in &s.names {
                    assert!(
                        crate::field_spawns::zone_spawns(p.zone).any(|f| &f.name == name),
                        "{} {name}",
                        p.zone
                    );
                }
            }
        }
        // West Ronfaure's first page, from LandSandBoat.
        let p = page(100, 1).unwrap();
        assert_eq!((p.regime, p.low, p.high, p.reward), (1, 1, 6, 270));
        assert_eq!(p.slots[0].count, 6);
        assert_eq!(p.slots[0].names, ["Carrion Worm", "Tunnel Worm"]);
        assert_eq!(regime(1).unwrap().zone, 100);
        assert_eq!(
            p.label(),
            "Page 1: 6 Carrion Worm or Tunnel Worm | Lv. 1-6 | 270 gil"
        );
        assert!(page(100, 6).is_none());
    }

    #[test]
    fn the_parser_refuses_what_it_does_not_understand() {
        let book = "book\t100\tfields\t010642dd\t1\t2\t3\t4\n";
        let ok = format!("{book}page\t100\t1\t1\t1\t6\t270\ntarget\t1\t6\tCarrion Worm\n");
        assert!(parse(&ok).is_ok());
        for bad in [
            // The id is not of the zone.
            ok.replace("010642dd", "010652dd"),
            // A page without targets.
            format!("{book}page\t100\t1\t1\t1\t6\t270\n"),
            // A target outside its page.
            ok.replace("target\t1\t", "target\t2\t"),
            // A count of none, a level range upside down, a page 11.
            ok.replace("\t6\tCarrion", "\t0\tCarrion"),
            ok.replace("\t1\t6\t270", "\t7\t6\t270"),
            ok.replace("page\t100\t1\t", "page\t100\t11\t"),
            // A book of the other kind in the same zone.
            format!("book\t100\tgrounds\t010642de\t1\t2\t3\t4\n{ok}"),
            // A name twice in a slot, an unknown row.
            ok.replace("Carrion Worm", "Carrion Worm|Carrion Worm"),
            format!("{ok}hunt\t1\n"),
        ] {
            assert!(parse(&bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_regime_counts_its_names_in_its_zone_only_and_completes() {
        let p = page(100, 3).unwrap();
        assert_eq!(p.slots.len(), 2);
        let mut a = Active::new(p);
        // Another zone, a monster without experience, another monster.
        assert_eq!(a.count(101, "Scarab Beetle", true), None);
        assert_eq!(a.count(100, "Scarab Beetle", false), None);
        assert_eq!(a.count(100, "Forest Hare", true), None);
        for k in 1..p.slots[0].count {
            assert_eq!(
                a.count(100, "Scarab Beetle", true),
                Some(Counted::Slot {
                    killed: k,
                    needed: 5
                })
            );
        }
        assert_eq!(
            a.count(100, "Scarab Beetle", true),
            Some(Counted::Slot {
                killed: 5,
                needed: 5
            })
        );
        // A full slot counts no more.
        assert_eq!(a.count(100, "Scarab Beetle", true), None);
        assert_eq!(
            a.count(100, "Forest Funguar", true),
            Some(Counted::Complete {
                killed: 1,
                needed: 1
            })
        );
        assert!(a.progress().contains("Scarab Beetle 5/5"));
    }

    #[test]
    fn experience_needs_a_level_near_the_page() {
        let p = page(102, 1).unwrap();
        assert_eq!(p.low, 8);
        assert_eq!(p.exp(1), p.reward);
        let deep = table().pages.iter().find(|p| p.low >= 60).unwrap();
        assert_eq!(deep.exp(deep.low - EXP_THRESHOLD), deep.reward);
        assert_eq!(deep.exp(deep.low - EXP_THRESHOLD - 1), 0);
    }
}
