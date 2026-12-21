//! Monsters' HP regeneration and their recovery out of combat.
//!
//! `content/lsb/mob-regen.tsv` names the monsters LandSandBoat gives a
//! regen (its `mob_pool_mods` REGEN rows and the REGEN a mob script or
//! family mixin sets on every spawn), by zone and name or by owned id,
//! with the HP each regains every 3 seconds, for Jailer of Love the falls
//! that cut it, and when a script sets the regen only under a condition,
//! that condition ([`When`]: the Vana'diel hours, set in a fight only, and
//! Absolute Virtue's share of Jailer of Love's minions that fell). The
//! table is read at start-up and refuses a row it does not understand, a
//! repeated row and a row that names no monster.
//!
//! The rules follow LandSandBoat's (at commit 8b86eb22, a behaviour
//! reference; no code copied): a monster's regen is added every 3 seconds
//! on the zone's own beat (its status effect tick), in a fight or out of
//! one; a monster out of its fight rests, regaining a tenth of its most HP
//! (rounded down) 10 seconds after it left the fight and every 10 seconds
//! after, until it is whole; a monster that fell rises whole at its
//! respawn. A regen a script sets in its fight only (`onMobFight`) stays
//! as the fight last set it when the monster leaves the fight; one it sets
//! as it roams and fights follows the hour at every beat.
//!
//! [`Session`] is the session's record: the monsters fighting at the last
//! tick and their HP, the monsters resting out of a fight with the HP they
//! have, the falls counted for a regen cut (and, for a master's last fall,
//! how many of its cut's ranges were met), and the regen a fight last set. It is never saved: a
//! restore or a new area clears it, and a monster it forgets is whole when
//! it fights again (as the engine's monsters were before).
//!
//! ENGINE-AUTHORED: a flat regen is scaled by the session's enemy HP rate
//! the fight adopted (`session_rules`), so it keeps its share of the HP
//! the session chose; the engine's monsters' HP is its own level profile,
//! not LandSandBoat's, so a flat regen weighs differently against it.
use std::collections::HashMap;
use std::sync::OnceLock;

/// The table (`content/lsb/mob-regen.tsv`).
pub const SOURCE: &str = include_str!("../content/lsb/mob-regen.tsv");

/// Version 2 (was 1): a sixth column, `when`.
const MAGIC: &str = "FFXI_MOB_REGEN 2";

/// Ticks between two regen beats (3 seconds at 60 Hz; LandSandBoat's
/// status effect tick).
pub const BEAT_TICKS: u64 = 180;
/// Ticks between two rests out of a fight (10 seconds).
pub const REST_TICKS: u64 = 600;
/// The share of its most HP a resting monster regains, in percent.
pub const REST_PERCENT: u32 = 10;
/// The most monsters the session follows at once (an area holds at most
/// `area::MAX_ACTORS` actors).
pub const MAX_FOLLOWED: usize = crate::area::MAX_ACTORS;

/// The HP a monster regains each beat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Amount {
    /// So much HP (before the session's HP rate).
    Flat(u16),
    /// This percent of its most HP.
    Percent(u8),
}

impl Amount {
    fn parse(s: &str) -> Option<Self> {
        if let Some(p) = s.strip_suffix('%') {
            p.parse::<u8>()
                .ok()
                .filter(|p| (1..=100).contains(p))
                .map(Self::Percent)
        } else {
            s.parse::<u16>()
                .ok()
                .filter(|n| (1..=9999).contains(n))
                .map(Self::Flat)
        }
    }
    /// The HP regained by a monster whose most HP is `max`, in a fight
    /// that adopted the session's enemy HP rate `percent` (0: not adopted,
    /// read as 100). At least 1.
    pub fn of(self, max: u16, percent: u16) -> u16 {
        let percent = if percent == 0 { 100 } else { percent };
        match self {
            Self::Flat(n) => {
                (u32::from(n) * u32::from(percent) / 100).clamp(1, u32::from(u16::MAX)) as u16
            }
            Self::Percent(p) => (u32::from(max) * u32::from(p) / 100).max(1) as u16,
        }
    }
}

/// A regen cut: the regen ends once `count` monsters of the ids `first`
/// to `last` have fallen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cut {
    pub count: u8,
    pub first: u32,
    pub last: u32,
}

impl Cut {
    pub fn holds(self, id: u32) -> bool {
        (self.first..=self.last).contains(&id)
    }
}

/// When a row's regen applies (the table's `when` column).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct When {
    /// The Vana'diel hours it applies (start inclusive, end exclusive,
    /// wrapping past midnight; `lsb_mobs::in_window`).
    pub hours: Option<(u8, u8)>,
    /// Set in a fight only: out of a fight the regen stays as the fight
    /// last set it (none before its first fight since it last fell).
    pub fight: bool,
    /// `(master, n)`: n HP more (before the session's HP rate) for each
    /// range of the master's regen cut that its falls had met when it
    /// last fell.
    pub per: Option<(u32, u16)>,
}

