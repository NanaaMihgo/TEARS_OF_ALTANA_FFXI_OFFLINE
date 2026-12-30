//! Records of Eminence: the objectives a character takes on (the timed one of
//! the day is `roe`'s).
//!
//! Data: `content/lsb/roe-records.tsv` (LandSandBoat's records, those whose
//! deed the engine knows).
//!
//! Behaviour (LandSandBoat's `roe.lua` read as a behaviour reference; no code
//! copied): up to thirty objectives are under way at once; one is given up
//! whenever the player likes, its count lost; a repeatable one begins again
//! when it is complete; the first completion pays three times the sparks and
//! gives the bonus items; without room for them it waits, complete.
//! Quests, missions and levels done before the objective was taken count.
//!
//! ENGINE-AUTHORED:
//! - The first list ("Tutorial: Basics") needs no taking on: it is under way
//!   from the start, beside the thirty.
//! - A daily objective opens again every Vana'diel day and a weekly one every
//!   Vana'diel week (eight days), as the timed ones change (`roe`).
//! - Objectives of the original's Unity Concord without a leader are open to
//!   all, by the week: the engine has no Unity.
//! - An item the engine does not have is not given; accolades neither.
use std::sync::OnceLock;

const SOURCE: &str = include_str!("../content/lsb/roe-records.tsv");
/// The list every character has under way.
pub const BASICS: &str = "Tutorial: Basics";
/// The most objectives under way beside the basics.
pub const MAX_ACTIVE: usize = 30;
const SLOTS: usize = MAX_ACTIVE + 12;
/// Record ids are below this.
const IDS: usize = 4096;
/// Daily and weekly objectives whose last completion is kept.
const STAMPS: usize = 40;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Often {
    Once,
    Repeat,
    Daily,
    Weekly,
}
impl Often {
    pub fn label(self) -> &'static str {
        match self {
            Self::Once => "",
            Self::Repeat => " (repeatable)",
            Self::Daily => " (daily)",
            Self::Weekly => " (weekly)",
        }
    }
}

/// A mission an objective asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mission {
    /// Mission `step` of `rank` of a nation (0 San d'Oria, 1 Bastok, 2
    /// Windurst).
    Nation(u8, u8, u8),
    /// Steps of `mission_line` completed.
    Zilart(u8),
    Promathia(u8),
    AhtUrhgan(u8),
    /// Mission numbers of the line's own module.
    Wings(u8),
    Adoulin(u8),
    Rhapsodies(u8),
}

