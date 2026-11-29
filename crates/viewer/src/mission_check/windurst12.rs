//! Isolated continuation of a sealed earned1-1 milestone. The legacy briefing
//! and explicitly selected six-orb route are checked separately; neither uses
//! the East116 arrival shortcut to establish legitimate orb collection.
use super::*;
use std::path::{Path, PathBuf};
use world_core::{key_items::KeyItem, windurst_experiment::Phase};
use world_host::identity::CharacterEntry;
mod charge_route;

fn already_talkable(
    collision: &world_core::collision::CollisionWorld,
    player: Vec3,
    visible: &[world_core::interaction::Npc],
    actor: u32,
) -> bool {
    world_core::interaction::Conversation::nearest(collision, player, visible)
        .is_some_and(|npc| npc.id == actor)
}

pub(super) fn stage(nations: world_core::other_nations::State, wanted: u8) -> Result<(), String> {
    let p = nations.progress(Nation::Windurst);
    if nations.nation() != Some(Nation::Windurst)
        || p.rank() != 0
        || !p.active()
        || p.titled()
        || p.stage() != wanted
    {
        return Err(format!(
            "Expected Windurst active rank1/stage{wanted}, got {p:?}"
        ));
    }
    Ok(())
}

fn trace(host: &mut Host, path: &Path, output: &Path, metres: &mut f32) -> Result<String, String> {
    use std::io::Read;
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|e| e.to_string())?
        .take(256 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    let text = std::str::from_utf8(&bytes).map_err(|e| e.to_string())?;
    let area = host
        .state()
        .area
        .as_ref()
        .ok_or("Trace has no actual area")?;
    let header = text
        .lines()
        .find(|l| l.starts_with("scene="))
        .ok_or("Trace identity missing")?;
    if bytes.len() > 256 * 1024
        || !header
            .split_whitespace()
            .any(|v| v == format!("scene={:016x}", area.binding().scene))
        || !header
            .split_whitespace()
            .any(|v| v == format!("population={:016x}", area.identity()))
    {
        return Err("Walking trace differs from actual scene/population or exceeds bound".into());
    }
    let points = fresh_route::trace_points(&bytes)?;
    let before = host.state().player.distance_walked;
    let distance = host.state().player.position.distance(points[0]);
    if distance > 6. {
        return Err(format!(
            "Trace origin {distance:.2}m away; no setup pose fallback"
        ));
    }
    if distance > 0.25 {
        fresh_route::walk(host, points[0], 0.12, 600)?;
    }
    if host.pending_exit().is_some() {
        return Err("Trace alignment crossed unexpected boundary".into());
    }
    fresh_route::follow_trace(host, &points)?;
    let name = path.file_name().ok_or("Trace filename absent")?;
    std::fs::write(output.join(name), &bytes).map_err(|e| e.to_string())?;
    let walked = host.state().player.distance_walked - before;
    *metres += walked;
    Ok(format!("PASS actual host walk {}: {:.3}m, {} hints, fingerprint{:016x}; no pose assignments or unexpected boundaries",
        path.display(), walked, points.len(), world_host::save::fingerprint(&bytes)))
}

fn cold(
    mut host: Host,
    entry: CharacterEntry,
    areas: &mut Areas,
    root: &Path,
    camera: world_host::save::Camera,
    wanted: u8,
) -> Result<(Host, CharacterEntry), String> {
    stage(host.state().other_nations, wanted)?;
    let before = host.checkpoint();
    let scene = areas.zone(241)?.scene;
    host.save(&SaveStore::new(root, scene), camera)?;
    drop(host);
    drop(entry);
    let (mut host, entry) = areas.continued(root, 241)?;
    if host.checkpoint() != before {
        return Err(format!("Stage{wanted} disk/drop/new Host Continue differs"));
    }
    for _ in 0..60 {
        host.advance(1. / 60.)?;
    }
    let after = host.checkpoint();
    if after.other_nations != before.other_nations
        || after.key_items != before.key_items
        || after.career != before.career
        || after.wallet != before.wallet
        || after.inventory != before.inventory
        || after.windurst_experiment != before.windurst_experiment
    {
        return Err("Mission/rewards changed during sixty post-Continue ticks".into());
    }
    Ok((host, entry))
}

