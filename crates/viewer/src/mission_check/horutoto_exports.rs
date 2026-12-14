//! Immutable ordinary-save milestones from the genuine fresh earned verifier.
//! FNV fingerprints bind exact input bytes; they are integrity checks, not
//! authentication of externally supplied earning history. No state is invented.
use super::*;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};
use world_host::{identity::CharacterEntry, journal, presentation::Capsule, save::Snapshot};

const HEADER: &str = "FFXI_EARNED_HORUTOTO_MILESTONE_V1";
const SEAL: &str = "FFXI_EARNED_HORUTOTO_ROUTE_PASS_V1";
const MAX_FILE: usize = 32 * 1024 * 1024;
pub(super) const NAMES: [&str; 8] = [
    "east-doorway",
    "gate-ready",
    "search",
    "intact-ready",
    "selected-ready",
    "held-orb",
    "report-ready",
    "reported",
];

pub(super) fn digest(snapshot: &Snapshot) -> Result<u64, String> {
    // The host's existing capsule API computes its canonical gameplay digest.
    // This temporary value is never committed or used as authority/payload.
    Ok(Capsule::new(snapshot, 0, vec![1])?.gameplay_digest())
}
fn bytes(path: &Path, limit: usize) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let metadata = std::fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if !metadata.file_type().is_file() || metadata.len() > limit as u64 {
        return Err("Milestone file is not a bounded ordinary file".into());
    }
    let mut result = Vec::new();
    std::fs::File::open(path)
        .map_err(|e| e.to_string())?
        .take(limit as u64 + 1)
        .read_to_end(&mut result)
        .map_err(|e| e.to_string())?;
    if result.len() > limit {
        return Err("Milestone file grew beyond its bound".into());
    }
    Ok(result)
}
fn write_new(path: &Path, contents: &[u8]) -> Result<(), String> {
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    f.write_all(contents)
        .and_then(|_| f.sync_all())
        .map_err(|e| e.to_string())
}
fn hash(b: &[u8]) -> u64 {
    world_host::save::fingerprint(b)
}

#[derive(Debug)]
pub(super) struct Manifest {
    pub name: String,
    pub scene: u64,
    pub population: u64,
    pub tick: u64,
    pub gameplay: u64,
    pub revision: u64,
    pub identity: u64,
    pub previous: u64,
    pub actor: u32,
    pub event: u16,
    pub journal_file: String,
    pub journal_hash: u64,
    pub roster_hash: u64,
    pub source: String,
}
impl Manifest {
    fn encode(&self) -> String {
        format!("{HEADER}\nname={}\nscene={:016x}\npopulation={:016x}\ntick={}\ngameplay={:016x}\nrevision={}\nidentity={:016x}\nprevious={:016x}\nactor={:08x}\nevent={}\njournal={}\njournal_hash={:016x}\nroster_hash={:016x}\nsource={}\n",self.name,self.scene,self.population,self.tick,self.gameplay,self.revision,self.identity,self.previous,self.actor,self.event,self.journal_file,self.journal_hash,self.roster_hash,self.source)
    }
    pub fn read(root: &Path) -> Result<Self, String> {
        let b = bytes(&root.join("milestone.txt"), 16 * 1024)?;
        let text = std::str::from_utf8(&b).map_err(|e| e.to_string())?;
        let mut lines = text.lines();
        if lines.next() != Some(HEADER) {
            return Err("Unknown milestone framing".into());
        }
        let mut fields = BTreeMap::new();
        for line in lines {
            let (k, v) = line.split_once('=').ok_or("Malformed milestone field")?;
            if fields.insert(k, v).is_some() {
                return Err("Repeated milestone field".into());
            }
        }
        if fields.len() != 14 {
            return Err("Incomplete or extended milestone record".into());
        }
        let get = |k| fields.get(k).copied().ok_or("Missing milestone field");
        let hex = |k| u64::from_str_radix(get(k)?, 16).map_err(|_| "Malformed milestone hash");
        let dec = |k| {
            get(k)?
                .parse::<u64>()
                .map_err(|_| "Malformed milestone number")
        };
        let name = get("name")?.to_owned();
        let journal_file = get("journal")?.to_owned();
        let source = get("source")?.to_owned();
        if !NAMES.contains(&name.as_str())
            || journal_file.len() != 35
            || !journal_file.starts_with("character-")
            || !journal_file.ends_with(".journeys")
            || journal_file.contains(['/', '\\'])
            || source.chars().any(char::is_control)
        {
            return Err("Unsafe milestone name/path".into());
        }
        Ok(Self {
            name,
            scene: hex("scene")?,
            population: hex("population")?,
            tick: dec("tick")?,
            gameplay: hex("gameplay")?,
            revision: dec("revision")?,
            identity: hex("identity")?,
            previous: hex("previous")?,
            actor: u32::try_from(hex("actor")?).map_err(|e| e.to_string())?,
            event: u16::try_from(dec("event")?).map_err(|e| e.to_string())?,
            journal_file,
            journal_hash: hex("journal_hash")?,
            roster_hash: hex("roster_hash")?,
            source,
        })
    }
    pub fn checked_snapshot(&self, root: &Path) -> Result<Snapshot, String> {
        let profile_root = root.join("profile");
        let r = bytes(&profile_root.join("characters.roster"), MAX_FILE)?;
        let j = bytes(&profile_root.join(&self.journal_file), MAX_FILE)?;
        if hash(&r) != self.roster_hash || hash(&j) != self.journal_hash {
            return Err("Milestone profile bytes differ from their bound hashes".into());
        }
        let entry = CharacterEntry::load(&profile_root);
        let profile = entry
            .view()
            .profile
            .as_ref()
            .ok_or("Milestone selected character absent")?;
        if profile.identity() != self.identity {
            return Err("Milestone character identity differs".into());
        }
        let journal = journal::Store::new(&profile_root, profile)?
            .load()?
            .ok_or("Milestone journal absent")?;
        let snapshot = journal.active();
        if journal.revision() != self.revision
            || snapshot.zone != self.scene
            || snapshot.area_identity != self.population
            || snapshot.clock.ticks() != self.tick
            || digest(&snapshot)? != self.gameplay
        {
            return Err("Milestone gameplay/checkpoint differs".into());
        }
        Ok(snapshot)
    }
    pub fn copy_profile(&self, source: &Path, destination: &Path) -> Result<Snapshot, String> {
        let snapshot = self.checked_snapshot(source)?;
        std::fs::create_dir(destination).map_err(|e| e.to_string())?;
        for name in ["characters.roster", self.journal_file.as_str()] {
            let b = bytes(&source.join("profile").join(name), MAX_FILE)?;
            write_new(&destination.join(name), &b)?;
        }
        copy_sidecars(&self.journal_file, &source.join("profile"), destination)?;
        // Recheck the read-only source after copying; the destination's exact
        // loaded snapshot is independently checked by actual Continue.
        if self.checked_snapshot(source)? != snapshot {
            return Err("Milestone changed while copied".into());
        }
        Ok(snapshot)
    }
}