impl When {
    /// Whether the hours allow it at Vana'diel `hour`.
    pub fn in_hours(self, hour: u8) -> bool {
        self.hours
            .is_none_or(|w| crate::lsb_mobs::in_window(w, hour))
    }
}

fn parse_when(s: &str, known: &Known) -> Result<When, String> {
    let mut when = When::default();
    if s == "-" {
        return Ok(when);
    }
    for term in s.split(',') {
        if term == "fight" {
            if when.fight {
                return Err("when: repeated fight".into());
            }
            when.fight = true;
        } else if let Some(hours) = term.strip_prefix("hour:") {
            let (a, b) = hours
                .split_once('-')
                .ok_or("when: expected hour:START-END")?;
            let hour = |h: &str| {
                (!h.is_empty() && h.len() <= 2 && h.bytes().all(|b| b.is_ascii_digit()))
                    .then(|| h.parse::<u8>().ok())
                    .flatten()
                    .filter(|h| *h < 24)
            };
            let (Some(a), Some(b)) = (hour(a), hour(b)) else {
                return Err("when: hours 0 to 23".into());
            };
            if a == b || when.hours.is_some() {
                return Err("when: an empty or repeated hour window".into());
            }
            when.hours = Some((a, b));
        } else if let Some(per) = term.strip_prefix("per:") {
            let (master, n) = per.split_once(':').ok_or("when: expected per:MASTER:N")?;
            let master = hex(master).ok_or("when: per master id")?;
            if (known.monster)(master).is_none() {
                return Err("when: the per master names no monster".into());
            }
            let n = n
                .parse::<u16>()
                .ok()
                .filter(|n| (1..=9999).contains(n))
                .ok_or("when: per amount")?;
            if when.per.is_some() {
                return Err("when: repeated per".into());
            }
            when.per = Some((master, n));
        } else {
            return Err(format!("when: unknown term {term:?}"));
        }
    }
    if when.fight && when.hours.is_none() {
        return Err("when: fight needs an hour window".into());
    }
    Ok(when)
}

/// Which monsters a row names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Monsters {
    /// Every field spawn of the row's name in its zone.
    Named,
    /// One monster.
    Id(u32),
}

/// One row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub zone: u16,
    pub name: String,
    pub monsters: Monsters,
    pub amount: Amount,
    pub cut: Vec<Cut>,
    pub when: When,
}

/// What the parser asks of the monsters.
struct Known {
    /// Whether a zone holds field spawns of a name.
    named: fn(u16, &str) -> bool,
    /// The zone and name of a monster id.
    monster: fn(u32) -> Option<(u16, String)>,
}

fn hex(s: &str) -> Option<u32> {
    (s.len() == 8 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| u32::from_str_radix(s, 16).ok())
        .flatten()
        .filter(|id| *id != 0)
}

fn parse_cut(s: &str, known: &Known) -> Result<Vec<Cut>, String> {
    if s == "-" {
        return Ok(Vec::new());
    }
    let mut cuts: Vec<Cut> = Vec::new();
    for part in s.split('+') {
        let (count, range) = part
            .split_once(':')
            .ok_or("cut: expected COUNT:FIRST-LAST")?;
        let (first, last) = range.split_once('-').ok_or("cut: expected FIRST-LAST")?;
        let (Some(first), Some(last)) = (hex(first), hex(last)) else {
            return Err("cut: ids".into());
        };
        let count = count
            .parse::<u8>()
            .ok()
            .filter(|c| *c >= 1)
            .ok_or("cut: count")?;
        if last < first || u64::from(last - first) + 1 < u64::from(count) {
            return Err("cut: the range holds fewer monsters than the count".into());
        }
        if (first..=last).any(|id| (known.monster)(id).is_none()) {
            return Err("cut: an id names no monster".into());
        }
        if cuts.iter().any(|c| c.first <= last && first <= c.last) {
            return Err("cut: overlapping ranges".into());
        }
        cuts.push(Cut { count, first, last });
    }
    Ok(cuts)
}

