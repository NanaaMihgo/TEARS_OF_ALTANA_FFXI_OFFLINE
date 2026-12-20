//! Body sizes: how far melee reaches and where a pursuing monster stops.
//!
//! `content/lsb/mob-size.tsv` gives each LandSandBoat monster pool its body
//! (hitbox) size, in tenths of a unit. The rule follows LandSandBoat (at
//! commit 8b86eb22, a behaviour reference; no code copied): melee reaches
//! from one body's surface to the other's, a base of 2.0 units plus the
//! attacker's body size plus the target's; a pursuing monster closes to its
//! reach less 0.4 and stands there. ENGINE-AUTHORED: the engine's melee
//! reaches [`EXTRA_REACH`] farther than that rule (a tester request); the
//! place a pursuer stops is unchanged. The original client measures ranges the
//! same way: it reads each actor's size from the server's updates (one byte,
//! tenths of a unit) and subtracts both sizes from the distance between
//! them. Engine units are the client's world units (the server frame's
//! scale), so a size of `n` tenths is `n / 10` engine units.
//!
//! A player's body size is LandSandBoat's 0.4 for a Hume, Elvaan or Mithra.
//! ENGINE-AUTHORED: every player and party member counts as 0.4 (the engine
//! does not size Tarutaru and Galka apart); a monster with no size in the
//! table (not a LandSandBoat spawn, or a pool without one) counts as
//! [`DEFAULT_BODY`], which keeps the engine's earlier fixed reach of 2.5.
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// The table (`content/lsb/mob-size.tsv`).
pub const SOURCE: &str = include_str!("../content/lsb/mob-size.tsv");
const MAGIC: &str = "FFXI_MOB_SIZE 1";

/// The reach between two bodies' surfaces (LandSandBoat's melee base).
pub const BASE_REACH: f32 = 2.0;
/// A player's (and party member's) body size.
pub const PLAYER_BODY: f32 = 0.4;
/// ENGINE-AUTHORED: a monster without a size in the table.
pub const DEFAULT_BODY: f32 = 0.1;
/// How much nearer than its reach a pursuer closes (LandSandBoat's default
/// target-distance offset).
pub const STOP_OFFSET: f32 = 0.4;
/// ENGINE-AUTHORED (tester request): melee reaches this much farther than
/// LandSandBoat's rule, either way. A pursuing monster still stops where
/// that rule puts it ([`stop_distance`]).
pub const EXTRA_REACH: f32 = 0.5;
/// The reach to a monster without a size of its own (3.0: the engine's
/// earlier fixed melee reach of 2.5 and [`EXTRA_REACH`]).
pub const DEFAULT_REACH: f32 = BASE_REACH + PLAYER_BODY + DEFAULT_BODY + EXTRA_REACH;
/// Where a monster without a size of its own stops ([`stop_distance`]).
pub const DEFAULT_STOP: f32 = DEFAULT_REACH - EXTRA_REACH - STOP_OFFSET;
/// The largest body size the table may hold (25.5 units: one byte).
const MAX_TENTHS: u16 = 255;

fn parse(source: &str) -> Result<BTreeMap<u32, u8>, String> {
    let mut lines = source.lines().filter(|l| !l.starts_with('#'));
    if lines.next() != Some(MAGIC) {
        return Err("Unknown monster size table".into());
    }
    let mut out = BTreeMap::new();
    for line in lines.filter(|l| !l.trim().is_empty()) {
        let bad = || format!("Bad monster size row: {line}");
        let cols: Vec<&str> = line.split('\t').collect();
        let [pool, name, model, hitbox] = cols[..] else {
            return Err(bad());
        };
        let pool: u32 = pool.parse().map_err(|_| bad())?;
        let model: u8 = model.parse().map_err(|_| bad())?;
        let hitbox: u16 = hitbox.parse().map_err(|_| bad())?;
        if name.is_empty() || model > 3 || hitbox == 0 || hitbox > MAX_TENTHS {
            return Err(bad());
        }
        if out.insert(pool, hitbox as u8).is_some() {
            return Err(format!("Repeated monster size pool {pool}"));
        }
    }
    if out.is_empty() {
        return Err("Empty monster size table".into());
    }
    Ok(out)
}

