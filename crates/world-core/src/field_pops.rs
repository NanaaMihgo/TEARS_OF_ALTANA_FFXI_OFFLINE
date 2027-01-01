//! The field areas' ??? that call notorious monsters (Behemoth, Fafnir,
//! Adamantoise, Mycophile, the Zeni monsters of Aht Urhgan and others) and
//! the session's calls, the Voidwalkers' (`crate::voidwalker`) included.
//!
//! Behaviour reference: LandSandBoat's `scripts/zones/*/npcs/*.lua` and
//! `npcUtil.popFromQM`, GPL-3.0-or-later, read as a reference; no code is
//! copied. The data is `content/lsb/field-pops.tsv`; the monsters' spawn
//! rows are `content/lsb/quest-spawns.tsv` (caller `qm`).
//!
//! ENGINE readings, as Abyssea's ??? (`crate::abyssea_nms`): there is no
//! trade window, so examining a ??? while holding what it asks for hands it
//! over; the monster stands beside the ??? until it falls or the area is
//! left; its level is at most 75 and its script's special behaviour is not
//! carried. The lines written are engine text.
use crate::attributes::Race;
use glam::Vec3;
use std::sync::OnceLock;

/// The table (`content/lsb/field-pops.tsv`).
pub const SOURCE: &str = include_str!("../content/lsb/field-pops.tsv");

/// How far from its spot a ??? may find its floor (metres).
pub const FLOOR_REACH: f32 = 2.5;

/// The host's fixed tick rate.
const TICKS_PER_SECOND: u64 = 60;

/// Newton Movalpolos's Moblin Showman, a resident who calls Bugbear Matman:
/// he is no ??? to place.
pub const SHOWMAN: u32 = 0x0100_c0cd;

/// What a ??? takes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Needs {
    /// Every item, one of each entry (a repeated one that many times).
    All(Vec<u16>),
    /// One of these.
    Any(Vec<u16>),
    Nothing,
}

/// When a ??? answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    Always,
    FullMoon,
    NewMoon,
    /// 19:00 to 4:00.
    Night,
    Race(Race),
}

/// One row: a ??? may have several (another item, moon or race).
#[derive(Clone, Debug, PartialEq)]
pub struct Pop {
    pub zone: u16,
    /// Its owned entity id.
    pub id: u32,
    /// Its spot in the engine frame.
    pub at: Vec3,
    pub monster: u32,
    pub needs: Needs,
    /// Percent that `monster` comes.
    pub chance: u8,
    /// Who comes instead (nobody when `None`).
    pub other: Option<u32>,
    pub when: When,
    /// Seconds it answers nothing after its monster is gone.
    pub rest: u32,
}

/// A ??? that hides an item: examined without one in hand, it gives it.
#[derive(Clone, Debug, PartialEq)]
pub struct Find {
    pub zone: u16,
    pub id: u32,
    pub at: Vec3,
    pub item: u16,
    /// Seconds before it can be found again.
    pub rest: u32,
    /// The item it takes for it; 0: none.
    pub takes: u16,
    /// The spot's name.
    pub name: String,
}

fn parse_finds(text: &str) -> Result<Vec<Find>, String> {
    let mut out: Vec<Find> = Vec::new();
    for line in text.lines().filter(|l| l.starts_with("find\t")) {
        let bad = || format!("field pop row: {line}");
        let f: Vec<&str> = line.split('\t').collect();
        let (zone, id, x, y, z, item, rest, takes, name) = match f[..] {
            [_, zone, id, x, y, z, item, rest] => (zone, id, x, y, z, item, rest, "0", "???"),
            [_, zone, id, x, y, z, item, rest, takes, name] if !name.is_empty() => {
                (zone, id, x, y, z, item, rest, takes, name)
            }
            _ => return Err(bad()),
        };
        let num = |s: &str| s.parse::<f32>().ok().filter(|v| v.is_finite());
        let (Some(x), Some(y), Some(z)) = (num(x), num(y), num(z)) else {
            return Err(bad());
        };
        let row = Find {
            zone: zone.parse().map_err(|_| bad())?,
            id: id.parse().map_err(|_| bad())?,
            at: Vec3::new(x, -y, z),
            item: item.parse().map_err(|_| bad())?,
            rest: rest.parse().map_err(|_| bad())?,
            takes: takes.parse().map_err(|_| bad())?,
            name: name.to_owned(),
        };
        if row.id >> 12 != 0x01000 | u32::from(row.zone)
            || out.iter().any(|o| o.id == row.id)
            || pops().iter().any(|p| p.id == row.id)
        {
            return Err(bad());
        }
        out.push(row);
    }
    Ok(out)
}