fn parse(text: &str, known: &Known) -> Result<Vec<Row>, String> {
    let mut lines = text.lines();
    if lines.next().map(str::trim_end) != Some(MAGIC) {
        return Err(format!("mob regen table: expected {MAGIC:?}"));
    }
    let mut rows: Vec<Row> = Vec::new();
    for line in lines {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let bad = |what: &str| format!("mob regen row {line:?}: {what}");
        let words: Vec<&str> = line.split('\t').collect();
        let [zone, name, id, hp, cut, when] = words[..] else {
            return Err(bad("expected six columns"));
        };
        let zone = zone
            .parse::<u16>()
            .ok()
            .filter(|z| *z > 0)
            .ok_or_else(|| bad("zone"))?;
        if name.is_empty() || name.trim() != name {
            return Err(bad("name"));
        }
        let monsters = if id == "-" {
            if !(known.named)(zone, name) {
                return Err(bad("no field spawn of that name in that zone"));
            }
            Monsters::Named
        } else {
            let id = hex(id).ok_or_else(|| bad("id"))?;
            if (known.monster)(id) != Some((zone, name.to_owned())) {
                return Err(bad("the id names no monster of that zone and name"));
            }
            Monsters::Id(id)
        };
        let amount = Amount::parse(hp).ok_or_else(|| bad("hp"))?;
        let cut = parse_cut(cut, known).map_err(|e| bad(&e))?;
        let when = parse_when(when, known).map_err(|e| bad(&e))?;
        if when.per.is_some() && matches!(amount, Amount::Percent(_)) {
            return Err(bad("when: per with a percent regen"));
        }
        if rows
            .iter()
            .any(|r| r.zone == zone && r.name == name && r.monsters == monsters)
        {
            return Err(bad("repeated"));
        }
        rows.push(Row {
            zone,
            name: name.to_owned(),
            monsters,
            amount,
            cut,
            when,
        });
    }
    if rows.is_empty() {
        return Err("mob regen table: no rows".into());
    }
    // A per master is another row's monster, with a cut.
    for r in &rows {
        if let Some((master, _)) = r.when.per {
            let has_cut = rows
                .iter()
                .any(|m| m.monsters == Monsters::Id(master) && !m.cut.is_empty());
            if !has_cut || r.monsters == Monsters::Id(master) {
                return Err(format!(
                    "mob regen row {:?}: when: the per master is no other row with a cut",
                    r.name
                ));
            }
        }
    }
    Ok(rows)
}

fn field_spawn_named(zone: u16, name: &str) -> bool {
    crate::field_spawns::zone_spawns(zone).any(|s| s.name == name)
}

/// The zone and name of a quest monster, field spawn or staged opponent.
fn monster(id: u32) -> Option<(u16, String)> {
    crate::quest_spawns::spawn(id)
        .map(|s| (s.zone, s.name.clone()))
        .or_else(|| crate::field_spawns::spawn(id).map(|s| (s.zone, s.name.clone())))
        .or_else(|| {
            crate::monster_pets::staged_name(id)
                .map(|n| (((id >> 12) & 0xfff) as u16, n.to_owned()))
        })
}

fn owned() -> Known {
    Known {
        named: field_spawn_named,
        monster,
    }
}

/// Every row, in table order.
pub fn rows() -> &'static [Row] {
    static ROWS: OnceLock<Vec<Row>> = OnceLock::new();
    ROWS.get_or_init(|| parse(SOURCE, &owned()).expect("content/lsb/mob-regen.tsv"))
}

/// Validate the table (start-up).
pub fn validate() -> Result<(), String> {
    parse(SOURCE, &owned()).map(|_| ())
}

/// The rows by monster id and by zone and name (indices into [`rows`]).
type Index = (HashMap<u32, usize>, HashMap<(u16, &'static str), usize>);

/// Monster `id`'s row: its own (by id) before its name's.
pub fn row(id: u32) -> Option<&'static Row> {
    static INDEX: OnceLock<Index> = OnceLock::new();
    let (ids, names) = INDEX.get_or_init(|| {
        let (mut ids, mut names) = (HashMap::new(), HashMap::new());
        for (i, r) in rows().iter().enumerate() {
            match r.monsters {
                Monsters::Id(id) => {
                    ids.insert(id, i);
                }
                Monsters::Named => {
                    names.insert((r.zone, r.name.as_str()), i);
                }
            }
        }
        (ids, names)
    });
    if let Some(&i) = ids.get(&id) {
        return Some(&rows()[i]);
    }
    let spawn = crate::field_spawns::spawn(id)?;
    names
        .get(&(spawn.zone, spawn.name.as_str()))
        .map(|&i| &rows()[i])
}

/// Whether `id` falls under a regen cut's ranges (of any row).
fn cut_counted(id: u32) -> bool {
    rows().iter().any(|r| r.cut.iter().any(|c| c.holds(id)))
}

/// A monster seen in a fight at the last tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seen {
    pub id: u32,
    pub hp: u16,
    pub max: u16,
    /// The session's enemy HP rate its fight adopted (0: not adopted).
    pub percent: u16,
}

/// A monster resting out of a fight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Resting {
    id: u32,
    hp: u16,
    max: u16,
    percent: u16,
    /// The tick it left its fight.
    since: u64,
}

/// The session's record (never saved).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Session {
    seen: Vec<Seen>,
    resting: Vec<Resting>,
    /// Falls counted for a regen cut: (fallen monster id).
    fallen: Vec<u32>,
    /// Monsters that fell since the last tick.
    falls: Vec<u32>,
    /// A master's last fall: (its id, how many of its cut's ranges were
    /// met then).
    met: Vec<(u32, u8)>,
    /// The regen of a monster whose row sets it in a fight only, as its
    /// fight last set it: (its id, on).
    held: Vec<(u32, bool)>,
}

