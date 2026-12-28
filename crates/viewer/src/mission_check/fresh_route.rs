//! Opt-in actual-cache first steps from normal Windurst creation. No trusted
//! checkpoint/position/level/gear/party setup. Does not claim an earned campaign.
use super::*;
use glam::Vec3Swizzles;
use std::path::{Path, PathBuf};
mod mission;

pub(super) fn walk(host: &mut Host, target: Vec3, stop: f32, limit: u32) -> Result<(), String> {
    for _ in 0..limit {
        if host.pending_exit().is_some() {
            return Ok(());
        }
        let d = target - host.state().player.position;
        if d.length() <= stop && host.state().player.motion == world_core::falling::Motion::Grounded
        {
            send(
                host,
                Command::Input {
                    movement: Vec2::ZERO,
                    yaw: 0.,
                },
            )?;
            // Neutral input updates the held intent immediately; the host's
            // observed moving flag settles on its next normal physics tick.
            host.advance(1. / 60.)?;
            return Ok(());
        }
        send(
            host,
            Command::Input {
                movement: Vec2::Y,
                yaw: (-d.x).atan2(-d.z),
            },
        )?;
        host.advance(1. / 60.)?;
        if host.state().health.hp == 0 {
            return Err("Fresh character downed during first boundary walk".into());
        }
    }
    Err(format!(
        "Bounded ordinary walk did not reach {target:?}; actual={:?}",
        host.state().player.position
    ))
}