/// The ??? that hide an item.
pub fn finds() -> &'static [Find] {
    static T: OnceLock<Vec<Find>> = OnceLock::new();
    T.get_or_init(|| parse_finds(SOURCE).expect("field-pops.tsv finds"))
}

fn parse(text: &str) -> Result<Vec<Pop>, String> {
    let mut out: Vec<Pop> = Vec::new();
    for line in text
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#') && !l.starts_with("find\t"))
    {
        let bad = || format!("field pop row: {line}");
        let f: Vec<&str> = line.split('\t').collect();
        let ["qm", zone, id, x, y, z, monster, needs, chance, other, when, rest] = f[..] else {
            return Err(bad());
        };
        let id_of = |s: &str| s.parse::<u32>().map_err(|_| bad());
        let num = |s: &str| {
            s.parse::<f32>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or_else(bad)
        };
        let list = |s: &str| -> Result<Vec<u16>, String> {
            s.split(',')
                .map(|n| n.parse::<u16>().ok().filter(|n| *n > 0).ok_or_else(bad))
                .collect()
        };
        let needs = match needs.split_once(':') {
            Some(("item", l)) => Needs::All(list(l)?),
            Some(("any", l)) => Needs::Any(list(l)?),
            None if needs == "none" => Needs::Nothing,
            _ => return Err(bad()),
        };
        let when = match when {
            "-" => When::Always,
            "moon:full" => When::FullMoon,
            "moon:new" => When::NewMoon,
            "night" => When::Night,
            "race:hume" => When::Race(Race::Hume),
            "race:elvaan" => When::Race(Race::Elvaan),
            "race:tarutaru" => When::Race(Race::Tarutaru),
            "race:mithra" => When::Race(Race::Mithra),
            "race:galka" => When::Race(Race::Galka),
            _ => return Err(bad()),
        };
        let p = Pop {
            zone: zone.parse().map_err(|_| bad())?,
            id: id_of(id)?,
            at: Vec3::new(num(x)?, -num(y)?, num(z)?),
            monster: id_of(monster)?,
            needs,
            chance: chance.parse().map_err(|_| bad())?,
            other: if other == "-" {
                None
            } else {
                Some(id_of(other)?)
            },
            when,
            rest: rest.parse().map_err(|_| bad())?,
        };
        let home = 0x01000 | u32::from(p.zone);
        if [Some(p.id), Some(p.monster), p.other]
            .into_iter()
            .flatten()
            .any(|i| i >> 12 != home)
            || !(1..=100).contains(&p.chance)
            || out.iter().any(|o| o.id == p.id && o.at != p.at)
        {
            return Err(bad());
        }
        out.push(p);
    }
    Ok(out)
}

/// Every row, in table order.
pub fn pops() -> &'static [Pop] {
    static T: OnceLock<Vec<Pop>> = OnceLock::new();
    T.get_or_init(|| parse(SOURCE).expect("field-pops.tsv"))
}

/// The rows of ??? `id` of `zone`.
pub fn rows(zone: u16, id: u32) -> impl Iterator<Item = &'static Pop> {
    pops().iter().filter(move |p| p.zone == zone && p.id == id)
}

