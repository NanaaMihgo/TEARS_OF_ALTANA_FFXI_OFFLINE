//! Ordinary earned host continuation. Walking inputs are explicit, identity-
//! bound hints; every position change is performed by the live player motor.
//! Headless owned event execution does not establish graphical effect fidelity.
use super::*;
use world_core::windurst_charge as orb;

pub(super) struct Context<'a> {
    pub areas: &'a mut Areas,
    pub events: &'a asset_cache::events::Events,
    pub root: &'a Path,
    pub output: &'a Path,
    pub camera: world_host::save::Camera,
    pub walks: [&'a Path; 3],
    pub exports: &'a mut Option<windurst12_exports::Exports>,
}
fn export(
    context: &mut Context<'_>,
    notes: &mut Vec<String>,
    name: &str,
    host: &mut Host,
    entry: &CharacterEntry,
) -> Result<(), String> {
    if let Some(exports) = context.exports.as_mut() {
        let text = exports.save(name, host, entry, context.root, context.camera)?;
        note(context, notes, text)?;
    }
    Ok(())
}
fn input(name: &str) -> Result<PathBuf, String> {
    std::env::var_os(name)
        .map(PathBuf::from)
        .ok_or_else(|| format!("{name} required"))
}
fn points(host: &Host, path: &Path, output: &Path) -> Result<Vec<Vec3>, String> {
    use std::io::Read;
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|e| e.to_string())?
        .take(256 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    let points = fresh_route::trace_points(&bytes)?;
    let text = std::str::from_utf8(&bytes).map_err(|e| e.to_string())?;
    let area = host
        .state()
        .area
        .as_ref()
        .ok_or("Route has no current area")?;
    let header = text
        .lines()
        .find(|l| l.starts_with("scene="))
        .ok_or("Route binding missing")?;
    for binding in [
        format!("scene={:016x}", area.binding().scene),
        format!("population={:016x}", area.identity()),
    ] {
        if !header.split_whitespace().any(|s| s == binding) {
            return Err(format!(
                "Route {} has another scene/population",
                path.display()
            ));
        }
    }
    std::fs::write(
        output.join(path.file_name().ok_or("Route filename absent")?),
        bytes,
    )
    .map_err(|e| e.to_string())?;
    Ok(points)
}
fn follow(host: &mut Host, points: &[Vec3]) -> Result<(), String> {
    if points.is_empty() || host.state().player.position.distance(points[0]) > 6. {
        return Err(format!(
            "Route origin {:?} is not beside current player {:?}; no pose fallback",
            points.first(),
            host.state().player.position
        ));
    }
    fresh_route::walk(host, points[0], 0.12, 600)?;
    fresh_route::follow_trace(host, points)
}
fn note(context: &Context<'_>, notes: &mut Vec<String>, text: String) -> Result<(), String> {
    notes.push(text);
    std::fs::write(context.output.join("report.txt"), notes.join("\n") + "\n")
        .map_err(|e| e.to_string())
}
fn cold(
    mut host: Host,
    entry: CharacterEntry,
    context: &mut Context<'_>,
) -> Result<(Host, CharacterEntry), String> {
    let zone = host
        .state()
        .area
        .as_ref()
        .ok_or("No current area")?
        .binding()
        .area_ordinal;
    let scene = context.areas.zone(zone)?.scene;
    let before = host.checkpoint();
    host.save(&SaveStore::new(context.root, scene), context.camera)?;
    drop(host);
    drop(entry);
    let (host, entry) = context.areas.continued(context.root, zone)?;
    if host.checkpoint() != before || host.state().mission_pending.is_some() {
        return Err("Orb disk/drop/new Host Continue differed or retained a scene request".into());
    }
    Ok((host, entry))
}
fn talkable(host: &Host, actor: u32) -> bool {
    let state = host.state();
    let visible = state
        .npcs
        .iter()
        .filter(|n| state.npc_visible(n.id))
        .cloned()
        .collect::<Vec<_>>();
    already_talkable(&state.collision, state.player.position, &visible, actor)
}
fn begin(host: &mut Host, actor: u32, event: u16) -> Result<(ne::Cue, u64), String> {
    send(host, Command::CloseDialogue)?;
    if !talkable(host, actor)
        || !send(host, Command::Interact)?
        || host.state().conversation.npc_id() != Some(actor)
    {
        return Err(format!(
            "Orb actor {actor:#x} is not the ordinary interaction at {:?}",
            host.state().player.position
        ));
    }
    let cue = host
        .state()
        .mission_pending
        .ok_or("Orb interaction has no pending scene")?;
    let receipt = host
        .state()
        .windurst_charge_receipt(cue)
        .ok_or("Orb scene lacks bound receipt")?;
    let zone = host
        .state()
        .area
        .as_ref()
        .ok_or("No orb area")?
        .binding()
        .area_ordinal;
    if cue.zone != zone || cue.event != event || cue.nation != Nation::Windurst || cue.rank != 1 {
        return Err(format!("Unexpected orb scene {cue:?}"));
    }
    Ok((cue, receipt))
}
fn finish(
    host: &mut Host,
    events: &asset_cache::events::Events,
    cue: ne::Cue,
    receipt: u64,
) -> Result<String, String> {
    let before = host.checkpoint();
    let (work, seconds, pages, _) = run_event(events, &cue, host.state())?;
    if host.checkpoint() != before
        || send(host, Command::MissionEventResult { played: true, work })?
    {
        return Err("Receipt-free or presentation-only execution changed orb progress".into());
    }
    if !send(
        host,
        Command::MissionSceneResult {
            receipt,
            played: true,
        },
    )? {
        return Err("Current completed orb scene was refused".into());
    }
    send(host, Command::CloseDialogue)?;
    let after = host.checkpoint();
    let mut expected = before;
    expected.other_nations = after.other_nations;
    expected.windurst_charge = after.windurst_charge;
    expected.key_items = after.key_items;
    if after != expected {
        return Err("Orb scene changed unrelated gameplay".into());
    }
    if send(
        host,
        Command::MissionSceneResult {
            receipt,
            played: true,
        },
    )? || host.checkpoint() != after
    {
        return Err("Repeated orb scene result changed gameplay".into());
    }
    Ok(format!("PASS owned {}/{} completed headless {seconds:.2}s/{pages}pages/work{work}; current receipt committed once; graphical consumers unverified", cue.zone, cue.event))
}
fn repeat(host: &mut Host, actor: u32) -> Result<(), String> {
    let before = host.checkpoint();
    send(host, Command::CloseDialogue)?;
    if !talkable(host, actor) {
        return Err("Repeat check lost its ordinary actor".into());
    }
    send(host, Command::Interact)?;
    if host.state().mission_pending.is_some() || host.checkpoint() != before {
        return Err("Repeated orb interaction offered or changed completed work".into());
    }
    send(host, Command::CloseDialogue)?;
    Ok(())
}