fn owned_talk(
    host: &mut Host,
    events: &asset_cache::events::Events,
    actor: u32,
    event: u16,
    wanted: u8,
) -> Result<String, String> {
    stage(host.state().other_nations, wanted - 1)?;
    let before = host.checkpoint();
    let sequence = host
        .state()
        .battle
        .entries()
        .back()
        .map_or(0, |e| e.sequence + 1);
    if !send(host, Command::Interact)? || host.state().conversation.npc_id() != Some(actor) {
        return Err(format!(
            "Ordinary1-2 interaction refused actor{actor:#x} at{:?}",
            host.state().player.position
        ));
    }
    let cue = host
        .state()
        .battle
        .entries()
        .iter()
        .filter(|e| e.sequence >= sequence)
        .find_map(|e| match e.kind {
            world_core::battle::Kind::MissionCue {
                nation,
                rank,
                step,
                npc,
                advances,
            } if npc == actor => ne::cue(nation, rank, step, npc, advances),
            _ => None,
        })
        .ok_or("Ordinary1-2 talk emitted no owned cue")?;
    if cue.zone != 241
        || cue.event != event
        || cue.nation != Nation::Windurst
        || cue.rank != 1
        || cue.step != wanted
        || !cue.advances
    {
        return Err(format!("Unexpected1-2 cue {cue:?}"));
    }
    let receipt = host.state().windurst_charge_receipt(cue);
    let (work, seconds, pages, speakers) = run_event(events, &cue, host.state())?;
    if pages == 0 || !cue.outcome.accepts(work) {
        return Err("Actual1-2 event did not accept".into());
    }
    if let Some(receipt) = receipt {
        if host.checkpoint() != before
            || send(host, Command::MissionEventResult { played: true, work })?
            || !send(
                host,
                Command::MissionSceneResult {
                    receipt,
                    played: true,
                },
            )?
        {
            return Err("Bound orb briefing did not await its current scene receipt".into());
        }
    } else if cue.outcome != Outcome::Always {
        if host.state().other_nations != before.other_nations
            || !send(host, Command::MissionEventResult { played: true, work })?
        {
            return Err("1-2 acceptance did not await its actual event result".into());
        }
    } else if host.state().mission_pending.is_some() {
        return Err("Existing Always briefing unexpectedly has a pending result".into());
    }
    if !send(host, Command::CloseDialogue)? {
        return Err("1-2 dialogue did not close".into());
    }
    stage(host.state().other_nations, wanted)?;
    let after = host.checkpoint();
    let mut expected = before;
    // Comparison only: these values are never restored/applied to authority.
    expected.other_nations = after.other_nations;
    if wanted == 5 && !expected.key_items.grant(KeyItem::DarkManaOrbs) {
        return Err("Briefing source already carried dark orbs".into());
    }
    if receipt.is_some() {
        use world_core::windurst_charge::{Access, Phase};
        if after.windurst_charge.phase() != Phase::Placing
            || after.windurst_charge.placed() != 0
            || after.windurst_charge.retrieved() != 0
            || after.windurst_charge.access() != Access::Unobtained
        {
            return Err("Current briefing did not establish a fresh six-orb task".into());
        }
        expected.key_items.take(KeyItem::DarkManaOrbs);
        for item in world_core::windurst_charge::DARK_ITEMS {
            if !expected.key_items.grant(item) {
                return Err("Briefing source already carried an individual dark orb".into());
            }
        }
        expected.windurst_charge = after.windurst_charge;
    }
    if after != expected {
        return Err("1-2 talk changed unrelated supplied gameplay state".into());
    }
    let unchanged = host.checkpoint();
    let legacy_repeated = send(host, Command::MissionEventResult { played: true, work })?;
    let receipt_repeated = match receipt {
        Some(receipt) => send(
            host,
            Command::MissionSceneResult {
                receipt,
                played: true,
            },
        )?,
        None => false,
    };
    if legacy_repeated || receipt_repeated || host.checkpoint() != unchanged {
        return Err("Duplicate1-2 event result changed gameplay".into());
    }
    Ok(format!("PASS owned241/{event}: {seconds:.2}s, {pages}pages, work{work}, speakers{speakers:?}; stage{}→{wanted}; {}",
        wanted-1, if receipt.is_some() { "six individual dark orbs granted only by current scene receipt" } else if cue.outcome == Outcome::Always { "existing authored briefing commits at ordinary talk, before presentation; native event-completion timing unproved" } else { "actual pending acceptance result" }))
}