pub(super) fn trace_points(bytes: &[u8]) -> Result<Vec<Vec3>, String> {
    if bytes.len() > 256 * 1024 {
        return Err("Walking trace exceeds256KiB".into());
    }
    let text = std::str::from_utf8(bytes).map_err(|_| "Walking trace must be UTF-8")?;
    if text.contains("diagnostic_collision_override=") {
        return Err("Diagnostic collision overrides are not production walking proof".into());
    }
    if !text.lines().any(|l| {
        (l.starts_with("continuous_replay=PASS ")
            || l.starts_with("continuous_waypoint_replay=PASS "))
            && l.contains("complete_route=true")
    }) {
        return Err("Walking trace must declare a complete continuous motor replay".into());
    }
    if !text.lines().any(|l| {
        l.split_whitespace()
            .any(|word| word.trim_end_matches(';') == "motor=original_player_fixed60")
    }) {
        return Err("Walking trace must use the live original-player fixed60 motor, not historical authored rules".into());
    }
    let (_, csv) = text
        .split_once("\nx,y,z\n")
        .ok_or("Walking trace has no XYZ rows")?;
    let points = csv
        .lines()
        .map(|l| {
            let values = l
                .split(',')
                .map(|v| v.parse::<f32>().map_err(|_| "Invalid walking coordinate"))
                .collect::<Result<Vec<_>, _>>()?;
            if values.len() != 3 {
                return Err("Walking row needs XYZ");
            }
            let p = Vec3::new(values[0], values[1], values[2]);
            if !p.is_finite() || p.abs().max_element() > 1_000_000. {
                return Err("Walking point is not finite/bounded");
            }
            Ok(p)
        })
        .collect::<Result<Vec<_>, _>>()?;
    if !(2..=1024).contains(&points.len()) || points.windows(2).any(|w| w[0].distance(w[1]) > 16.) {
        return Err("Walking trace count/edge length exceeds bounded waypoint contract".into());
    }
    Ok(points)
}
pub(super) fn follow_trace(host: &mut Host, points: &[Vec3]) -> Result<(), String> {
    if host.state().player.position.distance(points[0]) > 0.25 {
        return Err(
            "Current host pose does not match verified walking trace origin; no snapping allowed"
                .into(),
        );
    }
    for p in points.iter().skip(1) {
        walk(host, *p, 0.12, 600)?;
        if host.pending_exit().is_some() {
            return Err("Walking trace unexpectedly crossed an area boundary".into());
        }
    }
    Ok(())
}
pub(super) fn cross_to(
    host: &mut Host,
    areas: &mut Areas,
    root: &Path,
    camera: world_host::save::Camera,
    to: u16,
) -> Result<(), String> {
    let from = host
        .state()
        .area
        .as_ref()
        .ok_or("Current area absent")?
        .binding()
        .scene;
    let scene = areas.zone(to)?.scene;
    let exit = *areas
        .graph
        .edges()
        .iter()
        .find(|e| e.source() == from && e.destination() == scene && !e.local_portal())
        .ok_or("Actual linked walking boundary absent")?;
    let (plane, outward) = exit.map_hint();
    walk(host, plane + outward * 0.8, 0.1, 1800)?;
    if host.pending_exit() != Some(exit) {
        return Err("Ordinary walk did not produce its crossing permit".into());
    }
    let destination = {
        let z = areas.zone(to)?;
        z.content.authority(&z.terrain, z.scene)?
    };
    host.cross_world(exit, destination, SaveStore::new(root, scene), camera)?;
    Ok(())
}
fn local_segment(graph: &world_host::connections::Graph, scene: u64, from: Vec3, to: Vec3) -> bool {
    // An actor approach must not become a world crossing. Keep a conservative
    // half-metre steering margin around the real directed gate, rather than
    // cancelling a permit or changing any host crossing rule after the fact.
    graph
        .edges()
        .iter()
        .filter(|exit| exit.source() == scene)
        .all(|exit| {
            [
                Vec3::ZERO,
                Vec3::X * 0.5,
                Vec3::NEG_X * 0.5,
                Vec3::Z * 0.5,
                Vec3::NEG_Z * 0.5,
            ]
            .into_iter()
            .all(|offset| !exit.crossed(from + offset, to + offset))
        })
}
fn local_side_waypoint(
    state: &world_core::authority::State,
    navigator: &mut world_core::navigation::Navigator,
    graph: &world_host::connections::Graph,
    scene: u64,
    goal: Vec3,
) -> Option<Vec3> {
    let from = state.player.position;
    let mut best: Option<(f32, Vec3)> = None;
    // A bounded planning detour, not a pose assignment. Every candidate still
    // needs actual floor/standing clearance, a Navigator route and a safe gate
    // segment. Strict goal progress prevents repeated sideways orbiting.
    for radius in [2., 4., 6., 8.] {
        for direction in 0..16 {
            let angle = direction as f32 * std::f32::consts::TAU / 16.;
            let candidate = from + Vec3::new(angle.cos(), 0., angle.sin()) * radius;
            let Some(ground) = state.collision.ground(candidate.xz(), from.y + 1.) else {
                continue;
            };
            let candidate = candidate.with_y(ground.height);
            if (candidate.y - from.y).abs() > 1. || !state.collision.can_stand(candidate, 0.3) {
                continue;
            }
            let Some(waypoint) = navigator.waypoint(from, candidate) else {
                continue;
            };
            let remaining = waypoint.distance(goal);
            if waypoint.distance(from) >= 0.5
                && remaining + 0.25 < from.distance(goal)
                && local_segment(graph, scene, from, waypoint)
                && best.is_none_or(|(distance, _)| remaining < distance)
            {
                best = Some((remaining, waypoint));
            }
        }
    }
    best.map(|(_, waypoint)| waypoint)
}
pub(super) fn near(
    host: &mut Host,
    id: u32,
    graph: &world_host::connections::Graph,
) -> Result<(), String> {
    let state = host.state();
    let scene = state
        .area
        .as_ref()
        .ok_or("Local approach has no area")?
        .binding()
        .scene;
    let npc = state
        .npcs
        .iter()
        .find(|n| n.id == id)
        .ok_or("Required field actor absent")?;
    let bodies = state
        .area
        .as_ref()
        .unwrap()
        .actors()
        .iter()
        .map(|a| world_core::collision::BodyObstacle {
            feet: state
                .npcs
                .iter()
                .find(|n| n.id == a.id)
                .map_or(a.home, |n| n.position),
            radius: a.radius,
            height: a.height,
        })
        .collect::<Vec<_>>();
    let mut navigator = world_core::navigation::Navigator::new(
        state.collision.clone(),
        state.player.position,
        bodies.clone(),
    );
    let goals = beside(state, npc.position, 1.5);
    let choose_goal = |navigator: &mut world_core::navigation::Navigator| {
        goals.iter().copied().find(|p| {
            local_segment(graph, scene, state.player.position, *p)
                && navigator
                    .waypoint(state.player.position, *p)
                    .is_some_and(|waypoint| {
                        local_segment(graph, scene, state.player.position, waypoint)
                    })
        })
    };
    let mut goal = choose_goal(&mut navigator);
    if goal.is_none() && state.player.position.distance(npc.position) <= 32. {
        // The fixed16m NPC-style graph can cut off a legitimate short detour
        // at its edge. Try one equally bounded window around the midpoint.
        // This changes only planning coverage, never the real player pose or
        // any actor's production home/leash; the host must still walk each step.
        navigator = world_core::navigation::Navigator::new(
            state.collision.clone(),
            (state.player.position + npc.position) * 0.5,
            bodies,
        );
        goal = choose_goal(&mut navigator);
    }
    let goal = goal.ok_or_else(|| format!("No bounded ordinary route to field actor without crossing a live gate: actor{id:#x} from{:?} at{:?} distance{:.2} candidates{}; no setup position fallback",
        state.player.position, npc.position, state.player.position.distance(npc.position), goals.len()))?;
    for _ in 0..64 {
        if host.state().player.position.distance(goal) < 0.2 {
            return Ok(());
        }
        let planned = navigator
            .waypoint(host.state().player.position, goal)
            .ok_or("Local walking route became unavailable")?;
        let p = if local_segment(graph, scene, host.state().player.position, planned) {
            planned
        } else {
            local_side_waypoint(host.state(), &mut navigator, graph, scene, goal)
                .ok_or_else(|| format!("No bounded grounded side route around live gate: actor{id:#x} at{:?} waypoint{planned:?} goal{goal:?}; no permit cancellation fallback", host.state().player.position))?
        };
        walk(host, p, 0.12, 600)?;
        if host.pending_exit().is_some() {
            return Err(format!("Local field approach crossed an unexpected boundary: actor{id:#x} at{:?} waypoint{p:?} goal{goal:?} exit{:?}", host.state().player.position, host.pending_exit()));
        }
    }
    Err("Local actor approach exceeded bounded route service".into())
}
struct WalkingTraces<'a> {
    outward: &'a Path,
    returning: &'a Path,
}
pub(super) fn rest_and_respawn(host: &mut Host, target: u32) -> Result<(), String> {
    if host.state().health.hp < host.state().resource_caps().hp && !send(host, Command::Rest)? {
        return Err("Ordinary recovery rest refused; no refill fallback".into());
    }
    for _ in 0..3600 {
        if host.state().health.hp == host.state().resource_caps().hp
            && host.state().area_combat.remaining(target) == Some(0)
        {
            break;
        }
        host.advance(1. / 60.)?;
    }
    if host.state().health.resting.is_some() && !send(host, Command::Rest)? {
        return Err("Could not end ordinary recovery rest".into());
    }
    if host.state().health.hp != host.state().resource_caps().hp
        || host.state().area_combat.remaining(target) != Some(0)
    {
        return Err(
            "Bounded normal rest/respawn did not finish; no refill or respawn fallback".into(),
        );
    }
    Ok(())
}
fn earn_west(
    mut host: Host,
    mut entry: world_host::identity::CharacterEntry,
    areas: &mut Areas,
    root: &Path,
    camera: world_host::save::Camera,
    output: &Path,
    traces: WalkingTraces<'_>,
) -> Result<(Host, world_host::identity::CharacterEntry, String), String> {
    use world_core::{area_objective::Phase, party::Member};
    let out_bytes = std::fs::read(traces.outward).map_err(|e| e.to_string())?;
    let back_bytes = std::fs::read(traces.returning).map_err(|e| e.to_string())?;
    let out = trace_points(&out_bytes)?;
    let back = trace_points(&back_bytes)?;
    if out.first().unwrap().distance(*back.last().unwrap()) > 0.25
        || out.last().unwrap().distance(back[0]) > 0.25
    {
        return Err("Outbound/independent return trace endpoints differ".into());
    }
    std::fs::write(output.join("outbound.trace"), &out_bytes).map_err(|e| e.to_string())?;
    std::fs::write(output.join("return.trace"), &back_bytes).map_err(|e| e.to_string())?;
    follow_trace(&mut host, &out)?;
    cross_to(&mut host, areas, root, camera, 115)?;
    let manual = host
        .state()
        .area_objective_def
        .as_ref()
        .ok_or("West starter plan absent")?
        .giver();
    if host.state().area_objective.phase() != Phase::Available {
        return Err("Fresh West objective was already progressed".into());
    }
    near(&mut host, manual, &areas.graph)?;
    if !send(&mut host, Command::Interact)? || host.state().area_objective.phase() != Phase::Active
    {
        let s = host.state();
        let nearby = s
            .npcs
            .iter()
            .filter(|n| n.position.distance(s.player.position) < 5.)
            .map(|n| {
                format!(
                    "{} {:#x} {:.2}m",
                    n.name,
                    n.id,
                    n.position.distance(s.player.position)
                )
            })
            .collect::<Vec<_>>();
        return Err(format!("Ordinary first plan acceptance failed: phase{:?} moving{} motion{:?} position{:?} dialogue{:?} nearby{:?}",
            s.area_objective.phase(),s.moving,s.player.motion,s.player.position,s.conversation.npc_id(),nearby));
    }
    send(&mut host, Command::Interact)?;
    let scene = areas.zone(115)?.scene;
    let mut log = Vec::new();
    for kill in 1..=3 {
        if host
            .state()
            .career
            .party()
            .is_recruited(Member::SanDoriaHealer)
        {
            return Err("Healer appeared before plan claim".into());
        }
        let target = 0x01073006;
        near(&mut host, target, &areas.graph)?;
        if !send(&mut host, Command::SelectTarget(Some(target)))? {
            return Err(format!(
                "Ordinary starter selection refused: {:?}",
                host.state().target_selection_blocker(Some(target))
            ));
        }
        if let Some(reason) = host.state().engage_blocker() {
            return Err(format!(
                "Ordinary starter engagement blocked after physical approach: {reason}; at{:?}",
                host.state().player.position
            ));
        }
        if !send(&mut host, Command::Engage)?
            || host.state().auto_attack.map(|r| r.npc_id()) != Some(target)
        {
            return Err("Ordinary starter engagement was not accepted; no combat fallback".into());
        }
        let outcome = fight(&mut host, target, 240., |_| false)?;
        log.extend(outcome.transcript);
        if !outcome.won
            || outcome.lost
            || !outcome.defeated.contains(&target)
            || host.state().health.hp == 0
            || host.state().area_objective.kills() != kill
        {
            std::fs::write(output.join("earned-fights.log"), log.join("\n"))
                .map_err(|e| e.to_string())?;
            return Err(format!(
                "Fresh ordinary fight{kill} failed; HP{} phase{:?}; no resource/kill fallback",
                host.state().health.hp,
                host.state().area_objective.phase()
            ));
        }
        near(&mut host, manual, &areas.graph)?;
        rest_and_respawn(&mut host, target)?;
        let saved = host.checkpoint();
        host.save(&SaveStore::new(root, scene), camera)?;
        drop(host);
        drop(entry);
        (host, entry) = areas.continued(root, 115)?;
        if host.checkpoint() != saved {
            return Err(format!(
                "Earned victory{kill} cold Continue changed checkpoint"
            ));
        }
    }
    std::fs::write(output.join("earned-fights.log"), log.join("\n")).map_err(|e| e.to_string())?;
    if !send(&mut host, Command::Interact)? || host.state().area_objective.phase() != Phase::Claimed
    {
        return Err("Ordinary completed plan claim failed".into());
    }
    let job = host.state().career.main().unwrap();
    let xp = host.state().career.progress(
        job,
        world_core::job_content::rules_for(host.state().career)?,
    )?;
    if xp.total_xp != 420
        || host.state().wallet.gil() != 300
        || !host
            .state()
            .career
            .party()
            .is_active(Member::SanDoriaHealer)
    {
        return Err(format!(
            "Earned claim mismatch XP{} gil{} party{:?}",
            xp.total_xp,
            host.state().wallet.gil(),
            host.state().career.party().members().collect::<Vec<_>>()
        ));
    }
    send(&mut host, Command::Interact)?;
    let saved = host.checkpoint();
    host.save(&SaveStore::new(root, scene), camera)?;
    drop(host);
    drop(entry);
    (host, entry) = areas.continued(root, 115)?;
    if host.checkpoint() != saved {
        return Err("Earned first healer cold Continue changed checkpoint".into());
    }
    // Continue from that exact earned claim. No level, cap, skills, inventory
    // or companion records are injected: the next two ordinary wins must cross
    // the first level threshold and then use the resulting level's EXP band.
    let target = 0x01073006;
    let mut leveling_log = Vec::new();
    let claimed = host.state().area_objective;
    let mission = host.state().other_nations;
    let mut leveling_notes = Vec::new();
    for (expected_before, expected_after, expected_xp, expected_total) in
        [(1, 2, 100, 520), (2, 2, 70, 590)]
    {
        near(&mut host, target, &areas.graph)?;
        let state = host.state();
        let before = state
            .career
            .progress(job, world_core::job_content::rules_for(state.career)?)?;
        let old_caps = state.resource_caps();
        let old_wins = state.progression.wins;
        let old_gil = state.wallet.gil();
        let sequence = state.battle.entries().back().map_or(0, |e| e.sequence + 1);
        if before.level != expected_before
            || !state.career.party().is_active(Member::SanDoriaHealer)
            || world_core::enemies::builtin()?
                .actor(target)?
                .reward(before.level)
                != expected_xp
        {
            return Err("Earned leveling start/declared reward/first-healer state differs".into());
        }
        if !send(&mut host, Command::SelectTarget(Some(target)))?
            || host.state().engage_blocker().is_some()
            || !send(&mut host, Command::Engage)?
            || host.state().auto_attack.map(|r| r.npc_id()) != Some(target)
        {
            return Err(
                "Ordinary leveling engagement refused after physical approach; no fallback".into(),
            );
        }
        let outcome = fight(&mut host, target, 240., |_| false)?;
        let seconds = outcome.seconds;
        leveling_log.extend(outcome.transcript);
        std::fs::write(
            output.join("earned-leveling-fights.log"),
            leveling_log.join("\n"),
        )
        .map_err(|e| e.to_string())?;
        let state = host.state();
        let after = state
            .career
            .progress(job, world_core::job_content::rules_for(state.career)?)?;
        let won = state.battle.entries().iter().any(|e| e.sequence >= sequence
            && matches!(e.kind, world_core::battle::Kind::Won { opponent, xp, job: Some(won_job), .. }
                if opponent.npc_id() == target && xp == expected_xp && won_job == job));
        let level_receipt = state.battle.entries().iter().any(|e| e.sequence >= sequence
            && matches!(e.kind, world_core::battle::Kind::Level { job: Some(level_job), level: 2, up: true }
                if level_job == job));
        if !outcome.won
            || outcome.lost
            || !outcome.defeated.contains(&target)
            || !won
            || state.health.hp == 0
            || after.level != expected_after
            || after.total_xp != expected_total
            || after.total_xp - before.total_xp != expected_xp
            || state.progression.wins != old_wins + 1
            || state.wallet.gil() != old_gil + 40
            || state.area_objective != claimed
            || state.other_nations != mission
            || level_receipt != (expected_before == 1)
        {
            return Err(format!("Ordinary leveling proof failed: won{won} levelReceipt{level_receipt} before{before:?} after{after:?} HP{}; no trusted fallback", state.health.hp));
        }
        let caps = state.resource_caps();
        if (expected_before == 1 && caps.hp <= old_caps.hp)
            || (expected_before == 2 && caps != old_caps)
            || state.health.hp > caps.hp
            || state.magic.mana > caps.mp
        {
            return Err("Earned level resource caps did not reconcile safely".into());
        }
        leveling_notes.push(format!(
            "WAR{}→{} +{expected_xp}XP total{expected_total} HPcap{}→{} in{seconds:.2}s",
            before.level, after.level, old_caps.hp, caps.hp
        ));
        near(&mut host, manual, &areas.graph)?;
        rest_and_respawn(&mut host, target)?;
        let saved = host.checkpoint();
        host.save(&SaveStore::new(root, scene), camera)?;
        drop(host);
        drop(entry);
        (host, entry) = areas.continued(root, 115)?;
        if host.checkpoint() != saved {
            return Err("Earned leveling fresh Host/cold Continue changed checkpoint".into());
        }
        let career = host.state().career;
        let wallet = host.state().wallet;
        let wins = host.state().progression.wins;
        for _ in 0..60 {
            host.advance(1. / 60.)?;
        }
        if host.state().career != career
            || host.state().wallet != wallet
            || host.state().progression.wins != wins
        {
            return Err("Earned leveling rewards repeated after cold Continue".into());
        }
    }
    cross_to(&mut host, areas, root, camera, 116)?;
    walk(&mut host, back[0], 0.12, 600)?;
    follow_trace(&mut host, &back)?;
    let length = |p: &[Vec3]| p.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>();
    Ok((host,entry,format!("EARNED STARTER PLAN: normal three Tiny Mandragora wins, normal rest/respawn and claim, XP420/gil300/firstHealer; exact cold Continue after every victory and claim. EARNED FIRST LEVEL: {}; two further actual wins with the earned healer active, XP590/gil380, exact cold Continue after each and no repeated XP/gil/win count during60 ticks. Motor-calibrated waypoint polylines{:.1}m outbound + independently searched{:.1}m return, not a reversed one-way trace; hashes{:016x}/{:016x}. No trusted setup injections; normal starter kit, combat/plan rewards and roster commands only. Long walking burden remains.",leveling_notes.join("; "),length(&out),length(&back),world_host::save::fingerprint(&out_bytes),world_host::save::fingerprint(&back_bytes))))
}