/// The files the host keeps beside a journal (kept items, Trust recasts,
/// quest answers, mission progress): copied with it when present, so the
/// copy loads as the source does.
fn copy_sidecars(journal_file: &str, from: &Path, to: &Path) -> Result<(), String> {
    for suffix in [".extras", ".recasts", ".answers", ".missions"] {
        let name = format!("{journal_file}{suffix}");
        let path = from.join(&name);
        if path.is_file() {
            write_new(&to.join(&name), &bytes(&path, MAX_FILE)?)?;
        }
    }
    Ok(())
}

pub(super) struct Exports {
    root: PathBuf,
    records: Vec<(String, u64)>,
}
impl Exports {
    pub fn configured() -> Result<Option<Self>, String> {
        let Some(path) = std::env::var_os("FFXI_WINDURST_GRAPHICAL_EXPORTS") else {
            return Ok(None);
        };
        let root = PathBuf::from(path);
        if !root.is_absolute() {
            return Err("Graphical milestone output must be a NEW absolute directory".into());
        }
        std::fs::create_dir(&root).map_err(|e| format!("Exclusive milestone output: {e}"))?;
        Ok(Some(Self {
            root,
            records: Vec::new(),
        }))
    }
    #[allow(clippy::too_many_arguments)] // Exact source/save and cue binding stay explicit.
    pub fn save(
        &mut self,
        name: &str,
        host: &mut Host,
        entry: &CharacterEntry,
        source_root: &Path,
        camera: world_host::save::Camera,
        actor: u32,
        event: u16,
    ) -> Result<String, String> {
        if NAMES.get(self.records.len()).copied() != Some(name) {
            return Err("Earned milestone order differs".into());
        }
        if host.state().mission_pending.is_some() || host.state().conversation.is_open() {
            return Err(
                "Milestone must be saved before interaction or after scene teardown".into(),
            );
        }
        let before = host.checkpoint();
        let area = host.state().area.as_ref().ok_or("Milestone area absent")?;
        let scene = area.binding().scene;
        host.save(&SaveStore::new(source_root, scene), camera)?;
        if host.checkpoint() != before {
            return Err("Ordinary milestone Save altered gameplay".into());
        }
        let profile = entry
            .view()
            .profile
            .as_ref()
            .ok_or("Earned milestone profile absent")?;
        let store = journal::Store::new(source_root, profile)?;
        let journal = store.load()?.ok_or("Ordinary milestone save absent")?;
        let snapshot = journal.active();
        let roster = bytes(&source_root.join("characters.roster"), MAX_FILE)?;
        let data = bytes(store.path(), MAX_FILE)?;
        let journal_file = store
            .path()
            .file_name()
            .and_then(|x| x.to_str())
            .ok_or("Unsafe journal filename")?
            .to_owned();
        let source = source_root
            .to_str()
            .ok_or("Non-UTF8 source profile path")?
            .to_owned();
        if source.chars().any(char::is_control) {
            return Err("Control character in source profile path".into());
        }
        let manifest = Manifest {
            name: name.into(),
            scene,
            population: snapshot.area_identity,
            tick: snapshot.clock.ticks(),
            gameplay: digest(&snapshot)?,
            revision: journal.revision(),
            identity: profile.identity(),
            previous: self.records.last().map_or(0, |r| r.1),
            actor,
            event,
            journal_file,
            journal_hash: hash(&data),
            roster_hash: hash(&roster),
            source,
        };
        let out = self.root.join(name);
        std::fs::create_dir(&out).map_err(|e| e.to_string())?;
        std::fs::create_dir(out.join("profile")).map_err(|e| e.to_string())?;
        write_new(&out.join("profile/characters.roster"), &roster)?;
        write_new(&out.join("profile").join(&manifest.journal_file), &data)?;
        copy_sidecars(
            &manifest.journal_file,
            store.path().parent().unwrap_or(source_root),
            &out.join("profile"),
        )?;
        let encoded = manifest.encode();
        write_new(&out.join("milestone.txt"), encoded.as_bytes())?;
        if manifest.checked_snapshot(&out)? != snapshot || host.checkpoint() != before {
            return Err("Export did not preserve exact source/checkpoint".into());
        }
        self.records.push((name.into(), hash(encoded.as_bytes())));
        Ok(format!("EXPORT genuine earned {name}: scene{scene:016x}, tick{}, checkpoint{:016x}, revision{}, source profile bytes bound; no setup grants",manifest.tick,manifest.gameplay,manifest.revision))
    }
    pub fn finish(&self, report: &Path) -> Result<(), String> {
        if self.records.len() != NAMES.len() {
            return Err("Incomplete earned graphical milestone set".into());
        }
        let b = bytes(report, 256 * 1024)?;
        if !b.starts_with(b"PASS fresh earned native Horutoto1-1 acceptance.") {
            return Err("Cannot seal an incomplete earned route".into());
        }
        write_new(&self.root.join("earned-route.txt"), &b)?;
        let mut seal = format!("{SEAL}\nreport={:016x}\n", hash(&b));
        for (name, digest) in &self.records {
            seal.push_str(&format!("{name}={digest:016x}\n"));
        }
        write_new(&self.root.join("COMPLETE.txt"), seal.as_bytes())
    }
}

