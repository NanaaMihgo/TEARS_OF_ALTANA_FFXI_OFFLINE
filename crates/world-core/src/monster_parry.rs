//! The monsters that may parry.
//!
//! `content/lsb/mob-parry.tsv` names the monster pools LandSandBoat gives a
//! parry rank (its `mob_pool_mods` CAN_PARRY rows: the Dynamis Vanguard
//! beastmen), with that rank. The rules follow LandSandBoat's (at commit
//! 8b86eb22, a behaviour reference; no code copied): a monster parries only
//! when its pool holds such a rank, its parry skill is the base skill of
//! that rank at its level, and like any defender it must face its attacker
//! and be in its fight. Every other monster (beasts, vermin, the field
//! beastmen) has no parry skill and never parries.
//!
//! ENGINE-AUTHORED: LandSandBoat's ranks 1 to 5 read as the engine's skill
//! grades A+, B, C, D and E (the grades LandSandBoat's base skill takes for
//! them), and the engine's own grade curves give the skill.
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// The table (`content/lsb/mob-parry.tsv`).
pub const SOURCE: &str = include_str!("../content/lsb/mob-parry.tsv");
const MAGIC: &str = "FFXI_MOB_PARRY 1";

/// The engine grade of LandSandBoat's parry rank 1-5.
fn grade(rank: u8) -> Option<&'static str> {
    match rank {
        1 => Some("A+"),
        2 => Some("B"),
        3 => Some("C"),
        4 => Some("D"),
        5 => Some("E"),
        _ => None,
    }
}

fn parse() -> Result<BTreeMap<u32, &'static str>, String> {
    let mut lines = SOURCE.lines().filter(|l| !l.starts_with('#'));
    if lines.next() != Some(MAGIC) {
        return Err("Unknown monster parry table".into());
    }
    let mut out = BTreeMap::new();
    for line in lines.filter(|l| !l.trim().is_empty()) {
        let bad = || format!("Bad monster parry row: {line}");
        let cols: Vec<&str> = line.split('\t').collect();
        let [pool, template, rank] = cols[..] else {
            return Err(bad());
        };
        let pool: u32 = pool.parse().map_err(|_| bad())?;
        if template.is_empty() {
            return Err(bad());
        }
        let grade = rank.parse().ok().and_then(grade).ok_or_else(bad)?;
        if out.insert(pool, grade).is_some() {
            return Err(format!("Repeated monster parry pool {pool}"));
        }
    }
    if out.is_empty() {
        return Err("Empty monster parry table".into());
    }
    Ok(out)
}

fn table() -> Result<&'static BTreeMap<u32, &'static str>, String> {
    static DATA: OnceLock<Result<BTreeMap<u32, &'static str>, String>> = OnceLock::new();
    DATA.get_or_init(parse).as_ref().map_err(Clone::clone)
}

/// Checks the table at start-up.
pub fn validate_definition() -> Result<(), String> {
    table().map(|_| ())
}

/// The parry grade of LandSandBoat pool `pool`, if its monsters may parry.
pub fn pool_grade(pool: u32) -> Option<&'static str> {
    table().ok()?.get(&pool).copied()
}

/// The LandSandBoat pool of the monster with owned id `id`: a field spawn's
/// or a Dynamis monster's.
fn pool_of(id: u32) -> Option<u32> {
    let t = crate::lsb_mobs::tables().ok()?;
    if let Some(point) = crate::field_spawns::spawn(id)
        .and_then(|s| s.lsb)
        .and_then(|l| t.spawn(l))
    {
        return t.pool(point).map(|p| p.pool);
    }
    let m = crate::dynamis_spawns::mob(id)?;
    t.groups.get(&(m.zone, m.template.clone())).map(|g| g.pool)
}

/// The parry grade of the monster with owned id `id`; `None` when it has
/// no parry rank and so never parries.
pub fn grade_of(id: u32) -> Option<&'static str> {
    pool_of(id).and_then(pool_grade)
}

/// Its parry skill at `level`, 0 when it never parries.
pub fn skill(id: u32, level: u8) -> u16 {
    grade_of(id).map_or(0, |g| crate::melee_skills::grade_cap(g, level))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monster_parry_table_parses_and_names_lsb_pools() {
        validate_definition().unwrap();
        let t = table().unwrap();
        assert_eq!(t.len(), 40);
        // Every listed pool is one LandSandBoat's pool table holds.
        let lsb = crate::lsb_mobs::tables().unwrap();
        for pool in t.keys() {
            assert!(
                lsb.pools.keys().any(|(p, _)| p == pool),
                "pool {pool} is not in mob-pools.tsv"
            );
        }
        assert_eq!(pool_grade(4136), Some("C"));
        assert_eq!(pool_grade(1), None);
    }

    #[test]
    fn only_a_listed_pools_monsters_have_a_parry_skill() {
        let lsb = crate::lsb_mobs::tables().unwrap();
        let mut armed = 0;
        let mut unarmed = 0;
        for s in crate::field_spawns::table().unwrap() {
            let Some(pool) = s.lsb.and_then(|l| lsb.spawn(l)).and_then(|p| lsb.pool(p)) else {
                continue;
            };
            let listed = pool_grade(pool.pool).is_some();
            assert_eq!(grade_of(s.id).is_some(), listed, "{}", s.name);
            assert_eq!(skill(s.id, 75) > 0, listed, "{}", s.name);
            if listed {
                armed += 1;
            } else {
                unarmed += 1;
            }
        }
        assert!(armed > 0, "the Dynamis Vanguard parry");
        assert!(unarmed > armed, "most monsters never parry");
        // An id no table knows has no parry.
        assert_eq!(grade_of(0), None);
        assert_eq!(skill(0, 75), 0);
    }
}
