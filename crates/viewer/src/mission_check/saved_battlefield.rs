//! Reuse supplied progression without fixture helpers. Prior earnings are not
//! certified: the input may itself be a trusted fixture. Source stays read-only.
use super::*;
use std::{
    io::Read,
    path::{Path, PathBuf},
};

const MAX_FILE: u64 = 64 * 1024 * 1024;
const MAX_TOTAL: usize = 128 * 1024 * 1024;
fn profile_file(name: &str) -> bool {
    matches!(
        name,
        "character.profile" | "characters.roster" | "PROVENANCE.txt"
    ) || name
        .strip_prefix("character-")
        .and_then(|n| n.strip_suffix(".journeys"))
        .is_some_and(|key| key.len() == 16 && key.bytes().all(|b| b.is_ascii_hexdigit()))
}
pub(super) fn copy_profile(
    source: &Path,
    destination: &Path,
) -> Result<Vec<(PathBuf, Vec<u8>)>, String> {
    std::fs::create_dir(destination).map_err(|e| e.to_string())?;
    let mut names = std::fs::read_dir(source)
        .map_err(|e| e.to_string())?
        .map(|r| r.map(|r| r.file_name()).map_err(|e| e.to_string()))
        .collect::<Result<Vec<_>, _>>()?;
    names.sort();
    let mut files = Vec::new();
    let mut total = 0usize;
    for name in names {
        if !name.to_str().is_some_and(profile_file) {
            continue;
        }
        if files.len() >= 11 {
            return Err("Supplied profile exceeds bounded roster/journal file count".into());
        }
        let path = source.join(&name);
        if !std::fs::symlink_metadata(&path)
            .map_err(|e| e.to_string())?
            .file_type()
            .is_file()
        {
            return Err(
                "Supplied profile identity/journal must be a regular file, not a symlink".into(),
            );
        }
        let mut bytes = Vec::new();
        std::fs::File::open(&path)
            .map_err(|e| e.to_string())?
            .take(MAX_FILE + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        total = total
            .checked_add(bytes.len())
            .ok_or("Supplied profile size overflow")?;
        if name == "PROVENANCE.txt" && bytes.len() > 4096 {
            return Err("Supplied provenance annotation exceeds4KiB".into());
        }
        if bytes.len() as u64 > MAX_FILE || total > MAX_TOTAL {
            return Err("Supplied profile exceeds bounded journal copy budget".into());
        }
        std::fs::write(destination.join(&name), &bytes).map_err(|e| e.to_string())?;
        files.push((PathBuf::from(name), bytes));
    }
    if !files
        .iter()
        .any(|(p, _)| p == Path::new("character.profile") || p == Path::new("characters.roster"))
    {
        return Err("Supplied directory has no saved character identity".into());
    }
    Ok(files)
}
fn source_unchanged(source: &Path, originals: &[(PathBuf, Vec<u8>)]) -> Result<(), String> {
    for (name, bytes) in originals {
        if std::fs::read(source.join(name)).map_err(|e| e.to_string())? != *bytes {
            return Err(format!(
                "Source profile changed while acceptance ran: {}",
                name.display()
            ));
        }
    }
    Ok(())
}

pub(super) fn new_fenrir_output(destination: &Path, source: &Path) -> Result<(), String> {
    if !destination.is_absolute() || std::fs::symlink_metadata(destination).is_ok() {
        return Err("Fenrir proof output requires a NEW absolute path".into());
    }
    let parent = destination
        .parent()
        .ok_or("Fenrir proof output parent absent")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let source = source.canonicalize().map_err(|e| e.to_string())?;
    if parent.starts_with(source) {
        return Err("Fenrir proof output must be outside the immutable source".into());
    }
    Ok(())
}

/// A generated ordinary save at the first observed actor victory, not a
/// rewound or fabricated defeat timer. Prior career history stays unverified.
fn export_fenrir_victory(
    destination: &Path,
    root: &Path,
    snapshot: &world_host::save::Snapshot,
    source_files: &[(PathBuf, Vec<u8>)],
) -> Result<(), String> {
    let remaining = snapshot
        .area_combat
        .remaining(0x010aa001)
        .ok_or("Fenrir victory export lacks its saved population record")?;
    if !(331..=600).contains(&remaining) {
        return Err("Fenrir victory export is outside the bounded presentation age".into());
    }
    std::fs::create_dir(destination).map_err(|e| e.to_string())?;
    let files = copy_profile(root, &destination.join("profile"))?;
    let digest = world_host::presentation::Capsule::new(snapshot, 0, vec![1])?.gameplay_digest();
    let mut manifest = format!(
        "FFXI_FENRIR_VICTORY_EXPORT_V1\nscene={:016x}\ntick={}\ngameplay={digest:016x}\nremaining={remaining}\nPRIOR HISTORY UNVERIFIED; source may be trusted rank/level/gear/party fixture. Actual ordinary host actor victory only; not complete battlefield or earned campaign proof.\n",
        snapshot.zone, snapshot.clock.ticks(),
    );
    for (kind, records) in [("source", source_files), ("profile", files.as_slice())] {
        for (name, bytes) in records {
            manifest.push_str(&format!(
                "{kind} {} {} {:016x}\n",
                name.display(),
                bytes.len(),
                world_host::save::fingerprint(bytes)
            ));
        }
    }
    std::fs::write(destination.join("MANIFEST.txt"), manifest).map_err(|e| e.to_string())
}
fn mission_formation(
    career: world_core::jobs::Career,
    nations: world_core::other_nations::State,
    zone: u16,
) -> Result<(u32, u32), String> {
    if career.campaign() != Some(world_core::campaign::Campaign::Windurst)
        || nations.nation() != Some(Nation::Windurst)
    {
        return Err(
            "Saved battlefield acceptance requires a Windurst campaign serving Windurst".into(),
        );
    }
    let (line, p) = nations
        .line()
        .ok_or("Saved Windurst mission has no current line")?;
    let (formation, entrance, _) =
        ne::battlefield(Nation::Windurst, line.rank, p.active(), p.stage(), zone).ok_or(
            "Saved mission is not at an active Windurst battlefield objective in this area",
        )?;
    Ok((formation, entrance))
}
fn eligible(state: &world_core::authority::State, zone: u16) -> Result<(u32, u32), String> {
    let (formation, entrance) = mission_formation(state.career, state.other_nations, zone)?;
    if state.battle_group.active() && state.battle_group.formation_id() != Some(formation) {
        return Err(
            "Saved active encounter does not match this Windurst battlefield objective".into(),
        );
    }
    if state.health.hp == 0 {
        return Err("Saved character is downed; recover normally before acceptance".into());
    }
    Ok((formation, entrance))
}

struct VictoryRequirement {
    before: world_core::other_nations::Progress,
    stage: u8,
    actors: Vec<u32>,
}
#[derive(Default)]
struct VictoryEvidence {
    defeated: Vec<u32>,
    lost: bool,
}
impl VictoryEvidence {
    fn observe(&mut self, state: &world_core::authority::State) {
        // Saved partially completed attempts may already contain won rounds.
        // The fresh Host has no historical battle feed from an earlier attempt.
        self.defeated.extend(
            state
                .battle_group
                .rounds(state.practice)
                .iter()
                .flatten()
                .filter(|round| round.outcome == world_core::practice::Outcome::Won)
                .map(|round| round.opponent.npc_id()),
        );
        for entry in state.battle.entries() {
            match entry.kind {
                world_core::battle::Kind::Won { opponent, .. } => {
                    self.defeated.push(opponent.npc_id())
                }
                world_core::battle::Kind::Lost(_) => self.lost = true,
                _ => {}
            }
        }
        self.defeated.sort_unstable();
        self.defeated.dedup();
    }
}
impl VictoryRequirement {
    fn new(
        nations: world_core::other_nations::State,
        zone: u16,
        formation: u32,
    ) -> Result<Self, String> {
        let (line, before) = nations.line().ok_or("Missing active mission line")?;
        if ne::battlefield(
            line.nation,
            line.rank,
            before.active(),
            before.stage(),
            zone,
        )
        .is_none_or(|(id, _, _)| id != formation)
        {
            return Err(
                "Victory requirement does not match the saved battlefield objective".into(),
            );
        }
        let stage = ne::encounter(
            line.nation,
            line.rank,
            before.active(),
            before.stage(),
            zone,
        )
        .map_or(before.stage(), |encounter| encounter.last_stage)
        .checked_add(1)
        .ok_or("Battlefield stage overflow")?;
        let definition = world_core::battle_group::builtin()?.current(formation)?;
        let actors = definition
            .victory_actor
            .map_or_else(|| definition.members.clone(), |boss| vec![boss]);
        Ok(Self {
            before,
            stage,
            actors,
        })
    }
    fn confirmed(
        &self,
        after: world_core::other_nations::Progress,
        hp: u16,
        active: bool,
        evidence: &VictoryEvidence,
    ) -> bool {
        hp > 0
            && !active
            && !evidence.lost
            && after.rank() == self.before.rank()
            && after.active() == self.before.active()
            && after.titled() == self.before.titled()
            && after.stage() == self.stage
            && !self.actors.is_empty()
            && self.actors.iter().all(|id| evidence.defeated.contains(id))
    }
}

/// Continue a bounded private copy. No progression, gear, resources or position
/// setup is injected. This proves use of supplied state, not how it was earned.
pub fn verify_saved_battlefield(
    output: PathBuf,
    catalog: PathBuf,
    source: PathBuf,
    zone: u16,
    graph: Arc<world_host::connections::Graph>,
) -> Result<(), String> {
    let source = source.canonicalize().map_err(|e| e.to_string())?;
    if !source.is_dir() {
        return Err("Source profile must be a directory".into());
    }
    let parent = output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if parent.starts_with(&source) {
        return Err("Acceptance output must be outside the read-only source profile".into());
    }
    std::fs::create_dir(&output)
        .map_err(|e| format!("Exclusive output {}: {e}", output.display()))?;
    let root = output.join("profile-copy");
    let originals = copy_profile(&source, &root)?;
    let mut report=vec![format!("Saved-character Windurst battlefield acceptance; source={} area={zone}",source.display()),
        "PRIOR HISTORY UNVERIFIED: supplied career/mission/party/gear may themselves be trusted fixtures. This route never raises level, trains skills, grants cap/recruits/gear, refills HP/MP, restores a setup checkpoint, injects a setup teleport/position or calls trusted_mission_defeat. Ordinary battlefield admission transport still runs through the host. Only the private copy receives normal host actions and saves. This is headless integration, not an earned campaign or graphical/input proof.".into()];
    if originals.iter().any(|(name, bytes)| {
        name == Path::new("PROVENANCE.txt")
            && bytes.starts_with(b"TRUSTED MISSION WALKTHROUGH FIXTURE:")
    }) {
        report.push("SOURCE ANNOTATION: exported trusted --verify-mission entrance fixture; supplied level/party/gear/position history is not earned. Annotation is provenance disclosure, not authentication.".into());
    }
    for (name, bytes) in &originals {
        report.push(format!(
            "source {} bytes={} fingerprint={:016x}",
            name.display(),
            bytes.len(),
            world_host::save::fingerprint(bytes)
        ));
    }
    std::fs::write(
        output.join("report.txt"),
        format!("INCOMPLETE\n{}", report.join("\n")),
    )
    .map_err(|e| e.to_string())?;
    let result = (|| -> Result<(), String> {
        let mut areas = Areas {
            choices: crate::area_catalog::read(&catalog)?,
            by_zone: HashMap::new(),
            graph,
            outfit: false,
        };
        let entry = world_host::identity::CharacterEntry::load(&root);
        let profile = entry
            .view()
            .profile
            .clone()
            .ok_or("Source has no selected saved character")?;
        let journal = world_host::journal::Store::new(&root, &profile)?
            .load()?
            .ok_or("Source has no character journal; save normally first")?;
        let saved = journal.active();
        let scene = areas.zone(zone)?.scene;
        if saved.zone != scene {
            return Err(format!(
                "Source active scene {} differs from requested catalog area {zone} scene{scene}",
                saved.zone
            ));
        }
        let (mut host, mut entry) = areas.continued(&root, zone)?;
        let (formation, entrance) = eligible(host.state(), zone)?;
        let victory_export = std::env::var_os("FFXI_FENRIR_VICTORY_EXPORT").map(PathBuf::from);
        if victory_export.is_some() && (zone != 170 || formation != 21) {
            return Err("FFXI_FENRIR_VICTORY_EXPORT requires a NEW absolute output and actual formation21 in area170".into());
        }
        if let Some(path) = &victory_export {
            new_fenrir_output(path, &source)?;
        }
        let mut fenrir_exported = false;
        let before = host.state().other_nations.progress(Nation::Windurst);
        let victory = VictoryRequirement::new(host.state().other_nations, zone, formation)?;
        let career = host.state().career;
        let job = career.main().ok_or("Saved character has no main job")?;
        let progress = career.progress(job, world_core::job_content::rules_for(career)?)?;
        report.push(format!("continued rank{} stage{} active{} formation{formation} job{job:?} level{} totalXP{} party{:?} HP{} MP{}",
            before.rank(),before.stage(),before.active(),progress.level,progress.total_xp,
            career.party().members().collect::<Vec<_>>(),host.state().health.hp,host.state().magic.mana));
        let camera = world_host::save::Camera {
            yaw: saved.yaw,
            pitch: saved.pitch,
            distance: saved.distance,
        };
        let store = SaveStore::new(&root, scene);
        host.save(&store, camera)?;
        let roundtrip = world_host::journal::Store::new(&root, &profile)?
            .load()?
            .unwrap()
            .active();
        if roundtrip != saved {
            return Err(
                "Cold Continue/save changed the supplied snapshot before ordinary actions".into(),
            );
        }
        report.push("PASS initial cold Continue retained the exact supplied snapshot, with no setup mutations".into());
        if !host.state().battle_group.active() {
            if !send(&mut host, Command::Interact)?
                || host.state().conversation.npc_id() != Some(entrance)
            {
                return Err("Save normally beside this mission's battlefield entrance before running acceptance".into());
            }
            if !send(&mut host, Command::EnterBattlefield)? {
                return Err(format!(
                    "Ordinary admission refused: {}",
                    host.state()
                        .battlefield_entry_blocker()
                        .unwrap_or("host lifecycle/position")
                ));
            }
            report.push(
                "PASS ordinary Interact/EnterBattlefield admission from supplied entrance position"
                    .into(),
            );
        } else {
            report.push("NOTE supplied save was already inside its admitted attempt; this run does not re-prove original entrance admission".into());
        }
        let admitted = host.checkpoint();
        let mut evidence = VictoryEvidence::default();
        evidence.observe(host.state());
        if send(&mut host, Command::EnterBattlefield)? || host.checkpoint() != admitted {
            return Err("Duplicate admission changed the active encounter".into());
        }
        let target = host
            .state()
            .selected_target
            .or_else(|| {
                host.state()
                    .battle_group
                    .rounds(host.state().practice)
                    .iter()
                    .flatten()
                    .find(|r| r.active())
                    .map(|r| r.opponent.npc_id())
            })
            .ok_or("Active battlefield has no living opponent")?;
        if !send(&mut host, Command::SelectTarget(Some(target)))? {
            return Err("Saved character could not select its admitted opponent normally".into());
        }
        let approached = approach_engagement(&mut host, target)?;
        if approached > 0 {
            report.push(format!("PASS admission approach: {approached} ordinary grounded input ticks into strict Engage range; no position injection or boundary crossing"));
        }
        if !send(&mut host, Command::Engage)? {
            return Err(format!(
                "Saved character could not engage its admitted opponent normally: blocker={:?} target={target:#010x} player={:?} target_position={:?} selected={:?} auto_attack={:?}",
                host.state().engage_blocker(),
                host.state().player.position,
                host.state().npcs.iter().find(|npc| npc.id == target).map(|npc| npc.position),
                host.state().selected_target,
                host.state().auto_attack,
            ));
        }
        let initial = host.state().clock.ticks();
        for _ in 0..60 {
            host.advance(1. / 60.)?
        }
        if host.state().clock.ticks() != initial + 60
            || !host.state().battle_group.active()
            || host.state().health.hp == 0
        {
            return Err(
                "Attempt did not remain live for the sixty-tick cold Continue acceptance".into(),
            );
        }
        let checkpoint = host.checkpoint();
        evidence.observe(host.state());
        host.save(&store, camera)?;
        drop(host);
        drop(entry);
        (host, entry) = areas.continued(&root, zone)?;
        if host.checkpoint() != checkpoint {
            return Err("Midfight fresh Host/Continue changed the saved checkpoint".into());
        }
        report.push("PASS sixty live ticks, disk save/drop/new Host/cold Continue: exact midfight checkpoint".into());
        let mut seconds = 0.;
        let mut transcript = Vec::new();
        while seconds < 1800.
            && host.state().battle_group.active()
            && host.state().health.hp > 0
            && host.state().other_nations.progress(Nation::Windurst) == before
        {
            let target = host
                .state()
                .selected_target
                .or_else(|| {
                    host.state()
                        .battle_group
                        .rounds(host.state().practice)
                        .iter()
                        .flatten()
                        .find(|r| r.active())
                        .map(|r| r.opponent.npc_id())
                })
                .ok_or("Live attempt lost every target")?;
            let outcome = fight(&mut host, target, 1800. - seconds, |s| {
                s.other_nations.progress(Nation::Windurst) != before
            })?;
            if !fenrir_exported && outcome.defeated.contains(&0x010aa001) {
                if let Some(destination) = &victory_export {
                    let checkpoint = host.checkpoint();
                    host.save(&store, camera)?;
                    if host.checkpoint() != checkpoint {
                        return Err("Fenrir victory export save changed the live checkpoint".into());
                    }
                    let saved_victory = world_host::journal::Store::new(&root, &profile)?
                        .load()?
                        .ok_or("Fenrir victory save journal absent")?
                        .active();
                    export_fenrir_victory(destination, &root, &saved_victory, &originals)?;
                    report.push(format!("PASS immediate ordinary Fenrir actor-victory save export {}; no timer rewind, prior history unverified",destination.display()));
                    fenrir_exported = true;
                }
            }
            seconds += outcome.seconds;
            evidence.defeated.extend(outcome.defeated);
            evidence.lost |= outcome.lost;
            transcript.extend(outcome.transcript);
            if outcome.seconds <= 0. {
                break;
            }
        }
        std::fs::write(output.join("fight.log"), transcript.join("\n"))
            .map_err(|e| e.to_string())?;
        evidence.observe(host.state());
        if victory_export.is_some() && !fenrir_exported {
            return Err(
                "Requested Fenrir victory export had no observed ordinary actor victory".into(),
            );
        }
        if !victory.confirmed(
            host.state().other_nations.progress(Nation::Windurst),
            host.state().health.hp,
            host.state().battle_group.active(),
            &evidence,
        ) {
            return Err(format!("Supplied progression did not confirm victory: elapsed{seconds:.1}s HP{} active{} lost{} expected stage{} actual{:?} required wins{:?} observed{:?}; no trusted fallback used",
                host.state().health.hp,host.state().battle_group.active(),evidence.lost,victory.stage,
                host.state().other_nations.progress(Nation::Windurst),victory.actors,evidence.defeated));
        }
        let won = host.checkpoint();
        report.push(format!("PASS authoritative required actor victories {:?}, no loss, living character and retired attempt; exact expected objective stage{}", victory.actors, victory.stage));
        report.push(format!(
            "PASS ordinary combat advanced objective {:?}→{:?} in{seconds:.1}s; HP{} party{:?}",
            before,
            host.state().other_nations.progress(Nation::Windurst),
            host.state().health.hp,
            host.state().career.party().members().collect::<Vec<_>>()
        ));
        host.save(&store, camera)?;
        drop(host);
        drop(entry);
        (host, entry) = areas.continued(&root, zone)?;
        if host.checkpoint() != won {
            return Err("Victory cold Continue changed the checkpoint".into());
        }
        let mission = host.state().other_nations;
        let wallet = host.state().wallet;
        for _ in 0..60 {
            host.advance(1. / 60.)?
        }
        if host.state().other_nations != mission || host.state().wallet != wallet {
            return Err("Victory repeated mission advancement or currency payment".into());
        }
        let _keep_entry = entry;
        report.push(
            "PASS final victory save/new Host/Continue, no repeated objective/currency reward"
                .into(),
        );
        Ok(())
    })();
    let result = result.and(source_unchanged(&source, &originals));
    match &result { Ok(())=>report.push("PASS source bytes unchanged; supplied progression acceptance only; prior earning remains unverified".into()),
        Err(e)=>report.push(format!("FAIL {e}; no progression/combat fallback applied")) }
    std::fs::write(output.join("report.txt"), report.join("\n")).map_err(|e| e.to_string())?;
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fenrir_proof_outputs_refuse_existing_nested_and_aliased_source_paths() {
        let root = std::env::temp_dir().join(format!(
            "ffxi-fenrir-output-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        let source = root.join("source");
        std::fs::create_dir(&source).unwrap();
        assert!(new_fenrir_output(&root.join("new-proof"), &source).is_ok());
        assert!(new_fenrir_output(&source.join("nested"), &source).is_err());
        assert!(new_fenrir_output(&source, &source).is_err());
        assert!(new_fenrir_output(Path::new("relative-proof"), &source).is_err());
        #[cfg(unix)]
        {
            let alias = root.join("alias");
            std::os::unix::fs::symlink(&source, &alias).unwrap();
            assert!(new_fenrir_output(&alias.join("nested"), &source).is_err());
            let dangling = root.join("dangling");
            std::os::unix::fs::symlink(root.join("absent"), &dangling).unwrap();
            assert!(new_fenrir_output(&dangling, &source).is_err());
        }
        assert!(std::fs::read_dir(&source).unwrap().next().is_none());
        std::fs::remove_dir_all(&root).unwrap();
    }
    fn windurst_at(rank: u8, stage: u8) -> world_core::other_nations::State {
        let mut nations = world_core::other_nations::State::default();
        nations.adopt(Nation::Windurst).unwrap();
        for _ in 0..600 {
            if nations.line().is_some_and(|(line, progress)| {
                line.rank == rank && progress.active() && progress.stage() == stage
            }) {
                return nations;
            }
            assert!(
                nations.perform_step(Nation::Windurst).is_some(),
                "requested Windurst test stage {rank}/{stage} does not exist"
            );
        }
        panic!("missing Windurst test stage {rank}/{stage}");
    }
    #[test]
    fn saved_battlefield_victory_requires_all_wins_and_exact_advancement_not_loss_or_mutation() {
        let nations = windurst_at(6, 11);
        let requirement = VictoryRequirement::new(nations, 146, 17).unwrap();
        assert_eq!(requirement.stage, 15);
        assert_eq!(requirement.actors.len(), 4);
        let after = windurst_at(6, 15).progress(Nation::Windurst);
        let mut evidence = VictoryEvidence::default();
        assert!(
            !requirement.confirmed(after, 100, false, &evidence),
            "even exact mission mutation cannot stand in for actual victory receipts"
        );
        evidence.defeated = requirement.actors[..3].to_vec();
        assert!(
            !requirement.confirmed(after, 100, false, &evidence),
            "partial kills do not win"
        );
        evidence.defeated = requirement.actors.clone();
        for stage in [11, 12, 14] {
            assert!(
                !requirement.confirmed(
                    windurst_at(6, stage).progress(Nation::Windurst),
                    100,
                    false,
                    &evidence
                ),
                "wrong/partial advancement at stage{stage}"
            );
        }
        // Stage15 is the pre-report victory stage. Advancing the final talk
        // completes rank6 instead of producing a nonexistent active stage16.
        let mut overadvanced = windurst_at(6, 15);
        assert!(overadvanced.perform_step(Nation::Windurst).is_some());
        assert!(
            !requirement.confirmed(
                overadvanced.progress(Nation::Windurst),
                100,
                false,
                &evidence
            ),
            "a completed rank is not the exact battlefield victory transition"
        );
        evidence.lost = true;
        assert!(
            !requirement.confirmed(after, 100, false, &evidence),
            "loss cannot pass after a mutation"
        );
        evidence.lost = false;
        assert!(!requirement.confirmed(after, 0, false, &evidence));
        assert!(!requirement.confirmed(after, 100, true, &evidence));
        assert!(requirement.confirmed(after, 100, false, &evidence));
        // A legacy sequential save still has to win the linked encounter and
        // reach its common terminal stage, rather than advance only once.
        let partial = VictoryRequirement::new(windurst_at(6, 13), 146, 17).unwrap();
        assert_eq!(partial.stage, 15);
        assert!(partial.confirmed(after, 100, false, &evidence));
    }
    #[test]
    fn saved_battlefield_boss_victory_does_not_require_stopped_attendants() {
        let mut nations = windurst_at(5, 0);
        for _ in 0..100 {
            let progress = nations.progress(Nation::Windurst);
            if ne::battlefield(
                Nation::Windurst,
                5,
                progress.active(),
                progress.stage(),
                206,
            )
            .is_some()
            {
                break;
            }
            assert!(nations.perform_step(Nation::Windurst).is_some());
        }
        let requirement = VictoryRequirement::new(nations, 206, 4).unwrap();
        let definition = world_core::battle_group::builtin()
            .unwrap()
            .current(4)
            .unwrap();
        assert!(definition.members.len() > 1);
        assert_eq!(requirement.actors, vec![definition.victory_actor.unwrap()]);
        assert!(nations.perform_step(Nation::Windurst).is_some());
        let after = nations.progress(Nation::Windurst);
        let mut evidence = VictoryEvidence {
            defeated: vec![definition.members[1]],
            lost: false,
        };
        assert!(
            !requirement.confirmed(after, 100, false, &evidence),
            "an attendant win is not the boss win"
        );
        evidence.defeated = requirement.actors.clone();
        assert!(
            requirement.confirmed(after, 100, false, &evidence),
            "ordinary surviving attendants may be stopped by the boss objective"
        );
    }
    fn private_root() -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "ffxi-saved-battlefield-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&path).unwrap();
        path
    }
    #[test]
    fn saved_battlefield_copy_is_exact_read_only_bounded_and_exclusive() {
        let root = private_root();
        let source = root.join("source");
        std::fs::create_dir(&source).unwrap();
        std::fs::write(source.join("character.profile"), b"identity bytes").unwrap();
        std::fs::write(
            source.join("character-0123456789abcdef.journeys"),
            b"exact journal bytes",
        )
        .unwrap();
        std::fs::write(source.join("unrelated.secret"), b"do not copy").unwrap();
        std::fs::write(
            source.join("PROVENANCE.txt"),
            b"TRUSTED MISSION WALKTHROUGH FIXTURE: unit fixture",
        )
        .unwrap();
        let destination = root.join("copy");
        let manifest = copy_profile(&source, &destination).unwrap();
        assert_eq!(manifest.len(), 3);
        assert_eq!(
            std::fs::read(destination.join("PROVENANCE.txt")).unwrap(),
            b"TRUSTED MISSION WALKTHROUGH FIXTURE: unit fixture"
        );
        assert!(!destination.join("unrelated.secret").exists());
        source_unchanged(&source, &manifest).unwrap();
        assert!(
            copy_profile(&source, &destination).is_err(),
            "output must be exclusive"
        );
        std::fs::write(
            destination.join("character.profile"),
            b"working copy changed",
        )
        .unwrap();
        source_unchanged(&source, &manifest).unwrap();
        std::fs::write(
            source.join("character.profile"),
            b"source changed externally",
        )
        .unwrap();
        assert!(source_unchanged(&source, &manifest).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn saved_battlefield_copy_rejects_identity_symlink_and_unrelated_mission() {
        #[cfg(unix)]
        {
            let root = private_root();
            let source = root.join("source");
            std::fs::create_dir(&source).unwrap();
            std::fs::write(root.join("other"), b"outside").unwrap();
            std::os::unix::fs::symlink(root.join("other"), source.join("character.profile"))
                .unwrap();
            assert!(copy_profile(&source, &root.join("copy"))
                .unwrap_err()
                .contains("regular file"));
            std::fs::remove_dir_all(root).unwrap();
        }
        use world_core::{
            campaign::Campaign,
            jobs::{Career, Job},
        };
        let career = Career::start_campaign_encounters(Job::Warrior, Campaign::Windurst).unwrap();
        let mut nations = world_core::other_nations::State::default();
        nations.adopt(Nation::Windurst).unwrap();
        assert!(
            mission_formation(career, nations, 146).is_err(),
            "fresh mission cannot enter Saintly Invitation"
        );
        for _ in 0..600 {
            if nations
                .line()
                .is_some_and(|(l, p)| l.rank == 6 && p.active() && p.stage() == 11)
            {
                break;
            }
            assert!(nations.perform_step(Nation::Windurst).is_some());
        }
        let (formation, entrance) = mission_formation(career, nations, 146).unwrap();
        assert_eq!(formation, 17);
        let circle = ne::ENCOUNTERS.iter().find(|e| e.formation == formation);
        assert_eq!(Some(entrance), circle.map(|e| e.entrance.id));
        assert!(
            mission_formation(career, nations, 170).is_err(),
            "wrong saved area cannot borrow mission admission"
        );
        let foreign = Career::start_campaign_encounters(Job::Warrior, Campaign::Bastok).unwrap();
        assert!(mission_formation(foreign, nations, 146).is_err());
    }
}