/// The ??? of `zone` the engine places (each once).
pub fn markers(zone: u16) -> Vec<(u32, Vec3)> {
    let mut out: Vec<(u32, Vec3)> = Vec::new();
    for p in pops().iter().filter(|p| p.zone == zone && p.id != SHOWMAN) {
        if out.iter().all(|(id, _)| *id != p.id) {
            out.push((p.id, p.at));
        }
    }
    let hidden = finds().iter().filter(|f| f.zone == zone);
    out.extend(hidden.map(|f| (f.id, f.at)));
    out
}

/// Whether `id` of `zone` is a placed ??? (an undrawn session object).
pub fn actor(zone: u16, id: u32) -> bool {
    id != SHOWMAN
        && (rows(zone, id).next().is_some() || finds().iter().any(|f| f.zone == zone && f.id == id))
}

/// Every item a ??? takes.
pub fn items() -> impl Iterator<Item = u16> {
    pops()
        .iter()
        .flat_map(|p| match &p.needs {
            Needs::All(l) | Needs::Any(l) => l.as_slice(),
            Needs::Nothing => &[],
        })
        .copied()
}

/// The monster's name (its quest spawn row's).
pub fn name(monster: u32) -> String {
    let field = || crate::field_spawns::spawn(monster).map(|s| s.name.clone());
    crate::quest_spawns::spawn(monster)
        .map(|s| s.name.clone())
        .or_else(field)
        .unwrap_or_else(|| "Something".into())
}

fn label(item: u16) -> String {
    crate::inventory::Item::decode(u32::from(item)).map_or_else(
        |_| crate::crafting::item(item).map_or_else(|| "item".into(), |i| i.name.to_string()),
        |i| i.label().to_string(),
    )
}

/// What the ??? `id` says when examined.
pub fn hint(zone: u16, id: u32) -> String {
    let mut lines = Vec::new();
    if let Some(f) = finds().iter().find(|f| f.id == id) {
        lines.push(if f.takes == 0 {
            "Something may lie hidden here.".to_string()
        } else {
            format!(
                "You could fill a {} here with: {}.",
                label(f.takes),
                label(f.item)
            )
        });
    }
    for p in rows(zone, id) {
        let what = match &p.needs {
            Needs::Nothing => "something may happen here".to_string(),
            Needs::Any(l) => format!(
                "something may happen if only you had one of these: {}",
                l.iter().map(|i| label(*i)).collect::<Vec<_>>().join(", ")
            ),
            Needs::All(l) => {
                let mut names: Vec<String> = Vec::new();
                let mut left = l.as_slice();
                while let Some(first) = left.first() {
                    let n = left.iter().take_while(|i| *i == first).count();
                    names.push(if n > 1 {
                        format!("{} x{n}", label(*first))
                    } else {
                        label(*first)
                    });
                    left = &left[n..];
                }
                format!("something may happen if only you had: {}", names.join(", "))
            }
        };
        let when = match p.when {
            When::Always => "",
            When::FullMoon => " (under a full moon)",
            When::NewMoon => " (under a new moon)",
            When::Night => " (at night)",
            When::Race(Race::Hume) => " (a Hume alone)",
            When::Race(Race::Elvaan) => " (an Elvaan alone)",
            When::Race(Race::Tarutaru) => " (a Tarutaru alone)",
            When::Race(Race::Mithra) => " (a Mithra alone)",
            When::Race(Race::Galka) => " (a Galka alone)",
        };
        let line = format!("Your keen senses tell you that {what}{when}.");
        if !lines.contains(&line) {
            lines.push(line);
        }
    }
    lines.join(" ")
}

