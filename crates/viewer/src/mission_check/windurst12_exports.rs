//! Optional genuine pre-interaction saves. Hashes prove consistency, not earning
//! authentication. No receipt survives disk: graphical copies must Interact.
use super::*;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};
use world_core::windurst_charge::{self as orb, Access, Phase};
use world_host::{identity::CharacterEntry, journal, save::Snapshot};

const HEADER: &str = "FFXI_EARNED_WINDURST12_MILESTONE_V1";
const PARENT: &str = "FFXI_EARNED_WINDURST12_PARENT_V1";
const SEAL: &str = "FFXI_EARNED_WINDURST12_ROUTE_PASS_V1";
const MAX_FILE: usize = 32 * 1024 * 1024;
pub(super) const NAMES: [&str; 17] = [
    "accept-ready",
    "brief-ready",
    "pore-ready",
    "deposit-1-ready",
    "deposit-2-ready",
    "deposit-3-ready",
    "deposit-4-ready",
    "deposit-5-ready",
    "deposit-6-ready",
    "charge-ready",
    "retrieve-1-ready",
    "retrieve-2-ready",
    "retrieve-3-ready",
    "retrieve-4-ready",
    "retrieve-5-ready",
    "retrieve-6-ready",
    "report-ready",
];
fn hash(bytes: &[u8]) -> u64 {
    world_host::save::fingerprint(bytes)
}
fn bytes(path: &Path, limit: usize) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let meta = std::fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if !meta.is_file() || meta.len() > limit as u64 {
        return Err("Milestone requires a bounded regular file".into());
    }
    let mut data = vec![];
    std::fs::File::open(path)
        .map_err(|e| e.to_string())?
        .take(limit as u64 + 1)
        .read_to_end(&mut data)
        .map_err(|e| e.to_string())?;
    if data.len() > limit {
        return Err("Milestone file grew beyond bound".into());
    }
    Ok(data)
}
fn write_new(path: &Path, data: &[u8]) -> Result<(), String> {
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    f.write_all(data)
        .and_then(|_| f.sync_all())
        .map_err(|e| e.to_string())
}
fn fields<'a>(
    data: &'a [u8],
    header: &str,
    count: usize,
) -> Result<BTreeMap<&'a str, &'a str>, String> {
    let text = std::str::from_utf8(data).map_err(|e| e.to_string())?;
    let mut lines = text.lines();
    if lines.next() != Some(header) {
        return Err("Unknown Windurst milestone framing".into());
    }
    let mut fields = BTreeMap::new();
    for line in lines {
        let (k, v) = line.split_once('=').ok_or("Malformed milestone field")?;
        if fields.insert(k, v).is_some() {
            return Err("Repeated milestone field".into());
        }
    }
    if fields.len() != count {
        return Err("Incomplete or extended milestone fields".into());
    }
    Ok(fields)
}
fn value<'a>(fields: &BTreeMap<&str, &'a str>, key: &str) -> Result<&'a str, String> {
    fields
        .get(key)
        .copied()
        .ok_or_else(|| format!("Missing milestone {key}"))
}
fn hex(fields: &BTreeMap<&str, &str>, key: &str) -> Result<u64, String> {
    u64::from_str_radix(value(fields, key)?, 16).map_err(|_| format!("Malformed milestone {key}"))
}
fn dec(fields: &BTreeMap<&str, &str>, key: &str) -> Result<u64, String> {
    value(fields, key)?
        .parse()
        .map_err(|_| format!("Malformed milestone {key}"))
}

