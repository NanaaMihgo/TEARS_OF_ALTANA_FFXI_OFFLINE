//! Packager r6 step 2: event inputs for a packaged catalog.
//!
//! `bake_package_events census <owned-root> <catalog> <events.cache>` reports,
//! for the catalog's zones and the scenes packaged play triggers
//! (`supported_scenes`: openings and served nation-mission events):
//! - the zones with and without event data in the cache;
//! - the scenes whose strict provider plan is complete (certification
//!   candidates) and why each other scene is not;
//! - the PC and creature actors the candidates need.
//!
//! `census` is read-only. `bake <owned-root> <catalog> <events.cache> <NEW out
//! dir>` additionally writes, into a new directory:
//! - `scenes.providers`, the union strict provider cache of every candidate
//!   (`FFXI_EVENT_MOTIONS`);
//! - `runs.tsv`, one certification run per candidate: `zone event campaign
//!   params` (`-` = the zone-only opening form);
//! - `census.txt`, the counts and reasons above.
//!
//! Only candidates that later pass their certification run may enter the
//! packaged `FFXI_EVENT_STRICT_SCENES` list.
use asset_cache::original_emote::event_motion::{
    catalog::{Plan, Scene},
    event_creature_rig,
};
use formats::client_profile::{compat_line, CompatStatus};
use std::collections::BTreeSet;
use std::path::Path;

fn catalog_zones(catalog: &Path) -> Result<BTreeSet<u32>, String> {
    let mut zones = BTreeSet::new();
    for choice in viewer::area_catalog::read(catalog)? {
        let Some(paths) = choice.area_paths() else {
            continue;
        };
        let area = asset_cache::area::read(Path::new(&paths.population))?;
        zones.insert(u32::from(area.binding().area_ordinal));
    }
    Ok(zones)
}

