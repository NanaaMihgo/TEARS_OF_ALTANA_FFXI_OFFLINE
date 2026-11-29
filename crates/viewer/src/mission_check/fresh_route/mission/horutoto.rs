//! Opt-in fresh-character Horutoto acceptance. Hints drive ordinary Input;
//! no checkpoint, level, party, position or item setup is applied here.
use super::*;
use crate::mission_check::horutoto_exports::Exports;
use world_core::windurst_experiment::{self as experiment, Phase};

const FILES: [&str; 16] = [
    "east-outbound.log",
    "east-return.log",
    "inner-to-gate.log",
    "inner-return.log",
    "gizmo-0-outbound.log",
    "gizmo-0-return.log",
    "gizmo-1-outbound.log",
    "gizmo-1-return.log",
    "gizmo-2-outbound.log",
    "gizmo-2-return.log",
    "gizmo-3-outbound.log",
    "gizmo-3-return.log",
    "gizmo-4-outbound.log",
    "gizmo-4-return.log",
    "gizmo-5-outbound.log",
    "gizmo-5-return.log",
];
pub(super) struct Routes {
    traces: Vec<Trace>,
}
impl Routes {
    pub(super) fn read(root: &Path) -> Result<Self, String> {
        let traces = FILES
            .into_iter()
            .map(|name| {
                let mut bytes = Vec::new();
                std::fs::File::open(root.join(name))
                    .map_err(|e| format!("Native trace {name}: {e}"))?
                    .take(256 * 1024 + 1)
                    .read_to_end(&mut bytes)
                    .map_err(|e| e.to_string())?;
                Trace::decode(name, bytes)
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self { traces })
    }
    pub(super) fn require_owned_events(
        &self,
        events: &asset_cache::events::Events,
    ) -> Result<(), String> {
        let pairs = (48..=59).map(|event| (192, event));
        for (zone, event) in [(240, 90), (240, 93), (240, 94), (192, 42)]
            .into_iter()
            .chain(pairs)
        {
            let loaded = events.zone(zone).ok_or(format!(
                "Actual native route requires owned event zone{zone}"
            ))?;
            if loaded.data.joining(event).is_empty() {
                return Err(format!(
                    "Actual native route requires owned event {zone}/{event} before departure"
                ));
            }
        }
        Ok(())
    }
}
fn follow(
    trace: &Trace,
    host: &mut Host,
    notes: &mut Vec<String>,
    metres: &mut f32,
) -> Result<(), String> {
    // Gate interaction can finish a few metres from its cinematic stage.
    // Physically align to the first hint; never assign the starting pose.
    let first = trace.points[0];
    let distance = host.state().player.position.distance(first);
    if distance > 0.25 {
        if distance > 6. {
            return Err(format!(
                "{} origin is{distance:.2}m away; no pose fallback",
                trace.name
            ));
        }
        walk(host, first, 0.12, 600)?;
        if host.pending_exit().is_some() {
            return Err("Native trace alignment crossed an unexpected boundary".into());
        }
    }
    let before = host.state().player.distance_walked;
    notes.push(trace.follow(host)?);
    *metres += host.state().player.distance_walked - before;
    Ok(())
}
fn owned(
    host: &mut Host,
    events: &asset_cache::events::Events,
    actor: u32,
    event: u16,
    before_stage: u8,
    after_stage: u8,
) -> Result<String, String> {
    progress(host, before_stage)?;
    let before = host.checkpoint();
    let sequence = host
        .state()
        .battle
        .entries()
        .back()
        .map_or(0, |e| e.sequence + 1);
    if !send(host, Command::Interact)? || host.state().conversation.npc_id() != Some(actor) {
        return Err(format!(
            "Ordinary native interaction refused actor{actor:#x} at{:?}",
            host.state().player.position
        ));
    }
    let cue = host
        .state()
        .mission_pending
        .ok_or("Native interaction did not await its real presentation")?;
    let zone = host
        .state()
        .area
        .as_ref()
        .ok_or("Native event area missing")?
        .binding()
        .area_ordinal;
    if cue.nation != Nation::Windurst || cue.rank != 1 || cue.zone != zone || cue.event != event {
        return Err(format!(
            "Unexpected actual native cue{cue:?}, expected{zone}/{event}"
        ));
    }
    let (work, seconds, pages, speakers) = run_event(events, &cue, host.state())?;
    if (zone == 240 && pages == 0)
        || (zone == 192
            && event == 42
            && (pages != 26
                || !speakers.iter().any(|s| s == "Ajido-Marujido")
                || !speakers.iter().any(|s| s == "Apururu")))
    {
        return Err(format!("Owned native event{zone}/{event} presentation evidence differs: pages{pages}, speakers{speakers:?}"));
    }
    if !send(host, Command::CloseDialogue)?
        || !send(host, Command::MissionEventResult { played: true, work })?
    {
        return Err(format!(
            "Actual owned native event{zone}/{event} did not commit its current request"
        ));
    }
    progress(host, after_stage)?;
    let after = host.checkpoint();
    let mut expected = before;
    expected.other_nations = after.other_nations;
    expected.key_items = after.key_items;
    expected.windurst_experiment = after.windurst_experiment;
    if expected != after {
        return Err("Native scene altered unrelated gameplay/resources/inventory".into());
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
                        ..
                    }
                )
        })
        .count();
    if steps != usize::from(after_stage != before_stage) {
        return Err(format!(
            "Native event{zone}/{event} emitted{steps} objective receipts"
        ));
    }
    if host.state().mission_pending.is_some()
        || send(host, Command::MissionEventResult { played: true, work })?
        || host.checkpoint() != after
    {
        return Err("Stale native result replayed or changed gameplay".into());
    }
    Ok(format!("PASS ordinary actor{actor:#010x} actual owned{zone}/{event}: headless VM{seconds:.2}s/{pages}pages, speakers{speakers:?}, returned work{work} NOT used as item/eligibility authority; stage{before_stage}→{after_stage}, exactly{steps} objective receipt(s), stale result refused, unrelated checkpoint fields unchanged"))
}
fn cancel(host: &mut Host, actor: u32, event: u16) -> Result<String, String> {
    let before = host.checkpoint();
    if !send(host, Command::Interact)?
        || host.state().conversation.npc_id() != Some(actor)
        || host
            .state()
            .mission_pending
            .is_none_or(|c| c.event != event)
        || send(
            host,
            Command::MissionEventResult {
                played: false,
                work: 0,
            },
        )?
        || !send(host, Command::CloseDialogue)?
        || host.checkpoint() != before
        || host.state().mission_pending.is_some()
    {
        return Err("Cancelled native interaction changed objective/item state".into());
    }
    Ok(format!("PASS ordinary actor{actor:#010x} event{event} cancellation: no key, selector, stage or unrelated checkpoint change"))
}
fn repeat(host: &mut Host, actor: u32) -> Result<String, String> {
    let before = host.checkpoint();
    let opened = send(host, Command::Interact)?;
    if (opened
        && (host.state().conversation.npc_id() != Some(actor)
            || !send(host, Command::CloseDialogue)?))
        || host.state().mission_pending.is_some()
        || send(
            host,
            Command::MissionEventResult {
                played: true,
                work: 0,
            },
        )?
        || host.checkpoint() != before
    {
        return Err("Repeated native interaction/result changed checkpoint or ownership".into());
    }
    Ok(format!("PASS repeated actor{actor:#010x} interaction opened{opened}; complete checkpoint unchanged and no accepting pending result"))
}
fn milestone(
    exports: &mut Option<Exports>,
    name: &str,
    host: &mut Host,
    entry: &world_host::identity::CharacterEntry,
    context: &Context<'_>,
    recipient: (u32, u16),
) -> Result<Option<String>, String> {
    exports
        .as_mut()
        .map(|e| {
            e.save(
                name,
                host,
                entry,
                context.root,
                context.camera,
                recipient.0,
                recipient.1,
            )
        })
        .transpose()
}
pub(super) fn run(
    mut host: Host,
    mut entry: world_host::identity::CharacterEntry,
    areas: &mut Areas,
    context: Context<'_>,
    city: &super::Routes,
    native: &Routes,
    events: &asset_cache::events::Events,
) -> Result<(Host, world_host::identity::CharacterEntry, String), String> {
    native.require_owned_events(events)?;
    let output = context.output.join("horutoto-route");
    std::fs::create_dir(&output).map_err(|e| e.to_string())?;
    for trace in city.traces.iter().chain(native.traces.iter()) {
        std::fs::write(output.join(trace.name), &trace.bytes).map_err(|e| e.to_string())?;
    }
    std::fs::write(
        output.join("authored-doorways.txt"),
        world_host::connections::windurst_experiment::ROWS.join("\n"),
    )
    .map_err(|e| e.to_string())?;
    let report = output.join("report.txt");
    let mut notes=vec!["INCOMPLETE fresh earned native Horutoto1-1 acceptance. Normal creation/onboarding/Warrior2/home party precede this route, with no trusted level/gear/roster/position/item grants. Actual owned Gate192/42 and six extraction pairs; doorway bounds, ground-side targets, host-selected broken index and pair associations are EXPLICIT ENGINE-AUTHORED policy. East116 arrival grants nothing. Headless automatic dialogue only: no graphical/native model/camera/input fidelity claim. Roughly8.2km combined starter+mission travel remains a substantial burden.".into()];
    write_report(&report, &notes)?;
    let mut exports = Exports::configured()?;
    let baseline = host.checkpoint();
    let mut metres = 0.;
    let result = (|| -> Result<(Host, world_host::identity::CharacterEntry), String> {
        progress(&host, 0)?;
        if host.state().windurst_experiment.phase() != Phase::Required {
            return Err("Fresh native mission lacks its adopted Required marker".into());
        }
        follow(&city.traces[0], &mut host, &mut notes, &mut metres)?;
        cross_to(&mut host, areas, context.root, context.camera, 240)?;
        follow(&city.traces[1], &mut host, &mut notes, &mut metres)?;
        notes.push(owned(&mut host, events, ne::HAKKURU_RINKURU.id, 90, 0, 1)?);
        (host, entry) = cold(host, entry, areas, &context, 240, 1)?;
        notes.push(
            "PASS exact disk/drop/new-Host briefing Continue, Required marker and60tick no repeat"
                .into(),
        );
        write_report(&report, &notes)?;
        follow(&city.traces[2], &mut host, &mut notes, &mut metres)?;
        cross_to(&mut host, areas, context.root, context.camera, 241)?;
        follow(&city.traces[3], &mut host, &mut notes, &mut metres)?;
        cross_to(&mut host, areas, context.root, context.camera, 116)?;
        progress(&host, 1)?;
        if host
            .state()
            .key_items
            .has(world_core::key_items::KeyItem::CrackedManaOrb)
        {
            return Err("East arrival granted an orb without an examination".into());
        }
        notes.push("PASS ordinary Woods→East crossing retained stage1 with no orb; old arrival shortcut suppressed".into());
        follow(&native.traces[0], &mut host, &mut notes, &mut metres)?;
        if let Some(note) = milestone(
            &mut exports,
            "east-doorway",
            &mut host,
            &entry,
            &context,
            (0, 0),
        )? {
            notes.push(note);
        }
        cross_to(&mut host, areas, context.root, context.camera, 192)?;
        progress(&host, 1)?;
        notes.push("PASS ordinary actual eastern tower doorway→positive-X Inner192 entrance, supported host transport; negative-X N6 spawn was not used".into());
        follow(&native.traces[2], &mut host, &mut notes, &mut metres)?;
        near(&mut host, experiment::GATE, &areas.graph)?;
        if let Some(note) = milestone(
            &mut exports,
            "gate-ready",
            &mut host,
            &entry,
            &context,
            (experiment::GATE, 42),
        )? {
            notes.push(note);
        }
        notes.push(cancel(&mut host, experiment::GATE, 42)?);
        notes.push(owned(&mut host, events, experiment::GATE, 42, 1, 1)?);
        if host.state().windurst_experiment.phase() != Phase::Searching
            || host.state().windurst_experiment.examined() != 0
        {
            return Err("Gate scene did not open a fresh durable search".into());
        }
        let selected = host
            .state()
            .windurst_experiment
            .selected()
            .ok_or("Successful Gate did not retain authored selector")?;
        notes.push(format!("AUTHORED selection persisted once: index{selected}; this is host-clock policy, not recovered native server selection"));
        notes.push(repeat(&mut host, experiment::GATE)?);
        (host, entry) = cold(host, entry, areas, &context, 192, 1)?;
        notes.push(
            "PASS exact disk/drop/new-Host Gate/search/selector Continue and60tick no repeat"
                .into(),
        );
        if let Some(note) = milestone(
            &mut exports,
            "search",
            &mut host,
            &entry,
            &context,
            (experiment::GATE, 42),
        )? {
            notes.push(note);
        }
        write_report(&report, &notes)?;
        for index in (0..experiment::GIZMOS).filter(|i| *i != selected) {
            follow(
                &native.traces[4 + usize::from(index) * 2],
                &mut host,
                &mut notes,
                &mut metres,
            )?;
            let actor = experiment::ANCIENT_BASE + u32::from(index);
            if index == if selected == 0 { 1 } else { 0 } {
                if let Some(note) = milestone(
                    &mut exports,
                    "intact-ready",
                    &mut host,
                    &entry,
                    &context,
                    (actor, 48 + u16::from(index) * 2),
                )? {
                    notes.push(note);
                }
            }
            let mask = host.state().windurst_experiment.examined();
            notes.push(owned(
                &mut host,
                events,
                actor,
                48 + u16::from(index) * 2,
                1,
                1,
            )?);
            if host.state().windurst_experiment.examined() != (mask | (1 << index))
                || host
                    .state()
                    .key_items
                    .has(world_core::key_items::KeyItem::CrackedManaOrb)
            {
                return Err("Intact examination granted orb or altered wrong mask".into());
            }
            notes.push(repeat(&mut host, actor)?);
            follow(
                &native.traces[5 + usize::from(index) * 2],
                &mut host,
                &mut notes,
                &mut metres,
            )?;
            write_report(&report, &notes)?;
        }
        let expected_mask = 0x3f & !(1 << selected);
        if host.state().windurst_experiment.examined() != expected_mask {
            return Err("Five intact examinations were not retained".into());
        }
        (host, entry) = cold(host, entry, areas, &context, 192, 1)?;
        notes.push("PASS exact disk/drop/new-Host all-five-intact mask/selector Continue, no orb and no duplicate grant".into());
        follow(
            &native.traces[4 + usize::from(selected) * 2],
            &mut host,
            &mut notes,
            &mut metres,
        )?;
        let actor = experiment::ANCIENT_BASE + u32::from(selected);
        let event = 49 + u16::from(selected) * 2;
        if let Some(note) = milestone(
            &mut exports,
            "selected-ready",
            &mut host,
            &entry,
            &context,
            (actor, event),
        )? {
            notes.push(note);
        }
        notes.push(cancel(&mut host, actor, event)?);
        notes.push(owned(&mut host, events, actor, event, 1, 2)?);
        if host.state().windurst_experiment.phase() != Phase::OrbHeld
            || host.state().windurst_experiment.examined() != 0x3f
            || !host
                .state()
                .key_items
                .has(world_core::key_items::KeyItem::CrackedManaOrb)
        {
            return Err("Selected receptacle did not grant exactly the cracked Mana Orb".into());
        }
        notes.push("PASS one actual selected examination granted owned key identity28 (engine code73), stage2; no physical inventory item/XP/gil was manufactured".into());
        notes.push(repeat(&mut host, actor)?);
        (host, entry) = cold(host, entry, areas, &context, 192, 2)?;
        notes.push(
            "PASS exact disk/drop/new-Host held-orb/key/stage2 Continue and60tick no repeat".into(),
        );
        if let Some(note) = milestone(
            &mut exports,
            "held-orb",
            &mut host,
            &entry,
            &context,
            (actor, event),
        )? {
            notes.push(note);
        }
        write_report(&report, &notes)?;
        follow(
            &native.traces[5 + usize::from(selected) * 2],
            &mut host,
            &mut notes,
            &mut metres,
        )?;
        follow(&native.traces[3], &mut host, &mut notes, &mut metres)?;
        cross_to(&mut host, areas, context.root, context.camera, 116)?;
        follow(&native.traces[1], &mut host, &mut notes, &mut metres)?;
        cross_to(&mut host, areas, context.root, context.camera, 241)?;
        follow(&city.traces[4], &mut host, &mut notes, &mut metres)?;
        cross_to(&mut host, areas, context.root, context.camera, 240)?;
        follow(&city.traces[1], &mut host, &mut notes, &mut metres)?;
        if let Some(note) = milestone(
            &mut exports,
            "report-ready",
            &mut host,
            &entry,
            &context,
            (ne::HAKKURU_RINKURU.id, 94),
        )? {
            notes.push(note);
        }
        notes.push(cancel(&mut host, ne::HAKKURU_RINKURU.id, 94)?);
        notes.push(owned(&mut host, events, ne::HAKKURU_RINKURU.id, 94, 2, 3)?);
        if host.state().windurst_experiment.phase() != Phase::Reported
            || host
                .state()
                .key_items
                .has(world_core::key_items::KeyItem::CrackedManaOrb)
        {
            return Err("Report did not consume the actual orb once".into());
        }
        (host, entry) = cold(host, entry, areas, &context, 240, 3)?;
        notes.push(
            "PASS exact disk/drop/new-Host reported/consumed-orb Continue and60tick no repeat"
                .into(),
        );
        notes.push(repeat(&mut host, ne::HAKKURU_RINKURU.id)?);
        if let Some(note) = milestone(
            &mut exports,
            "reported",
            &mut host,
            &entry,
            &context,
            (ne::HAKKURU_RINKURU.id, 94),
        )? {
            notes.push(note);
        }
        if host.state().career != baseline.career
            || host.state().wallet != baseline.wallet
            || host.state().inventory != baseline.inventory
            || host.state().key_items != baseline.key_items
            || host.state().progression.wins != baseline.progression.wins
        {
            return Err(
                "Native mission altered earned career/currency/inventory/final keys/wins".into(),
            );
        }
        notes.push(format!("PASS actual mission traces{metres:.3}m of host walking (excludes gate/actor alignment), in addition to earlier roughly1.6km starter route; about8km combined remains a burden. Active rank1 stage3, no rank completion/reward or unrelated grants; all six actual actors examined, cold state and one-time item/report verified."));
        Ok((host, entry))
    })();
    match result {
        Ok((host, entry)) => {
            notes[0] = notes[0].replacen("INCOMPLETE", "PASS", 1);
            write_report(&report, &notes)?;
            if let Some(exports) = exports {
                exports.finish(&report)?;
            }
            Ok((host,entry,format!("NATIVE HORUTOTO EARNED ROUTE PASS: ordinary actual eastern-tower travel, actual owned192/42 and all six gizmo examinations, one owned key28, ordinary240/94 consumption/report; active rank1 stage3, exact disk cold milestones, cancel/stale/repeat refused; no setup or unrelated reward. Explicit authored link/selector/variant policy; headless only, graphics unverified. Trace walking{metres:.3}m plus earlier starter route. See {}",report.display())))
        }
        Err(error) => {
            notes.push(format!(
                "FAIL {error}; no position/item/progression fallback"
            ));
            write_report(&report, &notes)?;
            Err(error)
        }
    }
}