fn accept_first_mission(
    host: &mut Host,
    graph: &world_host::connections::Graph,
    events: &asset_cache::events::Events,
) -> Result<String, String> {
    let captain = ne::RAKOH_BUUMA;
    let progress = host.state().other_nations.progress(Nation::Windurst);
    if progress.active()
        || progress.rank() != 0
        || progress.stage() != 0
        || host
            .state()
            .area
            .as_ref()
            .is_none_or(|area| area.binding().area_ordinal != captain.zone)
    {
        return Err("First mission acceptance requires the fresh earned Woods state".into());
    }
    let walked = host.state().player.distance_walked;
    near(host, captain.id, graph)?;
    let walked = host.state().player.distance_walked - walked;
    let before = host.checkpoint();
    let sequence = host
        .state()
        .battle
        .entries()
        .back()
        .map_or(0, |e| e.sequence + 1);
    if !send(host, Command::Interact)? || host.state().conversation.npc_id() != Some(captain.id) {
        return Err("Ordinary first mission conversation refused after physical approach".into());
    }
    let cue = host
        .state()
        .mission_pending
        .ok_or("First mission supplied no pending owned event")?;
    if cue.zone != 241
        || cue.event != 121
        || cue.nation != Nation::Windurst
        || cue.rank != 1
        || cue.step != 0
        || !cue.advances
        || host.state().other_nations.progress(Nation::Windurst) != progress
    {
        return Err(format!("First mission cue/progress differs: {cue:?}"));
    }
    // The actual owned VM chooses from displayed options. Do not substitute
    // played:false, an accepting constant or the trusted mission-step hook.
    let (work, seconds, pages, speakers) = run_event(events, &cue, host.state())?;
    if pages == 0
        || !cue.outcome.accepts(work)
        || !send(host, Command::MissionEventResult { played: true, work })?
    {
        return Err(format!(
            "Owned first mission event did not accept: work{work} pages{pages}"
        ));
    }
    if !send(host, Command::CloseDialogue)? || host.state().mission_pending.is_some() {
        return Err("Accepted first mission did not close its pending conversation".into());
    }
    let after = host.checkpoint();
    let accepted = after.other_nations.progress(Nation::Windurst);
    if accepted.rank() != 0 || !accepted.active() || accepted.stage() != 0 || accepted.titled() {
        return Err("First mission acceptance skipped an objective or rank".into());
    }
    // Comparison value only: never restore this or inject mission progression.
    let mut expected = before;
    expected.other_nations = after.other_nations;
    if host.state().windurst_experiment_capability.is_some() {
        let nations = expected.other_nations;
        if !expected.windurst_experiment.adopt(nations) {
            return Err(
                "New native experiment acceptance did not adopt its required marker".into(),
            );
        }
    }
    if after != expected {
        return Err("Mission acceptance changed unrelated earned gameplay state".into());
    }
    let steps = host
        .state()
        .battle
        .entries()
        .iter()
        .filter(|e| {
            e.sequence >= sequence
                && matches!(
                    e.kind,
                    world_core::battle::Kind::MissionStep {
                        nation: Nation::Windurst,
                        rank: 1,
                        step: 0
                    }
                )
        })
        .count();
    if steps != 1
        || send(host, Command::MissionEventResult { played: true, work })?
        || host.checkpoint() != after
    {
        return Err("First mission outcome was not exactly once or accepted a stale result".into());
    }
    Ok(format!("EARNED FIRST MISSION ACCEPTANCE: physically walked{walked:.2}m to Rakoh Buuma; ordinary Interact emitted241/121, actual owned headless event ran{seconds:.2}s/{pages}pages, speakers{:?}, work0x1001={work}; ordinary played:true result accepted1-1 The Horutoto Ruins Experiment at active rank1 stage0, stale result refused, all unrelated checkpoint fields unchanged. No Port/ruins objective completed or rank reward claimed; event models/camera/native UI remain unverified.", speakers))
}

