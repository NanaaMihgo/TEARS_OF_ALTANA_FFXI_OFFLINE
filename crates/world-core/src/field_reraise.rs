//! Field monsters that rise again where they fell.
//!
//! `content/lsb/mob-reraise.tsv` names the field monsters LandSandBoat
//! raises (its Aern family: Al'Taieu's Ul'aern and Om'aern, the Grand
//! Palace of Hu'Xzoi's Eo'aern and The Garden of Ru'Hmet's Aw'aern) by
//! zone and the name of their field spawn rows (`crate::field_spawns`),
//! each with its reraise rule (`crate::monster_reraise`). The table is
//! read at start-up and refuses a row it does not understand, a repeated
//! row and a row that names no field spawn.
//!
//! [`Rises`] is the session's count: how many times each field monster has
//! risen since it last fell for good, and the rises under way (the tick
//! and the place of the fall). It is never saved: a restore or a new area
//! clears it, and a monster whose rise is lost so stays down for its
//! ordinary respawn. A fall that raises the monster pays its EXP but no
//! drop (LandSandBoat withholds a rising fall's drops); the authority
//! (`authority::field_reraise_actions`) fires no other defeat rule for it
//! (ENGINE-AUTHORED, as a Limbus sector's rising fall).
use crate::monster_reraise::Reraise;
use glam::Vec3;
use std::collections::HashMap;
use std::sync::OnceLock;

/// The table (`content/lsb/mob-reraise.tsv`).
pub const SOURCE: &str = include_str!("../content/lsb/mob-reraise.tsv");

const MAGIC: &str = "FFXI_MOB_RERAISE 1";

/// One row: the field monsters of a name in a zone, and their rule.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub zone: u16,
    pub name: String,
    pub rule: Reraise,
}

/// The rows of `text`. `known` says whether a zone holds field spawns of
/// a name (the field spawn table, or a test's).
fn parse(text: &str, known: impl Fn(u16, &str) -> bool) -> Result<Vec<Row>, String> {
    let mut lines = text.lines();
    if lines.next().map(str::trim_end) != Some(MAGIC) {
        return Err(format!("mob reraise table: expected {MAGIC:?}"));
    }
    let mut rows: Vec<Row> = Vec::new();
    for line in lines {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let bad = |what: &str| format!("mob reraise row {line:?}: {what}");
        let words: Vec<&str> = line.split('\t').collect();
        let [zone, name, times, chance, hp, seconds] = words[..] else {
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
        let rule = Reraise::parse(times, chance, hp, seconds).map_err(|e| bad(&e))?;
        if rows.iter().any(|r| r.zone == zone && r.name == name) {
            return Err(bad("repeated"));
        }
        if !known(zone, name) {
            return Err(bad("no field spawn of that name in that zone"));
        }
        rows.push(Row {
            zone,
            name: name.to_owned(),
            rule,
        });
    }
    if rows.is_empty() {
        return Err("mob reraise table: no rows".into());
    }
    Ok(rows)
}

fn field_spawn_named(zone: u16, name: &str) -> bool {
    crate::field_spawns::zone_spawns(zone).any(|s| s.name == name)
}

/// Every row, in table order.
pub fn rows() -> &'static [Row] {
    static ROWS: OnceLock<Vec<Row>> = OnceLock::new();
    ROWS.get_or_init(|| parse(SOURCE, field_spawn_named).expect("content/lsb/mob-reraise.tsv"))
}

/// Validate the table (start-up).
pub fn validate() -> Result<(), String> {
    parse(SOURCE, field_spawn_named).map(|_| ())
}