/// The host's event parameters for a served mission scene: the triggering
/// step's params, or zeros for a reminder.
fn mission_params(scene: Scene) -> [i32; 8] {
    // re777: a San d'Oria mission scene runs with the parameters the host
    // sends (the mission list shows the offered mission).
    if let Some((_, _, params)) = world_core::sandoria_events::scenes()
        .into_iter()
        .find(|(z, e, _)| u32::from(*z) == scene.zone && *e == scene.event)
    {
        return params;
    }
    // re789: a Rise of the Zilart scene runs with the parameters the host
    // sends (ZM1's full-cutscene form).
    if let Some((_, _, params)) = world_core::zilart_events::scenes()
        .into_iter()
        .find(|(z, e, _)| u32::from(*z) == scene.zone && *e == scene.event)
    {
        return params;
    }
    // A Chains of Promathia scene runs with the parameters the host sends
    // (a San d'Orian's, where the nation changes them).
    // And a Treasures of Aht Urhgan scene.
    if let Some((_, _, params)) = world_core::promathia_events::scenes()
        .into_iter()
        .chain(world_core::aht_urhgan_events::scenes())
        // A Crystalline Prophecy's scenes.
        .chain(world_core::acp::scenes())
        // A Shantotto Ascension's scenes.
        .chain(world_core::asa::scenes())
        // Rhapsodies of Vana'diel's scenes.
        .chain(world_core::rov::scenes())
        .find(|(z, e, _)| u32::from(*z) == scene.zone && *e == scene.event)
    {
        return params;
    }
    // re797: a maw scene runs with the parameters the host sends (mission
    // 1's event 500 takes the maw's bit slot).
    if let Some((_, _, params)) = world_core::shadowreign::scenes()
        .into_iter()
        // re803: Abyssea's maw, surveyor, conflux and Joachim scenes.
        .chain(world_core::abyssea::scenes())
        .find(|(z, e, _)| u32::from(*z) == scene.zone && *e == scene.event)
    {
        return params;
    }
    // re802: a Crystal War quest scene runs with the parameters the host
    // sends (Miah Riyuh's 104 takes the doors sealed so far).
    if let Some((_, _, params)) = world_core::crystal_war::scenes()
        .into_iter()
        .find(|(z, e, _)| u32::from(*z) == scene.zone && *e == scene.event)
    {
        return params;
    }
    for line in world_core::nation_events::LINES
        .iter()
        .filter(|line| world_core::nation_events::served(line))
    {
        for step in line.steps {
            if let world_core::nation_events::Trigger::Talk(talks) = step.trigger {
                if talks
                    .iter()
                    .any(|t| u32::from(t.npc.zone) == scene.zone && t.event == scene.event)
                {
                    return step.params;
                }
            }
        }
    }
    [0; 8]
}

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let (mode, root, catalog, events, out) = match args.as_slice() {
        [m, r, c, e] if m == "census" => (m, r, c, e, None),
        [m, r, c, e, o] if m == "bake" => (m, r, c, e, Some(Path::new(o))),
        _ => {
            return Err("Use: bake_package_events census|bake <owned-root> <catalog> <events.cache> [<NEW out dir>]".into())
        }
    };
    let _ = mode;
    let mut report = String::new();
    macro_rules! say {
        ($($t:tt)*) => {{ let line = format!($($t)*); println!("{line}"); report.push_str(&line); report.push('\n'); }};
    }
    let zones = catalog_zones(Path::new(catalog))?;
    let events = asset_cache::events::read(Path::new(events))?;
    let (with, without): (Vec<u32>, Vec<u32>) =
        zones.iter().partition(|z| events.zone(**z).is_some());
    say!(
        "catalog zones {}: {} with event data in the cache, {} without",
        zones.len(),
        with.len(),
        without.len()
    );
    say!("zones without event data: {without:?}");
    let scenes: Vec<Scene> =
        asset_cache::original_emote::event_motion::catalog::supported_scenes(&events, &[])
            .into_iter()
            // A second event table's scene plays in its zone (Whitegate's 1000).
            .filter(|s| zones.contains(&formats::event::table_zone(s.zone)))
            .collect();
    let mut candidates = Vec::new();
    let mut reasons = std::collections::BTreeMap::<String, usize>::new();
    // re777: which served scenes are not candidates, and why (per scene).
    let mut refused = Vec::new();
    let (mut pc, mut creatures) = (BTreeSet::new(), BTreeSet::new());
    let mut converts = std::collections::BTreeMap::<u32, bool>::new();
    for scene in &scenes {
        if events.zone(scene.zone).is_none() {
            *reasons
                .entry("zone absent from events cache".into())
                .or_default() += 1;
            continue;
        }
        match Plan::build(&events, &[*scene]) {
            Ok(plan)
                if plan.unavailable.is_empty()
                    && plan.census.incomplete.is_empty()
                    && !plan.player_required =>
            {
                // A creature rig this install cannot give at all (its model
                // file no longer converts): the scene is not a candidate.
                let broken: Vec<u32> = plan
                    .creature_actors
                    .iter()
                    .copied()
                    .filter(|&actor| {
                        !*converts.entry(actor).or_insert_with(|| {
                            match event_creature_rig(Path::new(root), &events, actor) {
                                Ok(_) => true,
                                Err(error) => {
                                    eprintln!(
                                        "{}",
                                        compat_line(
                                            "event-rig",
                                            &format!("entity:{actor:08x}"),
                                            CompatStatus::Off,
                                            &format!(
                                                "its model does not convert on your install \
                                                 ({error}); the scenes it plays in are left out"
                                            ),
                                        )
                                    );
                                    false
                                }
                            }
                        })
                    })
                    .collect();
                if !broken.is_empty() {
                    let why = "creature rig does not convert".to_string();
                    refused.push(format!(
                        "  {}/{}: {why} {broken:08x?}",
                        scene.zone, scene.event
                    ));
                    *reasons.entry(why).or_default() += 1;
                    continue;
                }
                pc.extend(plan.pc_actors.iter().copied());
                creatures.extend(plan.creature_actors.iter().copied());
                candidates.push(*scene);
            }
            Ok(plan) => {
                let why = if plan.player_required {
                    "own-player named work".to_string()
                } else if !plan.census.incomplete.is_empty() {
                    "incomplete traversal (dynamic switch etc.)".to_string()
                } else {
                    "unmapped actor provider".to_string()
                };
                refused.push(format!(
                    "  {}/{}: {why} {:?}",
                    scene.zone, scene.event, plan.unavailable
                ));
                *reasons.entry(why).or_default() += 1;
            }
            Err(error) => *reasons.entry(format!("plan error: {error}")).or_default() += 1,
        }
    }
    say!(
        "served scenes in catalog zones {}: {} certification candidates",
        scenes.len(),
        candidates.len()
    );
    for (why, n) in &reasons {
        say!("  not a candidate ({n}): {why}");
    }
    for line in &refused {
        say!("{line}");
    }
    say!(
        "candidate actors: {} PC, {} creature {:08x?}",
        pc.len(),
        creatures.len(),
        creatures
    );
    let Some(out) = out else {
        return Ok(());
    };
    std::fs::create_dir(out).map_err(|e| format!("Output must be a new directory: {e}"))?;
    let plan = Plan::build(&events, &candidates)?;
    let cache = plan.bake(Path::new(root), &events, &[])?;
    cache.write_new(&out.join("scenes.providers"))?;
    let summary = cache.report()?;
    say!(
        "wrote scenes.providers: {} PC bindings, {} creature bindings",
        summary.lines().filter(|l| l.starts_with("actor")).count(),
        summary
            .lines()
            .filter(|l| l.starts_with("nonpc actor"))
            .count()
    );
    let mut runs = String::from("# zone\tevent\tcampaign\tparams ('-' = zone-only opening form)\n");
    for scene in &candidates {
        let opening = world_core::opening::OPENINGS
            .iter()
            .any(|o| u32::from(o.zone) == scene.zone && o.event == scene.event);
        let capital = matches!(scene.zone, 230 | 235 | 241);
        let (campaign, params) = if opening && capital {
            let nation = match scene.zone {
                230 => "sandoria",
                235 => "bastok",
                _ => "windurst",
            };
            (nation, "-".to_string())
        } else if opening {
            let p = world_core::opening::params(world_core::jobs::Job::Warrior);
            (
                "sandoria",
                p.iter()
                    .map(|v| v.to_string())
                    .collect::<Vec<_>>()
                    .join(","),
            )
        } else {
            let p = mission_params(*scene);
            (
                "sandoria",
                p.iter()
                    .map(|v| v.to_string())
                    .collect::<Vec<_>>()
                    .join(","),
            )
        };
        runs.push_str(&format!(
            "{}\t{}\t{campaign}\t{params}\n",
            scene.zone, scene.event
        ));
    }
    std::fs::write(out.join("runs.tsv"), runs).map_err(|e| e.to_string())?;
    std::fs::write(out.join("census.txt"), &report).map_err(|e| e.to_string())?;
    say!("wrote runs.tsv ({} runs) and census.txt", candidates.len());
    Ok(())
}