#[test]
fn fresh_windurst_second_local_window_routes_beyond_initial_graph_edge() {
    let world = std::sync::Arc::new(world_core::collision::CollisionWorld::new([
        [[-10., 0., -20.], [70., 0., 20.], [70., 0., -20.]],
        [[-10., 0., -20.], [-10., 0., 20.], [70., 0., 20.]],
    ]));
    let from = Vec3::ZERO;
    let goal = Vec3::new(26., 0., 0.);
    let mut initial = world_core::navigation::Navigator::new(world.clone(), from, vec![]);
    assert!(
        initial.waypoint(from, goal).is_none(),
        "the ordinary16m home graph is still bounded"
    );
    let mut midpoint =
        world_core::navigation::Navigator::new(world.clone(), (from + goal) * 0.5, vec![]);
    let mut at = from;
    for _ in 0..32 {
        if at.distance(goal) < 0.1 {
            break;
        }
        let waypoint = midpoint
            .waypoint(at, goal)
            .expect("midpoint planning window connects both endpoints");
        assert!(world.can_stand(waypoint, 0.3));
        // Replay the unchanged real Original player motor on every planned
        // leg, rather than accepting a routing result as a movement proof.
        let mut player = world_core::collision::Player::new(at);
        for _ in 0..600 {
            let delta = waypoint - player.position;
            if delta.length() < 0.1 {
                break;
            }
            player.tick_with_stride(
                &world,
                Vec2::Y,
                ((-delta.x).atan2(-delta.z), 1.),
                1. / 60.,
                &[],
            );
        }
        assert!(player.position.distance(waypoint) < 0.1);
        assert!(
            player.position.distance(goal) < at.distance(goal),
            "each actual walk must progress"
        );
        at = player.position;
    }
    assert!(at.distance(goal) < 0.1);
    assert!(world.can_stand(Vec3::new(50., 0., 0.), 0.3));
    assert!(
        midpoint.waypoint(from, Vec3::new(50., 0., 0.)).is_none(),
        "the second window does not remove the graph bound"
    );
}

