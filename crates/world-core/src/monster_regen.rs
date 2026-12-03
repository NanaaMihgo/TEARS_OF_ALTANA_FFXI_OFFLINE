//! Monsters' HP regeneration and their recovery out of combat.
//!
//! `content/lsb/mob-regen.tsv` names the monsters LandSandBoat gives a
//! regen (its `mob_pool_mods` REGEN rows and the REGEN a mob script or
//! family mixin sets on every spawn), by zone and name or by owned id,
//! with the HP each regains every 3 seconds and, for Jailer of Love, the
//! falls that cut it. The table is read at start-up and refuses a row it
//! does not understand, a repeated row and a row that names no monster.
//!
//! The rules follow LandSandBoat's (at commit 8b86eb22, a behaviour
//! reference; no code copied): a monster's regen is added every 3 seconds
//! on the zone's own beat (its status effect tick), in a fight or out of
//! one; a monster out of its fight rests, regaining a tenth of its most HP
//! (rounded down) 10 seconds after it left the fight and every 10 seconds
//! after, until it is whole; a monster that fell rises whole at its
//! respawn.
//!
//! [`Session`] is the session's record: the monsters fighting at the last
//! tick and their HP, the monsters resting out of a fight with the HP they
//! have, and the falls counted for a regen cut. It is never saved: a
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

const MAGIC: &str = "FFXI_MOB_REGEN 1";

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
        let [zone, name, id, hp, cut] = words[..] else {
            return Err(bad("expected five columns"));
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
        });
    }
    if rows.is_empty() {
        return Err("mob regen table: no rows".into());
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
}