fn table() -> Result<&'static BTreeMap<u32, u8>, String> {
    static DATA: OnceLock<Result<BTreeMap<u32, u8>, String>> = OnceLock::new();
    DATA.get_or_init(|| parse(SOURCE))
        .as_ref()
        .map_err(Clone::clone)
}

/// Checks the table at start-up.
pub fn validate_definition() -> Result<(), String> {
    table().map(|_| ())
}

/// The body size (units) of LandSandBoat pool `pool`, if the table has it.
pub fn pool_body(pool: u32) -> Option<f32> {
    table()
        .ok()?
        .get(&pool)
        .map(|tenths| f32::from(*tenths) / 10.)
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

/// The body size (units) of the monster with owned id `id`.
pub fn body(id: u32) -> f32 {
    pool_of(id).and_then(pool_body).unwrap_or(DEFAULT_BODY)
}

/// How far melee reaches between a player-sized body and the monster `id`
/// (centre to centre), either way.
pub fn melee_reach(id: u32) -> f32 {
    BASE_REACH + PLAYER_BODY + body(id) + EXTRA_REACH
}

/// Where the monster `id` stops when it pursues a player-sized body.
pub fn stop_distance(id: u32) -> f32 {
    melee_reach(id) - EXTRA_REACH - STOP_OFFSET
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monster_size_table_parses_and_names_lsb_pools() {
        validate_definition().unwrap();
        let t = table().unwrap();
        assert!(t.len() > 2000, "{}", t.len());
        let lsb = crate::lsb_mobs::tables().unwrap();
        for pool in t.keys() {
            assert!(
                lsb.pools.keys().any(|(p, _)| p == pool)
                    || lsb.groups.values().any(|g| g.pool == *pool),
                "pool {pool} is not one the engine uses"
            );
        }
        // An unknown pool has no size of its own.
        assert_eq!(pool_body(0), None);
        assert_eq!(body(0), DEFAULT_BODY);
        // The default keeps the earlier fixed reach.
        assert!((melee_reach(0) - 2.5 - EXTRA_REACH).abs() < 1e-6);
        assert!((stop_distance(0) - 2.1).abs() < 1e-6);
        assert!((DEFAULT_STOP - 2.1).abs() < 1e-6);
    }

    #[test]
    fn bigger_bodies_reach_and_stop_farther() {
        let lsb = crate::lsb_mobs::tables().unwrap();
        let sized: Vec<(u32, f32)> = crate::field_spawns::table()
            .unwrap()
            .iter()
            .filter_map(|s| {
                let pool = lsb.pool(lsb.spawn(s.lsb?)?)?.pool;
                pool_body(pool).map(|b| (s.id, b))
            })
            .collect();
        assert!(sized.len() > 1000, "{}", sized.len());
        let (small, small_body) = sized
            .iter()
            .copied()
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap();
        let (big, big_body) = sized
            .iter()
            .copied()
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap();
        assert!(big_body > small_body + 1.);
        assert_eq!(body(small), small_body);
        assert_eq!(body(big), big_body);
        assert!(melee_reach(big) > melee_reach(small) + 1.);
        assert!(
            (melee_reach(big) - (BASE_REACH + PLAYER_BODY + big_body + EXTRA_REACH)).abs() < 1e-6
        );
        assert!(stop_distance(big) > stop_distance(small) + 1.);
        for id in [small, big, 0] {
            assert!((melee_reach(id) - stop_distance(id) - STOP_OFFSET - EXTRA_REACH).abs() < 1e-6);
            assert!(stop_distance(id) < melee_reach(id));
        }
    }

    #[test]
    fn rows_are_refused_when_malformed() {
        let good = format!("{MAGIC}\n# a comment\n1\tX\t1\t12\n");
        assert_eq!(parse(&good).unwrap()[&1], 12);
        for row in [
            "1\tX\t4\t12",
            "1\tX\t1\t0",
            "1\tX\t1\t256",
            "1\t\t1\t12",
            "x\tX\t1\t12",
            "1\tX\t1",
        ] {
            assert!(parse(&format!("{MAGIC}\n{row}\n")).is_err(), "{row}");
        }
        assert!(parse(&format!("{MAGIC}\n1\tX\t1\t12\n1\tY\t1\t13\n")).is_err());
        assert!(parse(&format!("{MAGIC}\n")).is_err());
        assert!(parse("FFXI_MOB_SIZE 2\n1\tX\t1\t12\n").is_err());
    }
}