fn run(
    output: &Path,
    source: &Path,
    catalog: &Path,
    connections: &Path,
    walks: [&Path; 3],
    charge: bool,
) -> Result<(), String> {
    let [city, captain, apururu] = walks;
    saved_battlefield::new_fenrir_output(output, source)?;
    horutoto_exports::validate_set(source)?;
    let reported = source.join("reported");
    let manifest = horutoto_exports::Manifest::read(&reported)?;
    let saved = manifest.checked_snapshot(&reported)?;
    stage(saved.other_nations, 3)?;
    if manifest.name != "reported"
        || saved.windurst_experiment.phase() != Phase::Reported
        || saved.career.campaign() != Some(world_core::campaign::Campaign::Windurst)
        || saved.key_items.has(KeyItem::DarkManaOrbs)
        || saved.key_items.has(KeyItem::GlowingManaOrbs)
    {
        return Err("Source must be the unchanged completed native1-1 Windurst milestone".into());
    }
    let events = crate::cutscene::load_events().ok_or("FFXI_EVENTS owned cache required")?;
    for event in [132, 137] {
        if events
            .zone(241)
            .is_none_or(|z| z.data.joining(event).is_empty())
        {
            return Err(format!("Owned241/{event} absent before departure"));
        }
    }
    let choices = crate::area_catalog::read(catalog)?;
    let populations = choices
        .iter()
        .filter_map(|c| c.area_paths())
        .map(|p| asset_cache::area::read(Path::new(&p.population)))
        .collect::<Result<Vec<_>, _>>()?;
    let mut graph = world_host::connections::Graph::read(connections)?
        .with_windurst_experiment_catalog(&populations)?;
    if charge {
        graph = graph.with_windurst_charge_catalog(&populations)?;
    }
    if graph.windurst_experiment_capability()?.is_none() {
        return Err("Complete native1-1 catalog required".into());
    }
    let mut areas = Areas {
        choices,
        by_zone: HashMap::new(),
        graph: Arc::new(graph),
        outfit: false,
    };
    if saved.zone != areas.zone(240)?.scene {
        return Err("Reported source is not in Port Windurst".into());
    }
    std::fs::create_dir(output).map_err(|e| e.to_string())?;
    let root = output.join("profile-copy");
    manifest.copy_profile(&reported, &root)?;
    if !charge && std::env::var_os("FFXI_WINDURST12_GRAPHICAL_EXPORTS").is_some() {
        return Err("Graphical orb exports require the complete selected six-orb route".into());
    }
    let mut exports = if charge {
        windurst12_exports::Exports::configured(source, &root)?
    } else {
        None
    };
    let report = output.join("report.txt");
    let mut notes = vec!["INCOMPLETE isolated Windurst1-2 acceptance/briefing continuation. Source is the sealed reported native1-1 milestone; fingerprints prove byte consistency, not independent authentication of supplied prior earning. No trusted level/gear/party/position grants. Actual host walking and owned headless event execution only; no native orb objective, East-arrival shortcut, graphical fidelity or manual gameplay claim. Earlier roughly8.2km earned route remains a usability burden.".into()];
    let result = (|| -> Result<(), String> {
        let (mut host, mut entry) = areas.continued(&root, 240)?;
        let camera = world_host::save::Camera {
            yaw: saved.yaw,
            pitch: saved.pitch,
            distance: saved.distance,
        };
        // A portable Checkpoint omits camera/world-save fields. Compare the
        // complete generated Snapshot after an immediate ordinary save.
        host.save(&SaveStore::new(&root, saved.zone), camera)?;
        let profile = entry
            .view()
            .profile
            .as_ref()
            .ok_or("Copied character absent")?;
        let roundtrip = world_host::journal::Store::new(&root, profile)?
            .load()?
            .ok_or("Copied character journal absent")?
            .active();
        if roundtrip != saved {
            return Err("Initial copied cold Continue/save changed source snapshot".into());
        }
        // The live distance counter is local to an area. Sum measured segments
        // instead of subtracting counters on opposite sides of a crossing.
        let mut trace_metres = 0.;
        notes.push(trace(
            &mut host,
            &city.join("port-return-full-fine.log"),
            output,
            &mut trace_metres,
        )?);
        fresh_route::cross_to(&mut host, &mut areas, &root, camera, 241)?;
        notes.push(trace(&mut host, captain, output, &mut trace_metres)?);
        fresh_route::near(&mut host, ne::RAKOH_BUUMA.id, &areas.graph)?;
        if let Some(exports) = &mut exports {
            notes.push(exports.save("accept-ready", &mut host, &entry, &root, camera)?);
        }
        notes.push(owned_talk(&mut host, &events, ne::RAKOH_BUUMA.id, 132, 4)?);
        (host, entry) = cold(host, entry, &mut areas, &root, camera, 4)?;
        notes.push(
            "PASS exact stage4 disk/drop/new Host Continue and60tick no reward repeat".into(),
        );
        std::fs::write(&report, notes.join("\n")).map_err(|e| e.to_string())?;
        notes.push(trace(&mut host, apururu, output, &mut trace_metres)?);
        // This trace can already end inside the authority's real2.5m talk
        // range. A second navigation goal at1.5m adds an unrelated failure.
        // Keep the same visible/pages/range/LOS/nearest selector as Interact.
        let state = host.state();
        let visible = state
            .npcs
            .iter()
            .filter(|n| state.npc_visible(n.id))
            .cloned()
            .collect::<Vec<_>>();
        let npc = state
            .npcs
            .iter()
            .find(|n| n.id == ne::APURURU.id)
            .ok_or("Apururu absent after actual walking")?;
        let talkable = already_talkable(
            &state.collision,
            state.player.position,
            &visible,
            ne::APURURU.id,
        );
        notes.push(format!("Actual pre-talk selector: player{:?}, Apururu{:?}, distance{:.3}m, LOS={}, actual_nearest_is_Apururu={talkable}",
            state.player.position,npc.position,state.player.position.distance(npc.position),
            state.collision.segment_hit(state.player.position+Vec3::Y,npc.position+Vec3::Y).is_none()));
        if !talkable {
            fresh_route::near(&mut host, ne::APURURU.id, &areas.graph)?;
        }
        if let Some(exports) = &mut exports {
            notes.push(exports.save("brief-ready", &mut host, &entry, &root, camera)?);
        }
        notes.push(owned_talk(&mut host, &events, ne::APURURU.id, 137, 5)?);
        (host, entry) = cold(host, entry, &mut areas, &root, camera, 5)?;
        notes.push(
            "PASS exact stage5 disk/drop/new Host Continue and60tick no reward repeat".into(),
        );
        let after = host.checkpoint();
        let dark_orbs = if charge {
            after.windurst_charge.used()
                && world_core::windurst_charge::DARK_ITEMS
                    .into_iter()
                    .all(|i| after.key_items.has(i))
                && !after.key_items.has(KeyItem::DarkManaOrbs)
        } else {
            after.key_items.has(KeyItem::DarkManaOrbs) && !after.windurst_charge.used()
        };
        if !dark_orbs
            || after.key_items.has(KeyItem::GlowingManaOrbs)
            || after.windurst_experiment != saved.windurst_experiment
            || after.career != saved.career
            || after.wallet != saved.wallet
            || after.inventory != saved.inventory
            || host.pending_exit().is_some()
        {
            return Err(
                "Continuation changed prior earning or reached the orb objective shortcut".into(),
            );
        }
        notes.push(format!("PASS actual additional trace walking{trace_metres:.3}m, excluding small boundary/local approaches; stopped Woods241/rank1/stage5 with dark orbs only. No orb charging/retrieval, rank reward or further mission advancement."));
        if charge {
            notes[0] = "INCOMPLETE earned Windurst1-2 six-orb continuation from the preserved reported1-1 milestone. Ordinary movement, actual host interactions and owned headless events; no setup grants. Doorway, click homes, event-variant pairing, access consumption and intact-return branch are explicitly authored. This is not graphical/native-rendering or human acceptance.".into();
            std::fs::write(&report, notes.join("\n")).map_err(|e| e.to_string())?;
            charge_route::run(
                host,
                entry,
                charge_route::Context {
                    areas: &mut areas,
                    events: &events,
                    root: &root,
                    output,
                    camera,
                    walks,
                    exports: &mut exports,
                },
                &mut notes,
            )?;
        } else {
            drop(entry);
        }
        Ok(())
    })();
    if manifest.checked_snapshot(&reported)? != saved {
        return Err("Read-only source changed".into());
    }
    horutoto_exports::validate_set(source)?;
    notes.push("PASS source milestone/profile bytes and complete sealed chain unchanged".into());
    if let Err(e) = &result {
        notes.push(format!("FAIL {e}"));
    } else {
        notes[0] = notes[0].replacen("INCOMPLETE", "PASS", 1);
    }
    std::fs::write(&report, notes.join("\n") + "\n").map_err(|e| e.to_string())?;
    if result.is_ok() {
        if let Some(exports) = &exports {
            exports.finish(&report)?;
        }
    }
    result
}