/// The reraise rule of field spawn `id`, if its zone and name have one.
pub fn rule(id: u32) -> Option<Reraise> {
    static INDEX: OnceLock<HashMap<(u16, &'static str), Reraise>> = OnceLock::new();
    let index = INDEX.get_or_init(|| {
        rows()
            .iter()
            .map(|r| ((r.zone, r.name.as_str()), r.rule))
            .collect()
    });
    let spawn = crate::field_spawns::spawn(id)?;
    index.get(&(spawn.zone, spawn.name.as_str())).copied()
}

/// The most field monsters the session counts at once (a fall beyond it
/// raises nothing: an area holds at most `area::MAX_ACTORS` actors).
pub const MAX_COUNTED: usize = crate::area::MAX_ACTORS;

/// A field monster's count.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Count {
    id: u32,
    /// Times it rose since it last fell for good.
    risen: u8,
    /// A rise under way: the tick it is due and where it fell.
    due: Option<(u64, Vec3)>,
    /// Its HP share as it rises (percent).
    hp: u8,
}

/// The session's rises (never saved).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rises {
    counts: Vec<Count>,
}

impl Rises {
    /// Monster `id` fell at tick `now` at `at` under `rule`, with `roll`
    /// the caller's draw: `true` when the fall raises it (a rise is then
    /// under way, due after the rule's wait); `false` when it fell for good
    /// (its count is forgotten).
    pub fn fall(&mut self, id: u32, rule: Reraise, roll: u64, now: u64, at: Vec3) -> bool {
        let at_index = self.counts.iter().position(|c| c.id == id);
        let risen = at_index.map_or(0, |i| self.counts[i].risen);
        if !rule.rises(risen, roll) || (at_index.is_none() && self.counts.len() >= MAX_COUNTED) {
            if let Some(i) = at_index {
                self.counts.swap_remove(i);
            }
            return false;
        }
        let due = Some((now + u64::from(rule.delay_ticks()), at));
        match at_index {
            Some(i) => {
                self.counts[i].due = due;
                self.counts[i].hp = rule.hp;
            }
            None => self.counts.push(Count {
                id,
                risen,
                due,
                hp: rule.hp,
            }),
        }
        true
    }
    /// Whether a rise of `id` is under way.
    pub fn rising(&self, id: u32) -> bool {
        self.counts.iter().any(|c| c.id == id && c.due.is_some())
    }
    /// How many times `id` has risen since it last fell for good.
    pub fn risen(&self, id: u32) -> u8 {
        self.counts
            .iter()
            .find(|c| c.id == id)
            .map_or(0, |c| c.risen)
    }
    /// The rises due by tick `now`: each monster's id, where it fell and
    /// its HP share.
    pub fn due(&self, now: u64) -> Vec<(u32, Vec3, u8)> {
        self.counts
            .iter()
            .filter_map(|c| match c.due {
                Some((tick, at)) if tick <= now => Some((c.id, at, c.hp)),
                _ => None,
            })
            .collect()
    }
    /// `id` rose: one more rise counts and none is under way.
    pub fn rose(&mut self, id: u32) {
        if let Some(c) = self
            .counts
            .iter_mut()
            .find(|c| c.id == id && c.due.is_some())
        {
            c.due = None;
            c.risen = c.risen.saturating_add(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = "FFXI_MOB_RERAISE 1\n# a comment\n";

    fn known(zone: u16, name: &str) -> bool {
        zone == 33 && ["Ul'aern", "Om'aern"].contains(&name)
    }

    fn aern() -> Reraise {
        Reraise::parse("1", "40", "100", "12").unwrap()
    }

    #[test]
    fn the_table_reads_and_names_the_field_aern() {
        validate().unwrap();
        let names: Vec<(u16, &str)> = rows().iter().map(|r| (r.zone, r.name.as_str())).collect();
        assert_eq!(
            names,
            [
                (33, "Ul'aern"),
                (33, "Om'aern"),
                (34, "Eo'aern"),
                (35, "Aw'aern")
            ]
        );
        assert!(rows().iter().all(|r| r.rule == aern()));
        // Every field spawn of those names has the rule; others none.
        let table = crate::field_spawns::table().unwrap();
        let mut with = 0;
        for s in table {
            let named = rows().iter().any(|r| r.zone == s.zone && r.name == s.name);
            assert_eq!(rule(s.id).is_some(), named, "{:#010x}", s.id);
            with += usize::from(named);
        }
        assert_eq!(with, 15 + 89 + 92 + 63);
        assert_eq!(rule(0x0102_0000), None);
    }

    #[test]
    fn a_row_parses() {
        let rows = parse(&format!("{HEAD}33\tOm'aern\t2\t50\t60\t9\n"), known).unwrap();
        assert_eq!(
            rows,
            [Row {
                zone: 33,
                name: "Om'aern".into(),
                rule: Reraise {
                    times: 2,
                    chance: 50,
                    hp: 60,
                    seconds: 9
                }
            }]
        );
    }

    #[test]
    fn a_malformed_table_is_refused() {
        // No magic, another version, no rows.
        assert!(parse("33\tOm'aern\t1\t40\t100\t12\n", known).is_err());
        assert!(parse("FFXI_MOB_RERAISE 2\n33\tOm'aern\t1\t40\t100\t12\n", known).is_err());
        assert!(parse(HEAD, known).is_err());
        for row in [
            // Too few and too many columns.
            "33\tOm'aern\t1\t40\t100",
            "33\tOm'aern\t1\t40\t100\t12\t1",
            "33 Om'aern 1 40 100 12",
            // A bad zone.
            "0\tOm'aern\t1\t40\t100\t12",
            "x\tOm'aern\t1\t40\t100\t12",
            "70000\tOm'aern\t1\t40\t100\t12",
            // A bad name: empty, padded, unknown, in another zone.
            "33\t\t1\t40\t100\t12",
            "33\t Om'aern\t1\t40\t100\t12",
            "33\tAw'aern\t1\t40\t100\t12",
            "35\tOm'aern\t1\t40\t100\t12",
            // A bad rule.
            "33\tOm'aern\t0\t40\t100\t12",
            "33\tOm'aern\t1\t0\t100\t12",
            "33\tOm'aern\t1\t40\t101\t12",
            "33\tOm'aern\t1\t40\t100\t601",
            "33\tOm'aern\t1\t40\t100\tx",
        ] {
            assert!(parse(&format!("{HEAD}{row}\n"), known).is_err(), "{row}");
        }
        // A repeated row.
        let row = "33\tOm'aern\t1\t40\t100\t12\n";
        assert!(parse(&format!("{HEAD}{row}{row}"), known).is_err());
    }

    #[test]
    fn a_fall_rises_while_its_rises_last_then_falls_for_good() {
        let at = Vec3::new(1., 2., 3.);
        let mut r = Rises::default();
        // A roll over the chance: it falls for good.
        assert!(!r.fall(7, aern(), 40, 100, at));
        assert!(!r.rising(7));
        // Under it: a rise is due 12 seconds later, where it fell.
        assert!(r.fall(7, aern(), 39, 100, at));
        assert!(r.rising(7));
        assert!(r.due(100 + 12 * 60 - 1).is_empty());
        assert_eq!(r.due(100 + 12 * 60), [(7, at, 100)]);
        r.rose(7);
        assert!(!r.rising(7));
        assert_eq!(r.risen(7), 1);
        assert!(r.due(u64::MAX).is_empty());
        // Its one rise spent: the next fall is for good and forgets it.
        assert!(!r.fall(7, aern(), 0, 2000, at));
        assert_eq!(r.risen(7), 0);
        assert_eq!(r, Rises::default());
        // Once fallen for good it may rise again in its next life.
        assert!(r.fall(7, aern(), 0, 3000, at));
        // Another monster counts apart.
        assert!(r.fall(8, aern(), 0, 3000, at));
        assert_eq!(r.due(u64::MAX).len(), 2);
    }

    #[test]
    fn the_count_is_bounded() {
        let mut r = Rises::default();
        for id in 0..MAX_COUNTED as u32 {
            assert!(r.fall(id, aern(), 0, 0, Vec3::ZERO));
        }
        assert!(!r.fall(u32::MAX, aern(), 0, 0, Vec3::ZERO));
        assert!(!r.rising(u32::MAX));
    }
}
