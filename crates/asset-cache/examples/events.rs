//! Private zone event cache (`FFXIEVNT`, Gates E1/E2): bake from the owned
//! install, or check a baked cache. Private outputs only.
//!
//! `events bake <FINAL FANTASY XI> <exclusive-private-output> [zone...]`
//! (default: the nine starting-city zones) | `events check <cache>`
use asset_cache::events;
use std::path::Path;

fn guard(output: &Path, root: &Path) -> Result<(), String> {
    let parent = output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let root = root.canonicalize().map_err(|e| e.to_string())?;
    if parent.starts_with(repo)
        || parent.starts_with(&root)
        || parent
            .ancestors()
            .any(|p| p.join("FTABLE.DAT").is_file() && p.join("VTABLE.DAT").is_file())
        || std::env::var_os("FFXI_DATA_DIR")
            .and_then(|p| std::fs::canonicalize(p).ok())
            .is_some_and(|p| parent.starts_with(p))
    {
        return Err(
            "Event cache output must be outside the repository and owned installation.".into(),
        );
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    let loaded = match a.first().map(String::as_str) {
        Some("bake") if a.len() >= 3 => {
            let root = Path::new(&a[1]);
            let out = Path::new(&a[2]);
            guard(out, root)?;
            let zones: Vec<u32> = if a.len() > 3 {
                a[3..]
                    .iter()
                    .map(|z| z.parse().map_err(|_| format!("bad zone {z}")))
                    .collect::<Result<_, _>>()?
            } else {
                events::CITY_ZONES.to_vec()
            };
            let cache = events::bake(root, &zones)?;
            events::write(out, &cache)?;
            events::read(out)?
        }
        Some("check") if a.len() == 2 => events::read(Path::new(&a[1]))?,
        _ => return Err(
            "events bake <FINAL FANTASY XI> <exclusive-private-output> [zone...] | check <cache>"
                .into(),
        ),
    };
    let effects = loaded
        .zones
        .values()
        .next()
        .map_or(0, |z| z.data.effects.len());
    for (zone, z) in &loaded.zones {
        let opening = world_core::opening::event_for_zone(*zone);
        println!(
            "zone {zone}: {} blocks, {} messages, {} names; opening {:?} joins {} blocks",
            z.data.script.blocks.len(),
            z.data.messages.len(),
            z.names.len(),
            opening,
            opening.map_or(0, |e| z.data.joining(e).len())
        );
    }
    let items = loaded
        .zones
        .values()
        .next()
        .map_or(0, |z| z.data.items.len());
    println!(
        "PASS events: zones={} effects={effects} motions={} items={items}; owned event scripts, English messages, entity names, constant-index effect files, event motion files and message item names, re-parsed",
        loaded.zones.len(),
        loaded.motions.len()
    );
    Ok(())
}