pub(super) fn validate_set(root: &Path) -> Result<(), String> {
    let data = bytes(&root.join("COMPLETE.txt"), 4096)?;
    let text = std::str::from_utf8(&data).map_err(|e| e.to_string())?;
    let mut lines = text.lines();
    if lines.next() != Some(SEAL) {
        return Err("Unsealed earned milestone set".into());
    }
    let report = bytes(&root.join("earned-route.txt"), 256 * 1024)?;
    if !report.starts_with(b"PASS fresh earned native Horutoto1-1 acceptance.")
        || lines.next() != Some(format!("report={:016x}", hash(&report)).as_str())
    {
        return Err("Earned route report differs".into());
    }
    let mut previous = 0;
    let mut identity = None;
    for name in NAMES {
        let m = Manifest::read(&root.join(name))?;
        let b = bytes(&root.join(name).join("milestone.txt"), 16384)?;
        let digest = hash(&b);
        if m.name != name
            || m.previous != previous
            || lines.next() != Some(format!("{name}={digest:016x}").as_str())
            || identity.is_some_and(|id| id != m.identity)
        {
            return Err("Earned milestone chain differs".into());
        }
        m.checked_snapshot(&root.join(name))?;
        identity = Some(m.identity);
        previous = digest;
    }
    if lines.next().is_some() {
        return Err("Unexpected milestone seal extension".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3Swizzles;
    struct Scratch(PathBuf);
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn scratch() -> Scratch {
        let p = std::env::temp_dir().join(format!(
            "horutoto-exports-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&p).unwrap();
        Scratch(p)
    }
    #[test]
    fn horutoto_exports_exact_ordinary_save_cold_copy_and_corruption_refusal() {
        // Synthetic flat geometry tests the byte/cold boundary only; it is
        // never sealed or represented as an earned actual-cache route.
        let temp = scratch();
        let source = temp.0.join("source");
        std::fs::create_dir(&source).unwrap();
        let start = world_core::campaign::Campaign::Windurst.start();
        let home = Vec3::from_array(start.home);
        let collision = || {
            world_core::collision::CollisionWorld::new([
                [
                    [-2000., 5., -2000.],
                    [2000., 5., 2000.],
                    [2000., 5., -2000.],
                ],
                [
                    [-2000., 5., -2000.],
                    [-2000., 5., 2000.],
                    [2000., 5., 2000.],
                ],
            ])
        };
        let area = Arc::new(
            world_core::area::Definition::new_with_spawn(
                world_core::area::Binding {
                    scene: start.scene,
                    area_ordinal: start.area_ordinal,
                    entity_slot: 1,
                    entity_source: 1,
                    area_source: 2,
                },
                vec![],
                home,
            )
            .unwrap(),
        );
        let authority = || {
            world_core::authority::Authority::new_area(
                collision(),
                home.xz(),
                start.scene,
                area.clone(),
            )
            .unwrap()
        };
        let mut entry = CharacterEntry::load(&source);
        let mut host = Host::new(
            authority(),
            entry.gate(),
            SaveStore::new(&source, start.scene),
        );
        entry
            .create_with_nation(
                "ExportProbe".into(),
                Appearance::Default,
                Appearance::Default.implied_look(),
                Some(world_core::jobs::Job::Warrior),
                world_core::campaign::Campaign::Windurst,
            )
            .unwrap();
        entry.enter(String::new()).unwrap();
        host.begin_campaign_character(&entry, Some(world_core::campaign::Campaign::Windurst))
            .unwrap();
        let before = host.checkpoint();
        let output = temp.0.join("exports");
        std::fs::create_dir(&output).unwrap();
        let mut exports = Exports {
            root: output.clone(),
            records: vec![],
        };
        exports
            .save(
                "east-doorway",
                &mut host,
                &entry,
                &source,
                world_host::save::Camera {
                    yaw: 0.,
                    pitch: 0.3,
                    distance: 6.,
                },
                0,
                0,
            )
            .unwrap();
        assert_eq!(host.checkpoint(), before);
        let milestone = output.join("east-doorway");
        let m = Manifest::read(&milestone).unwrap();
        let original = bytes(&source.join(&m.journal_file), MAX_FILE).unwrap();
        let copy = temp.0.join("cold-copy");
        let saved = m.copy_profile(&milestone, &copy).unwrap();
        assert_eq!(
            bytes(&copy.join(&m.journal_file), MAX_FILE).unwrap(),
            original
        );
        let mut cold_entry = CharacterEntry::load(&copy);
        let mut cold = Host::new(
            authority(),
            cold_entry.gate(),
            SaveStore::new(&copy, start.scene),
        );
        cold.continue_character(&mut cold_entry).unwrap();
        assert_eq!(cold.checkpoint(), before);
        assert_eq!(digest(&saved).unwrap(), m.gameplay);
        assert!(
            m.copy_profile(&milestone, &copy).is_err(),
            "never overwrite a destination"
        );
        assert!(
            validate_set(&output).is_err(),
            "uncompleted route is not graphical input"
        );
        let mut damaged = original.clone();
        damaged[0] ^= 1;
        std::fs::write(milestone.join("profile").join(&m.journal_file), damaged).unwrap();
        assert!(m
            .checked_snapshot(&milestone)
            .unwrap_err()
            .contains("bound hashes"));
        assert_eq!(
            bytes(&source.join(&m.journal_file), MAX_FILE).unwrap(),
            original,
            "source remains byte exact"
        );
    }
    #[test]
    fn horutoto_exports_refuse_unsafe_manifest_duplicate_fields_and_artifact_overwrite() {
        let temp = scratch();
        let path = temp.0.join("sentinel");
        write_new(&path, b"preserve").unwrap();
        assert!(write_new(&path, b"replace").is_err());
        assert_eq!(bytes(&path, 20).unwrap(), b"preserve");
        let mut m = Manifest {
            name: "gate-ready".into(),
            scene: 1,
            population: 2,
            tick: 3,
            gameplay: 4,
            revision: 5,
            identity: 6,
            previous: 0,
            actor: 7,
            event: 42,
            journal_file: "../../outside.journeys".into(),
            journal_hash: 8,
            roster_hash: 9,
            source: "/tmp/source".into(),
        };
        std::fs::write(temp.0.join("milestone.txt"), m.encode()).unwrap();
        assert!(Manifest::read(&temp.0).is_err());
        m.journal_file = "character-0000000000000006.journeys".into();
        let text = m.encode();
        std::fs::write(temp.0.join("milestone.txt"), format!("{text}scene=1\n")).unwrap();
        assert!(Manifest::read(&temp.0).is_err());
        std::fs::write(temp.0.join("milestone.txt"), text).unwrap();
        assert_eq!(Manifest::read(&temp.0).unwrap().event, 42);
    }
}