pub(super) fn run(
    mut host: Host,
    mut entry: CharacterEntry,
    mut context: Context<'_>,
    notes: &mut Vec<String>,
) -> Result<(), String> {
    let baseline = host.checkpoint();
    let [city, captain, apururu] = context.walks;
    // A forward arrival trace does not prove its reversed stair/wall route.
    // This independently replayed outward trace starts at the actual briefing.
    let p = points(
        &host,
        &input("FFXI_WINDURST12_APURURU_EAST_TRACE")?,
        context.output,
    )?;
    follow(&mut host, &p)?;
    fresh_route::cross_to(&mut host, context.areas, context.root, context.camera, 116)?;
    stage(host.state().other_nations, 5)?;
    (host, entry) = cold(host, entry, &mut context)?;
    note(
        &context,
        notes,
        "PASS earned ordinary Woods→East travel/cold; arrival did not replace orb collection"
            .into(),
    )?;
    let field = points(
        &host,
        &input("FFXI_WINDURST12_FIELD_TRACE")?,
        context.output,
    )?;
    follow(&mut host, &field)?;
    if !talkable(&host, orb::PORE_OHRE) {
        fresh_route::near(&mut host, orb::PORE_OHRE, &context.areas.graph)?;
    }
    export(&mut context, notes, "pore-ready", &mut host, &entry)?;
    let (cue, receipt) = begin(&mut host, orb::PORE_OHRE, 46)?;
    let before = host.checkpoint();
    if send(
        &mut host,
        Command::MissionSceneResult {
            receipt,
            played: false,
        },
    )? || host.checkpoint() != before
    {
        return Err("Cancelled Pore scene granted access".into());
    }
    let (current, new_receipt) = begin(&mut host, orb::PORE_OHRE, 46)?;
    if current != cue
        || new_receipt == receipt
        || send(
            &mut host,
            Command::MissionSceneResult {
                receipt,
                played: true,
            },
        )?
    {
        return Err("Cancelled Pore receipt was reused".into());
    }
    let text = finish(&mut host, context.events, current, new_receipt)?;
    note(&context, notes, text)?;
    if host.state().windurst_charge.access() != orb::Access::Held {
        return Err("Pore did not grant one held access charm".into());
    }
    repeat(&mut host, orb::PORE_OHRE)?;
    (host, entry) = cold(host, entry, &mut context)?;
    fresh_route::cross_to(&mut host, context.areas, context.root, context.camera, 194)?;
    let inbound = points(
        &host,
        &input("FFXI_WINDURST12_DOOR_CORRIDOR_REVERSE")?,
        context.output,
    )?;
    // The first interior waypoint is7.4m from the arrival; walking directly
    // here is the exact bounded segment already verified by the door probe.
    // The original trace origin lies beyond the outward plane and cannot be
    // used as an alignment point without leaving the zone again.
    fresh_route::walk(&mut host, inbound[1], 0.12, 600)?;
    fresh_route::follow_trace(&mut host, &inbound[1..])?;
    repeat(&mut host, orb::GATE)?;
    let six = points(
        &host,
        &input("FFXI_WINDURST12_DOOR_SIX_TRACE")?,
        context.output,
    )?;
    for retrieve in [false, true] {
        follow(&mut host, &six[..1])?;
        for p in six.iter().skip(1) {
            fresh_route::walk(&mut host, *p, 0.12, 600)?;
            if host.pending_exit().is_some() {
                return Err("Orb platform walk crossed an unexpected boundary".into());
            }
            for i in 0_u8..6 {
                let progress = host.state().windurst_charge;
                let mask = if retrieve {
                    progress.retrieved()
                } else {
                    progress.placed()
                };
                let actor = orb::GIZMO_BASE + u32::from(i);
                if mask & (1 << i) != 0 || !talkable(&host, actor) {
                    continue;
                }
                let event = u16::from(i) + if retrieve { 58 } else { 46 };
                let name = format!(
                    "{}-{}-ready",
                    if retrieve { "retrieve" } else { "deposit" },
                    i + 1
                );
                export(&mut context, notes, &name, &mut host, &entry)?;
                let (mut cue, mut receipt) = begin(&mut host, actor, event)?;
                if mask == 0 {
                    // A real pending scene is saved and destroyed; its old
                    // completion may not satisfy a new host's current request.
                    (host, entry) = cold(host, entry, &mut context)?;
                    let before = host.checkpoint();
                    if send(
                        &mut host,
                        Command::MissionSceneResult {
                            receipt,
                            played: true,
                        },
                    )? || host.checkpoint() != before
                    {
                        return Err("Cold host accepted abandoned scene receipt".into());
                    }
                    let old = receipt;
                    (cue, receipt) = begin(&mut host, actor, event)?;
                    if receipt == old {
                        return Err("New host reused old scene receipt".into());
                    }
                }
                let text = finish(&mut host, context.events, cue, receipt)?;
                note(&context, notes, text)?;
                repeat(&mut host, actor)?;
                (host, entry) = cold(host, entry, &mut context)?;
            }
        }
        if retrieve {
            if host.state().windurst_charge.phase() != orb::Phase::Collected
                || host.state().windurst_charge.retrieved() != 0x3f
            {
                return Err("Walk did not retrieve all six distinct energized orbs".into());
            }
        } else {
            if host.state().windurst_charge.placed() != 0x3f {
                return Err("Walk did not deposit all six distinct dark orbs".into());
            }
            export(&mut context, notes, "charge-ready", &mut host, &entry)?;
            let (cue, receipt) = begin(&mut host, orb::GATE, 44)?;
            let before = host.checkpoint();
            if send(
                &mut host,
                Command::MissionSceneResult {
                    receipt,
                    played: false,
                },
            )? || host.checkpoint() != before
            {
                return Err("Cancelled charge consumed access or energized orbs".into());
            }
            let (cue_retry, receipt_retry) = begin(&mut host, orb::GATE, 44)?;
            if cue_retry != cue || receipt_retry == receipt {
                return Err("Charge retry reused an obsolete scene".into());
            }
            let text = finish(&mut host, context.events, cue_retry, receipt_retry)?;
            note(&context, notes, text)?;
            repeat(&mut host, orb::GATE)?;
            (host, entry) = cold(host, entry, &mut context)?;
        }
    }
    stage(host.state().other_nations, 6)?;
    let outbound = points(
        &host,
        &input("FFXI_WINDURST12_DOOR_CORRIDOR_FORWARD")?,
        context.output,
    )?;
    follow(&mut host, &outbound[..outbound.len() - 1])?;
    fresh_route::cross_to(&mut host, context.areas, context.root, context.camera, 116)?;
    (host, entry) = cold(host, entry, &mut context)?;
    let mut field_back = field;
    field_back.reverse();
    fresh_route::walk(&mut host, field_back[0], 0.12, 1200)?;
    follow(&mut host, &field_back)?;
    fresh_route::cross_to(&mut host, context.areas, context.root, context.camera, 241)?;
    let p = points(&host, &city.join("woods-east-to-port.log"), context.output)?;
    follow(&mut host, &p)?;
    let p = points(&host, captain, context.output)?;
    follow(&mut host, &p)?;
    let p = points(&host, apururu, context.output)?;
    follow(&mut host, &p)?;
    export(&mut context, notes, "report-ready", &mut host, &entry)?;
    let (cue, receipt) = begin(&mut host, ne::APURURU.id, 145)?;
    let text = finish(&mut host, context.events, cue, receipt)?;
    note(&context, notes, text)?;
    (host, entry) = cold(host, entry, &mut context)?;
    stage(host.state().other_nations, 7)?;
    let after = host.checkpoint();
    if after.windurst_charge.phase() != orb::Phase::Reported
        || orb::GLOW_ITEMS.into_iter().any(|i| after.key_items.has(i))
        || after.key_items.has(KeyItem::SoutheasternStarCharm)
        || after.career != baseline.career
        || after.wallet != baseline.wallet
        || after.inventory != baseline.inventory
        || after.windurst_experiment != baseline.windurst_experiment
    {
        return Err("Completed orb route lost earlier earning or retained mission items".into());
    }
    // Completed Apururu may no longer have pages, so an ordinary repeated
    // Interact can refuse. It must neither open a mission nor change progress.
    send(&mut host, Command::Interact)?;
    if host.state().mission_pending.is_some() || host.checkpoint() != after {
        return Err("Report repeated mission work or rewards".into());
    }
    send(&mut host, Command::CloseDialogue)?;
    drop(entry);
    note(&context, notes, "PASS earned walked six deposits→charge→six retrievals→intact report145; exact cold Continue at all item phases and both first pending receptacle scenes; cancellation/stale/repeat refused, prior earning preserved. Rank reward remains the later ordinary mission step. Graphical actors/cameras/effects and human acceptance remain open.".into())
}