#[test]
fn fresh_windurst_local_approach_avoids_real_directed_gate_without_waiving_it() {
    // Exact authored connection geometry from the actual-cache failing route;
    // this checks planning, not a new world boundary or a setup position grant.
    let graph = world_host::connections::Graph::parse(b"FFXI_CONNECTIONS_V1\n2a5e43a10318d4b0\t0fa0e35e544b8a03\tZ\t140\t1\t493\t497\t8.5\t11.5\t-422.8\t0\t626\t0\t0\n").unwrap();
    let scene = 0x2a5e43a10318d4b0;
    let start = Vec3::new(495.64392, 9.673813, 134.50206);
    let unsafe_goal = Vec3::new(490.04, 9.534, 148.18);
    let safe_goal = Vec3::new(486.71, 9.534, 149.43);
    let exit = graph.edges()[0];
    assert!(
        exit.crossed(start, unsafe_goal),
        "old direct approach legitimately grants a crossing"
    );
    assert!(!local_segment(&graph, scene, start, unsafe_goal));
    assert!(!exit.crossed(start, safe_goal));
    assert!(
        local_segment(&graph, scene, start, safe_goal),
        "a real physical side approach can remain in West"
    );
    // Inward movement and an unrelated floor/scene are not turned into walls.
    assert!(local_segment(&graph, scene, unsafe_goal, start));
    assert!(local_segment(
        &graph,
        scene,
        start.with_y(50.),
        unsafe_goal.with_y(50.)
    ));
    assert!(local_segment(&graph, scene ^ 1, start, unsafe_goal));
    // A nominally clear segment too close to the gate still has no safe
    // steering margin, so the helper declines it before issuing motor input.
    let edge_goal = Vec3::new(487.71, 9.534, 149.43);
    assert!(!exit.crossed(start, edge_goal));
    assert!(!local_segment(&graph, scene, start, edge_goal));

    // The generic Navigator may later choose a crossing waypoint even when
    // the original goal segment was safe. The bounded replan must supply a
    // grounded, gate-safe waypoint that actually progresses toward the actor.
    let collision = world_core::collision::CollisionWorld::new([
        [[470., 10., 120.], [510., 10., 160.], [510., 10., 120.]],
        [[470., 10., 120.], [470., 10., 160.], [510., 10., 160.]],
    ]);
    let host =
        world_core::authority::Authority::new(collision, Vec2::new(493.734, 136.3981)).unwrap();
    let state = host.state();
    let goal = Vec3::new(488.102, 10.039, 147.189);
    let unsafe_waypoint = Vec3::new(493.67868, 9.755, 140.453);
    assert!(!local_segment(
        &graph,
        scene,
        state.player.position,
        unsafe_waypoint
    ));
    let mut navigator = world_core::navigation::Navigator::new(
        state.collision.clone(),
        state.player.position,
        vec![],
    );
    let side = local_side_waypoint(state, &mut navigator, &graph, scene, goal).unwrap();
    assert!(local_segment(&graph, scene, state.player.position, side));
    assert!(side.distance(goal) + 0.25 < state.player.position.distance(goal));
    assert!(state.collision.can_stand(side, 0.3));
    let mut unreachable = world_core::navigation::Navigator::new(
        std::sync::Arc::new(world_core::collision::CollisionWorld::new([])),
        state.player.position,
        vec![],
    );
    assert!(
        local_side_waypoint(state, &mut unreachable, &graph, scene, goal).is_none(),
        "missing walkable navigation can never become a direct pose fallback"
    );
}

