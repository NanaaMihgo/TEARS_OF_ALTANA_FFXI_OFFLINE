//! Weapon skill points: what a Vigil weapon gathers before Unlocking a
//! Myth teaches its mythic weapon skill (`content/lsb/vigil-weapons.tsv`,
//! LandSandBoat's `UnlockingAMyth`, `item_weapon.unlock_points` and
//! `ADDS_WEAPONSKILL`; read as a behaviour reference, no code copied).
//!
//! **Crediting** (LandSandBoat's `CCharEntity::OnWeaponSkillFinished` and
//! `charutils::AddWeaponSkillPoints`, `map.WS_POINTS_BASE` 5 and
//! `WS_POINTS_SKILLCHAIN` 2): a weapon skill whose first hit lands on a
//! monster that does not check "Too weak" adds [`BASE`] points to the
//! weapon that made it (the main hand's, or the ranged slot's for an
//! archery or marksmanship skill), and [`PER_CHAIN_LEVEL`] more per level
//! of a skillchain it closes; the weapon stops at its count ([`Row::wsp`],
//! 250). ENGINE: "Too weak" is the engine's own check (four or more levels
//! below, `aggro::too_weak`), where LandSandBoat reads its experience
//! table; the MP weapon skills (Starlight, Moonlight, Energy Steal and
//! Drain) and a pet's or automaton's weapon skills add none.
//!
//! **Per weapon.** LandSandBoat keeps the points on the item itself. The
//! Vigil weapons are RARE (one of each at a time, `Item::stars_rare`), so
//! the engine keeps them per weapon: one count per row of the table. A
//! weapon thrown away loses its points (the item is gone).
//!
//! A full weapon is *unlocked*: worn, it lets its job use its weapon skill
//! (LandSandBoat's `BuildingCharWeaponSkills`), and Zalsuhm takes it for
//! Unlocking a Myth.
//!
//! Kept beside the save (`world_host::weapon_points`, `.wsp`).
use crate::inventory::Item;
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/lsb/vigil-weapons.tsv");

/// The points a landed weapon skill adds (LandSandBoat `WS_POINTS_BASE`).
pub const BASE: u16 = 5;
/// The points added per level of a skillchain it closes
/// (`WS_POINTS_SKILLCHAIN`).
pub const PER_CHAIN_LEVEL: u16 = 2;
/// One row per job.
pub const ROWS: usize = 20;
/// The size of [`Record::encode`].
pub const RECORD_SIZE: usize = 4 + 8 + ROWS * 2 + 4;
const MAGIC: &[u8; 4] = b"WSP1";

/// One Vigil weapon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    /// The job (retail number, 1 Warrior .. 20 Scholar).
    pub job: u8,
    /// Its Unlocking a Myth quest (Jeuno log).
    pub quest: u16,
    pub item: Item,
    /// The weapon skill it adds when unlocked and the quest teaches.
    pub ws: u16,
    /// The points it gathers before it is unlocked.
    pub wsp: u16,
}

/// The Jeuno quest log (LandSandBoat `xi.questLog.JEUNO`).
pub const JEUNO_LOG: u8 = 3;