#[test]
fn windurst12_talkability_keeps_actual_range_los_pages_and_nearest() {
    use world_core::{collision::CollisionWorld, interaction::Npc};
    let npc = |id, position| Npc {
        id,
        name: "Apururu".into(),
        position,
        pages: vec!["Briefing".into()],
    };
    let empty = CollisionWorld::new([]);
    let apururu = npc(1, Vec3::new(0., 0., 2.05));
    assert!(
        already_talkable(&empty, Vec3::ZERO, std::slice::from_ref(&apururu), 1),
        "An already admitted2.05m conversation must not require another1.5m path"
    );
    let wall = CollisionWorld::new([
        [[-2., 0., 1.], [2., 3., 1.], [2., 0., 1.]],
        [[-2., 0., 1.], [-2., 3., 1.], [2., 3., 1.]],
    ]);
    assert!(!already_talkable(
        &wall,
        Vec3::ZERO,
        std::slice::from_ref(&apururu),
        1
    ));
    assert!(!already_talkable(
        &empty,
        Vec3::ZERO,
        &[apururu.clone(), npc(2, Vec3::X)],
        1
    ));
    assert!(!already_talkable(
        &empty,
        Vec3::ZERO,
        &[npc(1, Vec3::Z * 2.501)],
        1
    ));
    let mut no_pages = apururu;
    no_pages.pages.clear();
    assert!(!already_talkable(&empty, Vec3::ZERO, &[no_pages], 1));
}

