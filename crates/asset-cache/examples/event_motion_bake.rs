//! Bake a strict named-motion provider cache (`FFXI_EVENT_MOTIONS`) for any
//! set of event scenes, so the viewer's `--check-event` / `--verify-event`
//! can run them under the strict named host.
//!
//! `event_motion_bake <events.cache> <NEW out.providers> <zone>/<event>...`
//! with `FFXI_DATA_DIR` naming the owned install. Prints the conservative
//! census, every unavailable actor mapping and traversal obligation, and
//! refuses to write a cache for an incomplete plan.
use asset_cache::original_emote::event_motion::catalog::{Plan, Scene};
use std::path::Path;

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [events, out, scenes @ ..] = args.as_slice() else {
        return Err("Use: event_motion_bake <events.cache> <NEW out> <zone>/<event>...".into());
    };
    if scenes.is_empty() {
        return Err("Name at least one <zone>/<event> scene".into());
    }
    let root = std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR is required")?;
    let events = asset_cache::events::read(Path::new(events))?;
    let scenes = scenes
        .iter()
        .map(|s| {
            let (zone, event) = s.split_once('/').ok_or("Scene must be <zone>/<event>")?;
            Ok(Scene {
                zone: zone.parse().map_err(|_| "Bad zone")?,
                event: event.parse().map_err(|_| "Bad event")?,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let plan = Plan::build(&events, &scenes)?;
    println!(
        "PC actors {}, creature actors {}, own-player required {}",
        plan.pc_actors.len(),
        plan.creature_actors.len(),
        plan.player_required
    );
    for issue in &plan.census.incomplete {
        println!("INCOMPLETE {issue}");
    }
    for issue in &plan.unavailable {
        println!("UNAVAILABLE {issue}");
    }
    let cache = plan.bake(Path::new(&root), &events, &[])?;
    cache.write_new(Path::new(out))?;
    print!("{}", cache.report()?);
    println!("WROTE {out}");
    Ok(())
}