#[test]
fn fresh_windurst_trace_is_bounded_intent_data_not_a_setup_pose() {
    let good = b"motor=original_player_fixed60 fixed_dt=0.016666668\ncontinuous_replay=PASS complete_route=true\nx,y,z\n0,0,0\n2,0,0\n";
    assert_eq!(
        trace_points(good).unwrap(),
        [Vec3::ZERO, Vec3::new(2., 0., 0.)]
    );
    for wrong in [
        "motor=original_player_fixed60 fixed_dt=0.016666668\ncontinuous_replay=PASS complete_route=false\nx,y,z\n0,0,0\n2,0,0\n",
        "motor=original_player_fixed60 fixed_dt=0.016666668\ncontinuous_replay=PASS complete_route=true\nx,y,z\nNaN,0,0\n2,0,0\n",
        "motor=original_player_fixed60 fixed_dt=0.016666668\ncontinuous_replay=PASS complete_route=true\nx,y,z\n0,0,0\n99,0,0\n",
    ] {
        assert!(trace_points(wrong.as_bytes()).is_err());
    }
}

#[test]
fn fresh_windurst_native_waypoint_proof_accepts_inline_motor_but_refuses_prefix_or_authored() {
    let good="scene=54276002b3a228ab population=f787c6e9f48eba8d motor=original_player_fixed60; one diagnostic origin\ncontinuous_waypoint_replay=PASS waypoints=2 complete_route=true means all supplied hints reached\nx,y,z\n0,0,0\n2,0,0\n";
    assert_eq!(
        trace_points(good.as_bytes()).unwrap(),
        [Vec3::ZERO, Vec3::X * 2.]
    );
    assert!(
        trace_points(
            format!("diagnostic_collision_override=sloped_landing_rule2\n{good}").as_bytes()
        )
        .is_err(),
        "A different collision-rule probe cannot become current production route evidence"
    );
    for (from, to) in [
        (
            "continuous_waypoint_replay=PASS",
            "continuous_prefix_replay=PASS",
        ),
        ("complete_route=true", "complete_route=false"),
        ("motor=original_player_fixed60", "motor=authored_probe"),
    ] {
        assert!(trace_points(good.replace(from, to).as_bytes()).is_err());
    }
}