#[test]
fn windurst12_requires_exact_next_earned_stage() {
    let mut n = world_core::other_nations::State::default();
    n.adopt(Nation::Windurst).unwrap();
    assert!(stage(n, 3).is_err());
    assert!(n.accept(Nation::Windurst));
    for _ in 0..3 {
        n.perform_step(Nation::Windurst).unwrap();
    }
    assert!(stage(n, 3).is_ok());
    assert!(stage(n, 4).is_err());
    n.perform_step(Nation::Windurst).unwrap();
    assert!(stage(n, 3).is_err());
    assert!(stage(n, 4).is_ok());
}

#[test]
fn windurst12_owned_reported_milestone_walks_accepts_briefs_and_cold_continues() {
    let Some(output) = std::env::var_os("FFXI_WINDURST12_OUTPUT") else {
        return;
    };
    let input =
        |name| PathBuf::from(std::env::var_os(name).unwrap_or_else(|| panic!("{name} required")));
    run(
        Path::new(&output),
        &input("FFXI_WINDURST12_MILESTONES"),
        &input("FFXI_WINDURST12_CATALOG"),
        &input("FFXI_WINDURST12_CONNECTIONS"),
        [
            &input("FFXI_WINDURST12_CITY_TRACES"),
            &input("FFXI_WINDURST12_CAPTAIN_TRACE"),
            &input("FFXI_WINDURST12_APURURU_TRACE"),
        ],
        false,
    )
    .unwrap();
}

