//! Lists the cast of the zone events that has no body to draw.
//!
//! `event_cast_audit <events.cache> [--all]` reads a build's event cache and
//! prints, for every zone, each entity its events name that
//! `asset_cache::cast_models` finds no body for:
//!
//! `UNRESOLVED <event file> <entity id> <name> <why> events <count> [first ids]`
//!
//! `why` is `no-rig:<model>` (the model is known, no table row reads its
//! file) or `unknown` (no table says what it looks like). The game draws
//! nothing for these. Doors, markers and unnamed entities have no body in
//! the original either and are only counted. With `--all` every named entity
//! is printed with what draws it. The last lines are the totals. Writes no
//! file.

use asset_cache::cast_models::{Cast, Tables};
use std::collections::{BTreeMap, BTreeSet};

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let all = args.iter().any(|a| a == "--all");
    let path = args
        .iter()
        .find(|a| !a.starts_with("--"))
        .ok_or("usage: event_cast_audit <events.cache> [--all]")?;
    let events = asset_cache::events::read(std::path::Path::new(path))?;
    let tables = Tables::load()?;
    let mut totals: BTreeMap<&str, usize> = BTreeMap::new();
    for (file, zone) in &events.zones {
        let mut cast: BTreeMap<u32, Vec<u16>> = BTreeMap::new();
        let ids: BTreeSet<u16> = zone
            .data
            .script
            .blocks
            .iter()
            .flat_map(|b| b.entries.iter().map(|e| e.id))
            .filter(|e| *e != 0xffff)
            .collect();
        for event in ids {
            for id in zone.data.participants(event) {
                cast.entry(id).or_default().push(event);
            }
        }
        for (id, events) in cast {
            let name = zone.names.get(&id).map_or("", |n| n.trim());
            let (total, why) = match tables.cast(id, name) {
                Cast::Rig(rows) => (
                    "own rig",
                    format!(
                        "rig:{:?}:{}",
                        rows[0].0,
                        rows[0].1.model.map_or("-".into(), |m| m.to_string())
                    ),
                ),
                Cast::Dressed => ("dressed body", "dressed".into()),
                Cast::Bodiless => ("door or marker", "bodiless".into()),
                Cast::Unknown if matches!(name, "" | "???") => ("unnamed", "unnamed".into()),
                Cast::NoRig(model) => ("unresolved: no rig", format!("no-rig:{model}")),
                Cast::Unknown => ("unresolved: unknown", "unknown".into()),
            };
            *totals.entry(total).or_default() += 1;
            let unresolved = total.starts_with("unresolved");
            if unresolved || all {
                println!(
                    "{} {file} {id:#010x} {name:?} {why} events {} {:?}",
                    if unresolved { "UNRESOLVED" } else { "CAST" },
                    events.len(),
                    &events[..events.len().min(8)]
                );
            }
        }
    }
    for (what, count) in totals {
        println!("TOTAL {what}: {count}");
    }
    Ok(())
}
