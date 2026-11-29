//! Optional ordinary mission1-1 travel after earned creation/onboarding.
//! East116 is the existing authored ruins stand-in, not native ruins exploration.
use super::*;
use std::io::Read;
mod horutoto;

const FILES: [&str; 5] = [
    "woods-outbound.log",
    "port-to-orastery-full-fine.log",
    "port-return-full-fine.log",
    "woods-to-east.log",
    "woods-east-to-port.log",
];
struct Trace {
    name: &'static str,
    bytes: Vec<u8>,
    points: Vec<Vec3>,
    scene: u64,
    population: u64,
}
impl Trace {
    fn decode(name: &'static str, bytes: Vec<u8>) -> Result<Self, String> {
        let points = trace_points(&bytes)?;
        let text = std::str::from_utf8(&bytes).map_err(|e| e.to_string())?;
        let header = text
            .lines()
            .find(|line| line.starts_with("scene="))
            .ok_or("Mission walking trace lacks scene/population binding")?;
        let binding = |name: &str| -> Result<u64, String> {
            let value = header
                .split_whitespace()
                .find_map(|part| part.strip_prefix(name))
                .ok_or("Missing mission trace identity")?;
            if value.len() != 16 {
                return Err("Malformed mission trace identity".into());
            }
            u64::from_str_radix(value, 16).map_err(|e| e.to_string())
        };
        let scene = binding("scene=")?;
        let population = binding("population=")?;
        if scene == 0 || population == 0 {
            return Err("Zero mission trace identity".into());
        }
        Ok(Self {
            name,
            bytes,
            points,
            scene,
            population,
        })
    }
    fn follow(&self, host: &mut Host) -> Result<String, String> {
        let area = host
            .state()
            .area
            .as_ref()
            .ok_or("Mission walk has no area")?;
        if area.binding().scene != self.scene || area.identity() != self.population {
            return Err(format!(
                "{} does not match the actual host scene/population",
                self.name
            ));
        }
        let walked = host.state().player.distance_walked;
        follow_trace(host, &self.points).map_err(|e| format!("{}: {e}", self.name))?;
        let polyline: f32 = self.points.windows(2).map(|p| p[0].distance(p[1])).sum();
        Ok(format!("PASS ordinary {}: {} points, actual host walking{:.3}m, waypoint polyline{polyline:.3}m, fingerprint{:016x}; no unexpected crossing",
            self.name, self.points.len(), host.state().player.distance_walked-walked,
            world_host::save::fingerprint(&self.bytes)))
    }
}
pub(super) struct Routes {
    traces: Vec<Trace>,
    native: Option<horutoto::Routes>,
}
impl Routes {
    pub(super) fn read(root: &Path) -> Result<Self, String> {
        let traces = FILES
            .into_iter()
            .map(|name| {
                let mut bytes = Vec::new();
                std::fs::File::open(root.join(name))
                    .map_err(|e| format!("Mission trace {name}: {e}"))?
                    .take(256 * 1024 + 1)
                    .read_to_end(&mut bytes)
                    .map_err(|e| e.to_string())?;
                Trace::decode(name, bytes)
            })
            .collect::<Result<Vec<_>, _>>()?;
        let native = std::env::var_os("FFXI_WINDURST_HORUTOTO_TRACES")
            .map(|root| horutoto::Routes::read(Path::new(&root)))
            .transpose()?;
        Ok(Self { traces, native })
    }
    pub(super) fn validate_native_mode(
        &self,
        enabled: bool,
        events: &asset_cache::events::Events,
    ) -> Result<(), String> {
        match (enabled,self.native.as_ref()) {
            (true,Some(routes)) => routes.require_owned_events(events),
            (false,None) => Ok(()),
            _ => Err("Native Horutoto trace opt-in and exact catalog capability must be supplied together".into()),
        }
    }
}
pub(super) struct Context<'a> {
    pub root: &'a Path,
    pub output: &'a Path,
    pub camera: world_host::save::Camera,
}
fn progress(host: &Host, stage: u8) -> Result<(), String> {
    let value = host.state().other_nations.progress(Nation::Windurst);
    if value.rank() != 0 || !value.active() || value.stage() != stage || value.titled() {
        return Err(format!(
            "Expected earned Windurst active rank1 stage{stage}, got{value:?}"
        ));
    }
    if host.state().health.hp == 0 {
        return Err("Mission walking character is downed".into());
    }
    Ok(())
}
fn cold(
    mut host: Host,
    entry: world_host::identity::CharacterEntry,
    areas: &mut Areas,
    context: &Context<'_>,
    zone: u16,
    stage: u8,
) -> Result<(Host, world_host::identity::CharacterEntry), String> {
    progress(&host, stage)?;
    let saved = host.checkpoint();
    let scene = areas.zone(zone)?.scene;
    host.save(&SaveStore::new(context.root, scene), context.camera)?;
    drop(host);
    drop(entry);
    let (mut host, entry) = areas.continued(context.root, zone)?;
    if host.checkpoint() != saved {
        return Err(format!(
            "Mission stage{stage} area{zone} disk/new-Host Continue differs"
        ));
    }
    for _ in 0..60 {
        host.advance(1. / 60.)?;
    }
    if host.state().other_nations != saved.other_nations
        || host.state().career != saved.career
        || host.state().wallet != saved.wallet
        || host.state().inventory != saved.inventory
        || host.state().key_items != saved.key_items
        || host.state().windurst_experiment != saved.windurst_experiment
    {
        return Err(format!(
            "Mission stage{stage} rewards/progression repeated after Continue"
        ));
    }
    Ok((host, entry))
}
fn talk(
    host: &mut Host,
    events: &asset_cache::events::Events,
    stage: u8,
    event: u16,
) -> Result<String, String> {
    let captain = ne::HAKKURU_RINKURU;
    progress(host, stage - 1)?;
    let before = host.checkpoint();
    let sequence = host
        .state()
        .battle
        .entries()
        .back()
        .map_or(0, |e| e.sequence + 1);
    if !send(host, Command::Interact)? || host.state().conversation.npc_id() != Some(captain.id) {
        return Err(format!(
            "Orastery ordinary interaction refused at{:?}; nearest dialogue{:?}",
            host.state().player.position,
            host.state().conversation.npc_id()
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
            } if npc == captain.id => ne::cue(nation, rank, step, npc, advances),
            _ => None,
        })
        .ok_or("Orastery interaction emitted no actual owned mission cue")?;
    if cue.nation != Nation::Windurst
        || cue.rank != 1
        || cue.step != stage
        || cue.zone != 240
        || cue.event != event
        || !cue.advances
        || cue.outcome != Outcome::Always
        || host.state().mission_pending.is_some()
    {
        return Err(format!("Unexpected Orastery event cue{cue:?}"));
    }
    // Current authored Always steps advance at ordinary talk, before the
    // presentation. Execute the real event anyway; do not submit a fake result.
    progress(host, stage)?;
    let (work, seconds, pages, speakers) = run_event(events, &cue, host.state())?;
    if pages == 0 || !send(host, Command::CloseDialogue)? {
        return Err("Owned Orastery event lacked pages or could not close dialogue".into());
    }
    let after = host.checkpoint();
    let mut expected = before;
    expected.other_nations = after.other_nations; // expected value only; never restored.
    if after != expected || send(host, Command::MissionEventResult { played: true, work })? {
        return Err("Orastery talk altered unrelated state or accepted an unowned result".into());
    }
    let steps = host.state().battle.entries().iter().filter(|e| e.sequence >= sequence
        && matches!(e.kind, world_core::battle::Kind::MissionStep { nation: Nation::Windurst, rank: 1, step } if step == stage)).count();
    if steps != 1 {
        return Err("Orastery objective did not advance exactly once".into());
    }
    Ok(format!("PASS ordinary Hakkuru talk240/{event}: owned headless VM{seconds:.2}s/{pages}pages, work{work}, speakers{speakers:?}; exact stage{stage}, one receipt, unrelated checkpoint fields unchanged; current Always policy advances at talk"))
}
fn write_report(path: &Path, notes: &[String]) -> Result<(), String> {
    use std::io::Write;
    let temporary = path.with_extension("pending");
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .map_err(|e| e.to_string())?;
    let result = (|| {
        file.write_all(notes.join("\n").as_bytes())?;
        file.sync_all()?;
        drop(file);
        // Same-directory rename commits the complete status/body together.
        // Until then the prior report still says INCOMPLETE, including after
        // a failed final write. Never truncate it and expose a partial PASS.
        std::fs::rename(&temporary, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    result.map_err(|e| e.to_string())
}
pub(super) fn run(
    mut host: Host,
    mut entry: world_host::identity::CharacterEntry,
    areas: &mut Areas,
    context: Context<'_>,
    routes: &Routes,
    events: &asset_cache::events::Events,
) -> Result<(Host, world_host::identity::CharacterEntry, String), String> {
    if host.state().windurst_experiment_capability.is_some() {
        let native = routes
            .native
            .as_ref()
            .ok_or("Native Horutoto route inputs required")?;
        return horutoto::run(host, entry, areas, context, routes, native, events);
    }
    let output = context.output.join("mission-route");
    std::fs::create_dir(&output).map_err(|e| format!("Exclusive mission output: {e}"))?;
    for trace in &routes.traces {
        std::fs::write(output.join(trace.name), &trace.bytes).map_err(|e| e.to_string())?;
    }
    let report = output.join("report.txt");
    let mut notes = vec!["INCOMPLETE earned mission1-1 continuation. Every position is ordinary movement/host crossing, no setup grants. Actual owned240/90 and240/94 events; East116 arrival is the EXISTING AUTHORED RUINS STAND-IN, not Horutoto exploration. Headless automatic choices; graphical fidelity and full campaign remain unverified. Roughly2km extra city walking beyond the starter roughly1.6km remains a usability burden.".into()];
    write_report(&report, &notes)?;
    let baseline = host.checkpoint();
    let result = (|| -> Result<(Host, world_host::identity::CharacterEntry), String> {
        progress(&host, 0)?;
        notes.push(routes.traces[0].follow(&mut host)?);
        cross_to(&mut host, areas, context.root, context.camera, 240)?;
        progress(&host, 0)?;
        notes.push(
            "PASS ordinary live Woods→Port crossing; mission still waits for Orastery".into(),
        );
        notes.push(routes.traces[1].follow(&mut host)?);
        notes.push(talk(&mut host, events, 1, 90)?);
        // Explicitly drop both objects at every persistence gate; no restore
        // helper receives an injected checkpoint or manufactured progression.
        (host, entry) = cold(host, entry, areas, &context, 240, 1)?;
        notes.push("PASS Orastery briefing disk/new-Host exact Continue +60tick nonrepeat".into());
        write_report(&report, &notes)?;
        notes.push(routes.traces[2].follow(&mut host)?);
        cross_to(&mut host, areas, context.root, context.camera, 241)?;
        progress(&host, 1)?;
        notes.push(routes.traces[3].follow(&mut host)?);
        cross_to(&mut host, areas, context.root, context.camera, 116)?;
        progress(&host, 2)?;
        notes.push("PASS ordinary Woods→East crossing advanced ONLY the existing authored East116 ruins-arrival stand-in to stage2; no native ruins entered".into());
        (host, entry) = cold(host, entry, areas, &context, 116, 2)?;
        notes.push("PASS authored arrival disk/new-Host exact Continue +60tick nonrepeat".into());
        write_report(&report, &notes)?;
        cross_to(&mut host, areas, context.root, context.camera, 241)?;
        progress(&host, 2)?;
        notes.push(routes.traces[4].follow(&mut host)?);
        cross_to(&mut host, areas, context.root, context.camera, 240)?;
        notes.push(routes.traces[1].follow(&mut host)?);
        notes.push(talk(&mut host, events, 3, 94)?);
        (host, entry) = cold(host, entry, areas, &context, 240, 3)?;
        notes.push("PASS mission1-1 report disk/new-Host exact Continue +60tick nonrepeat; rank1 not completed".into());
        let complete = host.checkpoint();
        // A placed NPC without a current cue legitimately loses its talk
        // pages. A repeat may therefore refuse, or open harmless dialogue.
        let reopened = send(&mut host, Command::Interact)?;
        if (reopened && !send(&mut host, Command::CloseDialogue)?)
            || host.checkpoint() != complete
            || host.state().mission_pending.is_some()
        {
            return Err(
                "Repeated ordinary Orastery report changed completed objective/reward".into(),
            );
        }
        notes.push(format!("PASS repeated ordinary report interaction opened{reopened}; checkpoint unchanged and no pending result"));
        if host.state().career != baseline.career
            || host.state().wallet != baseline.wallet
            || host.state().inventory != baseline.inventory
            || host.state().key_items != baseline.key_items
            || host.state().progression.wins != baseline.progression.wins
        {
            return Err(
                "Mission walking changed earned career/currency/inventory/key/win records".into(),
            );
        }
        notes.push("PASS bounded earned mission1-1 through current authored stand-in: active rank1 stage3, no rank/XP/gil/gear/roster grants, repeated report unchanged".into());
        Ok((host, entry))
    })();
    match result {
        Ok((host, entry)) => {
            notes[0] = notes[0].replacen("INCOMPLETE", "PASS", 1);
            write_report(&report, &notes)?;
            Ok((host, entry, format!("EARNED MISSION1-1 ROUTE PASS: ordinary Port briefing240/90, existing authored East116 ruins-arrival stand-in, ordinary Port report240/94; active rank1 stage3, exact disk cold at all3 milestones, duplicate report/reward refused; no rank reward or unrelated progression granted. See {}. Actual native ruins, graphical event fidelity and later missions remain unverified.", report.display())))
        }
        Err(error) => {
            notes.push(format!(
                "FAIL {error}; no teleport/pose/progression fallback"
            ));
            write_report(&report, &notes)?;
            Err(error)
        }
    }
}

#[test]
fn fresh_windurst_mission_report_commits_status_atomically_and_preserves_incomplete_on_failure() {
    let root = std::env::temp_dir().join(format!(
        "ffxi-mission-report-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    let path = root.join("report.txt");
    let incomplete = vec![
        "INCOMPLETE bounded mission".to_owned(),
        "FAIL blocked path".into(),
    ];
    write_report(&path, &incomplete).unwrap();
    let success = vec![
        "PASS bounded mission; stand-in remains explicit".to_owned(),
        "PASS final checks".into(),
    ];
    // An occupied pending path must neither overwrite another file nor
    // replace the existing incomplete report with premature success.
    std::fs::write(path.with_extension("pending"), b"exclusive sentinel").unwrap();
    assert!(write_report(&path, &success).is_err());
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        incomplete.join("\n")
    );
    assert_eq!(
        std::fs::read(path.with_extension("pending")).unwrap(),
        b"exclusive sentinel"
    );
    std::fs::remove_file(path.with_extension("pending")).unwrap();
    write_report(&path, &success).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), success.join("\n"));
    assert!(!path.with_extension("pending").exists());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn fresh_windurst_mission_traces_require_complete_original_and_cache_identities() {
    let good = b"scene=0000000000000001 population=0000000000000002\nmotor=original_player_fixed60 fixed_dt=0.016666668\ncontinuous_replay=PASS complete_route=true\nx,y,z\n0,0,0\n2,0,0\n";
    let trace = Trace::decode(FILES[0], good.to_vec()).unwrap();
    assert_eq!(
        (trace.scene, trace.population, trace.points.len()),
        (1, 2, 2)
    );
    for (from, to) in [
        ("population=0000000000000002", "population=0000000000000000"),
        ("scene=0000000000000001", "scene=bad"),
        ("complete_route=true", "complete_route=false"),
        ("motor=original_player_fixed60", "motor=authored_probe"),
    ] {
        assert!(Trace::decode(
            FILES[0],
            String::from_utf8(good.to_vec())
                .unwrap()
                .replace(from, to)
                .into_bytes()
        )
        .is_err());
    }
}