#[test]
fn windurst12_owned_earned_six_orb_route_and_cold_continues() {
    let Some(output) = std::env::var_os("FFXI_WINDURST12_CHARGE_OUTPUT") else {
        return;
    };
    let input =
        |name| PathBuf::from(std::env::var_os(name).unwrap_or_else(|| panic!("{name} required")));
    run(
        Path::new(&output),
        &input("FFXI_WINDURST12_MILESTONES"),
        &input("FFXI_WINDURST12_CATALOG"),
        &input("FFXI_WINDURST12_CONNECTIONS"),
        [
            &input("FFXI_WINDURST12_CITY_TRACES"),
            &input("FFXI_WINDURST12_CAPTAIN_TRACE"),
            &input("FFXI_WINDURST12_APURURU_TRACE"),
        ],
        true,
    )
    .unwrap();
}

/// Controlled host-motor evidence only. The initial checkpoint is deliberately
/// placed at a validated diagnostic origin; it is not an earned admission.
#[test]
fn windurst12_outer_six_platforms_host_motor_probe() {
    let Some(output) = std::env::var_os("FFXI_WINDURST12_OUTER_PROBE_OUTPUT") else {
        return;
    };
    let input =
        |name| PathBuf::from(std::env::var_os(name).unwrap_or_else(|| panic!("{name} required")));
    let output = PathBuf::from(output);
    assert!(output.is_absolute());
    std::fs::create_dir(&output).expect("exclusive output directory required");
    let trace_path = input("FFXI_WINDURST12_OUTER_TRACE");
    let bytes = std::fs::read(&trace_path).unwrap();
    let points = fresh_route::trace_points(&bytes).unwrap();
    let choices = crate::area_catalog::read(&input("FFXI_WINDURST12_CATALOG")).unwrap();
    let populations = choices
        .iter()
        .filter_map(|c| c.area_paths())
        .map(|p| asset_cache::area::read(Path::new(&p.population)))
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    let graph = Arc::new(
        world_host::connections::Graph::read(&input("FFXI_WINDURST12_CONNECTIONS"))
            .unwrap()
            .with_windurst_experiment_catalog(&populations)
            .unwrap(),
    );
    let mut areas = Areas {
        choices,
        by_zone: HashMap::new(),
        graph,
        outfit: false,
    };
    let zone = areas.zone(194).unwrap();
    let authority = zone.content.authority(&zone.terrain, zone.scene).unwrap();
    let mut host = Host::diagnostic(authority);
    let area = host.state().area.as_ref().unwrap();
    let header = std::str::from_utf8(&bytes)
        .unwrap()
        .lines()
        .find(|l| l.starts_with("scene="))
        .unwrap();
    assert!(header
        .split_whitespace()
        .any(|s| s == format!("scene={:016x}", area.binding().scene)));
    assert!(header
        .split_whitespace()
        .any(|s| s == format!("population={:016x}", area.identity())));
    let mut checkpoint = host.checkpoint();
    checkpoint.position = points[0];
    host.restore_checkpoint(checkpoint)
        .expect("diagnostic origin must be valid standing ground");
    let start = host.state().player.distance_walked;
    fresh_route::follow_trace(&mut host, &points).unwrap();
    assert!(host.pending_exit().is_none());
    assert!(
        host.state()
            .player
            .position
            .distance(*points.last().unwrap())
            < 0.2
    );
    let walked = host.state().player.distance_walked - start;
    std::fs::write(output.join("report.txt"), format!("PASS controlled actual Host input/advance on owned Outer terrain, {} waypoints, {walked:.3}m. One initial validated diagnostic checkpoint placement; no intermediate pose assignments, mission interactions, earned admission, cold save or native parity claim.\n", points.len())).unwrap();
    std::fs::write(output.join("trace.log"), bytes).unwrap();
}