impl Session {
    /// Monster `id` fell: it rests no more, and a fall a regen cut counts
    /// is counted; a master's own fall clears the falls its cut counted.
    pub fn fell(&mut self, id: u32) {
        self.resting.retain(|r| r.id != id);
        if !self.falls.contains(&id) && self.falls.len() < MAX_FOLLOWED {
            self.falls.push(id);
        }
        if let Some(r) = row(id) {
            if !r.cut.is_empty() {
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
    /// The HP monster `id` regains at a beat (0: none, or cut).
    pub fn regen(&self, id: u32, max: u16, percent: u16) -> u16 {
        match row(id) {
            Some(r) if !self.cut(id) => r.amount.of(max, percent),
            _ => 0,
        }
    }
    /// Whether monster `id` is resting out of a fight.
    pub fn resting(&self, id: u32) -> Option<u16> {
        self.resting.iter().find(|r| r.id == id).map(|r| r.hp)
    }
    /// One tick at `now` with the monsters fighting now (`fighting`): a
    /// monster that left its fight since the last tick (and did not fall)
    /// rests; the resting monsters regain their regen at a beat and a
    /// tenth of their most HP every 10 seconds of rest; a monster whole
    /// is forgotten. Returns the monsters whose fight began since the last
    /// tick while they rested, with the HP they fight with (scaled to the
    /// fight's most HP).
    pub fn tick(&mut self, now: u64, fighting: &[Seen]) -> Vec<(u32, u16)> {
        let falls = std::mem::take(&mut self.falls);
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
                hp += u32::from(self.regen(r.id, r.max, r.percent));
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

    #[test]
    fn the_table_reads_the_monsters() {
        validate().unwrap();
        assert_eq!(rows().len(), 21);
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
        let ok = "FFXI_MOB_REGEN 1\n1\tBat\t-\t10\t-\n1\tBoss\t01001001\t5%\t2:01001002-01001003+1:01001004-01001005\n";
        let rows = parse(ok, &known()).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1].amount, Amount::Percent(5));
        for bad in [
            "FFXI_MOB_REGEN 2\n1\tBat\t-\t10\t-\n",
            "FFXI_MOB_REGEN 1\n",
            "FFXI_MOB_REGEN 1\n1\tBat\t-\t10\n",
            "FFXI_MOB_REGEN 1\n0\tBat\t-\t10\t-\n",
            "FFXI_MOB_REGEN 1\n1\tCrab\t-\t10\t-\n",
            "FFXI_MOB_REGEN 1\n1\tBat\t-\t0\t-\n",
            "FFXI_MOB_REGEN 1\n1\tBat\t-\t10000\t-\n",
            "FFXI_MOB_REGEN 1\n1\tBat\t-\t101%\t-\n",
            "FFXI_MOB_REGEN 1\n1\tBat\t-\tx\t-\n",
            "FFXI_MOB_REGEN 1\n1\tBat\t-\t10\t-\n1\tBat\t-\t20\t-\n",
            "FFXI_MOB_REGEN 1\n1\tBat\t01001001\t10\t-\n",
            "FFXI_MOB_REGEN 1\n2\tBoss\t01001001\t10\t-\n",
            "FFXI_MOB_REGEN 1\n1\tBoss\t0100100\t10\t-\n",
            "FFXI_MOB_REGEN 1\n1\tBoss\t01001001\t10\t3:01001002-01001003\n",
            "FFXI_MOB_REGEN 1\n1\tBoss\t01001001\t10\t1:01001002-01001009\n",
            "FFXI_MOB_REGEN 1\n1\tBoss\t01001001\t10\t1:01001003-01001002\n",
            "FFXI_MOB_REGEN 1\n1\tBoss\t01001001\t10\t1:01001002-01001003+1:01001003-01001004\n",
            "FFXI_MOB_REGEN 1\n1\tBoss\t01001001\t10\t0:01001002-01001003\n",
            "FFXI_MOB_REGEN 1\n1\tBoss\t01001001\t10\t01001002-01001003\n",
            "FFXI_MOB_REGEN 1\n1\t Bat\t-\t10\t-\n",
        ] {
            assert!(parse(bad, &known()).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn jailer_of_loves_regen_ends_after_nine_of_each_minion_and_returns_with_his_fall() {
        let mut s = Session::default();
        assert_eq!(s.regen(JAILER, 9600, 100), 260);
        for i in 0..9 {
            s.fell(XZOMIT + i);
        }
        for i in 0..8 {
            s.fell(HPEMDE + i);
        }
        assert_eq!(s.counted(JAILER), vec![9, 8]);
        assert!(!s.cut(JAILER));
        assert_eq!(s.regen(JAILER, 9600, 100), 260);
        s.fell(HPEMDE + 8);
        assert!(s.cut(JAILER));
        assert_eq!(s.regen(JAILER, 9600, 100), 0);
        // His fall clears the count: the next Jailer starts with his regen.
        s.fell(JAILER);
        assert_eq!(s.counted(JAILER), vec![0, 0]);
        assert_eq!(s.regen(JAILER, 9600, 100), 260);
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
        assert!(s.tick(0, &[seen(id, 1000, 3000)]).is_empty());
        assert!(s.tick(1, &[]).is_empty());
        assert_eq!(s.resting(id), Some(1000));
        for now in 2..601 {
            s.tick(now, &[]);
        }
        assert_eq!(s.resting(id), Some(1000));
        s.tick(601, &[]);
        assert_eq!(s.resting(id), Some(1300));
        for now in 602..=1201 {
            s.tick(now, &[]);
        }
        assert_eq!(s.resting(id), Some(1600));
        // Fighting again: it fights at 1600.
        assert_eq!(s.tick(1202, &[seen(id, 3000, 3000)]), vec![(id, 1600)]);
        assert_eq!(s.resting(id), None);
        // Out again at 2000 HP: whole after seven rests (70 seconds), then
        // forgotten.
        s.tick(1203, &[seen(id, 2000, 3000)]);
        s.tick(1204, &[]);
        for now in 1205..=1204 + 3 * REST_TICKS {
            s.tick(now, &[]);
        }
        assert_eq!(s.resting(id), Some(2900));
        for now in 1205 + 3 * REST_TICKS..=1204 + 4 * REST_TICKS {
            s.tick(now, &[]);
        }
        assert_eq!(s.resting(id), None);
        // A fight then begins whole.
        assert!(s.tick(5000, &[seen(id, 3000, 3000)]).is_empty());
    }

    #[test]
    fn a_resting_monster_regains_its_regen_at_each_beat_and_a_fall_ends_its_rest() {
        // Mountain Worm (the notorious one): 1 percent a beat.
        let id = 0x0100_514f;
        let mut s = Session::default();
        s.tick(BEAT_TICKS - 2, &[seen(id, 3000, 6000)]);
        s.tick(BEAT_TICKS - 1, &[]);
        s.tick(BEAT_TICKS, &[]);
        assert_eq!(s.resting(id), Some(3060));
        // A fall: no rest, and a fight after begins whole.
        s.fell(id);
        assert_eq!(s.resting(id), None);
        assert!(s.tick(BEAT_TICKS + 1, &[seen(id, 6000, 6000)]).is_empty());
        // A fight that ends in a fall is no rest either.
        s.tick(BEAT_TICKS + 2, &[seen(id, 50, 6000)]);
        s.fell(id);
        s.tick(BEAT_TICKS + 3, &[]);
        assert_eq!(s.resting(id), None);
        // Nor one seen at no HP.
        s.tick(BEAT_TICKS + 4, &[seen(id, 0, 6000)]);
        s.tick(BEAT_TICKS + 5, &[]);
        assert_eq!(s.resting(id), None);
    }
}