/// What an objective counts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Counts {
    /// Speak with a Records of Eminence person.
    First,
    /// Undertake a training regime of a Field Manual or (`true`) a tome.
    Regime(bool),
    /// Recover while resting.
    Rest,
    /// Call an alter ego: this one, or any.
    Trust(Option<&'static str>),
    Signet,
    /// Hold this many sparks.
    Sparks(u32),
    /// A level of a job (retail number), or of any.
    Level(u8, Option<u8>),
    Quest(u8, u16),
    Mission(Mission),
    Loot(Vec<u16>),
    /// Harvesting and the like in these areas.
    Gather(Vec<u16>),
    /// By its kind (LandSandBoat's number).
    GatherKind(u8),
    /// These items made, by a craft, or any.
    Make(Vec<u16>),
    Craft(crate::crafting::Craft),
    Synthesis,
    WeaponSkill,
    /// Hits of at least and at most this much damage.
    Deal(u32, u32),
    DealTotal,
    TakeTotal,
    Heal(u32),
    HealTotal,
    Buff,
    Defeat(Foe),
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Foe {
    /// Only a defeat that gives experience.
    pub exp: bool,
    pub zones: Vec<u16>,
    pub ids: Vec<u32>,
    pub names: Vec<&'static str>,
    pub systems: Vec<&'static str>,
}

/// Something done that may count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deed<'a> {
    First,
    Regime(bool),
    Rest,
    Trust(&'a str),
    Signet,
    Loot(u16),
    Gather {
        zone: u16,
        kind: u8,
    },
    Make {
        item: u16,
        craft: Option<crate::crafting::Craft>,
    },
    WeaponSkill,
    Deal(u32),
    Take(u32),
    Heal(u32),
    Buff,
    Defeat {
        id: u32,
        zone: u16,
        name: &'a str,
        system: Option<&'a str>,
        exp: bool,
    },
}

impl Counts {
    /// How much `deed` adds.
    fn adds(&self, deed: Deed) -> u32 {
        let yes = match (self, deed) {
            (Self::First, Deed::First)
            | (Self::Rest, Deed::Rest)
            | (Self::Trust(None), Deed::Trust(_))
            | (Self::Signet, Deed::Signet)
            | (Self::Synthesis, Deed::Make { .. })
            | (Self::WeaponSkill, Deed::WeaponSkill)
            | (Self::Buff, Deed::Buff) => true,
            (Self::Regime(a), Deed::Regime(b)) => *a == b,
            (Self::Trust(Some(a)), Deed::Trust(b)) => *a == b,
            (Self::Loot(items), Deed::Loot(item)) => items.contains(&item),
            (Self::Gather(zones), Deed::Gather { zone, .. }) => zones.contains(&zone),
            (Self::GatherKind(a), Deed::Gather { kind, .. }) => *a == kind,
            (Self::Make(items), Deed::Make { item, .. }) => items.contains(&item),
            (Self::Craft(a), Deed::Make { craft, .. }) => Some(*a) == craft,
            (Self::Deal(low, high), Deed::Deal(n)) => (*low..=*high).contains(&n),
            (Self::Heal(low), Deed::Heal(n)) => n >= *low,
            (Self::DealTotal, Deed::Deal(n))
            | (Self::TakeTotal, Deed::Take(n))
            | (Self::HealTotal, Deed::Heal(n)) => return n,
            (
                Self::Defeat(foe),
                Deed::Defeat {
                    id,
                    zone,
                    name,
                    system,
                    exp,
                },
            ) => {
                (exp || !foe.exp)
                    && (foe.zones.is_empty() || foe.zones.contains(&zone))
                    && (foe.ids.is_empty() || foe.ids.contains(&id))
                    && (foe.names.is_empty() || foe.names.contains(&name))
                    && (foe.systems.is_empty() || system.is_some_and(|s| foe.systems.contains(&s)))
            }
            _ => false,
        };
        yes.into()
    }
    /// Whether it is read from the character, not counted.
    pub fn held(&self) -> bool {
        matches!(
            self,
            Self::Level(..) | Self::Quest(..) | Self::Mission(_) | Self::Sparks(_)
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Objective {
    pub id: u16,
    pub often: Often,
    /// The original's list it is in.
    pub list: &'static str,
    pub name: &'static str,
    pub counts: Counts,
    pub goal: u32,
    pub sparks: u32,
    pub exp: u32,
    /// Given with the first completion.
    pub items: Vec<(u16, u8)>,
}
impl Objective {
    /// The items of the first completion the engine has.
    pub fn gifts(&self) -> impl Iterator<Item = (u16, u8)> + '_ {
        self.items.iter().copied().filter(|(id, _)| known(*id))
    }
    /// What it gives (`first`: with the first completion's extras).
    pub fn reward(&self, first: bool) -> String {
        let sparks = self.sparks * if first { crate::roe::FIRST_TIME } else { 1 };
        let mut out = format!("{sparks} sparks, {} EXP", self.exp);
        for (id, n) in self.gifts().filter(|_| first) {
            let name = crate::quest_log::item_name(id);
            out.push_str(&match n {
                1 => format!(", {name}"),
                n => format!(", {n} {name}"),
            });
        }
        out
    }
    /// Under way from the start ([`BASICS`]): never taken on or given up.
    pub fn basic(&self) -> bool {
        self.list == BASICS
    }
    /// What becomes of it once complete, for the log and its window (none
    /// for one done once).
    pub fn again(&self) -> &'static str {
        match self.often {
            Often::Once => "",
            Often::Repeat => "It begins again by itself until you give it up.",
            Often::Daily => "It can be taken on again the next Vana'diel day.",
            Often::Weekly => "It can be taken on again the next Vana'diel week.",
        }
    }
    /// How far between two lines of the log.
    fn notice(&self) -> u32 {
        (self.goal / 20).max(1)
    }
}

/// Whether the engine has this item to give.
pub fn known(item: u16) -> bool {
    crate::crafting::bag_item(item).is_some() || crate::crafting::satchel_item(item)
}

fn parse(text: &'static str) -> Result<Vec<Objective>, String> {
    let mut out: Vec<Objective> = Vec::new();
    for line in text
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let bad = || format!("roe record {line:?}");
        let f: Vec<&'static str> = line.split('\t').collect();
        let [id, often, list, name, counts, goal, sparks, exp, items] = f[..] else {
            return Err(bad());
        };
        let num = |s: &str| s.parse::<u32>().map_err(|_| bad());
        let small = |s: &str| s.parse::<u8>().map_err(|_| bad());
        let ids = |s: &str| {
            s.split(',')
                .map(|n| n.parse::<u16>().map_err(|_| bad()))
                .collect::<Result<Vec<_>, _>>()
        };
        let step = |steps: &[crate::mission_line::Step], key: &str| {
            let snake = |s: &str| {
                let plain = s.to_ascii_uppercase().replace('\'', "");
                let words: Vec<_> = plain
                    .split(|c: char| !c.is_ascii_alphanumeric())
                    .filter(|w| !w.is_empty())
                    .collect();
                words.join("_")
            };
            steps
                .iter()
                .rposition(|s| snake(s.name) == key)
                .map(|i| i as u8)
                .ok_or_else(bad)
        };
        let parts: Vec<&'static str> = counts.split(';').collect();
        let counts = match parts[..] {
            ["first"] => Counts::First,
            ["regime", "field"] => Counts::Regime(false),
            ["regime", "grounds"] => Counts::Regime(true),
            ["rest"] => Counts::Rest,
            ["trust"] => Counts::Trust(None),
            ["trust", who] => Counts::Trust(Some(who)),
            ["signet"] => Counts::Signet,
            ["sparks", n] => Counts::Sparks(num(n)?),
            ["level", n] => Counts::Level(small(n)?, None),
            ["level", n, job] => Counts::Level(small(n)?, Some(small(job)?)),
            ["quest", log, id] => {
                Counts::Quest(small(log)?, num(id)?.try_into().map_err(|_| bad())?)
            }
            ["mission", nation @ ("sandoria" | "bastok" | "windurst"), rank, step] => {
                let nation = match nation {
                    "sandoria" => 0,
                    "bastok" => 1,
                    _ => 2,
                };
                Counts::Mission(Mission::Nation(nation, small(rank)?, small(step)?))
            }
            ["mission", "zilart", key] => {
                Counts::Mission(Mission::Zilart(step(&crate::mission_line::ZILART, key)?))
            }
            ["mission", "cop", key] => Counts::Mission(Mission::Promathia(step(
                &crate::mission_line::PROMATHIA,
                key,
            )?)),
            ["mission", "toau", key] => Counts::Mission(Mission::AhtUrhgan(step(
                &crate::mission_line::AHT_URHGAN,
                key,
            )?)),
            ["mission", "wotg", n] => Counts::Mission(Mission::Wings(small(n)?)),
            ["mission", "soa", n] => Counts::Mission(Mission::Adoulin(small(n)?)),
            ["mission", "rov", n] => Counts::Mission(Mission::Rhapsodies(small(n)?)),
            ["loot", items] => Counts::Loot(ids(items)?),
            ["helm", by] => match by.split_once('=') {
                Some(("zone", zones)) => Counts::Gather(ids(zones)?),
                Some(("kind", kind)) => Counts::GatherKind(small(kind)?),
                _ => return Err(bad()),
            },
            ["synth"] => Counts::Synthesis,
            ["synth", by] => match by.split_once('=') {
                Some(("item", items)) => Counts::Make(ids(items)?),
                Some(("craft", craft)) => Counts::Craft(
                    crate::crafting::Craft::ALL
                        .into_iter()
                        .find(|c| c.label().eq_ignore_ascii_case(craft))
                        .ok_or_else(bad)?,
                ),
                _ => return Err(bad()),
            },
            ["weaponskill"] => Counts::WeaponSkill,
            ["deal", "total"] => Counts::DealTotal,
            ["take", "total"] => Counts::TakeTotal,
            ["heal", "total"] => Counts::HealTotal,
            ["deal", low] => Counts::Deal(num(low)?, u32::MAX),
            ["deal", low, high] => Counts::Deal(num(low)?, num(high)?),
            ["heal", low] => Counts::Heal(num(low)?),
            ["buff"] => Counts::Buff,
            ["defeat", ref rest @ ..] => {
                let mut foe = Foe::default();
                for part in rest {
                    match part.split_once('=') {
                        None if *part == "xp" => foe.exp = true,
                        Some(("zone", z)) => foe.zones = ids(z)?,
                        Some(("id", list)) => {
                            foe.ids = list.split(',').map(num).collect::<Result<_, _>>()?
                        }
                        Some(("name", names)) => foe.names = names.split('|').collect(),
                        Some(("system", names)) => foe.systems = names.split(',').collect(),
                        _ => return Err(bad()),
                    }
                }
                Counts::Defeat(foe)
            }
            _ => return Err(bad()),
        };
        let o = Objective {
            id: num(id)?.try_into().map_err(|_| bad())?,
            often: match often {
                "once" => Often::Once,
                "repeat" => Often::Repeat,
                "daily" => Often::Daily,
                "weekly" => Often::Weekly,
                _ => return Err(bad()),
            },
            list,
            name,
            counts,
            goal: num(goal)?,
            sparks: num(sparks)?,
            exp: num(exp)?,
            items: if items == "-" {
                Vec::new()
            } else {
                items
                    .split(',')
                    .map(|i| {
                        let (id, n) = i.split_once(':').ok_or_else(bad)?;
                        Ok((id.parse().map_err(|_| bad())?, small(n)?))
                    })
                    .collect::<Result<_, String>>()?
            },
        };
        if o.goal == 0
            || usize::from(o.id) >= IDS
            || name.is_empty()
            || out.iter().any(|p| p.id == o.id)
        {
            return Err(bad());
        }
        out.push(o);
    }
    Ok(out)
}

/// Every objective, list by list.
pub fn all() -> &'static [Objective] {
    static T: OnceLock<Vec<Objective>> = OnceLock::new();
    T.get_or_init(|| parse(SOURCE).expect("Records of Eminence objectives"))
}
pub fn get(id: u16) -> Option<&'static Objective> {
    static T: OnceLock<std::collections::HashMap<u16, usize>> = OnceLock::new();
    let by_id = T.get_or_init(|| all().iter().enumerate().map(|(i, o)| (o.id, i)).collect());
    by_id.get(&id).map(|i| &all()[*i])
}
/// The lists' names, in order.
pub fn lists() -> &'static [&'static str] {
    static T: OnceLock<Vec<&'static str>> = OnceLock::new();
    T.get_or_init(|| {
        let mut out: Vec<&'static str> = Vec::new();
        for o in all() {
            if !out.contains(&o.list) {
                out.push(o.list);
            }
        }
        out
    })
}

