//! Gate E2 check: which NPCs are still on a generic body, per zone.
//!
//! For every row of an area catalog (`FFXI_AREAS_V1`: name, bundle,
//! population, objective, presentation, …) it lists the figure NPCs the
//! viewer draws as people: population interactables bound to the bundled
//! Hume figure, hostile opponents on the Hume stand-in (Gate F1), session figures (`world_core::session_actors`) and the
//! other-nation scene actors; with an event cache, also the named actors of
//! the nine openings (script objects - unnamed entities, directors, camera
//! markers, home points - are skipped). Each is matched against the NPC look table
//! (`world_core::npc_look`). Prints one line per zone and every NPC still
//! generic; exit status 0 (it is a report, not a gate).
//!
//! `npc_looks <catalog.areas> [<events.cache>]`
use asset_cache::area_presentation::Kind;
use std::collections::BTreeMap;
use std::path::Path;
use world_core::npc_look::{self, Appearance};

/// (entity, name, where the viewer gets it from).
type Listed = (u32, String, &'static str);

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let Some(catalog) = a.first() else {
        return Err("npc_looks <catalog.areas> [<events.cache>]".into());
    };
    let catalog = Path::new(catalog);
    let dir = catalog.parent().unwrap_or(Path::new("."));
    let text = std::fs::read_to_string(catalog).map_err(|e| e.to_string())?;
    // zone → (zone name, [(entity, name, source)])
    let mut zones: BTreeMap<u16, (String, Vec<Listed>)> = BTreeMap::new();
    for line in text.lines().skip(1) {
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() < 5 || f[2] == "-" {
            continue;
        }
        let Ok(area) = asset_cache::area::read(&dir.join(f[2])) else {
            continue;
        };
        let presentation = (f[4] != "-")
            .then(|| asset_cache::area_presentation::read(&dir.join(f[4]), &area).ok())
            .flatten();
        let b = area.binding();
        let entry = zones
            .entry(b.area_ordinal)
            .or_insert_with(|| (f[0].to_string(), Vec::new()));
        let push = |list: &mut Vec<Listed>, id, name: String, from| {
            if !list.iter().any(|(i, _, _)| *i == id) {
                list.push((id, name, from));
            }
        };
        for actor in area.actors() {
            let kind = presentation
                .as_ref()
                .and_then(|p| p.binding(actor.id))
                .map(|b| b.kind);
            if actor.role == world_core::area::Role::Interactable
                && matches!(kind, Some(Kind::BundledHume | Kind::BundledHumeAlternate))
            {
                push(&mut entry.1, actor.id, actor.name.clone(), "population");
            }
            // Gate F1: hostile opponents on the Hume stand-in (Maat, the Ark
            // Angels, …) take the same look table.
            if actor.role == world_core::area::Role::Hostile
                && kind == Some(Kind::BundledHumeHostile)
            {
                push(&mut entry.1, actor.id, actor.name.clone(), "hostile");
            }
        }
        for table in world_core::session_actors::REGISTRY {
            for (actor, kind) in table.actors.iter().zip(table.kinds) {
                if *kind == world_core::session_actors::SessionKind::Figure
                    && actor.scene == b.scene
                    && actor.area == b.area_ordinal
                {
                    push(&mut entry.1, actor.id, actor.name.to_string(), "session");
                }
            }
        }
        for id in world_core::other_nations::scene_actors(b.scene) {
            if area.actor(id).is_none() {
                push(&mut entry.1, id, String::new(), "other-nation");
            }
        }
    }
    if let Some(cache) = a.get(1) {
        let events = asset_cache::events::read(Path::new(cache))?;
        for opening in world_core::opening::OPENINGS {
            let Some(z) = events.zone(opening.zone.into()) else {
                continue;
            };
            let entry = zones
                .entry(opening.zone)
                .or_insert_with(|| (format!("zone {}", opening.zone), Vec::new()));
            for id in z.data.participants(opening.event) {
                let name = z.names.get(&id).cloned().unwrap_or_default();
                if id == formats::event::PLAYER_ACTOR
                    || !entry.1.iter().all(|(i, _, _)| *i != id)
                    || world_core::opening::event_object(&name)
                {
                    continue;
                }
                entry.1.push((id, name, "opening"));
            }
        }
    }
    let (mut authored, mut generic) = (0, 0);
    for (zone, (name, npcs)) in &zones {
        let mut missing = Vec::new();
        let mut here = 0;
        for (id, npc, from) in npcs {
            match npc_look::look(*id).map(|e| e.appearance) {
                Some(Appearance::Body { .. }) => here += 1,
                Some(Appearance::Generic(why)) => {
                    missing.push(format!("{id:#010x} {npc} [{from}]: {why}"))
                }
                None => missing.push(format!("{id:#010x} {npc} [{from}]: no look row")),
            }
        }
        if npcs.is_empty() {
            continue;
        }
        authored += here;
        generic += missing.len();
        println!(
            "{zone:4} {name}: {here} authored, {} generic",
            missing.len()
        );
        for m in missing {
            println!("       {m}");
        }
    }
    println!(
        "TOTAL {authored} NPCs with an authored look, {generic} still generic (table rows: {}, identity {:016x})",
        npc_look::entries().len(),
        npc_look::identity()
    );
    Ok(())
}