/// A line of the battle log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Log {
    Handed(u16),
    /// A hidden item found.
    Found(u16),
    /// No room for it.
    NoRoom(u16),
    Called(u32),
    /// The offering is gone and nobody came.
    Nothing,
    /// The ??? rests, or it is not its hour.
    NotNow,
    /// What the Moblin Showman wants.
    Showman,
    /// Items of a monster's loot the engine does not carry.
    LeftOut(u8),
    /// The Voidwalkers' lines (`crate::voidwalker`).
    Void(crate::voidwalker::Log),
}

impl Log {
    pub fn text(self) -> String {
        match self {
            Self::Handed(item) => format!("You hand over the {}.", label(item)),
            Self::Found(item) => format!("You find: {}.", label(item)),
            Self::NoRoom(item) => format!("You have no room for: {}.", label(item)),
            Self::Called(m) => format!("{} appears!", name(m)),
            Self::Nothing => "Nothing seems to happen.".into(),
            Self::NotNow => "There is nothing out of the ordinary here at the moment.".into(),
            Self::Showman => format!("The Moblin Showman would like: {}.", label(1878)),
            Self::LeftOut(1) => "1 item of the loot the engine does not carry is left out.".into(),
            Self::LeftOut(n) => {
                format!("{n} items of the loot the engine does not carry are left out.")
            }
            Self::Void(l) => l.text(),
        }
    }
}

/// The world as a ??? sees it.
#[derive(Clone, Copy, Debug)]
pub struct Now {
    pub hour: u8,
    /// `fishing::Sky::phase`: 0 new, 4 full.
    pub moon: u8,
    /// The character's race, if the character has one.
    pub race: Option<Race>,
    /// World ticks.
    pub tick: u64,
    /// A uniform draw.
    pub draw: u64,
}

impl When {
    pub fn holds(self, now: &Now) -> bool {
        match self {
            Self::Always => true,
            Self::FullMoon => now.moon == 4,
            Self::NewMoon => now.moon == 0,
            Self::Night => now.hour >= 19 || now.hour < 4,
            Self::Race(r) => now.race.is_none_or(|n| n == r),
        }
    }
}

/// What examining a ??? does.
#[derive(Clone, Debug, PartialEq)]
pub enum Examined {
    /// Its monster stands: no answer.
    Up,
    /// It rests, or it is not its hour.
    NotNow,
    /// What it asks for is not held.
    Asks,
    /// It takes these and calls this monster (nobody: `None`).
    Takes(Vec<u16>, Option<u32>),
}

/// One monster called and not yet defeated.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Call {
    monster: u32,
    /// The ??? that called it (0: a Voidwalker).
    from: u32,
    at: Vec3,
}

/// The session's calls (never saved: an arrival or a restore sends the
/// called monsters away).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Session {
    called: Vec<Call>,
    /// The ??? resting, each until its tick.
    resting: Vec<(u32, u64)>,
    /// Counts arrivals and fallen Voidwalkers: where they lurk
    /// (`voidwalker::spot`).
    pub moves: u32,
}