/// How to do one of the basics (ENGINE's words).
pub fn advice(counts: &Counts) -> &'static str {
    match counts {
        Counts::First => {
            "Speak with Rolandienne (Southern San d'Oria), Isakoth (Bastok Markets) or Fhelm Jobeizat (Windurst Woods)."
        }
        Counts::Defeat(_) => "Defeat any enemy.",
        Counts::Regime(false) => {
            "Examine a Field Manual, near the ways into the open areas, and take a training regime."
        }
        Counts::Regime(true) => {
            "Examine a Grounds Tome, inside the dungeons, and take a training regime."
        }
        Counts::Rest => "Rest while you are hurt until you recover HP.",
        Counts::Trust(None) => "Call an alter ego (a Trust spell).",
        Counts::Trust(Some(_)) => "Call this alter ego (learn it from its cipher first).",
        _ => "",
    }
}

/// What counting a deed did to an objective.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Counted; the log hears of it.
    Progress(u16, u32),
    /// Its count is full.
    Full(u16),
}

/// The character's objectives (kept with the sparks, `roe::Record`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ledger {
    /// Under way (id, count); 0 an empty slot.
    active: [(u16, u32); SLOTS],
    /// Completed at least once, by id.
    completed: [u64; IDS / 64],
    /// Daily and weekly objectives' last completion (id, Vana'diel day).
    stamps: [(u16, u32); STAMPS],
}
impl Default for Ledger {
    fn default() -> Self {
        Self {
            active: [(0, 0); SLOTS],
            completed: [0; IDS / 64],
            stamps: [(0, 0); STAMPS],
        }
    }
}