/// Tests an explicitly authored candidate doorway, not a recovered zone line
/// or earned mission entry. A single trusted starting position is used.
#[test]
fn windurst12_authored_door_host_roundtrip_probe() {
    let Some(output) = std::env::var_os("FFXI_WINDURST12_DOOR_PROBE_OUTPUT") else {
        return;
    };
    let input =
        |name| PathBuf::from(std::env::var_os(name).unwrap_or_else(|| panic!("{name} required")));
    let output = PathBuf::from(output);
    assert!(output.is_absolute());
    std::fs::create_dir(&output).expect("exclusive output directory required");
    let choices = crate::area_catalog::read(&input("FFXI_WINDURST12_CATALOG")).unwrap();
    let populations = choices
        .iter()
        .filter_map(|c| c.area_paths())
        .map(|p| asset_cache::area::read(Path::new(&p.population)))
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    let charge_capability = world_core::windurst_charge::Capability::from_populations(&populations)
        .expect("owned candidate populations must not collide with reserved mission actors");
    for area in &populations {
        charge_capability.validate_area(area).unwrap();
    }
    let graph = Arc::new(
        world_host::connections::Graph::read(&input("FFXI_WINDURST12_CONNECTIONS"))
            .unwrap()
            .with_windurst_experiment_catalog(&populations)
            .unwrap()
            .with_windurst_charge_catalog(&populations)
            .unwrap(),
    );
    assert_eq!(
        graph.windurst_charge_capability().unwrap(),
        Some(charge_capability)
    );
    let mut areas = Areas {
        choices,
        by_zone: HashMap::new(),
        graph,
        outfit: false,
    };
    // Seed a valid campaign record in its real starting zone, then use the
    // established trusted diagnostic fixture to place that record at the door.
    let seed_root = output.join("seed");
    std::fs::create_dir(&seed_root).unwrap();
    let mut seed_entry = CharacterEntry::load(&seed_root);
    let graph = areas.graph.clone();
    let z = areas.zone(230).unwrap();
    let mut seed = Host::with_connections(
        z.content.authority(&z.terrain, z.scene).unwrap(),
        seed_entry.gate(),
        SaveStore::new(&seed_root, z.scene),
        graph,
    );
    seed_entry
        .create_with_nation(
            "DoorSeed".into(),
            Appearance::Default,
            Appearance::Default.implied_look(),
            Some(world_core::jobs::Job::Warrior),
            world_core::campaign::Campaign::SanDoria,
        )
        .unwrap();
    seed_entry.enter(String::new()).unwrap();
    seed.begin_campaign_character(&seed_entry, Some(world_core::campaign::Campaign::SanDoria))
        .unwrap();
    let carried = seed.checkpoint();
    drop(seed);
    drop(seed_entry);
    let root = output.join("profile");
    let (mut host, entry) = areas
        .host(&root, 116, &carried, |_| {
            vec![Vec3::new(260., 17.25, -440.)]
        })
        .unwrap();
    assert!(
        host.state()
            .player
            .position
            .distance(Vec3::new(260., 17.25, -440.))
            < 0.1,
        "initial diagnostic origin was not admitted"
    );
    let camera = world_host::save::Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    };
    fresh_route::cross_to(&mut host, &mut areas, &root, camera, 194).unwrap();
    assert!(
        host.state()
            .player
            .position
            .distance(Vec3::new(597.5, 32., -579.5))
            < 0.1
    );
    let outer = host.checkpoint();
    drop(host);
    drop(entry);
    let (mut host, mut entry) = areas.continued(&root, 194).unwrap();
    assert_eq!(host.checkpoint(), outer);
    let mut full_route = false;
    if let Some(reverse) = std::env::var_os("FFXI_WINDURST12_DOOR_CORRIDOR_REVERSE") {
        let load = |path: &Path| fresh_route::trace_points(&std::fs::read(path).unwrap()).unwrap();
        let inbound = load(Path::new(&reverse));
        let six = load(&input("FFXI_WINDURST12_DOOR_SIX_TRACE"));
        let outbound = load(&input("FFXI_WINDURST12_DOOR_CORRIDOR_FORWARD"));
        assert!(inbound.len() >= 3 && outbound.len() >= 3);
        // The doorway's outward plane lies before the diagnostic trace's
        // endpoint; use the next interior point so the entry cannot exit again.
        fresh_route::walk(&mut host, inbound[1], 0.12, 600).unwrap();
        fresh_route::follow_trace(&mut host, &inbound[1..]).unwrap();
        fresh_route::follow_trace(&mut host, &six).unwrap();
        let z = areas.zone(194).unwrap();
        host.save(&SaveStore::new(&root, z.scene), camera).unwrap();
        let six_saved = host.checkpoint();
        drop(host);
        drop(entry);
        (host, entry) = areas.continued(&root, 194).unwrap();
        assert_eq!(host.checkpoint(), six_saved);
        // Stop at the last interior waypoint; the normal crossing below
        // intentionally triggers the authored outward plane.
        fresh_route::follow_trace(&mut host, &outbound[..outbound.len() - 1]).unwrap();
        full_route = true;
    }
    fresh_route::cross_to(&mut host, &mut areas, &root, camera, 116).unwrap();
    assert!(
        host.state()
            .player
            .position
            .distance(Vec3::new(260., 17.25, -440.))
            < 0.1
    );
    let east = host.checkpoint();
    drop(host);
    drop(entry);
    let (host, _entry) = areas.continued(&root, 116).unwrap();
    assert_eq!(host.checkpoint(), east);
    std::fs::write(output.join("report.txt"), format!("PASS controlled host doorway roundtrip via ordinary input, typed crossing, disk saves and exact cold Continues. Full six-platform route={full_route}. Initial position is a trusted diagnostic setup; trigger volumes and arrivals are authored, not recovered client data. No earned mission, gating or objective claim.\n")).unwrap();
}