fn parse(source: &str) -> Result<Vec<Row>, String> {
    let mut lines = source
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'));
    if lines.next() != Some("job\tquest\titem\tws\twsp") {
        return Err("Invalid Vigil weapon header".into());
    }
    let mut out: Vec<Row> = Vec::new();
    for line in lines {
        let f: Vec<&str> = line.split('\t').collect();
        let n = |i: usize| {
            f.get(i)
                .and_then(|v| v.parse::<u32>().ok())
                .ok_or_else(|| format!("Invalid Vigil weapon row: {line}"))
        };
        if f.len() != 5 {
            return Err(format!("Invalid Vigil weapon row: {line}"));
        }
        let row = Row {
            job: u8::try_from(n(0)?).map_err(|_| "Vigil weapon job")?,
            quest: u16::try_from(n(1)?).map_err(|_| "Vigil weapon quest")?,
            item: Item::decode(n(2)?)?,
            ws: u16::try_from(n(3)?).map_err(|_| "Vigil weapon skill")?,
            wsp: u16::try_from(n(4)?).map_err(|_| "Vigil weapon points")?,
        };
        // Job order, one quest per job after Warrior's 102.
        if usize::from(row.job) != out.len() + 1
            || row.quest != 101 + u16::from(row.job)
            || row.wsp == 0
            || out.iter().any(|r| r.item == row.item || r.ws == row.ws)
        {
            return Err(format!("Invalid Vigil weapon row: {line}"));
        }
        out.push(row);
    }
    if out.len() != ROWS {
        return Err("Vigil weapon rows".into());
    }
    Ok(out)
}

pub fn rows() -> &'static [Row] {
    static TABLE: OnceLock<Vec<Row>> = OnceLock::new();
    TABLE.get_or_init(|| parse(SOURCE).expect("content/lsb/vigil-weapons.tsv"))
}

fn index(item: Item) -> Option<usize> {
    rows().iter().position(|r| r.item == item)
}

/// The Vigil weapon `item`'s row.
pub fn row(item: Item) -> Option<&'static Row> {
    rows().iter().find(|r| r.item == item)
}

/// The row of job `job` (retail number).
pub fn for_job(job: u8) -> Option<&'static Row> {
    rows().iter().find(|r| r.job == job)
}

/// The rows whose weapon skill is `ws`.
pub fn for_ws(ws: u16) -> Option<&'static Row> {
    rows().iter().find(|r| r.ws == ws)
}

/// The points a weapon skill adds: [`BASE`], and [`PER_CHAIN_LEVEL`] per
/// level of the skillchain it closed (0: none).
pub fn earned(chain_level: u8) -> u16 {
    BASE + PER_CHAIN_LEVEL * u16::from(chain_level)
}

/// The rules a saved record was written under.
pub fn identity() -> u64 {
    let mut rule = b"weapon-points-v1:base-5:chain-2-per-level:cap-wsp:".to_vec();
    for r in rows() {
        rule.extend_from_slice(&[r.job]);
        rule.extend_from_slice(&(r.item as u32).to_le_bytes());
        rule.extend_from_slice(&r.wsp.to_le_bytes());
    }
    crate::area::fingerprint(&rule)
}

/// The points each Vigil weapon holds (kept beside the save).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Record {
    points: [u16; ROWS],
}