/// The Vana'diel week of a day.
pub fn week(day: u32) -> u32 {
    day / 8
}

impl Ledger {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
    pub fn completed(&self, id: u16) -> bool {
        self.completed
            .get(usize::from(id) / 64)
            .is_some_and(|w| w >> (id % 64) & 1 != 0)
    }
    pub fn completed_count(&self) -> usize {
        self.completed.iter().map(|w| w.count_ones() as usize).sum()
    }
    fn slot(&self, id: u16) -> Option<usize> {
        self.active.iter().position(|s| s.0 == id)
    }
    /// The count of an objective under way.
    pub fn count(&self, id: u16) -> Option<u32> {
        if let Some(i) = self.slot(id) {
            return Some(self.active[i].1);
        }
        let basic = get(id).is_some_and(|o| o.list == BASICS);
        (basic && !self.completed(id)).then_some(0)
    }
    /// The objectives under way and their counts, the basics first.
    pub fn active(&self) -> impl Iterator<Item = (&'static Objective, u32)> + '_ {
        all()
            .iter()
            .filter_map(|o| self.count(o.id).map(|n| (o, n)))
    }
    /// How many of [`MAX_ACTIVE`] are taken.
    pub fn taken(&self) -> usize {
        let taken = |id: u16| get(id).is_some_and(|o| o.list != BASICS);
        self.active.iter().filter(|s| taken(s.0)).count()
    }
    /// Whether a daily or weekly objective was done in this day or week.
    fn closed(&self, o: &Objective, day: u32) -> bool {
        let Some((_, at)) = self.stamps.iter().find(|s| s.0 == o.id) else {
            return false;
        };
        match o.often {
            Often::Daily => *at == day,
            Often::Weekly => week(*at) == week(day),
            _ => false,
        }
    }
    /// Why an objective cannot be taken on now.
    pub fn blocker(&self, o: &Objective, day: u32) -> Option<&'static str> {
        if self.count(o.id).is_some() {
            Some("Already under way")
        } else if o.often == Often::Once && self.completed(o.id) {
            Some("Completed")
        } else if self.closed(o, day) {
            Some(match o.often {
                Often::Daily => "Done today",
                _ => "Done this week",
            })
        } else if self.taken() >= MAX_ACTIVE {
            Some("Thirty objectives are under way")
        } else {
            None
        }
    }
    pub fn take(&mut self, id: u16, day: u32) -> bool {
        let Some(o) = get(id) else {
            return false;
        };
        if self.blocker(o, day).is_some() {
            return false;
        }
        self.put(id, 0)
    }
    fn put(&mut self, id: u16, count: u32) -> bool {
        let Some(slot) = self.slot(id).or_else(|| self.slot(0)) else {
            return false;
        };
        self.active[slot] = (id, count);
        true
    }
    pub fn give_up(&mut self, id: u16) -> bool {
        // The basics stay.
        if id == 0 || get(id).is_some_and(|o| o.list == BASICS) {
            return false;
        }
        let Some(slot) = self.slot(id) else {
            return false;
        };
        self.active[slot] = (0, 0);
        true
    }
    /// Count `deed` toward everything under way.
    pub fn count_deed(&mut self, deed: Deed, out: &mut Vec<Step>) {
        let hit: Vec<_> = self
            .active()
            .filter(|(o, n)| *n < o.goal)
            .filter_map(|(o, n)| {
                let add = o.counts.adds(deed);
                (add > 0).then_some((o, n, n.saturating_add(add).min(o.goal)))
            })
            .collect();
        for (o, before, now) in hit {
            if !self.put(o.id, now) {
                continue;
            }
            if now == o.goal {
                out.push(Step::Full(o.id));
            } else if now / o.notice() > before / o.notice() {
                out.push(Step::Progress(o.id, now));
            }
        }
    }
    /// An objective read from the character holds now.
    pub fn fill(&mut self, o: &Objective) -> bool {
        self.count(o.id).is_some_and(|n| n < o.goal) && self.put(o.id, o.goal)
    }
    /// The objectives whose count is full.
    pub fn full(&self) -> impl Iterator<Item = &'static Objective> + '_ {
        self.active
            .iter()
            .filter_map(|(id, n)| get(*id).filter(|o| *n >= o.goal))
    }
    /// Pay an objective out: whether it is the first time.
    pub fn complete(&mut self, o: &Objective, day: u32) -> bool {
        let first = !self.completed(o.id);
        self.completed[usize::from(o.id) / 64] |= 1 << (o.id % 64);
        if let Some(slot) = self.slot(o.id) {
            self.active[slot] = match o.often {
                Often::Repeat => (o.id, 0),
                _ => (0, 0),
            };
        }
        if matches!(o.often, Often::Daily | Often::Weekly) {
            let at = self
                .stamps
                .iter()
                .position(|s| s.0 == o.id)
                .or_else(|| self.stamps.iter().position(|s| s.0 == 0));
            if let Some(i) = at {
                self.stamps[i] = (o.id, day);
            }
        }
        first
    }
    /// The bytes kept: the counts of each part, then the parts.
    pub fn encode(&self) -> Vec<u8> {
        let active: Vec<_> = self.active.iter().filter(|s| s.0 != 0).collect();
        let stamps: Vec<_> = self.stamps.iter().filter(|s| s.0 != 0).collect();
        let mut done = Vec::new();
        for id in 1..IDS as u16 {
            if self.completed(id) {
                done.push(id);
            }
        }
        let mut b = Vec::new();
        for n in [active.len(), stamps.len(), done.len()] {
            b.extend_from_slice(&(n as u16).to_le_bytes());
        }
        for (id, n) in active.into_iter().chain(stamps) {
            b.extend_from_slice(&id.to_le_bytes());
            b.extend_from_slice(&n.to_le_bytes());
        }
        for id in done {
            b.extend_from_slice(&id.to_le_bytes());
        }
        b
    }
    /// Reads [`Self::encode`]'s bytes from the start of `b`: the ledger and
    /// how many bytes it took. An objective this build does not have is
    /// left out of those under way.
    pub fn decode(b: &[u8]) -> Result<(Self, usize), String> {
        let bad = || String::from("Invalid Records of Eminence objectives");
        let mut at = 0;
        let mut take = |n: usize| {
            let part = b.get(at..at + n).ok_or_else(bad)?;
            at += n;
            Ok::<_, String>(part)
        };
        let u16_of = |p: &[u8]| u16::from_le_bytes([p[0], p[1]]);
        let mut sizes = [0usize; 3];
        for n in &mut sizes {
            *n = usize::from(u16_of(take(2)?));
        }
        let [active, stamps, done] = sizes;
        if active > SLOTS || stamps > STAMPS || done >= IDS {
            return Err(bad());
        }
        let mut out = Self::default();
        for i in 0..active + stamps {
            let p = take(6)?;
            let (id, n) = (u16_of(p), u32::from_le_bytes(p[2..].try_into().unwrap()));
            if id == 0 || usize::from(id) >= IDS {
                return Err(bad());
            }
            if i >= active {
                out.stamps[i - active] = (id, n);
            } else if let Some(o) = get(id) {
                if out.slot(id).is_some() {
                    return Err(bad());
                }
                out.active[i] = (id, n.min(o.goal));
            }
        }
        for _ in 0..done {
            let id = usize::from(u16_of(take(2)?));
            if id == 0 || id >= IDS {
                return Err(bad());
            }
            out.completed[id / 64] |= 1 << (id % 64);
        }
        Ok((out, at))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_objective_can_be_done_here() {
        let t = crate::lsb_mobs::tables().unwrap();
        let systems: std::collections::HashSet<_> =
            t.species.values().map(|s| s.ecosystem.as_str()).collect();
        let mut names = std::collections::HashSet::new();
        let mut zones = std::collections::HashSet::new();
        for s in &t.spawns {
            let zone = crate::roe::zone_of(s.id);
            zones.insert(zone);
            names.insert((zone, t.name(s)));
        }
        let mut lost = Vec::new();
        for o in all() {
            let ok = match &o.counts {
                Counts::Defeat(f) => {
                    assert!(f.systems.iter().all(|s| systems.contains(s)), "{o:?}");
                    (f.zones.is_empty() || f.zones.iter().any(|z| zones.contains(z)))
                        && (f.ids.is_empty() || f.ids.iter().any(|id| t.spawn(*id).is_some()))
                        && f.names.iter().all(|n| {
                            f.zones
                                .iter()
                                .any(|z| names.contains(&(*z, (*n).to_owned())))
                        })
                }
                Counts::Gather(z) => z
                    .iter()
                    .any(|z| crate::helm::areas().iter().any(|a| a.zone == *z)),
                Counts::Quest(log, id) => crate::quest_log::completes(*log, *id),
                Counts::Loot(items) | Counts::Make(items) => items.iter().any(|i| known(*i)),
                _ => true,
            };
            if !ok {
                lost.push(o.id);
            }
        }
        assert!(lost.is_empty(), "EXCLUDE {lost:?}");
    }

    #[test]
    fn the_lists_and_the_basics() {
        assert!(lists()
            .iter()
            .all(|l| all().iter().filter(|o| o.list == *l).count() < 200));
        assert!(lists().len() < 200);
        assert_eq!(lists()[0], BASICS);
        let basics = all().iter().filter(|o| o.list == BASICS).count();
        assert!((8..=SLOTS - MAX_ACTIVE).contains(&basics), "{basics}");
        assert_eq!(all()[0].name, "First Step Forward");
        let periodic = |o: &&Objective| matches!(o.often, Often::Daily | Often::Weekly);
        assert!(all().iter().filter(periodic).count() <= STAMPS);
    }

    #[test]
    fn an_objective_is_taken_counted_paid_and_repeated() {
        let mut l = Ledger::default();
        // The basics are under way, take no slot and stay.
        assert_eq!((l.count(1), l.taken()), (Some(0), 0));
        assert!(!l.give_up(1));
        let fire = get(71).unwrap();
        assert_eq!((fire.often, fire.goal), (Often::Repeat, 10));
        assert!(l.take(71, 5) && !l.take(71, 5));
        let mut steps = Vec::new();
        for _ in 0..12 {
            l.count_deed(Deed::Loot(4096), &mut steps);
            l.count_deed(Deed::Loot(4097), &mut steps);
        }
        assert_eq!(steps.len(), 10);
        assert_eq!(steps[9], Step::Full(71));
        assert_eq!(l.full().map(|o| o.id).collect::<Vec<_>>(), [71]);
        assert!(l.complete(fire, 5));
        assert_eq!(l.count(71), Some(0), "begins again");
        assert!(!l.complete(fire, 5), "the second time");
        // A daily one waits for the next day; a weekly one for the week.
        let daily = get(4084).unwrap();
        assert!(l.take(4084, 5));
        l.complete(daily, 5);
        assert_eq!(l.blocker(daily, 5), Some("Done today"));
        assert_eq!(l.blocker(daily, 6), None);
        let weekly = get(3367).unwrap();
        l.complete(weekly, 9);
        assert!(l.blocker(weekly, 15).is_some() && l.blocker(weekly, 16).is_none());
        // Kept.
        let bytes = l.encode();
        assert_eq!(Ledger::decode(&bytes).unwrap(), (l, bytes.len()));
        for cut in 0..bytes.len() {
            assert!(Ledger::decode(&bytes[..cut]).is_err());
        }
    }

    /// Only a repeatable objective begins again by itself; a daily or weekly
    /// one is not under way after it is complete, in its time or after it.
    #[test]
    fn only_repeatable_objectives_begin_again() {
        for o in all() {
            let mut l = Ledger::default();
            assert_eq!(l.take(o.id, 9), !o.basic(), "{}", o.name);
            l.complete(o, 9);
            let again = o.often == Often::Repeat;
            assert_eq!(l.count(o.id).is_some(), again, "{}", o.name);
            assert!(!l.take(o.id, 9), "{}", o.name);
            let later = matches!(o.often, Often::Daily | Often::Weekly);
            assert_eq!(l.take(o.id, 17), later, "{}", o.name);
            assert_eq!(o.again().is_empty(), o.often == Often::Once);
        }
    }

    #[test]
    fn thirty_at_once() {
        let mut l = Ledger::default();
        let ids: Vec<u16> = all()
            .iter()
            .filter(|o| o.list != BASICS)
            .map(|o| o.id)
            .take(31)
            .collect();
        assert!(ids[..30].iter().all(|id| l.take(*id, 0)));
        assert!(!l.take(ids[30], 0));
        // The basics still count beside them.
        let mut steps = Vec::new();
        l.count_deed(Deed::First, &mut steps);
        assert_eq!(steps, [Step::Full(1)]);
        assert!(l.give_up(ids[0]) && l.take(ids[30], 0));
    }
}