impl Session {
    pub fn up(&self, monster: u32) -> bool {
        self.called.iter().any(|c| c.monster == monster)
    }
    pub fn called(&self) -> impl Iterator<Item = u32> + '_ {
        self.called.iter().map(|c| c.monster)
    }
    /// An arrival sends every called monster away.
    pub fn arrive(&mut self) {
        self.called.clear();
        self.moves = self.moves.wrapping_add(1);
    }
    pub fn call(&mut self, monster: u32, from: u32, at: Vec3) {
        self.called.push(Call { monster, from, at });
    }
    /// Examining ??? `id` of `zone`; `held` counts an item. The session
    /// records a call.
    pub fn examine(
        &mut self,
        zone: u16,
        id: u32,
        held: impl Fn(u16) -> u16,
        now: &Now,
    ) -> Examined {
        if self.called.iter().any(|c| c.from == id) {
            return Examined::Up;
        }
        if self.resting.iter().any(|(i, t)| *i == id && now.tick < *t) {
            return Examined::NotNow;
        }
        let mut open = rows(zone, id).filter(|p| p.when.holds(now)).peekable();
        if open.peek().is_none() {
            return Examined::NotNow;
        }
        let Some((p, takes)) = open.find_map(|p| Some((p, offered(&p.needs, &held)?))) else {
            return Examined::Asks;
        };
        let comes = if now.draw % 100 < u64::from(p.chance) {
            Some(p.monster)
        } else {
            p.other
        };
        match comes {
            Some(m) => self.call(m, id, p.at),
            // A ??? that takes nothing rests after a miss too.
            None if p.needs == Needs::Nothing => self.rest(id, now.tick),
            None => {}
        }
        Examined::Takes(takes, comes)
    }
    /// Whether ??? `id` rests at `tick`.
    pub fn rests(&self, id: u32, tick: u64) -> bool {
        self.resting.iter().any(|(i, t)| *i == id && tick < *t)
    }
    pub fn rest(&mut self, id: u32, tick: u64) {
        let hidden = finds().iter().find(|f| f.id == id).map(|f| f.rest);
        let seconds = hidden
            .or_else(|| pops().iter().find(|p| p.id == id).map(|p| p.rest))
            .or_else(|| crate::nation_events::lure(id).map(|l| l.rest))
            .unwrap_or(0);
        self.resting.retain(|(i, t)| *i != id && tick < *t);
        self.resting
            .push((id, tick + u64::from(seconds) * TICKS_PER_SECOND));
    }
    /// A call that cannot stand (no owned floor bears the monster).
    pub fn forget(&mut self, monster: u32) {
        self.called.retain(|c| c.monster != monster);
    }
    /// A defeated monster is no longer called and its ??? rests.
    pub fn defeated(&mut self, monster: u32, tick: u64) -> bool {
        let Some(c) = self.called.iter().find(|c| c.monster == monster).copied() else {
            return false;
        };
        self.forget(monster);
        if c.from != 0 {
            self.rest(c.from, tick);
        }
        true
    }
    pub fn spot(&self, monster: u32) -> Option<Vec3> {
        self.called
            .iter()
            .find(|c| c.monster == monster)
            .map(|c| c.at)
    }
}