#[test]
fn fresh_windurst_creation_first_crossing_and_cold_continue_on_actual_cache() {
    let Some(output) = std::env::var_os("FFXI_WINDURST_FRESH_ROUTE_OUTPUT") else {
        return;
    };
    let catalog =
        std::env::var_os("FFXI_WINDURST_FRESH_ROUTE_CATALOG").expect("actual catalog required");
    let connections = std::env::var_os("FFXI_WINDURST_FRESH_ROUTE_CONNECTIONS")
        .expect("actual connection graph required");
    let mission_events = (std::env::var_os("FFXI_WINDURST_FRESH_OUTBOUND_TRACE").is_some()
        && std::env::var_os("FFXI_WINDURST_FRESH_RETURN_TRACE").is_some())
    .then(|| {
        crate::cutscene::load_events()
            .expect("FFXI_EVENTS owned cache required for fresh mission acceptance")
    });
    let mission_routes = std::env::var_os("FFXI_WINDURST_MISSION_TRACES").map(|path| {
        mission::Routes::read(Path::new(&path)).expect("bounded complete mission traces required")
    });
    assert!(
        mission_routes.is_none() || mission_events.is_some(),
        "Mission continuation requires complete earned starter traces and owned events"
    );
    let output = PathBuf::from(output);
    let parent = output.parent().unwrap().canonicalize().unwrap();
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    assert!(
        !parent.starts_with(repo),
        "private proof output must be outside repository"
    );
    std::fs::create_dir(&output).expect("exclusive private proof output required");
    let mut graph = world_host::connections::Graph::read(Path::new(&connections)).unwrap();
    let choices = crate::area_catalog::read(Path::new(&catalog)).unwrap();
    let native = graph.edges().iter().any(|e| {
        e.source() == world_core::windurst_experiment::EAST_SCENE
            && e.destination() == world_core::windurst_experiment::INNER_SCENE
    });
    if native {
        let populations = choices
            .iter()
            .filter_map(|c| c.area_paths())
            .map(|p| asset_cache::area::read(Path::new(&p.population)))
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        graph = graph
            .with_windurst_experiment_catalog(&populations)
            .unwrap();
    }
    if let Some(routes) = &mission_routes {
        routes
            .validate_native_mode(native, mission_events.as_deref().unwrap())
            .unwrap();
    } else {
        assert!(
            !native,
            "Native experiment capability requires complete earned mission route inputs"
        );
    }
    let graph = Arc::new(graph);
    let mut areas = Areas {
        choices,
        by_zone: HashMap::new(),
        graph: graph.clone(),
        outfit: false,
    };
    let start = world_core::campaign::Campaign::Windurst.start();
    let root = output.join("profile");
    std::fs::create_dir(&root).unwrap();
    let mut entry = world_host::identity::CharacterEntry::load(&root);
    let scene = areas.zone(start.area_ordinal).unwrap().scene;
    let authority = {
        let z = areas.zone(start.area_ordinal).unwrap();
        z.content.authority(&z.terrain, z.scene).unwrap()
    };
    let mut host = Host::with_connections(
        authority,
        entry.gate(),
        SaveStore::new(&root, scene),
        graph.clone(),
    );
    entry
        .create_with_nation(
            "FreshWindurst".into(),
            Appearance::Default,
            Appearance::Default.implied_look(),
            Some(world_core::jobs::Job::Warrior),
            world_core::campaign::Campaign::Windurst,
        )
        .unwrap();
    entry.enter(String::new()).unwrap();
    host.begin_campaign_character(&entry, Some(world_core::campaign::Campaign::Windurst))
        .unwrap();
    let baseline = host.checkpoint();
    let job = world_core::jobs::Job::Warrior;
    let xp = baseline
        .career
        .progress(
            job,
            world_core::job_content::rules_for(baseline.career).unwrap(),
        )
        .unwrap();
    assert_eq!((xp.level, xp.total_xp), (1, 0));
    assert!(baseline.career.party().is_empty());
    assert_eq!(host.state().other_nations.nation(), Some(Nation::Windurst));
    assert!(!send(&mut host, Command::RecruitParty).unwrap());
    assert!(!send(&mut host, Command::EnterBattlefield).unwrap());
    assert_eq!(
        host.checkpoint(),
        baseline,
        "fresh character cannot skip onboarding/admission"
    );
    let camera = world_host::save::Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    };
    host.save(&SaveStore::new(&root, scene), camera).unwrap();
    let field_scene = areas.zone(116).unwrap().scene;
    let exit = *graph
        .edges()
        .iter()
        .find(|e| e.source() == scene && e.destination() == field_scene && !e.local_portal())
        .expect("actual Woods to East Sarutabaruta boundary required");
    let (plane, outward) = exit.map_hint();
    walk(&mut host, plane + outward * 0.8, 0.1, 1800).unwrap();
    assert_eq!(
        host.pending_exit(),
        Some(exit),
        "ordinary walking must issue live crossing permit"
    );
    let crossed = host.state().player.position;
    let destination = {
        let z = areas.zone(116).unwrap();
        z.content.authority(&z.terrain, z.scene).unwrap()
    };
    host.cross_world(
        exit,
        destination,
        SaveStore::new(&root, field_scene),
        camera,
    )
    .unwrap();
    assert_eq!(host.state().career, baseline.career);
    assert_eq!(host.state().inventory, baseline.inventory);
    assert_eq!(host.state().wallet, baseline.wallet);
    assert_eq!(host.state().health.hp, baseline.health.hp);
    let field = host.checkpoint();
    let manual = host
        .state()
        .area_objective_def
        .as_ref()
        .expect("actual local field plan required")
        .giver();
    let manual_at = host
        .state()
        .npcs
        .iter()
        .find(|n| n.id == manual)
        .unwrap()
        .position;
    let manual_distance = manual_at.distance(host.state().player.position);
    host.save(&SaveStore::new(&root, field_scene), camera)
        .unwrap();
    drop(host);
    drop(entry);
    (host, entry) = areas.continued(&root, 116).unwrap();
    assert_eq!(
        host.checkpoint(),
        field,
        "unseeded first crossing must cold-Continue exactly"
    );
    let mut earned_note = None;
    match (
        std::env::var_os("FFXI_WINDURST_FRESH_OUTBOUND_TRACE"),
        std::env::var_os("FFXI_WINDURST_FRESH_RETURN_TRACE"),
    ) {
        (None, None) => {}
        (Some(out), Some(back)) => {
            let (next, next_entry, note) = earn_west(
                host,
                entry,
                &mut areas,
                &root,
                camera,
                &output,
                WalkingTraces {
                    outward: Path::new(&out),
                    returning: Path::new(&back),
                },
            )
            .unwrap();
            host = next;
            entry = next_entry;
            earned_note = Some(note);
        }
        _ => panic!("Supply both verified directional walking traces, or neither"),
    }
    let reverse = *graph
        .edges()
        .iter()
        .find(|e| e.source() == field_scene && e.destination() == scene && !e.local_portal())
        .unwrap();
    let (plane, outward) = reverse.map_hint();
    walk(&mut host, plane + outward * 0.8, 0.1, 1800).unwrap();
    assert_eq!(host.pending_exit(), Some(reverse));
    let destination = {
        let z = areas.zone(start.area_ordinal).unwrap();
        z.content.authority(&z.terrain, z.scene).unwrap()
    };
    host.cross_world(reverse, destination, SaveStore::new(&root, scene), camera)
        .unwrap();
    walk(&mut host, Vec3::from_array(start.home), 0.4, 1800).unwrap();
    assert_eq!(host.state().inventory, baseline.inventory);
    if earned_note.is_some() {
        use world_core::party::Member;
        assert_eq!(
            host.state()
                .career
                .progress(
                    job,
                    world_core::job_content::rules_for(host.state().career).unwrap()
                )
                .unwrap()
                .total_xp,
            590
        );
        assert_eq!(host.state().wallet.gil(), 380);
        assert!(
            send(&mut host, Command::RecruitParty).unwrap(),
            "home recruitment refused: {:?}",
            host.state().party_recruit_blocker()
        );
        for member in [
            Member::SanDoriaVanguard,
            Member::SanDoriaGuardian,
            Member::SanDoriaMage,
            Member::SanDoriaRanger,
        ] {
            assert!(send(&mut host, Command::InviteCompanion(member)).unwrap());
        }
        assert_eq!(host.state().career.party().members().count(), 5);
    } else {
        assert_eq!(host.state().career, baseline.career);
        assert!(host.state().career.party().is_empty());
        assert!(
            !send(&mut host, Command::RecruitParty).unwrap(),
            "crossing alone does not earn healer prerequisite"
        );
    }
    let home = host.checkpoint();
    host.save(&SaveStore::new(&root, scene), camera).unwrap();
    drop(host);
    drop(entry);
    let (mut host, mut entry) = areas.continued(&root, start.area_ordinal).unwrap();
    assert_eq!(
        host.checkpoint(),
        home,
        "normal return and new-host Continue must preserve state"
    );
    let mission_note = if earned_note.is_some() {
        let note =
            accept_first_mission(&mut host, &graph, mission_events.as_deref().unwrap()).unwrap();
        let accepted = host.checkpoint();
        host.save(&SaveStore::new(&root, scene), camera).unwrap();
        drop(host);
        drop(entry);
        (host, entry) = areas.continued(&root, start.area_ordinal).unwrap();
        assert_eq!(
            host.checkpoint(),
            accepted,
            "first accepted mission must cold-Continue exactly"
        );
        for _ in 0..60 {
            host.advance(1. / 60.).unwrap();
        }
        assert_eq!(host.state().other_nations, accepted.other_nations);
        assert_eq!(host.state().career, accepted.career);
        assert_eq!(host.state().wallet, accepted.wallet);
        format!("{note} Exact disk save/drop/new-Host Continue and60tick mission/reward nonrepeat passed.")
    } else {
        String::new()
    };
    let route_note = if let Some(routes) = &mission_routes {
        let note;
        (host, entry, note) = mission::run(
            host,
            entry,
            &mut areas,
            mission::Context {
                root: &root,
                output: &output,
                camera,
            },
            routes,
            mission_events.as_deref().unwrap(),
        )
        .unwrap();
        note
    } else {
        String::new()
    };
    let _keep_host = host;
    let _keep_entry = entry;
    let scope = earned_note.unwrap_or_else(|| {
        "FIRST CROSSING ONLY: no combat XP or first-healer claim; recruitment remains refused"
            .into()
    });
    let final_scope = if native {
        "Headless actual-cache earned onboarding and native Horutoto objective under explicit authored doorway/selector/variant policy. Native graphical input/event fidelity and later campaign remain unverified; roughly8km combined walking is a real burden."
    } else {
        "Headless actual cached-terrain travel/onboarding and bounded authored mission steps only, not native graphical input, native ruins exploration or full earned mission/campaign proof."
    };
    std::fs::write(output.join("report.txt"),format!(
        "PASS normal Windurst creation WAR1 XP0 partyempty; no trusted setup/restore or grants. Ordinary input crossed Woods→East at{crossed:?}, exact field/new-Host Continue. {scope} Ordinary reverse crossing/home walk and roster cold Continue exact; inventory preserved. {mission_note} {route_note} Fresh battlefield admission correctly refused. East first-manual distance1252.5m (measured{manual_distance:.1}m) at{manual_at:?}. Scope: {final_scope}\n" )).unwrap();
}