fn parent(source: &Path) -> Result<(Vec<u8>, Snapshot, u64), String> {
    horutoto_exports::validate_set(source)?;
    let reported = source.join("reported");
    let m = horutoto_exports::Manifest::read(&reported)?;
    let snapshot = m.checked_snapshot(&reported)?;
    super::windurst12::stage(snapshot.other_nations, 3)?;
    if snapshot.windurst_experiment.phase() != world_core::windurst_experiment::Phase::Reported {
        return Err("Parent is not a reported actual1-1 checkpoint".into());
    }
    let source = source.canonicalize().map_err(|e| e.to_string())?;
    let name = source.to_str().ok_or("Non-UTF8 parent path")?;
    if name.chars().any(char::is_control) {
        return Err("Unsafe parent path".into());
    }
    let encoded = format!("{PARENT}\nsource={name}\nseal={:016x}\nreported={:016x}\nidentity={:016x}\ngameplay={:016x}\n",
        hash(&bytes(&source.join("COMPLETE.txt"),4096)?),hash(&bytes(&reported.join("milestone.txt"),16384)?),m.identity,horutoto_exports::digest(&snapshot)?);
    Ok((encoded.into_bytes(), snapshot, m.identity))
}
fn checked_parent(root: &Path) -> Result<(u64, Snapshot, u64), String> {
    let data = bytes(&root.join("parent.txt"), 16384)?;
    let f = fields(&data, PARENT, 5)?;
    let source = Path::new(value(&f, "source")?);
    if !source.is_absolute() {
        return Err("Parent source must be absolute".into());
    }
    let (actual, snapshot, identity) = parent(source)?;
    if actual != data {
        return Err("Parent source/seal/checkpoint differs".into());
    }
    Ok((hash(&data), snapshot, identity))
}
type Expected = (u32, u16, u64, u8, Phase, Access, u8, u8);
fn expected(name: &str) -> Result<Expected, String> {
    let i = NAMES
        .iter()
        .position(|n| *n == name)
        .ok_or("Unknown Windurst milestone name")?;
    Ok(match i {
        0 => (
            ne::RAKOH_BUUMA.id,
            132,
            orb::WOODS_SCENE,
            3,
            Phase::Unused,
            Access::Unobtained,
            0,
            0,
        ),
        1 => (
            ne::APURURU.id,
            137,
            orb::WOODS_SCENE,
            4,
            // The live receipt transaction adopts WHC1 only on successful
            // briefing completion. Acceptance alone preserves unused bytes.
            Phase::Unused,
            Access::Unobtained,
            0,
            0,
        ),
        2 => (
            orb::PORE_OHRE,
            46,
            orb::EAST_SCENE,
            5,
            Phase::Placing,
            Access::Unobtained,
            0,
            0,
        ),
        3..=8 => {
            let n = (i - 3) as u8;
            (
                orb::GIZMO_BASE + u32::from(n),
                46 + u16::from(n),
                orb::OUTER_SCENE,
                5,
                Phase::Placing,
                Access::Held,
                (1 << n) - 1,
                0,
            )
        }
        9 => (
            orb::GATE,
            44,
            orb::OUTER_SCENE,
            5,
            Phase::Placing,
            Access::Held,
            0x3f,
            0,
        ),
        10..=15 => {
            let n = (i - 10) as u8;
            (
                orb::GIZMO_BASE + u32::from(n),
                58 + u16::from(n),
                orb::OUTER_SCENE,
                5,
                Phase::Energized,
                Access::Consumed,
                0x3f,
                (1 << n) - 1,
            )
        }
        16 => (
            ne::APURURU.id,
            145,
            orb::WOODS_SCENE,
            6,
            Phase::Collected,
            Access::Consumed,
            0x3f,
            0x3f,
        ),
        _ => unreachable!(),
    })
}
fn validate_phase(name: &str, snapshot: &Snapshot) -> Result<(), String> {
    snapshot.validate()?;
    validate_progress(
        name,
        snapshot.zone,
        snapshot.other_nations,
        snapshot.windurst_charge,
        snapshot.health.hp,
    )
}
fn validate_progress(
    name: &str,
    zone: u64,
    nations: world_core::other_nations::State,
    orb: orb::State,
    hp: u16,
) -> Result<(), String> {
    let (_, _, scene, stage, phase, access, placed, retrieved) = expected(name)?;
    super::windurst12::stage(nations, stage)?;
    if zone != scene
        || (orb.phase(), orb.access(), orb.placed(), orb.retrieved())
            != (phase, access, placed, retrieved)
        || hp == 0
    {
        return Err(format!("Milestone {name} requires scene{scene:016x}/stage{stage}/{phase:?}/{access:?}/placed{placed:02x}/retrieved{retrieved:02x}; actual scene{zone:016x}/{:?}/{:?}/placed{:02x}/retrieved{:02x}/HP{hp}", orb.phase(),orb.access(),orb.placed(),orb.retrieved()));
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub(super) struct Manifest {
    pub name: String,
    pub scene: u64,
    pub population: u64,
    pub tick: u64,
    pub gameplay: u64,
    pub revision: u64,
    pub identity: u64,
    pub previous: u64,
    pub parent: u64,
    pub actor: u32,
    pub event: u16,
    pub journal: String,
    pub journal_hash: u64,
    pub roster_hash: u64,
}
impl Manifest {
    fn encode(&self) -> String {
        format!("{HEADER}\nname={}\nscene={:016x}\npopulation={:016x}\ntick={}\ngameplay={:016x}\nrevision={}\nidentity={:016x}\nprevious={:016x}\nparent={:016x}\nactor={:08x}\nevent={}\njournal={}\njournal_hash={:016x}\nroster_hash={:016x}\n",self.name,self.scene,self.population,self.tick,self.gameplay,self.revision,self.identity,self.previous,self.parent,self.actor,self.event,self.journal,self.journal_hash,self.roster_hash)
    }
    fn parse(data: &[u8]) -> Result<Self, String> {
        let f = fields(data, HEADER, 14)?;
        let name = value(&f, "name")?.to_owned();
        let journal = value(&f, "journal")?.to_owned();
        let actor = u32::try_from(hex(&f, "actor")?).map_err(|e| e.to_string())?;
        let event = u16::try_from(dec(&f, "event")?).map_err(|e| e.to_string())?;
        let scene = hex(&f, "scene")?;
        let (a, e, s, ..) = expected(&name)?;
        if (actor, event, scene) != (a, e, s)
            || journal.len() != 35
            || !journal.starts_with("character-")
            || !journal.ends_with(".journeys")
            || !journal
                .as_bytes()
                .get(10..26)
                .is_some_and(|b| b.iter().all(u8::is_ascii_hexdigit))
        {
            return Err("Milestone actor/event/scene or journal path differs".into());
        }
        let m = Self {
            name,
            scene,
            population: hex(&f, "population")?,
            tick: dec(&f, "tick")?,
            gameplay: hex(&f, "gameplay")?,
            revision: dec(&f, "revision")?,
            identity: hex(&f, "identity")?,
            previous: hex(&f, "previous")?,
            parent: hex(&f, "parent")?,
            actor,
            event,
            journal,
            journal_hash: hex(&f, "journal_hash")?,
            roster_hash: hex(&f, "roster_hash")?,
        };
        if m.encode().as_bytes() != data {
            return Err("Noncanonical milestone encoding".into());
        }
        Ok(m)
    }
    pub fn read(root: &Path) -> Result<Self, String> {
        Self::parse(&bytes(&root.join("milestone.txt"), 16384)?)
    }
    pub fn checked_snapshot(&self, root: &Path) -> Result<Snapshot, String> {
        let (parent_hash, base, identity) =
            checked_parent(root.parent().ok_or("Milestone parent absent")?)?;
        if parent_hash != self.parent || identity != self.identity {
            return Err("Milestone belongs to another parent character".into());
        }
        let profile = root.join("profile");
        if hash(&bytes(&profile.join("characters.roster"), MAX_FILE)?) != self.roster_hash
            || hash(&bytes(&profile.join(&self.journal), MAX_FILE)?) != self.journal_hash
        {
            return Err("Milestone profile bytes changed".into());
        }
        let entry = CharacterEntry::load(&profile);
        let character = entry
            .view()
            .profile
            .as_ref()
            .ok_or("Milestone selected character absent")?;
        let store = journal::Store::new(&profile, character)?;
        if character.identity() != self.identity
            || store.path().file_name().and_then(|s| s.to_str()) != Some(self.journal.as_str())
        {
            return Err("Milestone selected journal/identity differs".into());
        }
        let journal = store.load()?.ok_or("Milestone journal absent")?;
        let s = journal.active();
        validate_phase(&self.name, &s)?;
        if journal.revision() != self.revision
            || s.zone != self.scene
            || s.area_identity != self.population
            || s.clock.ticks() != self.tick
            || horutoto_exports::digest(&s)? != self.gameplay
            || s.career != base.career
            || s.wallet != base.wallet
            || s.inventory != base.inventory
            || s.windurst_experiment != base.windurst_experiment
        {
            return Err("Milestone full gameplay/checkpoint or prior earning differs".into());
        }
        Ok(s)
    }
    pub fn copy_profile(&self, source: &Path, destination: &Path) -> Result<Snapshot, String> {
        let snapshot = self.checked_snapshot(source)?;
        saved_battlefield::new_fenrir_output(destination, source)?;
        std::fs::create_dir(destination).map_err(|e| e.to_string())?;
        for name in ["characters.roster", self.journal.as_str()] {
            let data = bytes(&source.join("profile").join(name), MAX_FILE)?;
            let expected = if name == "characters.roster" {
                self.roster_hash
            } else {
                self.journal_hash
            };
            if hash(&data) != expected {
                return Err("Source bytes changed during copy".into());
            }
            write_new(&destination.join(name), &data)?;
        }
        if self.checked_snapshot(source)? != snapshot {
            return Err("Source changed while copied".into());
        }
        Ok(snapshot)
    }
}

pub(super) struct Exports {
    root: PathBuf,
    records: Vec<(String, u64)>,
    parent: u64,
    identity: u64,
}
impl Exports {
    fn check_next(&self, name: &str) -> Result<(), String> {
        if NAMES.get(self.records.len()).copied() != Some(name) {
            return Err("Duplicate or out-of-order Windurst export".into());
        }
        Ok(())
    }
    pub fn configured(source: &Path, profile: &Path) -> Result<Option<Self>, String> {
        let Some(root) = std::env::var_os("FFXI_WINDURST12_GRAPHICAL_EXPORTS") else {
            return Ok(None);
        };
        let root = PathBuf::from(root);
        saved_battlefield::new_fenrir_output(&root, source)?;
        saved_battlefield::new_fenrir_output(&root, profile)?;
        let (parent, _, identity) = parent(source)?;
        std::fs::create_dir(&root).map_err(|e| e.to_string())?;
        write_new(&root.join("parent.txt"), &parent)?;
        Ok(Some(Self {
            root,
            records: vec![],
            parent: hash(&parent),
            identity,
        }))
    }
    pub fn save(
        &mut self,
        name: &str,
        host: &mut Host,
        entry: &CharacterEntry,
        profile: &Path,
        camera: world_host::save::Camera,
    ) -> Result<String, String> {
        self.check_next(name)?;
        let (actor, event, scene, ..) = expected(name)?;
        let state = host.state();
        validate_progress(
            name,
            state
                .area
                .as_ref()
                .ok_or("Export area absent")?
                .binding()
                .scene,
            state.other_nations,
            state.windurst_charge,
            state.health.hp,
        )?;
        let character = entry
            .view()
            .profile
            .as_ref()
            .ok_or("Export character absent")?;
        if character.identity() != self.identity {
            return Err("Export changed source character".into());
        }
        let visible = state
            .npcs
            .iter()
            .filter(|n| state.npc_visible(n.id))
            .cloned()
            .collect::<Vec<_>>();
        if state.mission_pending.is_some()
            || state.conversation.is_open()
            || host.pending_exit().is_some()
            || host.pending_service().is_some()
            || state.windurst_charge_capability.is_none()
            || world_core::interaction::Conversation::nearest(
                &state.collision,
                state.player.position,
                &visible,
            )
            .is_none_or(|n| n.id != actor)
        {
            return Err(
                "Export must be immediately before the actual ordinary actor interaction".into(),
            );
        }
        let before = host.checkpoint();
        host.save(&SaveStore::new(profile, scene), camera)?;
        if host.checkpoint() != before {
            return Err("Ordinary export save changed live checkpoint".into());
        }
        let store = journal::Store::new(profile, character)?;
        let j = store.load()?.ok_or("Export journal absent")?;
        let snapshot = j.active();
        validate_phase(name, &snapshot)?;
        let journal = store
            .path()
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or("Export journal path absent")?
            .to_owned();
        let roster = bytes(&profile.join("characters.roster"), MAX_FILE)?;
        let data = bytes(store.path(), MAX_FILE)?;
        let m = Manifest {
            name: name.into(),
            scene,
            population: snapshot.area_identity,
            tick: snapshot.clock.ticks(),
            gameplay: horutoto_exports::digest(&snapshot)?,
            revision: j.revision(),
            identity: character.identity(),
            previous: self.records.last().map_or(0, |r| r.1),
            parent: self.parent,
            actor,
            event,
            journal,
            journal_hash: hash(&data),
            roster_hash: hash(&roster),
        };
        if m.identity != self.identity {
            return Err("Export changed source character".into());
        }
        let root = self.root.join(name);
        std::fs::create_dir(&root).map_err(|e| e.to_string())?;
        std::fs::create_dir(root.join("profile")).map_err(|e| e.to_string())?;
        write_new(&root.join("profile/characters.roster"), &roster)?;
        write_new(&root.join("profile").join(&m.journal), &data)?;
        let encoded = m.encode();
        write_new(&root.join("milestone.txt"), encoded.as_bytes())?;
        if m.checked_snapshot(&root)? != snapshot || host.checkpoint() != before {
            return Err("Export did not preserve complete ordinary checkpoint".into());
        }
        self.records.push((name.into(), hash(encoded.as_bytes())));
        Ok(format!("EXPORT pre-interaction {name} actor{actor:08x} event{event} tick{} gameplay{:016x}; fresh graphical Interact/receipt required",m.tick,m.gameplay))
    }
    pub fn finish(&self, report: &Path) -> Result<(), String> {
        if self.records.len() != NAMES.len() {
            return Err("Incomplete Windurst1-2 export set".into());
        }
        let report = bytes(report, 256 * 1024)?;
        if !report.starts_with(b"PASS earned Windurst1-2 six-orb continuation") {
            return Err("Cannot seal an incomplete actual route".into());
        }
        let (parent, _, identity) = checked_parent(&self.root)?;
        if (parent, identity) != (self.parent, self.identity) {
            return Err("Export parent changed before seal".into());
        }
        checked_records(&self.root, &self.records, parent, identity)?;
        write_new(&self.root.join("earned-route.txt"), &report)?;
        let mut seal = format!(
            "{SEAL}\nparent={:016x}\nreport={:016x}\n",
            self.parent,
            hash(&report)
        );
        for (name, h) in &self.records {
            seal.push_str(&format!("{name}={h:016x}\n"));
        }
        write_new(&self.root.join("COMPLETE.txt"), seal.as_bytes())?;
        validate_set(&self.root)
    }
}
fn checked_records(
    root: &Path,
    records: &[(String, u64)],
    parent: u64,
    identity: u64,
) -> Result<(), String> {
    if records.len() != NAMES.len() {
        return Err("Incomplete Windurst milestone chain".into());
    }
    let (mut previous, mut tick, mut revision) = (0, 0, 0);
    for (name, (record_name, record_hash)) in NAMES.into_iter().zip(records) {
        let root = root.join(name);
        let m = Manifest::read(&root)?;
        let h = hash(&bytes(&root.join("milestone.txt"), 16384)?);
        if m.name != name
            || record_name != name
            || *record_hash != h
            || m.previous != previous
            || m.parent != parent
            || m.identity != identity
            || m.tick < tick
            || m.revision <= revision
        {
            return Err("Windurst milestone lineage/order differs".into());
        }
        m.checked_snapshot(&root)?;
        previous = h;
        tick = m.tick;
        revision = m.revision;
    }
    Ok(())
}
pub(super) fn validate_set(root: &Path) -> Result<(), String> {
    let (parent, _, identity) = checked_parent(root)?;
    let seal = bytes(&root.join("COMPLETE.txt"), 8192)?;
    let text = std::str::from_utf8(&seal).map_err(|e| e.to_string())?;
    let mut lines = text.lines();
    let report = bytes(&root.join("earned-route.txt"), 256 * 1024)?;
    if lines.next() != Some(SEAL)
        || lines.next() != Some(format!("parent={parent:016x}").as_str())
        || lines.next() != Some(format!("report={:016x}", hash(&report)).as_str())
        || !report.starts_with(b"PASS earned Windurst1-2 six-orb continuation")
    {
        return Err("Unsealed or changed Windurst route".into());
    }
    let mut records = Vec::new();
    for name in NAMES {
        let line = lines.next().ok_or("Missing milestone seal entry")?;
        let (found, encoded) = line
            .split_once('=')
            .ok_or("Malformed milestone seal entry")?;
        let h = u64::from_str_radix(encoded, 16).map_err(|e| e.to_string())?;
        if found != name || encoded != format!("{h:016x}") {
            return Err("Wrong/noncanonical milestone seal entry".into());
        }
        records.push((found.to_owned(), h));
    }
    if lines.next().is_some() {
        return Err("Unexpected Windurst route seal extension".into());
    }
    checked_records(root, &records, parent, identity)
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Scratch(PathBuf);
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn scratch() -> Scratch {
        let path = std::env::temp_dir().join(format!(
            "windurst12-exports-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&path).unwrap();
        Scratch(path)
    }
    fn profile(root: &Path, roster: &[u8], snapshot: &Snapshot) -> (String, Vec<u8>, u64, u64) {
        std::fs::create_dir(root).unwrap();
        write_new(&root.join("characters.roster"), roster).unwrap();
        let entry = CharacterEntry::load(root);
        let p = entry.view().profile.as_ref().unwrap();
        let store = journal::Store::new(root, p).unwrap();
        let journal = journal::Journal::new(p, snapshot.clone()).unwrap();
        store.commit(None, &journal).unwrap();
        (
            store.path().file_name().unwrap().to_str().unwrap().into(),
            bytes(store.path(), MAX_FILE).unwrap(),
            p.identity(),
            journal.revision(),
        )
    }
    // All geometry/progress here is explicitly synthetic codec input, never
    // evidence of earned travel. Even the legacy seal is a test fixture.
    fn fixture(temp: &Path) -> (PathBuf, PathBuf, Manifest, Snapshot, Vec<u8>) {
        let seed = temp.join("seed");
        std::fs::create_dir(&seed).unwrap();
        let start = world_core::campaign::Campaign::Windurst.start();
        let mut entry = CharacterEntry::load(&seed);
        entry
            .create_with_nation(
                "OrbExportTest".into(),
                Appearance::Default,
                Appearance::Default.implied_look(),
                Some(world_core::jobs::Job::Warrior),
                world_core::campaign::Campaign::Windurst,
            )
            .unwrap();
        entry.enter(String::new()).unwrap();
        let world = world_core::collision::CollisionWorld::new([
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
        ]);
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
                Vec3::from_array(start.home),
            )
            .unwrap(),
        );
        let authority = world_core::authority::Authority::new_area(
            world,
            Vec2::new(start.home[0], start.home[2]),
            start.scene,
            area,
        )
        .unwrap();
        let mut host = Host::new(authority, entry.gate(), SaveStore::new(&seed, start.scene));
        host.begin_campaign_character(&entry, Some(world_core::campaign::Campaign::Windurst))
            .unwrap();
        host.save(
            &SaveStore::new(&seed, start.scene),
            world_host::save::Camera {
                yaw: 0.,
                pitch: 0.35,
                distance: 6.,
            },
        )
        .unwrap();
        let selected = entry.view().profile.as_ref().unwrap();
        let mut s = journal::Store::new(&seed, selected)
            .unwrap()
            .load()
            .unwrap()
            .unwrap()
            .active();
        let mut n = world_core::other_nations::State::default();
        n.adopt(Nation::Windurst).unwrap();
        assert!(n.accept(Nation::Windurst));
        let mut experiment = world_core::windurst_experiment::State::default();
        assert!(experiment.adopt(n));
        n.perform_step(Nation::Windurst).unwrap();
        assert!(experiment.begin_search(n, 0));
        let mut keys = s.key_items;
        experiment.examine(&mut n, &mut keys, 0).unwrap();
        assert!(experiment.report(&mut n, &mut keys).unwrap());
        s.data_mut().other_nations = n;
        s.data_mut().windurst_experiment = experiment;
        s.data_mut().key_items = keys;
        s.validate().unwrap();
        let roster = bytes(&seed.join("characters.roster"), MAX_FILE).unwrap();
        let parent_root = temp.join("parent");
        std::fs::create_dir(&parent_root).unwrap();
        let mut previous = 0;
        let mut seal = String::from("FFXI_EARNED_HORUTOTO_ROUTE_PASS_V1\n");
        let report =
            b"PASS fresh earned native Horutoto1-1 acceptance. SYNTHETIC codec fixture only\n";
        seal.push_str(&format!("report={:016x}\n", hash(report)));
        for name in horutoto_exports::NAMES {
            let out = parent_root.join(name);
            std::fs::create_dir(&out).unwrap();
            let (journal, data, identity, revision) = profile(&out.join("profile"), &roster, &s);
            let text=format!("FFXI_EARNED_HORUTOTO_MILESTONE_V1\nname={name}\nscene={:016x}\npopulation={:016x}\ntick={}\ngameplay={:016x}\nrevision={revision}\nidentity={identity:016x}\nprevious={previous:016x}\nactor=00000000\nevent=0\njournal={journal}\njournal_hash={:016x}\nroster_hash={:016x}\nsource={}\n",s.zone,s.area_identity,s.clock.ticks(),horutoto_exports::digest(&s).unwrap(),hash(&data),hash(&roster),seed.display());
            write_new(&out.join("milestone.txt"), text.as_bytes()).unwrap();
            previous = hash(text.as_bytes());
            seal.push_str(&format!("{name}={previous:016x}\n"));
        }
        write_new(&parent_root.join("earned-route.txt"), report).unwrap();
        write_new(&parent_root.join("COMPLETE.txt"), seal.as_bytes()).unwrap();
        horutoto_exports::validate_set(&parent_root).unwrap();
        let (parent_data, _, identity) = parent(&parent_root).unwrap();
        let root = temp.join("exports");
        std::fs::create_dir(&root).unwrap();
        write_new(&root.join("parent.txt"), &parent_data).unwrap();
        let out = root.join("accept-ready");
        std::fs::create_dir(&out).unwrap();
        let (journal, data, _, revision) = profile(&out.join("profile"), &roster, &s);
        let m = Manifest {
            name: "accept-ready".into(),
            scene: s.zone,
            population: s.area_identity,
            tick: s.clock.ticks(),
            gameplay: horutoto_exports::digest(&s).unwrap(),
            revision,
            identity,
            previous: 0,
            parent: hash(&parent_data),
            actor: ne::RAKOH_BUUMA.id,
            event: 132,
            journal,
            journal_hash: hash(&data),
            roster_hash: hash(&roster),
        };
        write_new(&out.join("milestone.txt"), m.encode().as_bytes()).unwrap();
        (root, parent_root, m, s, roster)
    }
    #[test]
    fn windurst12_exports_exact_checkpoint_copy_corruption_and_parent_refusal() {
        let temp = scratch();
        let (root, parent, m, s, _) = fixture(&temp.0);
        let out = root.join("accept-ready");
        assert_eq!(m.checked_snapshot(&out).unwrap(), s);
        let copy = temp.0.join("copy");
        assert_eq!(m.copy_profile(&out, &copy).unwrap(), s);
        assert!(
            m.copy_profile(&out, &copy).is_err(),
            "exclusive copy cannot overwrite"
        );
        let copied = bytes(&copy.join(&m.journal), MAX_FILE).unwrap();
        let mut bad = copied.clone();
        bad[0] ^= 1;
        std::fs::write(out.join("profile").join(&m.journal), &bad).unwrap();
        assert!(m.checked_snapshot(&out).is_err());
        std::fs::write(out.join("profile").join(&m.journal), &copied).unwrap();
        let seal = bytes(&parent.join("COMPLETE.txt"), 4096).unwrap();
        std::fs::write(parent.join("COMPLETE.txt"), b"changed parent").unwrap();
        assert!(
            m.checked_snapshot(&out).is_err(),
            "parent bytes are independently rechecked"
        );
        std::fs::write(parent.join("COMPLETE.txt"), seal).unwrap();
        assert_eq!(m.checked_snapshot(&out).unwrap(), s);
        assert!(
            validate_set(&root).is_err(),
            "one valid checkpoint is not a complete earned route"
        );
    }
    #[test]
    fn windurst12_exports_canonical_fields_wrong_actor_stage_and_exclusive_output() {
        let temp = scratch();
        let (root, _, m, s, _) = fixture(&temp.0);
        assert_eq!(
            Manifest::parse(m.encode().as_bytes()).unwrap().actor,
            ne::RAKOH_BUUMA.id
        );
        assert!(Manifest::parse(format!("{}event=132\n", m.encode()).as_bytes()).is_err());
        let mut bad = m.clone();
        bad.actor = ne::APURURU.id;
        assert!(Manifest::parse(bad.encode().as_bytes()).is_err());
        bad = m.clone();
        bad.journal = "character-é00000000000000.journeys".into();
        assert!(Manifest::parse(bad.encode().as_bytes()).is_err());
        bad = m.clone();
        bad.journal = "../../outside/character.journeys".into();
        assert!(Manifest::parse(bad.encode().as_bytes()).is_err());
        let mut wrong = s.clone();
        wrong
            .data_mut()
            .other_nations
            .perform_step(Nation::Windurst)
            .unwrap();
        assert!(validate_phase("accept-ready", &wrong).is_err());
        assert!(validate_phase("brief-ready", &s).is_err());
        assert!(!wrong.windurst_charge.used());
        assert!(validate_phase("brief-ready", &wrong).is_ok(),
            "real stage4 before first briefing retains unused WHC1; only the completed live receipt adopts it");
        let mut premature = wrong.clone();
        let nations = premature.other_nations;
        let keys = premature.key_items;
        assert!(premature
            .data_mut()
            .windurst_charge
            .adopt(nations, true, &keys));
        assert!(validate_phase("brief-ready", &premature).is_err(),
            "this exact earned-route export contract must not silently accept a different pre-adopted history");
        assert!(write_new(&root.join("parent.txt"), b"overwrite").is_err());
        let original = bytes(&root.join("parent.txt"), 16384).unwrap();
        let changed = String::from_utf8(original.clone())
            .unwrap()
            .replace("source=", "source=../");
        std::fs::write(root.join("parent.txt"), changed).unwrap();
        assert!(checked_parent(&root).is_err());
        std::fs::write(root.join("parent.txt"), original).unwrap();
        assert!(checked_parent(&root).is_ok());
        let exports = Exports {
            root: root.clone(),
            records: vec![("accept-ready".into(), 1)],
            parent: m.parent,
            identity: m.identity,
        };
        assert!(
            exports.check_next("accept-ready").is_err(),
            "cannot export an interaction twice"
        );
        assert!(
            exports.check_next("pore-ready").is_err(),
            "cannot skip briefing"
        );
        assert!(exports.check_next("brief-ready").is_ok());
        assert_eq!(NAMES.len(), 17);
        let mut pairs = std::collections::BTreeSet::new();
        for name in NAMES {
            let (a, e, ..) = expected(name).unwrap();
            assert!(
                pairs.insert((a, e)),
                "each exact scene must be exported once"
            );
        }
    }
}