/// Explicit owned-data placement audit. No progress, inventory, or player
/// position is manufactured; this checks admission against each actual mesh.
#[test]
fn windurst12_owned_actor_homes_are_supported_and_bound() {
    let Some(catalog) = std::env::var_os("FFXI_WINDURST12_CATALOG") else {
        return;
    };
    use world_core::windurst_charge as orb;
    let choices = crate::area_catalog::read(Path::new(&catalog)).unwrap();
    let populations = choices
        .iter()
        .filter_map(|c| c.area_paths())
        .map(|p| asset_cache::area::read(Path::new(&p.population)))
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    let cap = orb::Capability::from_populations(&populations).unwrap();
    let mut areas = Areas {
        choices,
        by_zone: HashMap::new(),
        graph: Arc::new(world_host::connections::Graph::default()),
        outfit: false,
    };
    for zone in [241, 116, 194] {
        let z = areas.zone(zone).unwrap();
        let mut authority = z.content.authority(&z.terrain, z.scene).unwrap();
        authority.configure_windurst_charge(Some(cap)).unwrap();
        let ids = match zone {
            241 => vec![ne::APURURU.id],
            116 => vec![orb::PORE_OHRE],
            _ => orb::HOMES.iter().map(|(id, _)| *id).collect(),
        };
        for id in ids {
            let actor = authority.state().npcs.iter().find(|n| n.id == id).unwrap();
            // Apururu's dialogue is supplied by normal nation adoption; this
            // placement-only authority has not created/adopted a character.
            if zone != 241 {
                assert!(!actor.pages.is_empty());
            }
            println!(
                "PASS owned zone{zone} actor{id:#010x} supported home {:?}",
                actor.position
            );
        }
    }
}