/// What of `needs` the character hands over, when all of it is held.
fn offered(needs: &Needs, held: impl Fn(u16) -> u16) -> Option<Vec<u16>> {
    match needs {
        Needs::Nothing => Some(Vec::new()),
        Needs::Any(l) => l.iter().find(|i| held(**i) > 0).map(|i| vec![*i]),
        Needs::All(l) => l
            .iter()
            .all(|i| usize::from(held(*i)) >= l.iter().filter(|o| *o == i).count())
            .then(|| l.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quest_spawns::{spawn, Caller};

    fn now() -> Now {
        Now {
            hour: 12,
            moon: 2,
            race: Some(Race::Hume),
            tick: 1000,
            draw: 0,
        }
    }
    fn pop(name_: &str) -> &'static Pop {
        pops()
            .iter()
            .find(|p| name(p.monster) == name_)
            .unwrap_or_else(|| panic!("{name_}"))
    }

    #[test]
    fn every_called_monster_is_a_quest_spawn_of_its_area() {
        assert!(pops().len() >= 80);
        for p in pops() {
            for m in [Some(p.monster), p.other].into_iter().flatten() {
                let s = spawn(m).unwrap_or_else(|| panic!("{m}"));
                assert_eq!((s.caller, s.zone), (Caller::Field, p.zone), "{}", s.name);
            }
        }
        for wanted in [
            "Behemoth",
            "King Behemoth",
            "Fafnir",
            "Nidhogg",
            "Adamantoise",
            "Aspidochelone",
            "Mycophile",
            "Tinnin",
            "Tyger",
            "Sarameya",
            "Pandemonium Warden",
            "Ob",
        ] {
            pop(wanted);
        }
    }

    /// Every item a ??? asks for can be had: from a monster, the sea, a
    /// recipe, a shop or the Auction House's supplies.
    #[test]
    fn every_offering_can_be_had() {
        for i in items() {
            let had = crate::lsb_shops::obtainable(i);
            assert!(had, "{i} {}", label(i));
        }
    }

    #[test]
    fn a_call_takes_the_items_and_the_qm_rests_after_the_fall() {
        let p = pop("Fafnir");
        let mut s = Session::default();
        assert_eq!(s.examine(p.zone, p.id, |_| 0, &now()), Examined::Asks);
        let wine = |i: u16| u16::from(i == 3339);
        assert_eq!(
            s.examine(p.zone, p.id, wine, &now()),
            Examined::Takes(vec![3339], Some(p.monster))
        );
        assert!(s.up(p.monster) && s.spot(p.monster) == Some(p.at));
        // Nidhogg shares the ???.
        let tea = |i: u16| u16::from(i == 3340);
        assert_eq!(s.examine(p.zone, p.id, tea, &now()), Examined::Up);
        assert!(s.defeated(p.monster, 1000) && !s.defeated(p.monster, 1000));
        assert_eq!(s.examine(p.zone, p.id, tea, &now()), Examined::NotNow);
        let later = Now {
            tick: 1000 + u64::from(p.rest) * TICKS_PER_SECOND,
            ..now()
        };
        assert!(matches!(
            s.examine(p.zone, p.id, tea, &later),
            Examined::Takes(_, Some(_))
        ));
        s.arrive();
        assert_eq!(s.called().count(), 0);
    }

    #[test]
    fn chances_counts_moons_and_races_are_kept() {
        // Twelve of an item; a miss brings the crawler instead.
        let p = pop("Habetrot");
        let mut s = Session::default();
        assert_eq!(s.examine(p.zone, p.id, |_| 11, &now()), Examined::Asks);
        let miss = Now { draw: 99, ..now() };
        let Examined::Takes(took, came) = s.examine(p.zone, p.id, |_| 12, &miss) else {
            panic!()
        };
        assert_eq!((took.len(), came), (12, p.other));
        // The coneys' moons.
        let white = pop("White Coney");
        let mut s = Session::default();
        let at = |moon: u8| Now { moon, ..now() };
        assert_eq!(
            s.examine(white.zone, white.id, |_| 1, &at(2)),
            Examined::NotNow
        );
        let Examined::Takes(_, came) = s.examine(white.zone, white.id, |_| 1, &at(4)) else {
            panic!()
        };
        assert_eq!(came, Some(white.monster));
        // Sacrarium's drafts answer their own race.
        let balor = pop("Balor");
        let elvaan = Now {
            race: Some(Race::Elvaan),
            ..now()
        };
        let mut s = Session::default();
        assert_eq!(
            s.examine(balor.zone, balor.id, |_| 1, &elvaan),
            Examined::NotNow
        );
        assert!(hint(white.zone, white.id).contains("full moon"));
        assert!(hint(p.zone, p.id).contains("x12"));
    }

    /// Every item a ??? takes can be come by, and nearly all in the world
    /// itself: the auction house's supply rule fills in only for two shards
    /// whose monsters the engine does not carry and the Relic Shield.
    #[test]
    fn every_item_a_qm_takes_has_a_source() {
        use crate::inventory::Item;
        let mut bought = Vec::new();
        for id in items() {
            assert!(crate::lsb_shops::obtainable(id), "{} ({id})", label(id));
            if Item::decode(u32::from(id)).is_ok_and(crate::lsb_shops::quest_supply) {
                bought.push(id);
            }
        }
        bought.sort_unstable();
        bought.dedup();
        assert_eq!(bought, [6013, 6015]);
        for f in finds() {
            // Asked for by a ??? or by a battlefield's key item.
            assert!(
                items().any(|i| i == f.item)
                    || crate::enm::GIVERS.iter().any(|g| g.takes == f.item),
                "{}",
                f.id
            );
        }
    }
}