impl Session {
    /// Monster `id` fell: it rests no more, and a fall a regen cut counts
    /// is counted; a master's own fall clears the falls its cut counted.
    pub fn fell(&mut self, id: u32) {
        self.resting.retain(|r| r.id != id);
        self.held.retain(|h| h.0 != id);
        if !self.falls.contains(&id) && self.falls.len() < MAX_FOLLOWED {
            self.falls.push(id);
        }
        if let Some(r) = row(id) {
            if !r.cut.is_empty() {
                // What a row's `per` reads of this fall (LandSandBoat reads
                // the master's counts when the monster that follows him
                // spawns; they are reset only at the master's next spawn).
                let met = r
                    .cut
                    .iter()
                    .zip(self.counted(id))
                    .filter(|(c, n)| *n >= usize::from(c.count))
                    .count() as u8;
                self.met.retain(|m| m.0 != id);
                self.met.push((id, met));
                self.fallen.retain(|f| !r.cut.iter().any(|c| c.holds(*f)));
            }
        }
        if cut_counted(id) && self.fallen.len() < 4 * MAX_FOLLOWED {
            self.fallen.push(id);
        }
    }
    /// Whether monster `id`'s regen is cut (its row's cut is met).
    pub fn cut(&self, id: u32) -> bool {
        row(id).is_some_and(|r| {
            !r.cut.is_empty()
                && r.cut.iter().all(|c| {
                    self.fallen.iter().filter(|f| c.holds(**f)).count() >= usize::from(c.count)
                })
        })
    }
    /// How many falls monster `id`'s cut has counted for each of its
    /// ranges.
    pub fn counted(&self, id: u32) -> Vec<usize> {
        row(id).map_or_else(Vec::new, |r| {
            r.cut
                .iter()
                .map(|c| self.fallen.iter().filter(|f| c.holds(**f)).count())
                .collect()
        })
    }
    /// How many ranges of master `id`'s cut were met at its last fall.
    pub fn met(&self, id: u32) -> u8 {
        self.met.iter().find(|m| m.0 == id).map_or(0, |m| m.1)
    }
    /// Whether monster `id`'s regen applies at Vana'diel `hour`: a row set
    /// in a fight only as its fight last set it, another by its hours.
    pub fn applies(&self, id: u32, hour: u8) -> bool {
        row(id).is_some_and(|r| {
            if r.when.fight {
                self.held.iter().any(|h| h.0 == id && h.1)
            } else {
                r.when.in_hours(hour)
            }
        })
    }
    /// The HP monster `id` regains at a beat at Vana'diel `hour` (0: none,
    /// cut, or its condition not met).
    pub fn regen(&self, id: u32, max: u16, percent: u16, hour: u8) -> u16 {
        match row(id) {
            Some(r) if !self.cut(id) && self.applies(id, hour) => {
                let more = r.when.per.map_or(0, |(master, n)| {
                    u32::from(self.met(master)) * u32::from(Amount::Flat(n).of(max, percent))
                });
                (u32::from(r.amount.of(max, percent)) + more).min(u32::from(u16::MAX)) as u16
            }
            _ => 0,
        }
    }
    /// Whether monster `id` is resting out of a fight.
    pub fn resting(&self, id: u32) -> Option<u16> {
        self.resting.iter().find(|r| r.id == id).map(|r| r.hp)
    }
    /// The HP a resting monster has and its most HP (`None`: whole, or in a
    /// fight).
    pub fn resting_hp(&self, id: u32) -> Option<(u16, u16)> {
        self.resting
            .iter()
            .find(|r| r.id == id)
            .map(|r| (r.hp, r.max))
    }
    /// One tick at `now` (Vana'diel `hour`) with the monsters fighting now
    /// (`fighting`): a fight sets the regen of a row set in a fight only; a
    /// monster that left its fight since the last tick (and did not fall)
    /// rests; the resting monsters regain their regen at a beat and a
    /// tenth of their most HP every 10 seconds of rest; a monster whole
    /// is forgotten. Returns the monsters whose fight began since the last
    /// tick while they rested, with the HP they fight with (scaled to the
    /// fight's most HP).
    pub fn tick(&mut self, now: u64, hour: u8, fighting: &[Seen]) -> Vec<(u32, u16)> {
        let falls = std::mem::take(&mut self.falls);
        // A fight sets the regen of a row set in a fight only.
        for f in fighting {
            let Some(r) = row(f.id).filter(|r| r.when.fight) else {
                continue;
            };
            let on = r.when.in_hours(hour);
            if let Some(h) = self.held.iter_mut().find(|h| h.0 == f.id) {
                h.1 = on;
            } else if self.held.len() < MAX_FOLLOWED {
                self.held.push((f.id, on));
            }
        }
        // Those who left their fight.
        for s in &self.seen {
            if fighting.iter().any(|f| f.id == s.id) || falls.contains(&s.id) || s.hp == 0 {
                continue;
            }
            if s.hp >= s.max || self.resting.len() >= MAX_FOLLOWED {
                continue;
            }
            self.resting.retain(|r| r.id != s.id);
            self.resting.push(Resting {
                id: s.id,
                hp: s.hp,
                max: s.max,
                percent: s.percent,
                since: now,
            });
        }
        // Those whose fight began.
        let mut begun = Vec::new();
        for f in fighting {
            if self.seen.iter().any(|s| s.id == f.id) {
                continue;
            }
            if let Some(i) = self.resting.iter().position(|r| r.id == f.id) {
                let r = self.resting.swap_remove(i);
                let hp = (u32::from(r.hp) * u32::from(f.max) / u32::from(r.max.max(1)))
                    .clamp(1, u32::from(f.max.max(1))) as u16;
                begun.push((f.id, hp));
            }
        }
        // The resting regain.
        let beat = now.is_multiple_of(BEAT_TICKS);
        let mut resting = std::mem::take(&mut self.resting);
        for r in &mut resting {
            let mut hp = u32::from(r.hp);
            if beat {
                hp += u32::from(self.regen(r.id, r.max, r.percent, hour));
            }
            let rested = now - r.since;
            if rested > 0 && rested.is_multiple_of(REST_TICKS) {
                hp += u32::from(r.max) * REST_PERCENT / 100;
            }
            r.hp = hp.min(u32::from(r.max)) as u16;
        }
        resting.retain(|r| r.hp < r.max);
        self.resting = resting;
        self.seen = fighting.iter().take(MAX_FOLLOWED).copied().collect();
        begun
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const XZOMIT: u32 = 0x0102_11da;
    const HPEMDE: u32 = 0x0102_11e3;
    const JAILER: u32 = 0x0102_11d0;
    const VIRTUE: u32 = 0x0102_11ec;

    #[test]
    fn the_table_reads_the_monsters() {
        validate().unwrap();
        assert_eq!(rows().len(), 27);
        // Jailer of Love: 260 HP a beat until nine Qn'xzomit and nine
        // Qn'hpemde have fallen.
        let jailer = row(JAILER).unwrap();
        assert_eq!(jailer.name, "Jailer of Love");
        assert_eq!(jailer.amount, Amount::Flat(260));
        assert_eq!(
            jailer.cut,
            vec![
                Cut {
                    count: 9,
                    first: XZOMIT,
                    last: XZOMIT + 8
                },
                Cut {
                    count: 9,
                    first: HPEMDE,
                    last: HPEMDE + 8
                },
            ]
        );
        // A named row covers every field spawn of the name: the Om'hpemde.
        let hpemde = crate::field_spawns::zone_spawns(33)
            .filter(|s| s.name == "Om'hpemde")
            .collect::<Vec<_>>();
        assert!(hpemde.len() > 10);
        assert!(hpemde
            .iter()
            .all(|s| row(s.id).unwrap().amount == Amount::Flat(10)));
        // Mountain Worm: only LandSandBoat's notorious one (spawn 16798031)
        // regains a percent; the others none.
        assert_eq!(row(0x0100_514f).unwrap().amount, Amount::Percent(1));
        assert!(row(0x0100_512f).is_none());
        // A monster without a row has no regen.
        assert!(row(0x0102_11d1).is_none());
    }

    #[test]
    fn amounts_scale_with_the_session_rate() {
        assert_eq!(Amount::Flat(260).of(9600, 100), 260);
        assert_eq!(Amount::Flat(260).of(9600, 0), 260);
        assert_eq!(Amount::Flat(260).of(4800, 50), 130);
        assert_eq!(Amount::Flat(5).of(100, 10), 1);
        assert_eq!(Amount::Percent(1).of(6000, 100), 60);
        assert_eq!(Amount::Percent(1).of(6000, 50), 60);
        assert_eq!(Amount::Percent(1).of(50, 100), 1);
    }

    fn known() -> Known {
        Known {
            named: |zone, name| zone == 1 && name == "Bat",
            monster: |id| match id {
                0x0100_1001 => Some((1, "Boss".into())),
                0x0100_1002..=0x0100_1005 => Some((1, "Minion".into())),
                _ => None,
            },
        }
    }

    #[test]
    fn the_parser_refuses_what_it_does_not_understand() {
        let ok = "FFXI_MOB_REGEN 2\n1\tBat\t-\t10\t-\thour:20-4\n1\tBoss\t01001001\t50\t2:01001002-01001003+1:01001004-01001005\tfight,hour:6-18\n1\tMinion\t01001002\t5\t-\tper:01001001:7\n";
        let rows = parse(ok, &known()).unwrap();
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].when.hours, Some((20, 4)));
        assert!(!rows[0].when.fight);
        assert_eq!(
            rows[1].when,
            When {
                hours: Some((6, 18)),
                fight: true,
                per: None
            }
        );
        assert_eq!(rows[2].when.per, Some((0x0100_1001, 7)));
        let row = |cut: &str, when: &str| {
            format!("FFXI_MOB_REGEN 2\n1\tBoss\t01001001\t10\t{cut}\t{when}\n")
        };
        let boss = "1\tBoss\t01001001\t10\t1:01001002-01001003\t-\n";
        for bad in [
            // The old version and its five columns.
            "FFXI_MOB_REGEN 1\n1\tBat\t-\t10\t-\n".to_owned(),
            "FFXI_MOB_REGEN 2\n1\tBat\t-\t10\t-\n".into(),
            "FFXI_MOB_REGEN 2\n1\tBat\t-\t10\t-\t-\t-\n".into(),
            "FFXI_MOB_REGEN 2\n".into(),
            "FFXI_MOB_REGEN 2\n0\tBat\t-\t10\t-\t-\n".into(),
            "FFXI_MOB_REGEN 2\n1\tCrab\t-\t10\t-\t-\n".into(),
            "FFXI_MOB_REGEN 2\n1\tBat\t-\t0\t-\t-\n".into(),
            "FFXI_MOB_REGEN 2\n1\tBat\t-\t10000\t-\t-\n".into(),
            "FFXI_MOB_REGEN 2\n1\tBat\t-\t101%\t-\t-\n".into(),
            "FFXI_MOB_REGEN 2\n1\tBat\t-\tx\t-\t-\n".into(),
            "FFXI_MOB_REGEN 2\n1\tBat\t-\t10\t-\t-\n1\tBat\t-\t20\t-\t-\n".into(),
            "FFXI_MOB_REGEN 2\n1\tBat\t01001001\t10\t-\t-\n".into(),
            "FFXI_MOB_REGEN 2\n2\tBoss\t01001001\t10\t-\t-\n".into(),
            "FFXI_MOB_REGEN 2\n1\tBoss\t0100100\t10\t-\t-\n".into(),
            "FFXI_MOB_REGEN 2\n1\t Bat\t-\t10\t-\t-\n".into(),
            row("3:01001002-01001003", "-"),
            row("1:01001002-01001009", "-"),
            row("1:01001003-01001002", "-"),
            row("1:01001002-01001003+1:01001003-01001004", "-"),
            row("0:01001002-01001003", "-"),
            row("01001002-01001003", "-"),
            // The `when` column.
            row("-", ""),
            row("-", "day"),
            row("-", "hour:6"),
            row("-", "hour:6-24"),
            row("-", "hour:6-6"),
            row("-", "hour:-1-6"),
            row("-", "hour:+6-18"),
            row("-", "hour:006-18"),
            row("-", "hour:6-18,hour:1-2"),
            row("-", "fight"),
            row("-", "fight,fight,hour:6-18"),
            row("-", "hour:6-18,"),
            row("-", "Fight,hour:6-18"),
            // A per master: another row's monster, with a cut; a flat regen.
            format!("FFXI_MOB_REGEN 2\n{boss}1\tMinion\t01001002\t5\t-\tper:01001009:7\n"),
            format!("FFXI_MOB_REGEN 2\n{boss}1\tMinion\t01001002\t5\t-\tper:01001001:0\n"),
            format!("FFXI_MOB_REGEN 2\n{boss}1\tMinion\t01001002\t5\t-\tper:01001001\n"),
            format!("FFXI_MOB_REGEN 2\n{boss}1\tMinion\t01001002\t5%\t-\tper:01001001:7\n"),
            format!(
                "FFXI_MOB_REGEN 2\n{boss}1\tMinion\t01001002\t5\t-\tper:01001001:7,per:01001001:7\n"
            ),
            "FFXI_MOB_REGEN 2\n1\tBoss\t01001001\t10\t-\t-\n1\tMinion\t01001002\t5\t-\tper:01001001:7\n".into(),
            "FFXI_MOB_REGEN 2\n1\tMinion\t01001002\t5\t-\tper:01001001:7\n".into(),
            row("1:01001002-01001003", "per:01001001:7"),
        ] {
            assert!(parse(&bad, &known()).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn hour_rows_follow_the_hour_and_fight_rows_hold_what_their_fight_set() {
        // Fraelissa: 25 from hour 4 to 20, in a fight or out.
        let fraelissa = crate::field_spawns::zone_spawns(104)
            .find(|s| s.name == "Fraelissa")
            .unwrap()
            .id;
        let mut s = Session::default();
        assert_eq!(s.regen(fraelissa, 3000, 100, 4), 25);
        assert_eq!(s.regen(fraelissa, 3000, 100, 19), 25);
        assert_eq!(s.regen(fraelissa, 3000, 100, 20), 0);
        assert_eq!(s.regen(fraelissa, 3000, 100, 3), 0);
        // Resting by day it regains its regen at the beat; by night not.
        s.tick(BEAT_TICKS - 2, 12, &[seen(fraelissa, 1000, 3000)]);
        s.tick(BEAT_TICKS - 1, 12, &[]);
        s.tick(BEAT_TICKS, 12, &[]);
        assert_eq!(s.resting(fraelissa), Some(1025));
        s.tick(2 * BEAT_TICKS, 22, &[]);
        assert_eq!(s.resting(fraelissa), Some(1025));
        // Emergent Elm: 100 set in its fight, off at night and midnight.
        let elm = crate::field_spawns::zone_spawns(52)
            .find(|s| s.name == "Emergent Elm")
            .unwrap()
            .id;
        let mut s = Session::default();
        // No fight yet: none, whatever the hour.
        assert_eq!(s.regen(elm, 5000, 100, 12), 0);
        // A fight by day sets it.
        s.tick(1, 12, &[seen(elm, 2000, 5000)]);
        assert_eq!(s.regen(elm, 5000, 100, 12), 100);
        // Its fight goes on into the night: off.
        s.tick(2, 21, &[seen(elm, 2000, 5000)]);
        assert_eq!(s.regen(elm, 5000, 100, 21), 0);
        assert_eq!(s.regen(elm, 5000, 100, 12), 0);
        // Back to day in its fight, then out of it: it stays on at night.
        s.tick(3, 4, &[seen(elm, 2000, 5000)]);
        s.tick(4, 23, &[]);
        assert_eq!(s.resting(elm), Some(2000));
        assert_eq!(s.regen(elm, 5000, 100, 23), 100);
        s.tick(BEAT_TICKS, 23, &[]);
        assert_eq!(s.resting(elm), Some(2100));
        // A fall forgets it.
        s.fell(elm);
        assert_eq!(s.regen(elm, 5000, 100, 12), 0);
        // Sabotender Bailarina's fight sets it through hour 18 inclusive.
        let bailarina = crate::field_spawns::zone_spawns(208)
            .find(|s| s.name == "Sabotender Bailarina")
            .unwrap()
            .id;
        s.tick(10, 18, &[seen(bailarina, 100, 3000)]);
        assert_eq!(s.regen(bailarina, 3000, 100, 18), 30);
        s.tick(11, 19, &[seen(bailarina, 100, 3000)]);
        assert_eq!(s.regen(bailarina, 3000, 100, 19), 0);
    }

    #[test]
    fn the_table_carries_the_conditional_rows() {
        let named = |zone: u16, name: &str| {
            let id = crate::field_spawns::zone_spawns(zone)
                .find(|s| s.name == name)
                .unwrap_or_else(|| panic!("{name}"))
                .id;
            row(id).unwrap()
        };
        assert_eq!(named(104, "Fraelissa").when.hours, Some((4, 20)));
        assert_eq!(named(153, "Leshonki").amount, Amount::Flat(160));
        assert_eq!(named(153, "Leshonki").when.hours, Some((6, 18)));
        assert_eq!(named(174, "Sabotender Mariachi").when.hours, Some((6, 18)));
        assert!(!named(174, "Sabotender Mariachi").when.fight);
        assert!(named(208, "Sabotender Bailarina").when.fight);
        assert!(named(52, "Emergent Elm").when.fight);
        // The palace Qn'aern: only the white mage (16916817) regains 3.
        assert_eq!(row(16_916_817).unwrap().amount, Amount::Flat(3));
        assert_eq!(row(16_916_817).unwrap().zone, 34);
        assert!(row(16_916_816).is_none());
        assert!(row(16_921_019).is_none());
        // Absolute Virtue: 250 and 125 per kind of Jailer's minions.
        assert_eq!(row(VIRTUE).unwrap().when.per, Some((JAILER, 125)));
    }

    #[test]
    fn absolute_virtue_takes_125_for_each_kind_of_which_nine_fell_before_jailers_fall() {
        let mut s = Session::default();
        assert_eq!(s.regen(VIRTUE, 9600, 100, 12), 250);
        // Nine Qn'xzomit and five Qn'hpemde, then Jailer of Love falls.
        for i in 0..9 {
            s.fell(XZOMIT + i);
        }
        for i in 0..5 {
            s.fell(HPEMDE + i);
        }
        s.fell(JAILER);
        assert_eq!(s.met(JAILER), 1);
        assert_eq!(s.regen(VIRTUE, 9600, 100, 12), 375);
        // At half the HP rate, half of each.
        assert_eq!(s.regen(VIRTUE, 4800, 50, 12), 187);
        // The counts are his next fight's: the fall kept what Virtue reads.
        assert_eq!(s.counted(JAILER), vec![0, 0]);
        for i in 0..9 {
            s.fell(XZOMIT + i);
            s.fell(HPEMDE + i);
        }
        assert_eq!(s.regen(VIRTUE, 9600, 100, 12), 375);
        s.fell(JAILER);
        assert_eq!(s.met(JAILER), 2);
        assert_eq!(s.regen(VIRTUE, 9600, 100, 12), 500);
        // A Jailer who fell with none of them: Virtue's base.
        s.fell(JAILER);
        assert_eq!(s.regen(VIRTUE, 9600, 100, 12), 250);
    }

    #[test]
    fn jailer_of_loves_regen_ends_after_nine_of_each_minion_and_returns_with_his_fall() {
        let mut s = Session::default();
        assert_eq!(s.regen(JAILER, 9600, 100, 12), 260);
        for i in 0..9 {
            s.fell(XZOMIT + i);
        }
        for i in 0..8 {
            s.fell(HPEMDE + i);
        }
        assert_eq!(s.counted(JAILER), vec![9, 8]);
        assert!(!s.cut(JAILER));
        assert_eq!(s.regen(JAILER, 9600, 100, 12), 260);
        s.fell(HPEMDE + 8);
        assert!(s.cut(JAILER));
        assert_eq!(s.regen(JAILER, 9600, 100, 12), 0);
        // His fall clears the count: the next Jailer starts with his regen.
        s.fell(JAILER);
        assert_eq!(s.counted(JAILER), vec![0, 0]);
        assert_eq!(s.regen(JAILER, 9600, 100, 12), 260);
    }

    fn seen(id: u32, hp: u16, max: u16) -> Seen {
        Seen {
            id,
            hp,
            max,
            percent: 100,
        }
    }

    #[test]
    fn a_monster_out_of_its_fight_rests_a_tenth_every_ten_seconds() {
        // No regen row: only the rest.
        let id = 0x0100_512f;
        assert!(row(id).is_none());
        let mut s = Session::default();
        // Fighting at 1000 of 3000 HP, then out of the fight at tick 1.
        assert!(s.tick(0, 12, &[seen(id, 1000, 3000)]).is_empty());
        assert!(s.tick(1, 12, &[]).is_empty());
        assert_eq!(s.resting(id), Some(1000));
        for now in 2..601 {
            s.tick(now, 12, &[]);
        }
        assert_eq!(s.resting(id), Some(1000));
        s.tick(601, 12, &[]);
        assert_eq!(s.resting(id), Some(1300));
        for now in 602..=1201 {
            s.tick(now, 12, &[]);
        }
        assert_eq!(s.resting(id), Some(1600));
        // Fighting again: it fights at 1600.
        assert_eq!(s.tick(1202, 12, &[seen(id, 3000, 3000)]), vec![(id, 1600)]);
        assert_eq!(s.resting(id), None);
        // Out again at 2000 HP: whole after seven rests (70 seconds), then
        // forgotten.
        s.tick(1203, 12, &[seen(id, 2000, 3000)]);
        s.tick(1204, 12, &[]);
        for now in 1205..=1204 + 3 * REST_TICKS {
            s.tick(now, 12, &[]);
        }
        assert_eq!(s.resting(id), Some(2900));
        for now in 1205 + 3 * REST_TICKS..=1204 + 4 * REST_TICKS {
            s.tick(now, 12, &[]);
        }
        assert_eq!(s.resting(id), None);
        // A fight then begins whole.
        assert!(s.tick(5000, 12, &[seen(id, 3000, 3000)]).is_empty());
    }

    #[test]
    fn a_resting_monster_regains_its_regen_at_each_beat_and_a_fall_ends_its_rest() {
        // Mountain Worm (the notorious one): 1 percent a beat.
        let id = 0x0100_514f;
        let mut s = Session::default();
        s.tick(BEAT_TICKS - 2, 12, &[seen(id, 3000, 6000)]);
        s.tick(BEAT_TICKS - 1, 12, &[]);
        s.tick(BEAT_TICKS, 12, &[]);
        assert_eq!(s.resting(id), Some(3060));
        // A fall: no rest, and a fight after begins whole.
        s.fell(id);
        assert_eq!(s.resting(id), None);
        assert!(s
            .tick(BEAT_TICKS + 1, 12, &[seen(id, 6000, 6000)])
            .is_empty());
        // A fight that ends in a fall is no rest either.
        s.tick(BEAT_TICKS + 2, 12, &[seen(id, 50, 6000)]);
        s.fell(id);
        s.tick(BEAT_TICKS + 3, 12, &[]);
        assert_eq!(s.resting(id), None);
        // Nor one seen at no HP.
        s.tick(BEAT_TICKS + 4, 12, &[seen(id, 0, 6000)]);
        s.tick(BEAT_TICKS + 5, 12, &[]);
        assert_eq!(s.resting(id), None);
    }
}