impl Record {
    pub fn is_default(self) -> bool {
        self == Self::default()
    }
    /// The points `item` holds (0 for a weapon that gathers none).
    pub fn points(self, item: Item) -> u16 {
        index(item).map_or(0, |i| self.points[i])
    }
    /// Whether `item` is a Vigil weapon with all its points.
    pub fn unlocked(self, item: Item) -> bool {
        row(item).is_some_and(|r| self.points(item) >= r.wsp)
    }
    /// Add `points` to `item`, up to its count. Returns the points added.
    pub fn credit(&mut self, item: Item, points: u16) -> u16 {
        let Some(i) = index(item) else {
            return 0;
        };
        let cap = rows()[i].wsp;
        let before = self.points[i];
        self.points[i] = before.saturating_add(points).min(cap);
        self.points[i] - before
    }
    /// `item` is gone: its points with it.
    pub fn clear(&mut self, item: Item) {
        if let Some(i) = index(item) {
            self.points[i] = 0;
        }
    }
    pub fn validate(self) -> Result<(), String> {
        if self.points.iter().zip(rows()).any(|(p, r)| *p > r.wsp) {
            return Err("Invalid weapon skill points".into());
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        b[..4].copy_from_slice(MAGIC);
        b[4..12].copy_from_slice(&identity().to_le_bytes());
        for (i, p) in self.points.iter().enumerate() {
            b[12 + i * 2..14 + i * 2].copy_from_slice(&p.to_le_bytes());
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let b: &[u8; RECORD_SIZE] = b
            .try_into()
            .map_err(|_| "Invalid weapon point record extent")?;
        if &b[..4] != MAGIC
            || u64::from_le_bytes(b[4..12].try_into().unwrap()) != identity()
            || b[RECORD_SIZE - 4..] != [0; 4]
        {
            return Err("Invalid weapon point record rules/header".into());
        }
        let mut out = Self::default();
        for (i, p) in out.points.iter_mut().enumerate() {
            *p = u16::from_le_bytes([b[12 + i * 2], b[13 + i * 2]]);
        }
        out.validate()?;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_one_weapon_per_job_matching_the_other_tables() {
        assert_eq!(rows().len(), ROWS);
        for r in rows() {
            // The kept weapons carry the same count (kept-weapons.tsv);
            // the Inferno Claws is an item the save holds.
            match crate::kept_gear::weapon(r.item) {
                Some(w) => assert_eq!(w.wsp, r.wsp, "{:?}", r.item),
                None => assert_eq!(r.item, Item::InfernoClaws),
            }
            // Nyzul Isle drops the same weapon for the job.
            assert_eq!(crate::nyzul::weapon(r.job), Some(r.item as u16));
            // Its weapon skill is a mythic row of that job alone.
            let id = crate::retail_weapon_skills::from_id(r.ws).unwrap();
            let ws = crate::retail_weapon_skills::row(id).unwrap();
            assert_eq!(ws.gate, crate::retail_weapon_skills::Gate::Mythic);
            let job = crate::jobs::Job::decode(r.job).unwrap();
            assert!(ws.permits(job));
            assert_eq!(ws.jobs().count(), 1);
        }
        // Every kept weapon with points is a Vigil weapon.
        for w in crate::kept_gear::weapons().iter().filter(|w| w.wsp > 0) {
            assert!(row(w.item).is_some());
        }
    }

    #[test]
    fn points_are_credited_capped_and_cleared() {
        assert_eq!(earned(0), 5);
        assert_eq!(earned(1), 7);
        assert_eq!(earned(3), 11);
        let mut r = Record::default();
        assert_eq!(r.credit(Item::SturdyAxe, 5), 5);
        assert_eq!(r.points(Item::SturdyAxe), 5);
        assert!(!r.unlocked(Item::SturdyAxe));
        // A weapon that gathers none.
        assert_eq!(r.credit(Item::Elixir, 5), 0);
        for _ in 0..60 {
            r.credit(Item::SturdyAxe, earned(2));
        }
        assert_eq!(r.points(Item::SturdyAxe), 250);
        assert!(r.unlocked(Item::SturdyAxe));
        assert_eq!(r.credit(Item::SturdyAxe, 5), 0);
        r.clear(Item::SturdyAxe);
        assert!(r.is_default());
    }

    #[test]
    fn the_record_round_trips_and_refuses_other_rules() {
        let mut r = Record::default();
        r.credit(Item::SturdyAxe, 250);
        r.credit(Item::InfernoClaws, 42);
        let b = r.encode();
        assert_eq!(Record::decode(&b), Ok(r));
        assert_eq!(
            Record::decode(&Record::default().encode()),
            Ok(Record::default())
        );
        for i in 0..12 {
            let mut bad = b;
            bad[i] ^= 1;
            assert!(Record::decode(&bad).is_err(), "byte {i}");
        }
        let mut over = b;
        over[12..14].copy_from_slice(&251u16.to_le_bytes());
        assert!(Record::decode(&over).is_err());
        let mut tail = b;
        tail[RECORD_SIZE - 1] = 1;
        assert!(Record::decode(&tail).is_err());
        assert!(Record::decode(&b[1..]).is_err());
    }
}
