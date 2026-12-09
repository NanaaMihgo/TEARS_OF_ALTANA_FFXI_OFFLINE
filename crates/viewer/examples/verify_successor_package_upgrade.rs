//! Generalized private SUCCESSOR package proof (generalizes the unchanged
//! verify_wave_e_package_upgrade). Never accepts an existing profile directory.
//!
//! verify_successor_package_upgrade PREDECESSOR_DIR CANDIDATE_DIR
//!     NEW_PROFILE_ROOT NEW_PROOF_DIR
//!     --predecessor-files N --predecessor-areas N
//!
//! The predecessor census is an explicit parameter cross-checked against the
//! predecessor's own manifest; the candidate is any manifest written by
//! scripts/package-successor-candidate.py (any checkpoint/label; every row is
//! rehashed and the tree must be exact). Old eligibility/history uses the
//! existing published Stars fixture inside the predecessor. Every save/journal
//! fixture is written by the production save path with no header rewrite; the
//! packaged upgrade binaries are then run on it and it is cold-Continued.
//! Per-job admission scenarios run only for jobs the candidate enables; the
//! others are reported as skipped. Seeded prior history is labelled as such.
//! Chains of Promathia scenarios (27S) run only when the candidate's active
//! catalog carries the policy: a predecessor-era Zilart save Continues
//! unchanged, a fresh 1-1 -> 1-2 walk sample, and the predecessor's refusal of
//! the resulting Promathia save. `--cop-stage-sample PREDECESSOR STAGE_CATALOG
//! PROFILE_ROOT PROOF_DIR --predecessor-files N --predecessor-areas N` runs
//! only those three against a stage catalog (pre-build evidence, not a proof).
//! Treasures of Aht Urhgan scenarios (28J) run only when the candidate's
//! active catalog carries toau.rules: a predecessor-era Promathia save
//! Continues unchanged, a fresh Mhaura ferry -> mission 1 Naja sample, and the
//! predecessor's refusal of the resulting save149; `--toau-stage-sample` (same
//! arguments) runs only those three against a stage catalog. The Promathia
//! scenarios are skipped when the predecessor already carries Promathia.
#[path = "support/stars_fixture.rs"]
mod fixture;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::{Command as Process, Stdio},
    sync::Arc,
};
use viewer::{area_catalog, area_scene};
/// The candidate's active catalog file name, from its manifest's
/// admission.policy_catalog (world-wave-e.areas for packages that predate an
/// area-expanding successor). world-wave-b/-e/v63 stay the explicit upgrade
/// catalogs; play, Continue and admission use the active one.
static ACTIVE_CATALOG: std::sync::OnceLock<String> = std::sync::OnceLock::new();
fn active(candidate: &Path) -> PathBuf {
    candidate.join(
        ACTIVE_CATALOG
            .get()
            .map(String::as_str)
            .unwrap_or("world-wave-e.areas"),
    )
}
use world_core::{
    authority::{Authority, Checkpoint, Command, Request},
    inventory::Item,
    jobs::{ChangeContext, Job},
    puppetmaster_trial_instance as instance,
    puppetmaster_trial_travel::Action as TravelAction,
    WorldSelection,
};
use world_host::{
    identity::{Appearance, CharacterEntry, Profile},
    journal::{Journal, Store},
    save::{Camera, SaveStore, Snapshot},
    Host,
};
// The CharacterEntry owns the live session gate. Its Drop deliberately closes
// that gate, so keep it alive until AFTER the Host is finished/dropped.
struct LiveSession {
    host: Host,
    _entry: CharacterEntry,
}
impl std::ops::Deref for LiveSession {
    type Target = Host;
    fn deref(&self) -> &Host {
        &self.host
    }
}
impl std::ops::DerefMut for LiveSession {
    fn deref_mut(&mut self) -> &mut Host {
        &mut self.host
    }
}
fn require(ok: bool, why: &str) -> Result<(), String> {
    if ok {
        Ok(())
    } else {
        Err(why.into())
    }
}
fn io<T>(r: std::io::Result<T>) -> Result<T, String> {
    r.map_err(|e| e.to_string())
}
fn camera() -> Camera {
    Camera {
        yaw: 0.4,
        pitch: 0.35,
        distance: 6.,
    }
}
fn json(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c < ' ' => out.push_str(&format!("\\u{:04x}", c as u32)),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}
fn exclusive(path: &Path, private: bool) -> Result<(), String> {
    require(
        path.is_absolute() && !path.exists() && !path.is_symlink(),
        "Fresh absolute output required",
    )?;
    let parent = io(path.parent().ok_or("Missing output parent")?.canonicalize())?;
    let repo = io(Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize())?;
    require(
        !private || parent == io(std::env::temp_dir().canonicalize())?,
        "Private profile root must be a direct OS-temp child",
    )?;
    require(
        !private || !path.starts_with(&repo),
        "Private profiles must be outside repository",
    )?;
    require(
        private
            || parent.starts_with(repo.join("target"))
            || parent.starts_with(io(std::env::temp_dir().canonicalize())?),
        "Proof output must be under target or OS temp",
    )?;
    // Refuse parent aliases rather than following a symlink into another root.
    require(
        parent == path.parent().unwrap(),
        "Canonical output parent required",
    )?;
    io(fs::create_dir(path))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        io(fs::set_permissions(path, fs::Permissions::from_mode(0o700)))?;
    }
    Ok(())
}
fn tree(root: &Path) -> Result<BTreeMap<PathBuf, Vec<u8>>, String> {
    fn walk(root: &Path, at: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) -> Result<(), String> {
        for row in io(fs::read_dir(at))? {
            let row = io(row)?;
            let ty = io(row.file_type())?;
            require(!ty.is_symlink(), "Private fixture symlink refused")?;
            if ty.is_dir() {
                walk(root, &row.path(), out)?;
            } else {
                require(ty.is_file(), "Private fixture special file refused")?;
                out.insert(
                    row.path()
                        .strip_prefix(root)
                        .map_err(|e| e.to_string())?
                        .to_path_buf(),
                    io(fs::read(row.path()))?,
                );
            }
        }
        Ok(())
    }
    let mut out = BTreeMap::new();
    walk(root, root, &mut out)?;
    Ok(out)
}
fn backups(root: &Path) -> Result<Vec<Vec<u8>>, String> {
    Ok(tree(root)?
        .into_iter()
        .filter(|(p, _)| p.extension().is_some_and(|v| v == "bak"))
        .map(|(_, b)| b)
        .collect())
}
fn send(h: &mut Host, c: Command) -> Result<bool, String> {
    h.receive(
        &Request {
            sequence: h.next_sequence(),
            command: c,
        }
        .encode()?,
    )
}
fn step(h: &mut Host, n: usize) -> Result<(), String> {
    for _ in 0..n {
        h.advance(1. / 60.)?;
    }
    Ok(())
}
fn load(
    catalog: &Path,
    ordinal: u16,
    selection: Option<WorldSelection>,
) -> Result<Authority, String> {
    // These are the SAME production catalog/Content functions used by the
    // ordinary viewer worker, including full optional24-model decoding.
    let choices = area_catalog::read(catalog)?;
    for choice in choices {
        let Some(paths) = choice.area_paths() else {
            continue;
        };
        let area = asset_cache::area::read(Path::new(&paths.population))?;
        if area.binding().area_ordinal != ordinal {
            continue;
        }
        let bundle = asset_cache::bundle::ExplorationBundle::read(Path::new(&paths.bundle))?;
        let selection = selection.unwrap_or_else(|| WorldSelection::ordinary(bundle.zone));
        let content = area_scene::Content::read_selected(
            &paths,
            bundle.creature.as_ref(),
            Some(&bundle.character),
            selection,
        )?;
        // PUP-specific loader proof: only when the verified gate enables PUP.
        if catalog.file_name().is_some_and(|n| {
            n.to_str()
                == Some(
                    ACTIVE_CATALOG
                        .get()
                        .map(String::as_str)
                        .unwrap_or("world-wave-e.areas"),
                )
        }) && world_core::job_access::enabled(Job::Puppetmaster)
        {
            require(
                content.puppetmaster_appearances.complete(),
                "Packaged loader did not decode all24 automata",
            )?;
            require(
                content.puppetmaster_complete_available,
                "Complete loaded PUP acquisition/stock/appearance candidate missing",
            )?;
        }
        return content.authority(&bundle.terrain, bundle.zone);
    }
    Err(format!("Catalog lacks ordinal{ordinal}"))
}
fn graph(catalog: &Path) -> Result<Arc<world_host::connections::Graph>, String> {
    let choices = area_catalog::read(catalog)?;
    let mut areas = Vec::new();
    for c in choices {
        if let Some(p) = c.area_paths() {
            areas.push(asset_cache::area::read(Path::new(&p.population))?);
        }
    }
    Ok(Arc::new(
        world_host::connections::Graph::read(
            &catalog
                .parent()
                .ok_or("Catalog parent")?
                .join("rank-ten.connections"),
        )?
        .with_kazham_services(&areas)?
        .with_windurst_charge_if_available(&areas)?,
    ))
}
fn rebind(mut cp: Checkpoint, a: &Authority) -> Checkpoint {
    let local = a.checkpoint();
    cp.area_identity = local.area_identity;
    cp.area_combat = local.area_combat;
    cp.area_motion = local.area_motion;
    cp.area_objective = local.area_objective;
    cp.area_loot = local.area_loot;
    cp.area_shop = local.area_shop;
    cp.loot = local.loot;
    cp.position = local.position;
    cp.heading = local.heading;
    cp.motion = local.motion;
    cp.practice = None;
    cp.battle_group = Default::default();
    cp.battle_magic = Default::default();
    cp.steal_claims = world_core::steal::Claims::for_population(cp.area_identity, cp.area_combat);
    if cp.puppetmaster_feedback.adopted() {
        cp.puppetmaster_feedback.arrive();
        cp.puppetmaster_feedback.scene = a.state().area.as_ref().unwrap().binding().scene;
        cp.puppetmaster_feedback.population = cp.area_identity;
    }
    cp
}
fn snapshot(mut a: Authority, cp: Checkpoint, root: &Path) -> Result<Snapshot, String> {
    let scene = a
        .state()
        .area
        .as_ref()
        .ok_or("Missing area")?
        .binding()
        .scene;
    a.restore(cp.clone())
        .map_err(|e| format!("Private snapshot restore scene{scene:016x}: {e}"))?;
    let store = SaveStore::new(root, scene);
    let mut h = Host::diagnostic(a);
    h.save(&store, camera())?;
    store.read()
}
fn disk_version(root: &Path, zone: u64) -> Result<u32, String> {
    // Inspect the actual naturally written private fixture, never re-encode or
    // rewrite its header to imitate a published predecessor.
    use std::io::Read;
    let mut file = io(fs::File::open(SaveStore::new(root, zone).path))?;
    let mut header = [0u8; 12];
    io(file.read_exact(&mut header))?;
    Ok(u32::from_le_bytes(header[8..12].try_into().unwrap()))
}
fn old_history(base: &Path) -> Result<Checkpoint, String> {
    // Exactly the existing frozen helper; no weakened identities or version
    // downcast. Retained v63 contains these historical Stars cache files.
    let (mut a, _) = fixture::load(base, base, &base.join("horlais.bin"), Job::Warrior)?;
    fixture::prepare(&mut a, Job::Warrior)?;
    Ok(a.checkpoint())
}
fn create_profile(root: &Path, name: &str) -> Result<Profile, String> {
    let mut entry = CharacterEntry::load(root);
    entry.create_with_starting_job(name.into(), Appearance::Default, Some(Job::Warrior))?;
    entry
        .view()
        .profile
        .clone()
        .ok_or("Private profile creation failed".into())
}
fn seed_journal(root: &Path, profile: &Profile, records: &[Snapshot]) -> Result<Journal, String> {
    let store = Store::new(root, profile)?;
    let mut j = Journal::new(profile, records.first().ok_or("Empty fixture")?.clone())?;
    store.commit(None, &j)?;
    for s in &records[1..] {
        let r = j.revision();
        let incoming = j.arrive(j.active(), s.clone())?;
        j = j.travel(j.active(), incoming.clone())?;
        store.commit(Some(r), &j)?;
    }
    Ok(j)
}
fn cold(
    root: &Path,
    catalog: &Path,
    ordinal: u16,
    selection: WorldSelection,
) -> Result<LiveSession, String> {
    let mut entry = CharacterEntry::load(root);
    let a = load(catalog, ordinal, Some(selection))?;
    let mut h = Host::with_connections(
        a,
        entry.gate(),
        SaveStore::new(root, selection.scene),
        graph(catalog)?,
    )
    .with_world_selection(selection)?;
    h.continue_character(&mut entry)
        .map_err(|e| format!("Cold Continue ordinal{ordinal}: {e}"))?;
    Ok(LiveSession {
        host: h,
        _entry: entry,
    })
}
fn run_tool(
    candidate: &Path,
    role: &str,
    root: &Path,
    name: &str,
    catalogs: (&Path, &Path),
    proof: &Path,
    label: &str,
) -> Result<bool, String> {
    let (before, after) = catalogs;
    let result = Process::new(candidate.join(role))
        .args([
            root.as_os_str(),
            std::ffi::OsStr::new(name),
            before.as_os_str(),
            after.as_os_str(),
        ])
        .env_remove("FFXI_DATA_DIR")
        .env("FFXI_SAVE_DIR", root)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    io(fs::write(
        proof.join(format!("{label}.stdout")),
        &result.stdout,
    ))?;
    io(fs::write(
        proof.join(format!("{label}.stderr")),
        &result.stderr,
    ))?;
    Ok(result.status.success())
}
fn unchanged_refusal(
    candidate: &Path,
    role: &str,
    root: &Path,
    name: &str,
    catalogs: (&Path, &Path),
    proof: &Path,
    label: &str,
) -> Result<(), String> {
    let bytes = tree(root)?;
    require(
        !run_tool(candidate, role, root, name, catalogs, proof, label)?,
        "Malformed/stale catalog unexpectedly upgraded",
    )?;
    require(
        tree(root)? == bytes,
        "Refused upgrade changed private bytes/backup",
    )
}
fn compare_progress(before: Snapshot, mut after: Snapshot) -> Result<(), String> {
    for id in before.area_combat.ids() {
        require(
            before.area_combat.remaining(id) == after.area_combat.remaining(id),
            "Old actor recovery changed",
        )?;
        require(
            before.area_motion.pose(id) == after.area_motion.pose(id),
            "Old actor motion changed",
        )?;
    }
    require(
        before.loot.pending() == after.loot.pending(),
        "Pending loot changed",
    )?;
    for id in 1..=u16::MAX {
        if let Ok(item) = Item::decode(u32::from(id)) {
            require(
                before.loot.item_count(item) == after.loot.item_count(item),
                "Owned loot count changed",
            )?;
        }
    }
    // ONLY the documented world-local migration bindings and zero-grant loot
    // vocabulary are normalized. Every career/item/currency/pool/recast/receipt,
    // position, camera, party resource and earned story field remains compared.
    after.area_identity = before.area_identity;
    after.area_combat = before.area_combat;
    after.area_motion = before.area_motion;
    after.area_objective = before.area_objective;
    after.area_loot = before.area_loot;
    after.area_shop = before.area_shop;
    after.steal_claims = before.steal_claims;
    after.loot = before.loot;
    require(
        before == after,
        "Upgrade changed earned/shared state or existing finite resources",
    )
}
fn absolute_catalog(path: &Path, missing: Option<&Path>) -> Result<String, String> {
    let mut output = String::new();
    let mut changed = false;
    for line in io(fs::read_to_string(path))?.lines() {
        if line.is_empty() || line.starts_with('#') || line == "FFXI_AREAS_V1" {
            output.push_str(line);
            output.push('\n');
            continue;
        }
        let mut f = line.split('\t').map(str::to_owned).collect::<Vec<_>>();
        require(f.len() == 8, "Expected catalog8columns")?;
        for v in &mut f[1..] {
            if v != "-" {
                *v = path
                    .parent()
                    .unwrap()
                    .join(&*v)
                    .to_string_lossy()
                    .into_owned();
            }
        }
        if let Some(missing) = missing.filter(|_| !changed && f[2].contains("regional-")) {
            f[2] = missing.to_string_lossy().into_owned();
            changed = true;
        }
        output.push_str(&f.join("\t"));
        output.push('\n');
    }
    require(
        missing.is_none() || changed,
        "Missing-sidecar negative fixture not staged",
    )?;
    Ok(output)
}
/// Historical-catalog view for the frozen <=80 predecessor records. The
/// predecessor's retained world-rankten catalog is rewritten with absolute row
/// paths into the READ-ONLY predecessor, beside private COPIES of its top-level
/// policy files minus the later Wave B and Wave C (regional) policy packs: they
/// sit in every post-WaveC package directory but the historical catalog never
/// declared them, so reading it in place refuses as a partial pack.
/// A zone-expansion predecessor (one whose manifest declares
/// zone_expansion.preserved_upgrade_connections) also carries expansion
/// policies (zilart.rules, cop*.rules, toau*.rules) and expanded rank-ten/jungle graphs that
/// name areas the historical catalog lacks; the view leaves those policies out
/// and pairs the historical catalog with the preserved pre-expansion graph,
/// exactly as the packaged --upgrade path pairs world-v63.areas with it.
/// Nothing is written under the predecessor.
fn historical_view(base: &Path, proof: &Path) -> Result<PathBuf, String> {
    let dir = proof.join("historical-catalog-view");
    io(fs::create_dir(&dir))?;
    let preserved = preserved_upgrade_graph(base)?;
    // Exactly the two additive packs that the packaged B then C upgrades
    // introduce; the historical (pre-WaveB) catalog declares neither.
    let later = world_core::regional_content::sources()
        .map(|(name, _)| name)
        .into_iter()
        .chain(
            world_core::wave_b_supplies::POLICY_MARKERS
                .iter()
                .map(|(name, _)| *name),
        )
        // Expansion policies a zone-expansion predecessor adds; the historical
        // catalog has no Norg/Safehold/Paradox/Whitegate for them, so it never
        // declared them.
        .chain({
            use world_core::content_policies::*;
            [
                ZILART,
                COP,
                COP_DAWN,
                COP_TELEPORTS,
                COP_PARADOX,
                ZILART_PARADOX,
                TOAU,
                TOAU_FINALE,
            ]
            .map(|p| p.name)
        })
        .collect::<Vec<_>>();
    for row in io(fs::read_dir(base))? {
        let row = io(row)?;
        let name = row.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        let ty = io(row.file_type())?;
        if !ty.is_file()
            || ![".rules", ".txt", ".connections"]
                .iter()
                .any(|suffix| name.ends_with(suffix))
            || later.contains(&name)
        {
            continue;
        }
        require(
            io(row.metadata())?.len() <= 4 * 1024 * 1024,
            "Oversized predecessor policy file",
        )?;
        io(fs::write(dir.join(name), io(fs::read(row.path()))?))?;
    }
    if let Some(graph) = preserved {
        let bytes = io(fs::read(base.join(&graph)))?;
        for name in ["rank-ten.connections", "jungle.connections"] {
            io(fs::write(dir.join(name), &bytes))?;
        }
    }
    let catalog = dir.join("world-rankten.areas");
    io(fs::write(
        &catalog,
        absolute_catalog(&base.join("world-rankten.areas"), None)?,
    ))?;
    Ok(catalog)
}
/// The predecessor's declared pre-expansion rank-ten graph (its manifest's
/// zone_expansion.preserved_upgrade_connections), hash-checked; None for a
/// predecessor that is not a zone expansion (its rank-ten graph is already
/// the historical one).
const PRESERVED_GRAPH: &str = r#"
import hashlib,json,pathlib,sys
root=pathlib.Path(sys.argv[1]).resolve(strict=True)
adm=json.loads((root/'manifest.json').read_bytes()).get('admission')
z=adm.get('zone_expansion') if isinstance(adm,dict) else None
p=z.get('preserved_upgrade_connections') if isinstance(z,dict) else None
if p is None:
 print('-');sys.exit()
path=p.get('path') if isinstance(p,dict) else None;sha=p.get('sha256') if isinstance(p,dict) else None
if not(isinstance(path,str) and path and '/' not in path and path.endswith('.connections') and isinstance(sha,str)):raise ValueError('preserved upgrade graph malformed')
if hashlib.sha256((root/path).read_bytes()).hexdigest()!=sha:raise ValueError('preserved upgrade graph hash mismatch')
print(path)
"#;
fn preserved_upgrade_graph(base: &Path) -> Result<Option<String>, String> {
    let result = Process::new("python3")
        .args(["-I", "-c", PRESERVED_GRAPH])
        .arg(base)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    require(
        result.status.success(),
        &format!(
            "Predecessor preserved upgrade graph: {}",
            String::from_utf8_lossy(&result.stderr)
        ),
    )?;
    let out = String::from_utf8(result.stdout).map_err(|e| e.to_string())?;
    let name = out.trim();
    Ok((name != "-").then(|| name.to_owned()))
}
fn upgrade_case(
    base: &Path,
    historical: &Path,
    candidate: &Path,
    root: &Path,
    proof: &Path,
) -> Result<(), String> {
    let profile = create_profile(root, "PackageTraveler")?;
    let identity = profile.identity();
    let mut template = old_history(base)?;
    require(
        template.special.begin(
            0,
            world_core::special_abilities::Ability::MightyStrikes,
            Job::Warrior,
            true,
        ),
        "Finite paid special fixture",
    )?;
    for _ in 0..37 {
        template.special.tick();
    }
    let mut records = Vec::new();
    for ordinal in [100, 139, 230, 244, 248, 106] {
        let a = load(historical, ordinal, None)?;
        let cp = rebind(template.clone(), &a);
        let saved = snapshot(a, cp, root)?;
        let version = disk_version(root, saved.zone)?;
        require(
            version <= 80,
            "Fixture no longer uses a frozen released predecessor format",
        )?;
        records.push(saved);
    }
    let prior = seed_journal(root, &profile, &records)?;
    let store = Store::new(root, &profile)?;
    // Genuine stale CAS after another valid no-effect checkpoint won the serial
    // revision. There is no monkeypatch, lock bypass or resource mutation.
    let next = prior.checkpoint(prior.active())?;
    store.commit(Some(prior.revision()), &next)?;
    let won = tree(root)?;
    require(
        store.commit(Some(prior.revision()), &next).is_err(),
        "Stale CAS was accepted",
    )?;
    require(tree(root)? == won, "Stale CAS changed bytes")?;
    let old = store.load()?.ok_or("Missing fixture journal")?;
    let before = io(fs::read(store.path()))?;
    let original_records = old.visited_worlds().collect::<Vec<_>>();
    let b = candidate.join("world-wave-b.areas");
    let e = candidate.join("world-wave-e.areas");
    let v = candidate.join("world-v63.areas");
    let malformed = proof.join("malformed.areas");
    io(fs::write(&malformed, b"FFXI_AREAS_V1\nwrong\n"))?;
    unchanged_refusal(
        candidate,
        "ffxi-upgrade-wave-b",
        root,
        &profile.name,
        (&v, &malformed),
        proof,
        "refused-malformed",
    )?;
    unchanged_refusal(
        candidate,
        "ffxi-upgrade-wave-b",
        root,
        &profile.name,
        (&e, &b),
        proof,
        "refused-wrong-source",
    )?;
    let missing = proof.join("missing.areas");
    io(fs::write(
        &missing,
        absolute_catalog(&e, Some(&proof.join("never-created-sidecar.area")))?,
    ))?;
    unchanged_refusal(
        candidate,
        "ffxi-upgrade-wave-c",
        root,
        &profile.name,
        (&b, &missing),
        proof,
        "refused-missing-sidecar",
    )?;
    let baseline = backups(root)?.len();
    require(
        run_tool(
            candidate,
            "ffxi-upgrade-wave-b",
            root,
            &profile.name,
            (&v, &b),
            proof,
            "upgrade-wave-b",
        )?,
        "WaveB actual tool failed",
    )?;
    require(
        backups(root)?.len() == baseline + 1 && backups(root)?.contains(&before),
        "WaveB exact predecessor backup missing",
    )?;
    let current = store.load()?.ok_or("WaveB journal missing")?;
    let after_b = io(fs::read(store.path()))?;
    for old in &original_records {
        let new = current
            .visited_worlds()
            .find(|s| s.zone == old.zone)
            .ok_or("Visited world lost")?;
        compare_progress(old.clone(), new)?;
    }
    let once = tree(root)?;
    require(
        run_tool(
            candidate,
            "ffxi-upgrade-wave-b",
            root,
            &profile.name,
            (&v, &b),
            proof,
            "wave-b-rerun",
        )?,
        "WaveB repeat failed",
    )?;
    require(tree(root)? == once, "WaveB replay changed bytes/backup")?;
    let baseline = backups(root)?.len();
    require(
        run_tool(
            candidate,
            "ffxi-upgrade-wave-c",
            root,
            &profile.name,
            (&b, &e),
            proof,
            "upgrade-wave-c",
        )?,
        "WaveC actual tool failed",
    )?;
    require(
        backups(root)?.len() == baseline + 1 && backups(root)?.contains(&after_b),
        "WaveC exact predecessor backup missing",
    )?;
    let current = store.load()?.ok_or("WaveC journal missing")?;
    require(
        current.world_count() == original_records.len(),
        "Visited world count changed",
    )?;
    for old in &original_records {
        let new = current
            .visited_worlds()
            .find(|s| s.zone == old.zone)
            .ok_or("Visited world lost")?;
        compare_progress(old.clone(), new)?;
    }
    let once = tree(root)?;
    require(
        run_tool(
            candidate,
            "ffxi-upgrade-wave-c",
            root,
            &profile.name,
            (&b, &e),
            proof,
            "wave-c-rerun",
        )?,
        "WaveC repeat failed",
    )?;
    require(tree(root)? == once, "WaveC replay changed bytes/backup")?;
    let active = current.active();
    let catalog = self::active(candidate);
    let mut h = cold(root, &catalog, 106, WorldSelection::ordinary(active.zone))?;
    require(
        h.checkpoint().career == active.career
            && h.checkpoint().inventory == active.inventory
            && h.checkpoint().health == active.health,
        "Cold Continue refilled/shared mutation",
    )?;
    let a = load(&catalog, 230, None)?;
    let scene = a.state().area.as_ref().unwrap().binding().scene;
    h.travel(a, SaveStore::new(root, scene), camera())?;
    h.save(&SaveStore::new(root, scene), camera())?;
    let expected = Box::new(h.checkpoint());
    let resumed = cold(root, &catalog, 230, WorldSelection::ordinary(scene))?;
    require(
        resumed.checkpoint() == *expected,
        "Second ordinary cold Continue differs",
    )?;
    let entry = CharacterEntry::load(root);
    require(
        entry
            .view()
            .profile
            .as_ref()
            .is_some_and(|p| p.identity() == identity),
        "Profile identity changed",
    )?;
    Ok(())
}

fn seed_pup_history(mut cp: Checkpoint, source_population: u64) -> Result<Checkpoint, String> {
    use world_core::{
        artifact_chains::Piece,
        pets::Target,
        puppetmaster_feedback::Key,
        puppetmaster_rewards::Component,
        puppetmaster_trial_witness::{self as witness, Capture, Victory},
    };
    // Existing-save eligibility only, matching the previously verified ready135
    // typed fixture. This is not an ordinary job command, native source combat,
    // source callback acceptance proof or paid Starter acquisition claim.
    let rules = world_core::job_content::rules_for(cp.career)?;
    cp.career.change_main(
        Job::Puppetmaster,
        ChangeContext {
            alive: true,
            at_job_change_location: true,
            ..Default::default()
        },
        rules,
    )?;
    cp.career.award(
        world_core::campaign::progression()?
            .threshold(70)
            .ok_or("PUP70")?,
        rules,
    )?;
    cp.stars = Default::default();
    cp.inventory = Default::default();
    {
        let portable_data = cp.data_mut();
        portable_data
            .inventory
            .enable_loadout(portable_data.career, portable_data.journey)
    }?;
    require(cp.inventory.add(Item::Animator, 1), "Fixture Animator")?;
    require(
        {
            let portable_data = cp.data_mut();
            portable_data.inventory.equip_slot(
                world_core::loadout::Slot::Range,
                Some(Item::Animator),
                portable_data.career,
            )
        },
        "Fixture Animator slot",
    )?;
    cp.puppetmaster_rewards
        .acquire_component(Component::Starter)?;
    // PTK134 requires the earlier friendly-affliction policy as well as the
    // melee/control policies already present in the frozen Stars fixture.
    // This belongs to labelled prior-save setup, before any consumer proof.
    {
        let portable_data = cp.data_mut();
        portable_data.afflictions.adopt(portable_data.career, true)
    }?;
    cp.clock = world_core::clock::WorldClock::decode(100).ok_or("Invalid prior history clock")?;
    for (i, piece) in [Piece::Weapon, Piece::Legs, Piece::Head]
        .into_iter()
        .enumerate()
    {
        let r = world_core::puppetmaster_gear::step(piece);
        cp.puppetmaster_rewards
            .start_quest(piece, 10 + i as u64 * 2)?;
        cp.puppetmaster_rewards
            .record_victory(r.area, r.actor, 11 + i as u64 * 2)?;
        cp.puppetmaster_rewards.claim(piece)?;
    }
    cp.puppetmaster_effects.adopt();
    cp.puppetmaster_triggers.adopt();
    cp.puppetmaster_feedback.adopt();
    cp.puppetmaster_circuits.adopt();
    cp.puppetmaster_damage.adopt();
    cp.puppetmaster_toolkit.adopt();
    cp.puppetmaster_witness.adopt();
    cp.puppetmaster_instance.adopt();
    cp.puppetmaster_trial_runtime.adopt();
    {
        let portable_data = cp.data_mut();
        portable_data.puppetmaster_trial.accept_proof(
            portable_data.career,
            true,
            portable_data.inventory,
            portable_data.storage,
        )
    }?;
    {
        let portable_data = cp.data_mut();
        portable_data
            .puppetmaster_witness
            .new_accept(portable_data.puppetmaster_trial.proof)
    }?;
    let reference = world_core::enemies::builtin()?
        .actor(witness::SOURCE_ACTOR)?
        .reference;
    let maximum = world_core::enemies::builtin()?.resolve(reference)?.hp;
    let key = Key {
        target: Target::Enemy(witness::SOURCE_ACTOR),
        epoch: 1,
    };
    let origin = {
        let portable_data = cp.data_mut();
        portable_data.puppetmaster_witness.capture(
            portable_data.puppetmaster_trial.proof,
            Capture {
                cycle: 1,
                area: witness::SOURCE_AREA,
                level: 70,
                scene: witness::SOURCE_SCENE,
                population: source_population,
                actor: witness::SOURCE_ACTOR,
                reference,
                fresh_key: key,
                tick: 50,
                max_hp: maximum,
            },
        )
    }?
    .ok_or("Seeded prior witness")?;
    require(
        {
            let portable_data = cp.data_mut();
            portable_data.puppetmaster_witness.resolve(
                &mut portable_data.puppetmaster_trial.proof,
                Victory {
                    serial: origin.serial,
                    cycle: 1,
                    scene: witness::SOURCE_SCENE,
                    population: source_population,
                    actor: witness::SOURCE_ACTOR,
                    reference,
                    key,
                    tick: 60,
                    max_hp: maximum,
                    previous_active: true,
                    now_won: true,
                    enemy_hp: 0,
                    player_alive: true,
                    current_main_pup: true,
                    current_level: 70,
                },
            )
        }?,
        "Seeded prior witness receipt",
    )?;
    {
        let portable_data = cp.data_mut();
        portable_data
            .puppetmaster_trial
            .proof
            .claim(&mut portable_data.inventory, portable_data.storage)
    }?;
    {
        let portable_data = cp.data_mut();
        portable_data
            .party_battle
            .reconcile_level(portable_data.career)
    };
    {
        let portable_data = cp.data_mut();
        portable_data.tactical.abilities.reconcile(
            portable_data.career,
            true,
            portable_data.party_battle,
        )
    };
    {
        let portable_data = cp.data_mut();
        portable_data.paladin.reconcile(
            portable_data.career,
            true,
            portable_data.paladin_rewards.merits(),
        )
    };
    {
        let portable_data = cp.data_mut();
        portable_data.dark_knight.reconcile(
            portable_data.career,
            true,
            portable_data.dark_knight_rewards.merits(),
        )
    };
    {
        let portable_data = cp.data_mut();
        portable_data
            .support_abilities
            .reconcile(portable_data.career, true)
    };
    {
        let portable_data = cp.data_mut();
        portable_data
            .mnk_toolkit
            .reconcile(portable_data.career, true)
    };
    let caps = world_core::authority::checkpoint_resource_caps(&cp);
    cp.health.hp = caps.hp;
    cp.magic.mana = caps.mp;
    Ok(cp)
}
fn local_archive_same(a: Snapshot, b: Snapshot) -> bool {
    a.area_identity == b.area_identity
        && a.position == b.position
        && a.heading == b.heading
        && a.motion == b.motion
        && a.area_combat == b.area_combat
        && a.area_motion == b.area_motion
        && a.area_objective == b.area_objective
        && a.area_loot == b.area_loot
        && a.area_shop == b.area_shop
        && a.steal_claims == b.steal_claims
}
fn pup_case(base: &Path, candidate: &Path, root: &Path) -> Result<(), String> {
    let catalog = active(candidate);
    let profile = create_profile(root, "PackagePup")?;
    let source = load(&catalog, 162, None)?;
    let template = seed_pup_history(
        old_history(base)?,
        source.state().area.as_ref().unwrap().identity(),
    )?;
    let a = load(&catalog, 139, None)?;
    let cp = rebind(template.clone(), &a);
    let ordinary = snapshot(a, cp, root)?;
    let a = load(&catalog, 230, None)?;
    let mut cp = rebind(template, &a);
    let station = a
        .state()
        .area
        .as_ref()
        .unwrap()
        .actor(world_core::puppetmaster_gear::STATION)
        .ok_or("Native Endracion")?;
    cp.position = fixture::approach(&a, station.home)?;
    let home = snapshot(a, cp, root)?;
    require(
        disk_version(root, home.zone)? == 137,
        "PUP fixture is not naturally canonical137",
    )?;
    seed_journal(root, &profile, &[ordinary.clone(), home.clone()])?;
    let store = Store::new(root, &profile)?;
    let mut h = cold(root, &catalog, 230, WorldSelection::ordinary(home.zone))?;
    require(
        send(
            &mut h,
            Command::PuppetmasterTrialTravel(TravelAction::Invite),
        )?,
        "Actual PUP invitation failed",
    )?;
    require(
        send(
            &mut h,
            Command::PuppetmasterTrialTravel(TravelAction::Enter),
        )?,
        "Actual sealed PUP entry request failed",
    )?;
    let selection = h
        .pending_world_selection()
        .ok_or("No sealed selected room")?;
    let destination = load(&catalog, 139, Some(selection))?;
    h.service_travel_selected(
        destination,
        SaveStore::new(root, selection.scene),
        camera(),
        selection,
    )
    .map_err(|e| format!("PUP selected instance entry: {e}"))?;
    require(
        h.state().inventory.count(Item::PuppetmasterTestimony) == 0,
        "Admission did not spend exactly one testimony",
    )?;
    let j = store.load()?.ok_or("PUP instance journal")?;
    require(
        j.active_instance().is_some() && j.world_count() == 2,
        "PUP slot replaced an ordinary visit",
    )?;
    let archive = j
        .visited_worlds()
        .find(|s| s.zone == ordinary.zone)
        .ok_or("Ordinary Horlais archive missing")?;
    require(
        local_archive_same(ordinary.clone(), archive),
        "Ordinary Horlais local archive changed",
    )?;
    // Genuine movement in the derived room; no pose, HP, hit, outcome or paid
    // action is injected after the initial historical fixture.
    let mentor = h
        .state()
        .area
        .as_ref()
        .unwrap()
        .actor(instance::MENTOR_ACTOR)
        .ok_or("Derived mentor")?
        .home;
    let mut reached = false;
    for _ in 0..900 {
        let delta = mentor - h.state().player.position;
        if delta.length() <= 7. {
            send(
                &mut h,
                Command::Input {
                    movement: glam::Vec2::ZERO,
                    yaw: 0.,
                },
            )?;
            step(&mut h, 1)?;
            reached = true;
            break;
        }
        send(
            &mut h,
            Command::Input {
                movement: glam::Vec2::new(0.25, 1.),
                yaw: (-delta.x).atan2(-delta.z),
            },
        )?;
        step(&mut h, 1)?;
    }
    require(reached, "Native derived approach did not reach mentor")?;
    require(
        send(&mut h, Command::SelectTarget(Some(instance::MENTOR_ACTOR)))?
            && send(&mut h, Command::Engage)?,
        "Actual mentor engagement failed",
    )?;
    let mut pending = false;
    for _ in 0..600 {
        if h.state().puppetmaster_trial.boss.owner_pending().is_some()
            || h.state().puppetmaster_trial.boss.pet_pending().is_some()
        {
            pending = true;
            break;
        }
        step(&mut h, 1)?;
        require(h.state().health.hp > 0, "PUP pending fixture died")?;
    }
    require(pending, "No actual paid PUP pending context")?;
    h.save(&SaveStore::new(root, selection.scene), camera())?;
    let paid = Box::new(h.checkpoint());
    let mut resumed = cold(root, &catalog, 139, selection)?;
    require(
        resumed.checkpoint() == *paid,
        "PUP137 cold Continue changed paid context",
    )?;
    step(&mut h, 1)?;
    step(&mut resumed, 1)?;
    require(
        h.checkpoint() == resumed.checkpoint(),
        "PUP actual pending advancement diverged",
    )?;
    require(
        !resumed.state().puppetmaster_stringing.used()
            && !resumed.state().puppetmaster_auxiliary.used()
            && !resumed.state().puppetmaster_gear_effects.used(),
        "Appearance loading adopted an unrelated policy",
    )?;
    resumed.save(&SaveStore::new(root, selection.scene), camera())?;
    let expected = Box::new(resumed.checkpoint());
    let second = cold(root, &catalog, 139, selection)?;
    require(
        second.checkpoint() == *expected,
        "Second selected PUP Continue differs",
    )?;
    Ok(())
}
fn native141_case(base: &Path, candidate: &Path, root: &Path) -> Result<(), String> {
    use world_core::{limit_break::stars, native_recipient_packets as native, pets::Recipient};
    let catalog = active(candidate);
    let profile = create_profile(root, "PackageNativeAim")?;
    let mut cp = old_history(base)?;
    let rules = world_core::job_content::rules_for(cp.career)?;
    cp.career.change_main(
        Job::Ranger,
        ChangeContext {
            alive: true,
            at_job_change_location: true,
            ..Default::default()
        },
        rules,
    )?;
    cp.career.award(
        world_core::campaign::progression()?
            .threshold(70)
            .ok_or("RNG70")?,
        rules,
    )?;
    cp.stars = Default::default();
    {
        let portable_data = cp.data_mut();
        portable_data.stars.adopt(portable_data.career, true, true)
    }?;
    {
        let portable_data = cp.data_mut();
        portable_data.stars.accept(portable_data.career, true)
    }?;
    require(
        cp.inventory.add(Item::RangerTestimony, 1),
        "Private RNG testimony",
    )?;
    require(
        {
            let portable_data = cp.data_mut();
            portable_data
                .stars
                .invite(portable_data.career, portable_data.inventory)
        },
        "Private RNG invitation history",
    )?;
    {
        let portable_data = cp.data_mut();
        portable_data.ranger.reconcile(
            portable_data.career,
            true,
            portable_data.ranger_rewards.merits(),
        )
    };
    {
        let portable_data = cp.data_mut();
        portable_data
            .party_battle
            .reconcile_level(portable_data.career)
    };
    {
        let portable_data = cp.data_mut();
        portable_data.tactical.abilities.reconcile(
            portable_data.career,
            true,
            portable_data.party_battle,
        )
    };
    {
        let portable_data = cp.data_mut();
        portable_data.paladin.reconcile(
            portable_data.career,
            true,
            portable_data.paladin_rewards.merits(),
        )
    };
    {
        let portable_data = cp.data_mut();
        portable_data.dark_knight.reconcile(
            portable_data.career,
            true,
            portable_data.dark_knight_rewards.merits(),
        )
    };
    let mut a = load(&catalog, 139, None)?;
    cp = rebind(cp, &a);
    let actor = stars::maat_actor(Job::Ranger);
    let target = a
        .state()
        .area
        .as_ref()
        .unwrap()
        .actor(actor)
        .ok_or("Native Maat")?
        .home;
    cp.position = fixture::approach(&a, target)?;
    let caps = world_core::authority::checkpoint_resource_caps(&cp);
    cp.health.hp = caps.hp;
    cp.magic.mana = caps.mp;
    a.restore(cp.clone())?;
    let testimony = a.state().inventory.count(Item::RangerTestimony);
    require(
        a.admit_stars_trial()?,
        "Actual legal Ranger trial admission",
    )?;
    require(
        a.state().inventory.count(Item::RangerTestimony) == testimony - 1,
        "Trial did not pay testimony",
    )?;
    let mut h = Host::diagnostic(a);
    require(
        send(&mut h, Command::SelectTarget(Some(actor)))? && send(&mut h, Command::Engage)?,
        "Actual Ranger Maat engagement",
    )?;
    let quiver = h.state().maat.ranger_quiver();
    let mut found = false;
    for _ in 0..600 {
        step(&mut h, 1)?;
        if h.state()
            .pets
            .cast_recipient(actor, native::TAG_RANGED_NORMAL)
            == Some(Recipient::Player)
        {
            found = true;
            break;
        }
        require(
            h.state().health.hp > 0,
            "Ranger source fixture died before paid aim",
        )?;
    }
    require(
        found && h.state().maat.ranger_quiver() < quiver,
        "Actual native Hero aim was not paid/bound",
    )?;
    step(&mut h, 13)?;
    let disk = SaveStore::new(root, stars::world::for_job(Job::Ranger).scene);
    h.save(&disk, camera())?;
    let saved = disk.read()?;
    require(
        disk_version(root, saved.zone)? == 141,
        "Native Hero receipt did not naturally select141",
    )?;
    seed_journal(root, &profile, std::slice::from_ref(&saved))?;
    let selection = WorldSelection::ordinary(saved.zone);
    let mut cold1 = cold(root, &catalog, 139, selection)?;
    require(
        cold1.checkpoint() == h.checkpoint(),
        "Native141 first cold Continue differs",
    )?;
    let remaining = h.state().maat.ranger_aim().ok_or("Paid aim missing")?.1;
    let paid_quiver = h.state().maat.ranger_quiver();
    step(&mut h, usize::from(remaining))?;
    step(&mut cold1, usize::from(remaining))?;
    require(
        h.checkpoint() == cold1.checkpoint(),
        "Native141 actual release diverged",
    )?;
    require(
        cold1.state().maat.ranger_quiver() == paid_quiver,
        "Native release charged ammunition twice",
    )?;
    cold1.save(&disk, camera())?;
    let expected = Box::new(cold1.checkpoint());
    let cold2 = cold(root, &catalog, 139, selection)?;
    require(
        cold2.checkpoint() == *expected,
        "Native141 second Continue replayed/refilled",
    )?;
    Ok(())
}

fn walk_to(h: &mut Host, target: glam::Vec3, radius: f32) -> Result<(), String> {
    // Route around actual terrain/NPC bodies with the existing grounded
    // navigator. Planning never changes the live pose; only ordinary Input and
    // Host ticks below move it. An NPC's own centre is not a walking goal.
    let state = h.state();
    let bodies = state.area.as_ref().map_or_else(Vec::new, |area| {
        state
            .area_motion
            .bodies_filtered(area, |id| state.npc_visible(id))
    });
    let mut navigation = world_core::navigation::Navigator::new(
        state.collision.clone(),
        state.player.position,
        bodies.clone(),
    );
    let mut goals = vec![target];
    for i in 0..16 {
        let angle = i as f32 * std::f32::consts::TAU / 16.;
        let mut p = target + glam::Vec3::new(angle.cos(), 0., angle.sin()) * (radius * 0.8);
        if let Some(ground) = state
            .collision
            .ground(glam::Vec2::new(p.x, p.z), target.y + 1.)
        {
            p.y = ground.height;
            goals.push(p);
        }
    }
    goals.retain(|p| {
        p.distance(target) < radius
            && state.collision.can_stand(*p, 0.3)
            && !bodies.iter().any(|b| b.blocks(*p))
            && state
                .collision
                .segment_hit(*p + glam::Vec3::Y, target + glam::Vec3::Y)
                .is_none()
    });
    goals.sort_by(|a, b| {
        a.distance_squared(state.player.position)
            .total_cmp(&b.distance_squared(state.player.position))
    });
    let destination = goals
        .into_iter()
        .find(|p| navigation.waypoint(state.player.position, *p).is_some())
        .ok_or_else(|| format!("No grounded ordinary service route to {target:?}"))?;
    for _ in 0..2400 {
        let position = h.state().player.position;
        if position.distance(target) <= radius
            && h.state()
                .collision
                .segment_hit(position + glam::Vec3::Y, target + glam::Vec3::Y)
                .is_none()
        {
            send(
                h,
                Command::Input {
                    movement: glam::Vec2::ZERO,
                    yaw: 0.,
                },
            )?;
            step(h, 1)?;
            return Ok(());
        }
        let waypoint = navigation
            .waypoint(position, destination)
            .ok_or("Grounded service route lost its current connector")?;
        let delta = waypoint - position;
        send(
            h,
            Command::Input {
                movement: glam::Vec2::Y,
                yaw: (-delta.x).atan2(-delta.z),
            },
        )?;
        step(h, 1)?;
    }
    Err(format!(
        "Actual ordinary service approach blocked: {:?} to {target:?}",
        h.state().player.position
    ))
}
fn normal_case(base: &Path, candidate: &Path, root: &Path) -> Result<(), String> {
    use world_core::{loadout::Slot, puppetmaster::Ability, puppetmaster_rewards::Component};
    let catalog = active(candidate);
    let main_root = root.join("main");
    io(fs::create_dir(&main_root))?;
    let profile = create_profile(&main_root, "PackageOrdinary")?;
    let identity = profile.identity();
    // Typed prior WAR30 eligibility only. There is no saved/current PUP job,
    // Starter/Animator ownership or PUP EXP before actual packet17 below.
    let mut cp = old_history(base)?;
    // The frozen Stars helper carries a private WAR testimony. This distinct
    // ordinary-entry fixture has no Stars adoption, so retain no such rare item.
    require(
        cp.inventory.remove(
            world_core::limit_break::stars::trial(Job::Warrior).testimony,
            1,
        ),
        "Remove prior helper's private WAR testimony",
    )?;
    cp.stars = Default::default();
    let rules = world_core::job_content::rules_for(cp.career)?;
    let target = world_core::campaign::progression()?
        .threshold(30)
        .ok_or("WAR30")?;
    {
        let portable_data = cp.data_mut();
        portable_data.career.lose_experience(
            portable_data
                .career
                .xp_of(Job::Warrior)
                .checked_sub(target)
                .ok_or("Prior WAR30")?,
            rules,
        )
    }?;
    require(
        world_core::melee_skills::career_level(cp.career) == 30
            && cp.career.xp_of(Job::Puppetmaster) == 0
            && !cp.puppetmaster_rewards.used(),
        "Ordinary fixture already has PUP history",
    )?;
    {
        let portable_data = cp.data_mut();
        portable_data
            .party_battle
            .reconcile_level(portable_data.career)
    };
    {
        let portable_data = cp.data_mut();
        portable_data.tactical.abilities.reconcile(
            portable_data.career,
            true,
            portable_data.party_battle,
        )
    };
    let mut wallet = cp.wallet.prepare().encode();
    wallet[16..20].copy_from_slice(&10_000u32.to_le_bytes());
    cp.wallet = world_core::currency::Wallet::decode(&wallet)?;
    let a = load(&catalog, 230, None)?;
    cp = rebind(cp, &a);
    cp.position = world_core::campaign::job_station(
        world_core::campaign::Campaign::SanDoria,
        a.state().area.as_ref().unwrap().binding().scene,
        230,
    )
    .ok_or("Actual job station")?;
    let saved = snapshot(a, cp, &main_root)?;
    seed_journal(&main_root, &profile, std::slice::from_ref(&saved))?;
    let selection = WorldSelection::ordinary(saved.zone);
    let mut h = cold(&main_root, &catalog, 230, selection)?;
    require(
        h.state().puppetmaster_catalog_blocker().is_none(),
        "Actual Content factory has no complete PUP capability",
    )?;
    let before = Box::new(h.checkpoint());
    require(
        send(&mut h, Command::SelectJob(Job::Puppetmaster))?,
        "Actual packet17 PUP entry refused",
    )?;
    require(
        h.state().career.main() == Some(Job::Puppetmaster)
            && world_core::melee_skills::career_level(h.state().career) == 1,
        "Actual entry is not PUP1",
    )?;
    require(
        h.state().career.xp_of(Job::Warrior) == before.career.xp_of(Job::Warrior)
            && h.state().career.xp_of(Job::Puppetmaster) == 0
            && h.state().wallet == before.wallet,
        "Job selection granted EXP/currency",
    )?;
    require(
        !h.state().puppetmaster_rewards.starter_earned()
            && h.state().inventory.count(Item::Animator) == 0,
        "Job selection granted a Starter/Animator",
    )?;
    require(
        h.state().health.hp <= before.health.hp
            && h.state().magic.mana <= before.magic.mana
            && h.state().tactical.amount() <= before.tactical.amount(),
        "Job selection refilled resources",
    )?;
    let owned = h.state().inventory;
    h.save(&SaveStore::new(&main_root, saved.zone), camera())?;
    for _ in 0..2 {
        let expected = Box::new(h.checkpoint());
        h = cold(&main_root, &catalog, 230, selection)?;
        require(
            h.checkpoint() == *expected && h.state().inventory == owned,
            "Ordinary PUP1 cold Continue differs or grants",
        )?;
        h.save(&SaveStore::new(&main_root, saved.zone), camera())?;
    }
    // Now earn the real1000-gil Starter at its loaded source as WAR30. Movement
    // uses actual motor inputs within the native town; no full roadwalk claim.
    require(
        send(&mut h, Command::SelectJob(Job::Warrior))?,
        "Return to earned WAR30",
    )?;
    let station = h
        .state()
        .area
        .as_ref()
        .unwrap()
        .actor(world_core::puppetmaster_gear::STATION)
        .ok_or("Actual Starter source")?
        .home;
    walk_to(&mut h, station, 2.)?;
    let gil = h.state().wallet.gil();
    let hp = h.state().health.hp;
    require(
        send(
            &mut h,
            Command::AcquirePuppetmasterComponent(Component::Starter),
        )?,
        "Actual package Starter payment refused",
    )?;
    require(
        h.state().wallet.gil() == gil - 1000
            && h.state().inventory.count(Item::Animator) == 1
            && h.state().health.hp == hp,
        "Starter actual cost/item/no-refill mismatch",
    )?;
    require(
        !send(
            &mut h,
            Command::AcquirePuppetmasterComponent(Component::Starter),
        )?,
        "Duplicate Starter paid/granted",
    )?;
    walk_to(&mut h, world_core::campaign::INITIAL_HOME.into(), 1.5)?;
    require(
        send(&mut h, Command::SelectJob(Job::Puppetmaster))?,
        "Actual paid PUP1 reselection",
    )?;
    require(
        send(
            &mut h,
            Command::EquipSlot {
                slot: Slot::Range,
                item: Some(Item::Animator),
            },
        )?,
        "Actual basic Animator equip",
    )?;
    require(
        send(&mut h, Command::UsePuppetmasterAbility(Ability::Activate))?,
        "Actual package Activate",
    )?;
    step(&mut h, 1)?;
    require(
        send(
            &mut h,
            Command::UsePuppetmasterAbility(Ability::WindManeuver),
        )?,
        "Actual package maneuver",
    )?;
    step(&mut h, 17)?;
    let paid = Box::new(h.checkpoint());
    h.save(&SaveStore::new(&main_root, saved.zone), camera())?;
    let mut resumed = cold(&main_root, &catalog, 230, selection)?;
    require(
        resumed.checkpoint() == *paid,
        "Actual paid PUP1 Continue changed actor/resources",
    )?;
    step(&mut h, 13)?;
    step(&mut resumed, 13)?;
    require(
        h.checkpoint() == resumed.checkpoint(),
        "Actual PUP1 paid clocks diverged",
    )?;
    resumed.save(&SaveStore::new(&main_root, saved.zone), camera())?;
    let expected = Box::new(resumed.checkpoint());
    let second = cold(&main_root, &catalog, 230, selection)?;
    require(
        second.checkpoint() == *expected,
        "Second actual paid PUP1 Continue replay/refill",
    )?;
    require(
        CharacterEntry::load(&main_root)
            .view()
            .profile
            .as_ref()
            .is_some_and(|p| p.identity() == identity),
        "Ordinary profile identity changed",
    )?;
    // Separate prior earned cap/training/Elder history input, never combat-to-
    // cap or a test-only gate override. Actual support selection is packet57.
    let sub = root.join("support");
    io(fs::create_dir(&sub))?;
    let p = create_profile(&sub, "PackageSupport")?;
    let mut cp = old_history(base)?;
    require(
        {
            let portable_data = cp.data_mut();
            portable_data
                .stars
                .admit(&mut portable_data.career, 139, &mut portable_data.inventory)
        },
        "Prior domain cap eligibility",
    )?;
    require(cp.stars.engage(), "Prior cap-domain engagement history")?;
    require(
        cp.stars.damage_resolved(true, 0),
        "Prior cap-domain outcome history",
    )?;
    require(
        {
            let portable_data = cp.data_mut();
            portable_data.stars.leave(&mut portable_data.career)
        }?,
        "Prior cap-domain return history",
    )?;
    require(
        {
            let portable_data = cp.data_mut();
            portable_data.stars.report(&mut portable_data.career)
        }?,
        "Prior earned cap75 report history",
    )?;
    let rules = world_core::job_content::rules_for(cp.career)?;
    let ctx = ChangeContext {
        alive: true,
        at_job_change_location: true,
        ..Default::default()
    };
    cp.career.change_main(Job::Puppetmaster, ctx, rules)?;
    cp.career.award(
        world_core::campaign::progression()?
            .threshold(37)
            .ok_or("Prior PUP37")?,
        rules,
    )?;
    cp.career.change_main(Job::Warrior, ctx, rules)?;
    {
        let portable_data = cp.data_mut();
        portable_data.career.award(
            world_core::campaign::progression()?
                .threshold(75)
                .ok_or("Prior WAR75")?
                .saturating_sub(portable_data.career.xp_of(Job::Warrior)),
            rules,
        )
    }?;
    require(cp.career.accept_elder_memories()?, "Prior Elder history")?;
    for item in world_core::support_job::ITEMS {
        require(cp.inventory.add(item, 1), "Prior Elder item")?;
        require(
            {
                let portable_data = cp.data_mut();
                portable_data
                    .career
                    .trade_elder_memories(&mut portable_data.inventory)
            } == Some(item),
            "Prior Elder ordered trade",
        )?;
    }
    require(cp.career.observe_support_zone(), "Prior Elder departure")?;
    {
        let portable_data = cp.data_mut();
        portable_data
            .party_battle
            .reconcile_level(portable_data.career)
    };
    {
        let portable_data = cp.data_mut();
        portable_data.tactical.abilities.reconcile(
            portable_data.career,
            true,
            portable_data.party_battle,
        )
    };
    let a = load(&catalog, 230, None)?;
    cp = rebind(cp, &a);
    cp.position = world_core::campaign::INITIAL_HOME.into();
    let s = snapshot(a, cp, &sub)?;
    seed_journal(&sub, &p, std::slice::from_ref(&s))?;
    let mut h = cold(&sub, &catalog, 230, selection)?;
    let before = Box::new(h.checkpoint());
    require(
        send(&mut h, Command::SelectSupportJob(Some(Job::Puppetmaster)))?,
        "Actual package packet57 refused",
    )?;
    require(
        h.state()
            .career
            .support_level_for_selected(world_core::job_content::rules_for(h.state().career)?)?
            == Some((Job::Puppetmaster, 37)),
        "Actual earned support37 cap differs",
    )?;
    require(
        h.state().inventory == before.inventory
            && h.state().wallet == before.wallet
            && h.state().health.hp <= before.health.hp
            && h.state().magic.mana <= before.magic.mana
            && h.state().tactical.amount() <= before.tactical.amount()
            && !h.state().puppetmaster_rewards.starter_earned(),
        "Support selection granted kit/resources",
    )?;
    h.save(&SaveStore::new(&sub, s.zone), camera())?;
    let expected = Box::new(h.checkpoint());
    let cold = cold(&sub, &catalog, 230, selection)?;
    require(
        cold.checkpoint() == *expected,
        "Actual support37 Continue differs",
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Save/journal format fixtures for the post-141 chain (save142..max).
// ---------------------------------------------------------------------------

// The compiled source's own constants; a packaged copy of this verifier carries
// exactly the maxima it was built with, so it cannot vouch for another source.
const SAVE_SOURCE: &str = include_str!("../../world-host/src/save.rs");
const JOURNAL_SOURCE: &str = include_str!("../../world-host/src/journal.rs");
fn source_max(text: &str, suffix: &str) -> Result<u32, String> {
    let mut best = None;
    for line in text.lines() {
        let l = line.trim_start();
        let l = l
            .strip_prefix("pub(crate) ")
            .or_else(|| l.strip_prefix("pub "))
            .unwrap_or(l);
        let Some((name, rest)) = l.strip_prefix("const ").and_then(|r| r.split_once(':')) else {
            continue;
        };
        if !name.ends_with(suffix)
            || !name
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
        {
            continue;
        }
        if let Some(v) = rest
            .trim()
            .strip_prefix("u32 = ")
            .and_then(|v| v.strip_suffix(';'))
            .and_then(|v| v.parse::<u32>().ok())
        {
            best = best.max(Some(v));
        }
    }
    best.ok_or_else(|| format!("No {suffix} constants in compiled source"))
}
fn journal_version(path: &Path) -> Result<u32, String> {
    use std::io::Read;
    let mut file = io(fs::File::open(path))?;
    let mut header = [0u8; 12];
    io(file.read_exact(&mut header))?;
    require(&header[..8] == b"FFXIJRNL", "Journal magic")?;
    Ok(u32::from_le_bytes(header[8..12].try_into().unwrap()))
}
/// The journal format that carries a single-record save of `save` (journal125
/// carries save141; each later conditional save maps one-to-one until the
/// framed tail journal129, which carries the save145-147 tails; journal130 is
/// the same framing chosen only for a save148 Chains of Promathia record, and
/// journal131 only for a save149 Treasures of Aht Urhgan record, 28B). The
/// save150 presentation envelope pairs with the journal132 envelope
/// (presentation.rs), and the Windurst experiment/orb tails with journal133/134
/// (journal.rs picks fire 135 -> charge 134 -> experiment 133 -> aht 131).
fn expected_journal(save: u32, journal_max: u32) -> u32 {
    if save <= 144 {
        save - 16
    } else if save <= 147 {
        journal_max.min(129)
    } else if save == 148 {
        journal_max.min(130)
    } else if save == 149 {
        // The production save path pairs save149 with journal131; later
        // save formats (save150+) pair with newer journals.
        journal_max.min(131)
    } else if save == 150 {
        journal_max.min(132)
    } else if save == 151 {
        journal_max.min(133)
    } else if save == 152 {
        journal_max.min(134)
    } else if save == 153 {
        journal_max.min(135)
    } else if save == 154 {
        // re772: save155 (AXT1) pairs with journal137.
        journal_max.min(136)
    } else if save == 155 {
        // re775: save156 (MOG1) pairs with journal138.
        journal_max.min(137)
    } else if save == 156 {
        // re794: save157 (RMT1) pairs with journal139.
        journal_max.min(138)
    } else if save == 157 {
        // re795: save158 (XJ2) pairs with journal140.
        journal_max.min(139)
    } else if save == 158 {
        // re797: save159 (WTG1) pairs with journal141.
        journal_max.min(140)
    } else if save == 159 {
        // re799: save160 (JPT1) pairs with journal142.
        journal_max.min(141)
    } else if save == 160 {
        // re801: save162 (XSP1 + XGS1) pairs with journal144.
        journal_max.min(142)
    } else if save == 161 {
        // re802: save161 (CWQ1, the Crystal War quest log) pairs with
        // journal143 (re806 extended CWQ1 in place).
        journal_max.min(143)
    } else if save == 162 {
        // re803: save163 (AYS1) pairs with journal145.
        journal_max.min(144)
    } else if save == 163 {
        // re810: save164 (AYS1 + AYA1) pairs with journal146.
        journal_max.min(145)
    } else if save == 164 {
        // re816: save165 (SOA1) pairs with journal147.
        journal_max.min(146)
    } else if save == 165 {
        // re823: save166 (TRU1) pairs with journal148.
        journal_max.min(147)
    } else if save == 166 {
        // Field spawn revision 28: save167 (AXT2) pairs with journal149.
        journal_max.min(148)
    } else {
        journal_max
    }
}

#[derive(Clone, Copy, Debug)]
enum Tail {
    /// save142: BRD knowledge/runtime/effects records (bard_format).
    Bard,
    /// save143: + Master tempo book (bard_tempo_format).
    BardTempo,
    /// save144: ordinary ambient multi-body history (ambient_format).
    Ambient,
    /// save145: used mixed-native history envelope (native TP book).
    Mixed,
    /// save146: earned Bard artifact claim (BRW1).
    BardRewards,
    /// save147: the ninja-era tail (here: a held key item, KEY1).
    KeyItems,
    /// save148: Chains of Promathia progress (COP1, with BCF2), here 1-1
    /// completed with its Mysterious Amulet.
    Promathia,
    /// save149: Treasures of Aht Urhgan progress (AHT1, with BCF4), here
    /// mission 1 completed with its Supplies package (28B).
    AhtUrhgan,
    /// save150: the presentation envelope (presentation.rs: an outer FFXISAVE
    /// v150 around the natural save153 FireWitness save plus an opaque
    /// presentation capsule, with the journal132 envelope around journal135).
    /// Packaged play never writes it (no owned action effects/weather), but a
    /// development profile may carry one into the package.
    Presentation,
    /// save151: Windurst 1-1 Horutoto experiment history (WHE1), seeded
    /// through the production state machines to its Reported phase.
    Horutoto,
    /// save152: + Windurst orb history (the charge record awaiting its
    /// briefing at 1-1 stage 4), which needs the orb capability.
    WindurstOrbs,
    /// save153: a begun Fire witness lineage (an ordinary paid Fire's area
    /// population), with the experiment and charge records unused.
    FireWitness,
    /// save154 (re751): a registered Home Point set as the home point (TEL1),
    /// with the Fire witness record unused.
    WarpNetwork,
    /// save155 (re772): a character in a field area whose population is
    /// above the inline 128 rows (the actor extension record, AXT1), in the
    /// candidate's field catalog (re778: `world-field6.areas`, else
    /// `world-field5.areas`, else the active one).
    ActorExtension,
    /// save156 (re775): a used Mog Safe (MOG1: one bag stack moved into it,
    /// as the room moogle's Mog Safe does), the AXT1 slot zero.
    MogHouse,
    /// save157 (re794): used retail merits (RMT1: merit and limit points),
    /// the AXT1 and MOG1 slots canonical.
    RetailMerits,
    /// save158 (re795): an unlocked Geomancer (XJ2), the RMT1 slot zero.
    ExpansionJobs,
    /// save159 (re797): WotG mission 1 done (the Pure White Feather) and the
    /// Batallia Downs maw pair registered (WTG1), the XJ2 slot zero.
    Wings,
    /// save160 (re799): Warrior job points (capacity points, a raised
    /// Mighty Strikes Effect) and the Job Breaker (JPT1), the WTG1 slot zero.
    JobPoints,
    /// save161 (re802): the Windurst Crystal War chain under way (the Green
    /// Recommendation Letter, Snake on the Plains accepted) in CWQ1 with the
    /// Pure White Feather: re802's bytes (CWQ1 bytes 44-47 zero).
    CrystalWar,
    /// save161 (re806): the San d'Oria and Bastok chains (The Fighting
    /// Fourth under way, the Red Recommendation Letter) in the same CWQ1,
    /// using bytes 44-47 and the key byte's high bits, which builds before
    /// re806 refuse ("Invalid Crystal War record").
    CrystalWarNations,
    /// save162 (re801): a Matre Bell in the bag and trained Geomancy and
    /// Handbell skills (XGS1), the XSP1 and JPT1 slots zero.
    ExpansionSpells,
    /// save163 (re803): "A Journey Begins" done (a Traverser Stone), cruor,
    /// stored visitant time and Abyssea - La Theine's first conflux (AYS1),
    /// the XSP1 and XGS1 slots zero.
    Abyssea,
    /// save164 (re810): the save163 fixture's Abyssea progress plus a held
    /// atma (Atma of the Lion) and the first Lunar Abyssite (AYA1).
    Atma,
    /// save165 (re816): Seekers of Adoulin at mission 1-6 (Life on the
    /// Frontier) with its key items, a Waypoint attuned (SOA1); the AYS1
    /// and AYA1 slots zero.
    Adoulin,
    /// save166 (re823): "Trust: San d'Oria" completed (the permit) with
    /// Trust: Excenmille and Trust: Curilla learned (TRU1); the AYS1, AYA1
    /// and SOA1 slots zero.
    Trust,
    /// save167 (field spawn revision 28): a character in an area whose
    /// population is above AXT1's 384 rows (the second actor extension
    /// record, AXT2), in the candidate's active catalog (Al'Taieu or The
    /// Garden of Ru'Hmet); the TRU1 slot zero.
    WideArea,
}
// Every compiled save format after 141 has one fixture. save150 cannot be
// WRITTEN by packaged play (the launcher does not set FFXI_ACTION_EFFECTS), so
// its fixture stands for a development-build profile carried into the
// package: it Continues (the host restores the opaque capsule beside the
// unchanged inner gameplay; the packaged presenter ignores it and the next
// packaged save drops it). save151 Continues only when the candidate's
// connections carry the complete Horutoto capability, otherwise it is refused
// unchanged; save152 likewise needs the orb capability, which packaged play
// selects when its catalog can carry it.
// save161 has two fixtures (re808): re802's Windurst-only bytes and re806's
// San d'Oria/Bastok bytes in the same record.
const FORMAT_FIXTURES: [(u32, Tail); 27] = [
    (142, Tail::Bard),
    (143, Tail::BardTempo),
    (144, Tail::Ambient),
    (145, Tail::Mixed),
    (146, Tail::BardRewards),
    (147, Tail::KeyItems),
    (148, Tail::Promathia),
    (149, Tail::AhtUrhgan),
    (150, Tail::Presentation),
    (151, Tail::Horutoto),
    (152, Tail::WindurstOrbs),
    (153, Tail::FireWitness),
    (154, Tail::WarpNetwork),
    (155, Tail::ActorExtension),
    (156, Tail::MogHouse),
    (157, Tail::RetailMerits),
    (158, Tail::ExpansionJobs),
    (159, Tail::Wings),
    (160, Tail::JobPoints),
    (161, Tail::CrystalWar),
    (161, Tail::CrystalWarNations),
    (162, Tail::ExpansionSpells),
    (163, Tail::Abyssea),
    (164, Tail::Atma),
    (165, Tail::Adoulin),
    (166, Tail::Trust),
    (167, Tail::WideArea),
];

/// Seeded prior Windurst history through the production state machines only:
/// the other-nations pack serves Windurst, 1-1 is accepted, the Horutoto
/// experiment is adopted at stage 0, searched at stage 1, its selected orb
/// examined (stage 2) and reported (stage 3). With `charge`, one more 1-1 step
/// reaches stage 4 and the orb record is adopted, awaiting its briefing.
fn seed_windurst(
    nations: &mut world_core::other_nations::State,
    keys: &mut world_core::key_items::KeyItems,
    experiment: &mut world_core::windurst_experiment::State,
    charge: Option<&mut world_core::windurst_charge::State>,
) -> Result<(), String> {
    use world_core::other_nations::{Nation, Performed};
    use world_core::windurst_experiment::Examination;
    require(
        nations.adopt(Nation::Windurst)?,
        "Seeded prior Windurst service",
    )?;
    require(
        nations.perform_step(Nation::Windurst) == Some(Performed::Accepted),
        "Seeded prior Windurst 1-1 acceptance",
    )?;
    require(experiment.adopt(*nations), "Seeded prior Horutoto adoption")?;
    require(
        nations.perform_step(Nation::Windurst) == Some(Performed::Advanced),
        "Seeded prior Windurst 1-1 stage 1",
    )?;
    require(
        experiment.begin_search(*nations, 0),
        "Seeded prior Horutoto search",
    )?;
    require(
        experiment.examine(nations, keys, 0)? == Examination::Obtained,
        "Seeded prior Horutoto orb",
    )?;
    require(
        experiment.report(nations, keys)?,
        "Seeded prior Horutoto report",
    )?;
    experiment.validate(*nations, keys)?;
    if let Some(charge) = charge {
        require(
            nations.perform_step(Nation::Windurst) == Some(Performed::Advanced),
            "Seeded prior Windurst 1-1 stage 4",
        )?;
        require(
            charge.adopt(*nations, true, keys),
            "Seeded prior Windurst orb adoption",
        )?;
        charge.validate_records(*nations, keys)?;
    }
    Ok(())
}

fn catalog_areas(catalog: &Path) -> Result<Vec<world_core::area::Definition>, String> {
    let mut areas = Vec::new();
    for c in area_catalog::read(catalog)? {
        if let Some(p) = c.area_paths() {
            areas.push(asset_cache::area::read(Path::new(&p.population))?);
        }
    }
    Ok(areas)
}

/// Writer-only policy, labelled: the experiment (and for the orbs, the charge)
/// capability a development build with the explicit Windurst catalog would
/// configure. It is joined from the candidate's own populations when they can
/// carry it; otherwise from actor-free placeholders bound to the exact
/// scene/ordinal identities (a save records only the policy, never these
/// identities). The candidate's Continue below never uses this capability.
fn windurst_writer(catalog: &Path, a: &mut Authority, orbs: bool) -> Result<String, String> {
    use world_core::{windurst_charge as orb, windurst_experiment as horutoto};
    let areas = catalog_areas(catalog)?;
    let placeholder = |scene, area_ordinal| {
        world_core::area::Definition::new_with_spawn(
            world_core::area::Binding {
                scene,
                area_ordinal,
                entity_slot: 1,
                entity_source: 2,
                area_source: 3,
            },
            vec![],
            glam::Vec3::ZERO,
        )
    };
    let mut notes = Vec::new();
    let experiment = match horutoto::Capability::from_populations(&areas) {
        Ok(c) => {
            notes.push("Horutoto from candidate populations".to_owned());
            c
        }
        Err(e) => {
            notes.push(format!("Horutoto from placeholders ({e})"));
            horutoto::Capability::from_populations(&[
                placeholder(horutoto::EAST_SCENE, 116)?,
                placeholder(horutoto::INNER_SCENE, 192)?,
            ])?
        }
    };
    a.configure_windurst_experiment(Some(experiment))?;
    if orbs {
        let charge = match orb::Capability::from_populations(&areas) {
            Ok(c) => {
                notes.push("orbs from candidate populations".to_owned());
                c
            }
            Err(e) => {
                notes.push(format!("orbs from placeholders ({e})"));
                orb::Capability::from_populations(&[
                    placeholder(orb::EAST_SCENE, 116)?,
                    placeholder(orb::OUTER_SCENE, 194)?,
                    placeholder(orb::WOODS_SCENE, 241)?,
                ])?
            }
        };
        a.configure_windurst_charge(Some(charge))?;
    }
    Ok(notes.join(", "))
}

fn seed_tail(cp: &mut Checkpoint, tail: Tail, scene: u64) -> Result<(), String> {
    match tail {
        Tail::Bard | Tail::BardTempo => {
            require(
                cp.bard_knowledge.adopt() && cp.bard_runtime.adopt() && cp.bard_effects.adopt(),
                "Seeded prior Bard records",
            )?;
            if matches!(tail, Tail::BardTempo) {
                require(cp.bard_tempo.adopt(), "Seeded prior Master tempo")?;
            }
        }
        Tail::Ambient => {
            // Canonical used-but-empty ambient history bound to this actual
            // world (no parked bodies); decoded, never hand-assembled state.
            let mut bytes = [0u8; world_core::ambient_combat::RECORD_SIZE];
            bytes[..8].copy_from_slice(b"FFXIAMBT");
            bytes[8..12].copy_from_slice(&1u32.to_le_bytes());
            bytes[14..16].copy_from_slice(&1u16.to_le_bytes());
            bytes[16..24].copy_from_slice(&world_core::ambient_combat::identity().to_le_bytes());
            bytes[24..32].copy_from_slice(&scene.to_le_bytes());
            bytes[32..40].copy_from_slice(&cp.area_identity.to_le_bytes());
            cp.ambient = world_core::ambient_combat::Roster::decode(&bytes, cp.career)?;
            require(cp.ambient.used(), "Seeded ambient history unused")?;
        }
        Tail::Mixed => {
            use world_core::native_tp::{Context, Legacy};
            let mut mixed = world_core::mixed_native::Extensions::default();
            require(
                mixed.tp.adopt_checked(
                    Context {
                        world: (scene, cp.area_identity),
                        owners: &[],
                    },
                    Legacy {
                        career: cp.career,
                        samurai: &cp.samurai,
                        dark_magic: &cp.dark_magic,
                    },
                )?,
                "Seeded mixed native TP history",
            )?;
            cp.mixed = mixed;
        }
        Tail::BardRewards => {
            require(
                cp.bard_rewards
                    .claim(world_core::artifact_chains::Piece::Head),
                "Seeded prior Bard artifact claim",
            )?;
        }
        Tail::KeyItems => {
            require(
                cp.key_items
                    .grant(world_core::key_items::KeyItem::MapOfNorg),
                "Seeded prior key item",
            )?;
        }
        Tail::Promathia => {
            // Seeded prior history through the line's own completion: 1-1
            // The Rites of Life, granting the Mysterious Amulet.
            let (mut progress, mut keys) = (cp.cop, cp.key_items);
            require(
                progress.complete(&mut keys, &cp.cop_battlefields)?,
                "Seeded prior Promathia step",
            )?;
            cp.cop = progress;
            cp.key_items = keys;
        }
        Tail::FireWitness => {
            // The natural begin of an ordinary Fire lineage over the
            // checkpoint's own area population (as the production cast does).
            let ids: Vec<_> = cp.area_combat.ids().collect();
            let area = cp.area_identity;
            cp.fire_witness
                .begin_area(area, &ids)
                .map_err(|e| format!("Seeded Fire witness lineage: {e}"))?;
            let _ = scene;
        }
        Tail::WarpNetwork => {
            // Southern San d'Oria's Home Point #1, registered and set, as
            // touching it and choosing "Set this as your home point." does.
            let key = world_core::warp_network::Key {
                network: world_core::warp_network::Network::HomePoint,
                index: 0,
            };
            require(cp.warp_book.register(key), "Seeded Home Point registration")?;
            require(cp.warp_book.set_home(0), "Seeded set home point")?;
        }
        // The area's own population selects save155; nothing is seeded.
        Tail::ActorExtension | Tail::WideArea => {}
        Tail::ExpansionJobs => {
            if !cp
                .career
                .unlock_expansion_job(world_core::jobs::Job::Geomancer)
            {
                return Err("The fixture career cannot unlock Geomancer".into());
            }
        }
        Tail::Wings => {
            cp.key_items
                .grant(world_core::key_items::KeyItem::PureWhiteFeather);
            cp.wotg.complete_mission_one();
            if !cp.wotg.register(0) {
                return Err("The fixture cannot register the Batallia maw".into());
            }
        }
        Tail::JobPoints => {
            use world_core::jobs::Job;
            cp.key_items
                .grant(world_core::key_items::KeyItem::JobBreaker);
            let mut ledger = world_core::job_points::Ledger::default();
            ledger.add_capacity(Job::Warrior, 30_000 * 2 + 500);
            ledger.raise(Job::Warrior, 0)?;
            cp.merits.job_points = ledger;
        }
        Tail::CrystalWar | Tail::CrystalWarNations => {
            cp.key_items
                .grant(world_core::key_items::KeyItem::PureWhiteFeather);
            *cp.wotg.quests_mut() = crystal_war_log(matches!(tail, Tail::CrystalWarNations))?;
        }
        Tail::Trust => {
            cp.trust = world_core::trust::Record::verification_seed()?;
        }
        Tail::Adoulin => {
            let mut r =
                world_core::soa::Record::verification_seed(world_core::soa::LIFE_ON_THE_FRONTIER)?;
            if !r.attune(0, &mut Vec::new()) {
                return Err("The fixture cannot attune a Waypoint".into());
            }
            cp.soa = r;
        }
        Tail::Abyssea | Tail::Atma => {
            let mut r = world_core::abyssea::Record::default();
            if !(r.journey_arrived() && r.journey_done() && r.truth_entered()) {
                return Err("The fixture cannot begin the Abyssea quests".into());
            }
            r.add_cruor(1_000);
            r.store(900);
            if !r.activate(world_core::landscapes::ABYSSEA_LA_THEINE, 1) {
                return Err("The fixture cannot activate a conflux".into());
            }
            if matches!(tail, Tail::Atma) && !(r.gain_atma(1) && r.gain_lunar()) {
                return Err("The fixture cannot hold an atma".into());
            }
            cp.abyssea = r;
        }
        Tail::ExpansionSpells => {
            if !cp.inventory.add(world_core::inventory::Item::MatreBell, 1) {
                return Err("The fixture cannot hold a Matre Bell".into());
            }
            let mut skills = world_core::expansion_gear::Skills::default();
            skills.train(60, true, 1);
            cp.real_magic.geomancy_skills = skills;
        }
        Tail::RetailMerits => {
            let mut ledger = world_core::retail_merits::Ledger::default();
            ledger.activate();
            ledger.grant_points(3);
            ledger.add_limit(1_234);
            cp.merits.retail = ledger;
        }
        Tail::MogHouse => {
            let item = cp
                .inventory
                .stacks
                .iter()
                .filter_map(|st| st.item)
                .find(|i| {
                    cp.inventory.equipped_count(*i) == 0 && !world_core::mog_house::safe_refuses(*i)
                })
                .ok_or("Seeded Mog Safe: no unequipped bag stack")?;
            let n = cp.inventory.count(item);
            let mut bag = cp.inventory;
            require(
                cp.mog_house.safe.transfer(&mut bag, item, n, n, true),
                "Seeded Mog Safe deposit",
            )?;
            cp.inventory = bag;
        }
        // The envelope's inner gameplay is the natural save153 FireWitness.
        Tail::Presentation => seed_tail(cp, Tail::FireWitness, scene)?,
        Tail::Horutoto | Tail::WindurstOrbs => {
            let (mut nations, mut keys) = (cp.other_nations, cp.key_items);
            let (mut experiment, mut charge) = (cp.windurst_experiment, cp.windurst_charge);
            seed_windurst(
                &mut nations,
                &mut keys,
                &mut experiment,
                matches!(tail, Tail::WindurstOrbs).then_some(&mut charge),
            )?;
            cp.other_nations = nations;
            cp.key_items = keys;
            cp.windurst_experiment = experiment;
            cp.windurst_charge = charge;
        }
        Tail::AhtUrhgan => {
            // Seeded prior history through the line's own completion: mission
            // 1 Land of Sacred Serpents, granting the Supplies package.
            let (mut progress, mut keys) = (cp.aht, cp.key_items);
            require(
                progress.complete(&mut keys, &cp.aht_battlefields)?,
                "Seeded prior Aht Urhgan step",
            )?;
            cp.aht = progress;
            cp.key_items = keys;
        }
    }
    Ok(())
}

/// The save161 fixtures' Crystal War quest log, through the production quest
/// logic (`crystal_war::talk`): re802's Windurst chain (the Green
/// Recommendation Letter, Snake on the Plains accepted at Miah Riyuh), or
/// with `nations` re806's San d'Oria and Bastok chains (Turbulent Storm's
/// Blue Recommendation Letter, The Fighting Fourth at Adelbrecht and
/// Gebhardt, Randecque's Red Recommendation Letter), whose record uses CWQ1
/// bytes 44-47 and the key byte's high bits.
fn crystal_war_log(nations: bool) -> Result<world_core::crystal_war::Log, String> {
    use world_core::crystal_war::{self as cw, Actor, Key, Log};
    let mut log = Log::default();
    if nations {
        for actor in [
            Actor::TurbulentStorm,
            Actor::Adelbrecht,
            Actor::Gebhardt,
            Actor::Randecque,
        ] {
            cw::talk(actor, &mut log)
                .ok_or_else(|| format!("The fixture's {actor:?} did not answer"))?;
        }
        require(
            log.accepted(cw::THE_FIGHTING_FOURTH) && log.has(Key::RedRecommendationLetter),
            "The fixture did not begin The Fighting Fourth",
        )?;
        require(
            log.encode()[44..].iter().any(|b| *b != 0),
            "The San d'Oria/Bastok fixture leaves CWQ1's re806 bytes unused",
        )?;
    } else {
        log.grant(Key::GreenRecommendationLetter);
        cw::talk(Actor::MiahRiyuh, &mut log).ok_or("The fixture's Miah Riyuh did not answer")?;
        require(
            log.accepted(cw::SNAKE_ON_THE_PLAINS),
            "The fixture did not accept Snake on the Plains",
        )?;
        require(
            log.encode()[44..].iter().all(|b| *b == 0),
            "The Windurst fixture is not re802's bytes",
        )?;
    }
    Ok(log)
}

/// The re806 decoder's own refusal; a predecessor binary without it predates
/// re806's CWQ1 bytes.
const RE806_CWQ1_MARKER: &[u8] = b"Invalid Bastok Crystal War quest state";
/// What a build with re802's decoder but not re806's says of those bytes.
const PRE_RE806_CWQ1_REFUSAL: &str = "Invalid Crystal War record";

/// re808: an older build's refusal of a save161 fixture, as the Promathia and
/// Aht Urhgan scenarios check theirs: the predecessor's own packaged Wave C
/// upgrade (a real older build) is run on the fixture and must leave every
/// byte unchanged. A predecessor without save161 (manifest save_max below
/// 161) refuses both fixtures; one with re802's save161 keeps the Windurst
/// fixture ("already current") and refuses the San d'Oria/Bastok one with
/// "Invalid Crystal War record" unless its binary carries re806's decoder.
fn predecessor_crystal_war_case(
    base: &Path,
    base_save_max: Option<u32>,
    root: &Path,
    name: &str,
    proof: &Path,
    tail: Tail,
) -> Result<String, String> {
    let tool = base.join("ffxi-upgrade-wave-c");
    if !tool.is_file() {
        return Ok("predecessor-tool-absent".into());
    }
    let knows_save161 = base_save_max.is_some_and(|v| v >= 161);
    let knows_re806 = knows_save161
        && io(fs::read(&tool))?
            .windows(RE806_CWQ1_MARKER.len())
            .any(|w| w == RE806_CWQ1_MARKER);
    let nations = matches!(tail, Tail::CrystalWarNations);
    let expect_ok = knows_save161 && (!nations || knows_re806);
    let label = format!("save161-{tail:?}-predecessor-wave-c");
    let bytes = tree(root)?;
    let (b, e) = (
        base.join("world-wave-b.areas"),
        base.join("world-wave-e.areas"),
    );
    let ok = run_tool(
        base,
        "ffxi-upgrade-wave-c",
        root,
        name,
        (&b, &e),
        proof,
        &label,
    )?;
    require(
        tree(root)? == bytes,
        &format!("Predecessor Wave C upgrade changed a save161 {tail:?} profile"),
    )?;
    let stderr = io(fs::read_to_string(proof.join(format!("{label}.stderr"))))?;
    let why = |what: &str| {
        format!(
            "Predecessor Wave C (save_max {base_save_max:?}, re806 decoder {knows_re806}) {what} a save161 {tail:?} profile: {stderr}"
        )
    };
    if !expect_ok {
        require(!ok, &why("accepted"))?;
        if knows_save161 {
            require(
                stderr.contains(PRE_RE806_CWQ1_REFUSAL),
                &why("refused for another reason"),
            )?;
            return Ok(format!(
                "predecessor-wave-c-refused-unchanged(\"{PRE_RE806_CWQ1_REFUSAL}\")"
            ));
        }
        return Ok("predecessor-wave-c-refused-unchanged(no save161)".into());
    }
    if ok {
        return Ok("predecessor-wave-c-left-bytes-unchanged".into());
    }
    // A reader of the record may still refuse the profile's area as outside
    // its own predecessor populations (as the candidate's tools may for a
    // field area), never the record itself.
    require(
        !stderr.contains("Crystal War")
            && (stderr.contains("Unknown predecessor population")
                || stderr.contains("scene outside the supplied catalogs")),
        &why("refused"),
    )?;
    Ok("predecessor-wave-c-refused-unchanged(area outside its populations)".into())
}

/// re772: the save155 fixture's catalog (the candidate's `world-field5.areas`
/// when it has one, else the active catalog) and the first area ordinal of
/// it whose population holds more hostiles than the inline 128 rows.
/// re778: the candidate's `world-field6.areas` first.
fn dense_area(candidate: &Path) -> Result<(PathBuf, u16), String> {
    let catalog = ["world-field6.areas", "world-field5.areas"]
        .iter()
        .map(|f| candidate.join(f))
        .find(|p| p.is_file())
        .unwrap_or_else(|| active(candidate));
    for choice in area_catalog::read(&catalog)? {
        let Some(paths) = choice.area_paths() else {
            continue;
        };
        let area = asset_cache::area::read(Path::new(&paths.population))?;
        let hostiles = area
            .actors()
            .iter()
            .filter(|a| a.role == world_core::area::Role::Hostile)
            .count();
        if hostiles > world_core::area::LEGACY_ACTORS {
            return Ok((catalog, area.binding().area_ordinal));
        }
    }
    Err(format!(
        "No area of {} holds more than {} hostiles for the save155 fixture",
        catalog.display(),
        world_core::area::LEGACY_ACTORS
    ))
}

/// Field spawn revision 28: an area of the candidate's active catalog whose
/// population is above AXT1's 384 rows (for the save167 fixture).
fn wide_area(candidate: &Path) -> Result<(PathBuf, u16), String> {
    let catalog = active(candidate);
    for choice in area_catalog::read(&catalog)? {
        let Some(paths) = choice.area_paths() else {
            continue;
        };
        let area = asset_cache::area::read(Path::new(&paths.population))?;
        if area.actors().len() > world_core::area::EXTENSION_ACTORS {
            return Ok((catalog, area.binding().area_ordinal));
        }
    }
    Err(format!(
        "No area of {} holds more than {} actors for the save167 fixture",
        catalog.display(),
        world_core::area::EXTENSION_ACTORS
    ))
}

/// One natural save`target` / journal fixture: written by the production save
/// path, replayed through the PACKAGED upgrade binaries (which must leave it
/// byte-exact) and cold-Continued twice in the candidate's own Content, or —
/// when the candidate catalog lacks the record's policy — refused unchanged.
/// re808: the save161 fixtures are also run through the predecessor's own
/// packaged Wave C upgrade (`predecessor_crystal_war_case`).
#[allow(clippy::too_many_arguments)]
fn format_case(
    base: &Path,
    candidate: &Path,
    root: &Path,
    proof: &Path,
    target: u32,
    tail: Tail,
    journal_max: u32,
    base_save_max: Option<u32>,
) -> Result<String, String> {
    let (catalog, ordinal) = if matches!(tail, Tail::ActorExtension) {
        dense_area(candidate)?
    } else if matches!(tail, Tail::WideArea) {
        wide_area(candidate)?
    } else {
        (active(candidate), 230)
    };
    // A name is at most 24 letters ("PackageSaveActorExtension" has 25);
    // every shorter fixture keeps its name.
    let name: String = format!("PackageSave{tail:?}").chars().take(24).collect();
    let profile = create_profile(root, &name)?;
    let mut a = load(&catalog, ordinal, None)?;
    // Exactly what Host::with_connections configures for the packaged launch
    // (lib.rs): the experiment capability of the launcher's own connections,
    // and the orb capability when that catalog can carry it (FFXI_WINDURST_ORBS
    // unset; viewer main.rs, Graph::with_windurst_charge_if_available).
    let roads = graph(&catalog)?;
    let horutoto_ready = roads.windurst_experiment_capability()?.is_some();
    let orbs_ready = roads.selected_windurst_charge_capability()?.is_some();
    const HORUTOTO_REFUSAL: &str =
        "Saved Horutoto experiment requires its complete capability; preserve save";
    const ORB_REFUSAL: &str =
        "Saved Windurst orb progress requires its complete capability; preserve save";
    let s = a.state();
    let (supported, policy) = match tail {
        Tail::Bard => (s.bard_available, "Bard"),
        Tail::BardTempo => (s.bard_tempo_available, "Bard tempo"),
        // Used-but-empty ambient history is inert: Authority::restore demands
        // the ambient policy only for parked peers, so any candidate continues it.
        Tail::Ambient => (true, "ambient combat"),
        Tail::BardRewards => (s.bard_available, "Bard"),
        Tail::KeyItems => (s.zilart_available, "Zilart"),
        Tail::Promathia => (s.cop_available, "Chains of Promathia"),
        Tail::AhtUrhgan => (s.toau_missions, "Treasures of Aht Urhgan"),
        Tail::Horutoto => (horutoto_ready, "complete Horutoto experiment"),
        Tail::WindurstOrbs => (horutoto_ready && orbs_ready, "selected Windurst orb"),
        _ => (true, "-"),
    };
    // The production refusal (windurst_experiment::prepare_character checks
    // the experiment before Authority::restore checks the orbs).
    let refusal = match tail {
        Tail::Horutoto => Some(HORUTOTO_REFUSAL),
        Tail::WindurstOrbs if horutoto_ready => Some(ORB_REFUSAL),
        Tail::WindurstOrbs => Some(HORUTOTO_REFUSAL),
        _ => None,
    };
    // Writer-only policy, labelled: the fixture represents a profile saved by a
    // catalog that HAD the policy. The candidate's own Content is used below.
    if matches!(tail, Tail::Bard | Tail::BardTempo | Tail::BardRewards) && !a.state().bard_available
    {
        a = a.with_bard_content(true)?;
    }
    if matches!(tail, Tail::BardTempo) && !a.state().bard_tempo_available {
        a = a.with_bard_tempo_content(true)?;
    }
    if matches!(tail, Tail::Ambient) && !a.state().ambient_available {
        a = a.with_ambient_content(true)?;
    }
    if matches!(tail, Tail::KeyItems | Tail::Promathia) && !a.state().zilart_available {
        a = a.with_zilart_content(true)?;
    }
    if matches!(tail, Tail::Promathia) && !a.state().cop_available {
        a = a.with_cop_content(true)?;
    }
    if matches!(tail, Tail::AhtUrhgan) && !a.state().toau_available {
        a = a.with_toau_content(true)?;
    }
    if matches!(tail, Tail::AhtUrhgan) && !a.state().toau_missions {
        a = a.with_toau_missions(true)?;
    }
    let writer = if matches!(tail, Tail::Horutoto | Tail::WindurstOrbs) {
        Some(windurst_writer(
            &catalog,
            &mut a,
            matches!(tail, Tail::WindurstOrbs),
        )?)
    } else {
        None
    };
    let scene = a
        .state()
        .area
        .as_ref()
        .ok_or("Fixture area")?
        .binding()
        .scene;
    let mut cp = rebind(old_history(base)?, &a);
    seed_tail(&mut cp, tail, scene)?;
    a.restore(cp)
        .map_err(|e| format!("save{target} fixture restore: {e}"))?;
    let store = SaveStore::new(root, scene);
    let mut h = Host::diagnostic(a);
    h.save(&store, camera())?;
    let expected = Box::new(h.checkpoint());
    drop(h);
    let saved = store.read()?;
    require(
        disk_version(root, scene)? == target,
        &format!(
            "Fixture did not naturally select save{target} (got {})",
            disk_version(root, scene)?
        ),
    )?;
    seed_journal(root, &profile, std::slice::from_ref(&saved))?;
    let journal = Store::new(root, &profile)?;
    let jv = expected_journal(target, journal_max);
    require(
        journal_version(journal.path())? == jv,
        &format!(
            "save{target} journal is not journal{jv} (got {})",
            journal_version(journal.path())?
        ),
    )?;
    let field_area = matches!(tail, Tail::ActorExtension | Tail::WideArea);
    current_upgrades_unchanged(
        candidate,
        root,
        &profile.name,
        proof,
        &fixture_dir(target, tail),
        jv,
        field_area,
    )?;
    // re808: an older build's refusal of the save161 fixtures.
    let older = if matches!(tail, Tail::CrystalWar | Tail::CrystalWarNations) {
        format!(
            ", {}",
            predecessor_crystal_war_case(base, base_save_max, root, &profile.name, proof, tail)?
        )
    } else {
        String::new()
    };
    let selection = WorldSelection::ordinary(scene);
    if !supported {
        let bytes = tree(root)?;
        match cold(root, &catalog, 230, selection) {
            Ok(_) => {
                return Err(format!(
                    "Candidate without the {policy} policy continued a save{target}"
                ))
            }
            Err(error) => {
                if let Some(reason) = refusal {
                    require(
                        error.contains(reason),
                        &format!("save{target} Continue refused for another reason: {error}"),
                    )?;
                }
            }
        }
        require(
            tree(root)? == bytes,
            "Refused unsupported Continue changed bytes",
        )?;
        if let (Some(reason), Some(writer)) = (refusal, &writer) {
            return Ok(format!(
                "save{target}/journal{jv}: natural (seeded prior Windurst 1-1 history; writer-only capability: {writer}), packaged-upgrades-unchanged, cold-Continue refused-unchanged (\"{reason}\"; the packaged launch lacks the {policy} capability)"
            ));
        }
        return Ok(format!(
            "save{target}/journal{jv}: natural, packaged-upgrades-unchanged, cold-Continue refused-unchanged (candidate catalog lacks the {policy} policy)"
        ));
    }
    let mut first = cold(root, &catalog, ordinal, selection)?;
    require(
        first.checkpoint() == *expected,
        &format!("save{target} first cold Continue differs"),
    )?;
    step(&mut first, 1)?;
    first.save(&store, camera())?;
    require(
        disk_version(root, scene)? == target && journal_version(journal.path())? == jv,
        &format!("save{target} Continue changed its format"),
    )?;
    let expected = Box::new(first.checkpoint());
    drop(first);
    let second = cold(root, &catalog, ordinal, selection)?;
    require(
        second.checkpoint() == *expected,
        &format!("save{target} second cold Continue differs"),
    )?;
    if let Some(writer) = &writer {
        return Ok(format!(
            "save{target}/journal{jv}: natural (seeded prior Windurst 1-1 history; writer-only capability: {writer}), packaged-upgrades-unchanged, two cold Continues identical (the packaged connections carry the {policy} capability)"
        ));
    }
    Ok(format!(
        "save{target}/journal{jv}: natural{}, packaged-upgrades-unchanged{older}, two cold Continues identical",
        fixture_note(tail)
    ))
}

/// The fixture's own label where one save format has two fixtures.
fn fixture_note(tail: Tail) -> &'static str {
    match tail {
        Tail::CrystalWar => " (Windurst chain, re802's CWQ1 bytes)",
        Tail::CrystalWarNations => " (San d'Oria and Bastok chains, re806's CWQ1 bytes)",
        _ => "",
    }
}

/// The fixture's private directory under formats/ (save161 has two).
fn fixture_dir(target: u32, tail: Tail) -> String {
    match tail {
        Tail::CrystalWarNations => format!("save{target}-nations"),
        _ => format!("save{target}"),
    }
}

/// Packaged upgrade binaries on a current-format profile: success with
/// byte-identical bytes/backups ("already current"), never a rewrite.
/// re773: a profile in a field-grown area (`field_area`, the save155
/// fixture) is outside the wave-b/wave-c tools' known predecessor
/// populations; there each tool may instead refuse with "Unknown predecessor
/// population" and "No saves changed", the profile byte-identical.
fn current_upgrades_unchanged(
    candidate: &Path,
    root: &Path,
    name: &str,
    proof: &Path,
    // The fixture's proof-log prefix (its directory name: save161 has two).
    tag: &str,
    jv: u32,
    field_area: bool,
) -> Result<(), String> {
    let v = candidate.join("world-v63.areas");
    let b = candidate.join("world-wave-b.areas");
    let e = candidate.join("world-wave-e.areas");
    for (role, catalogs, label) in [
        ("ffxi-upgrade-wave-b", (&v, &b), "wave-b"),
        ("ffxi-upgrade-wave-c", (&b, &e), "wave-c"),
    ] {
        let bytes = tree(root)?;
        let ok = run_tool(
            candidate,
            role,
            root,
            name,
            (catalogs.0, catalogs.1),
            proof,
            &format!("{tag}-{label}"),
        )?;
        let refused_unchanged = || -> Result<bool, String> {
            let err = io(fs::read_to_string(
                proof.join(format!("{tag}-{label}.stderr")),
            ))?;
            Ok(err.contains("Unknown predecessor population") && err.contains("No saves changed"))
        };
        require(
            ok || (field_area && refused_unchanged()?),
            &format!("Packaged {role} failed on a journal{jv} profile ({tag})"),
        )?;
        require(
            tree(root)? == bytes,
            &format!("Packaged {role} changed a current journal{jv} profile"),
        )?;
    }
    Ok(())
}

/// Opaque to the host (presentation.rs). Without the presentation magic the
/// packaged presenter reads it as legacy raw weather, and with no owned
/// weather cache (the launcher sets no FFXI_WEATHER) it ignores it
/// (presentation_runtime.rs).
const PRESENTATION_PAYLOAD: &[u8] = b"successor-verifier opaque presentation payload";

/// save150: the presentation envelope a development build writes around a
/// natural save (the standalone SaveStore::write_bundle commit and the
/// journal132 Journal::with_presentation commit of the shared character).
/// The packaged candidate Continues it with gameplay identical to the inner
/// save and the opaque capsule restored; the packaged save (no presentation
/// writer) keeps gameplay and drops the optional capsule.
fn presentation_case(
    base: &Path,
    candidate: &Path,
    root: &Path,
    proof: &Path,
    journal_max: u32,
) -> Result<String, String> {
    use world_host::presentation::{Capsule, SavedBundle};
    let target = 150;
    let catalog = active(candidate);
    let profile = create_profile(root, &format!("PackageSave{:?}", Tail::Presentation))?;
    let mut a = load(&catalog, 230, None)?;
    let scene = a
        .state()
        .area
        .as_ref()
        .ok_or("Fixture area")?
        .binding()
        .scene;
    let mut cp = rebind(old_history(base)?, &a);
    seed_tail(&mut cp, Tail::Presentation, scene)?;
    a.restore(cp)
        .map_err(|e| format!("save{target} fixture restore: {e}"))?;
    let store = SaveStore::new(root, scene);
    let mut h = Host::diagnostic(a);
    h.save(&store, camera())?;
    let expected = Box::new(h.checkpoint());
    drop(h);
    let inner = disk_version(root, scene)?;
    require(
        inner == 153,
        &format!("save{target} inner gameplay is not the natural save153 (got {inner})"),
    )?;
    let ij = expected_journal(inner, journal_max);
    let saved = store.read()?;
    let bundle = SavedBundle {
        gameplay: saved.clone(),
        presentation: Some(Capsule::new(&saved, 0, PRESENTATION_PAYLOAD.to_vec())?),
    };
    store.write_bundle(&bundle)?;
    require(
        disk_version(root, scene)? == target,
        &format!(
            "Presentation envelope is not save{target} (got {})",
            disk_version(root, scene)?
        ),
    )?;
    require(
        store.read_bundle()? == bundle && store.read()? == saved,
        "save150 envelope does not decode to its inner save and capsule",
    )?;
    let journal = Store::new(root, &profile)?;
    journal.commit(
        None,
        &Journal::new(&profile, saved.clone())?.with_presentation(PRESENTATION_PAYLOAD.to_vec())?,
    )?;
    let jv = expected_journal(target, journal_max);
    require(
        journal_version(journal.path())? == jv,
        &format!(
            "save{target} journal is not journal{jv} (got {})",
            journal_version(journal.path())?
        ),
    )?;
    let committed = journal.load()?.ok_or("save150 journal missing")?;
    require(
        committed.active() == saved
            && committed.active_presentation().map(Capsule::payload) == Some(PRESENTATION_PAYLOAD),
        "journal132 does not decode to its inner journal and capsule",
    )?;
    current_upgrades_unchanged(
        candidate,
        root,
        &profile.name,
        proof,
        &format!("save{target}"),
        jv,
        false,
    )?;
    let selection = WorldSelection::ordinary(scene);
    // Two cold Continues with no save between them: each admits exactly the
    // inner gameplay and restores the same opaque capsule; Continue itself
    // never rewrites the envelope.
    let envelope = tree(root)?;
    for n in ["first", "second"] {
        let session = cold(root, &catalog, 230, selection)?;
        require(
            session.checkpoint() == *expected,
            &format!("save{target} {n} cold Continue differs from its inner gameplay"),
        )?;
        require(
            session.restored_presentation().map(Capsule::payload) == Some(PRESENTATION_PAYLOAD),
            &format!("save{target} {n} cold Continue did not restore its presentation capsule"),
        )?;
        drop(session);
        require(
            tree(root)? == envelope,
            &format!("save{target} {n} cold Continue changed the profile"),
        )?;
    }
    // The packaged save path writes no presentation: the next save keeps
    // gameplay, commits the inner journal format without the capsule, and
    // leaves the standalone world envelope untouched (the shared character
    // commits only its journal).
    let mut third = cold(root, &catalog, 230, selection)?;
    step(&mut third, 1)?;
    third.save(&store, camera())?;
    require(
        disk_version(root, scene)? == target && journal_version(journal.path())? == ij,
        &format!("save{target} packaged re-save did not commit journal{ij} beside the untouched envelope"),
    )?;
    require(
        journal
            .load()?
            .ok_or("save150 journal missing")?
            .active_presentation()
            .is_none(),
        "save150 packaged re-save kept a presentation capsule",
    )?;
    let expected = Box::new(third.checkpoint());
    drop(third);
    let fourth = cold(root, &catalog, 230, selection)?;
    require(
        fourth.checkpoint() == *expected && fourth.restored_presentation().is_none(),
        &format!("save{target} cold Continue after the packaged re-save differs"),
    )?;
    Ok(format!(
        "save{target}/journal{jv}: natural presentation envelope around save{inner}/journal{ij}, packaged-upgrades-unchanged, two cold Continues identical to the inner gameplay with the opaque capsule restored and the profile unchanged; the packaged re-save keeps gameplay, drops the optional capsule (journal{ij}) and leaves the save{target} world envelope untouched"
    ))
}

// ---------------------------------------------------------------------------
// Chains of Promathia package scenarios (27S). They run only when the
// candidate's active catalog carries the Promathia policy (cop_available);
// otherwise they are reported as skipped. `base_active` is the predecessor's
// own active catalog (its manifest admission.policy_catalog), read in place.
// `tools` is the packaged candidate whose upgrade binaries must leave a
// current profile byte-exact; the stage sample passes None (no binaries).
// ---------------------------------------------------------------------------

const NORG: u16 = 252;

/// The packaged B then C upgrades on a current profile never rewrite it:
/// each either succeeds with byte-identical bytes/backups (as in format_case)
/// or, for a profile whose scene (e.g. Norg) lies outside the explicit
/// pre-expansion upgrade catalogs, refuses with that exact reason, unchanged.
fn packaged_upgrades_unchanged(
    tools: Option<&Path>,
    root: &Path,
    name: &str,
    proof: &Path,
    label: &str,
) -> Result<String, String> {
    let Some(candidate) = tools else {
        return Ok("stage-sample-no-packaged-upgrades".into());
    };
    let v = candidate.join("world-v63.areas");
    let b = candidate.join("world-wave-b.areas");
    let e = candidate.join("world-wave-e.areas");
    let mut outcomes = Vec::new();
    for (role, catalogs, step) in [
        ("ffxi-upgrade-wave-b", (&v, &b), "wave-b"),
        ("ffxi-upgrade-wave-c", (&b, &e), "wave-c"),
    ] {
        let bytes = tree(root)?;
        let log = format!("{label}-{step}");
        let ok = run_tool(
            candidate,
            role,
            root,
            name,
            (catalogs.0, catalogs.1),
            proof,
            &log,
        )?;
        require(
            tree(root)? == bytes,
            &format!("Packaged {role} changed a current {label} profile"),
        )?;
        if ok {
            outcomes.push(format!("{step}-unchanged"));
        } else {
            let stderr = io(fs::read_to_string(proof.join(format!("{log}.stderr"))))?;
            require(
                stderr.contains("scene outside the supplied catalogs; no saves changed"),
                &format!("Packaged {role} failed on a current {label} profile: {stderr}"),
            )?;
            outcomes.push(format!(
                "{step}-refused-unchanged(scene outside upgrade catalogs)"
            ));
        }
    }
    Ok(format!("packaged-upgrades {}", outcomes.join(" ")))
}

/// A predecessor-era Zilart save (written in the predecessor's own active
/// catalog with seeded prior Zilart steps, labelled) Continues in the
/// candidate unchanged: exact checkpoint, and its save/journal format stays
/// the pre-Promathia one across a natural re-save and two cold Continues.
fn cop_zilart_save_case(
    base: &Path,
    base_active: &Path,
    candidate_active: &Path,
    tools: Option<&Path>,
    root: &Path,
    proof: &Path,
) -> Result<String, String> {
    let profile = create_profile(root, "PackageZilartEra")?;
    let a = load(base_active, NORG, None)?;
    require(
        a.state().zilart_available && !a.state().cop_available,
        "Predecessor catalog is not a Zilart-only catalog",
    )?;
    let scene = a
        .state()
        .area
        .as_ref()
        .ok_or("Fixture area")?
        .binding()
        .scene;
    let mut cp = rebind(old_history(base)?, &a);
    // Seeded prior history: the Zilart steps that need no battlefield, through
    // the line's own `complete` (labelled; no Zilart fight is claimed here).
    let (mut zilart, mut keys) = (cp.zilart, cp.key_items);
    while zilart.completed() < 3 && zilart.complete(&mut keys, &cp.battlefields)? {}
    require(zilart.completed() > 0, "Seeded prior Zilart steps")?;
    cp.zilart = zilart;
    cp.key_items = keys;
    let mut a = a;
    a.restore(cp)
        .map_err(|e| format!("Zilart-era fixture restore: {e}"))?;
    let store = SaveStore::new(root, scene);
    let mut h = Host::diagnostic(a);
    h.save(&store, camera())?;
    let expected = Box::new(h.checkpoint());
    drop(h);
    let saved = store.read()?;
    let version = disk_version(root, scene)?;
    require(
        version < 148,
        &format!("Zilart-era fixture selected save{version}, a Promathia format"),
    )?;
    seed_journal(root, &profile, std::slice::from_ref(&saved))?;
    let journal = Store::new(root, &profile)?;
    let jv = journal_version(journal.path())?;
    let upgrades = packaged_upgrades_unchanged(tools, root, &profile.name, proof, "zilart-era")?;
    let selection = WorldSelection::ordinary(scene);
    let mut first = cold(root, candidate_active, NORG, selection)?;
    require(
        first.checkpoint() == *expected,
        "Zilart-era save: first cold Continue in the candidate differs",
    )?;
    require(
        !first.state().cop.used(),
        "Continue granted Promathia progress",
    )?;
    step(&mut first, 1)?;
    first.save(&store, camera())?;
    require(
        disk_version(root, scene)? == version && journal_version(journal.path())? == jv,
        "Zilart-era save: Continue in the candidate changed its format",
    )?;
    let expected = Box::new(first.checkpoint());
    drop(first);
    let second = cold(root, candidate_active, NORG, selection)?;
    require(
        second.checkpoint() == *expected,
        "Zilart-era save: second cold Continue differs",
    )?;
    Ok(format!(
        "zilart-era save{version}/journal{jv} (predecessor catalog, seeded {} Zilart steps): {upgrades}, two cold Continues in the candidate identical, format unchanged",
        expected.zilart.completed()
    ))
}

/// Approach session actor `id` on the real floor: an ordinary grounded walk
/// when the navigator finds a route ("walked"), otherwise (labelled
/// "placed") the first free floor point 1.5 m from it, as the host tests do.
fn approach(h: &mut LiveSession, id: u32) -> Result<&'static str, String> {
    let at = h
        .state()
        .npcs
        .iter()
        .find(|n| n.id == id)
        .ok_or_else(|| format!("Speaker {id:#010x} is not in the candidate's scene"))?
        .position;
    Ok(if walk_to(h, at, 1.8).is_ok() {
        "walked"
    } else {
        // First standable floor point 1.5 m from the speaker (16 bearings).
        let mut placed = Err("No standable floor beside the speaker".to_owned());
        for i in 0..16 {
            let angle = i as f32 * std::f32::consts::TAU / 16.;
            let mut p = at + glam::Vec3::new(angle.sin(), 0., angle.cos()) * 1.5;
            let Some(ground) = h
                .state()
                .collision
                .ground(glam::Vec2::new(p.x, p.z), at.y + 1.)
            else {
                continue;
            };
            p.y = ground.height;
            if !h.state().collision.can_stand(p, 0.3) {
                continue;
            }
            let mut cp = h.checkpoint();
            cp.position = p;
            placed = h
                .restore(cp)
                .map_err(|e| format!("Placement beside the speaker: {e}"));
            if placed.is_ok() {
                break;
            }
        }
        placed?;
        step(h, 1)?;
        "placed"
    })
}
/// Walk to a session speaker on the real floor and speak through the
/// ordinary Interact packet; the line must advance exactly once.
/// The approach is an ordinary grounded walk from the arrival when the
/// navigator finds a route; otherwise (labelled "placed") the fixture stands
/// on the first free floor point 1.5 m from the speaker, as the host test
/// does (1.5 m), and the
/// talk itself is still the ordinary Interact packet.
fn speak_to(h: &mut LiveSession, id: u32, completed: u8) -> Result<&'static str, String> {
    let approach = approach(h, id)?;
    require(
        h.state().cop.completed() + 1 == completed,
        "Promathia line not at the expected step",
    )?;
    require(send(h, Command::Interact)?, "Ordinary Interact refused")?;
    send(h, Command::CloseDialogue)?;
    require(
        h.state().cop.completed() == completed,
        &format!("Speaking to {id:#010x} did not complete Promathia step {completed}"),
    )?;
    require(send(h, Command::Interact)?, "Second Interact refused")?;
    send(h, Command::CloseDialogue)?;
    require(
        h.state().cop.completed() == completed,
        "A repeated talk advanced the line twice",
    )?;
    Ok(approach)
}

/// A fresh Promathia walk sample: a WAR character (frozen prior history,
/// no Promathia record) walks to Monberaux in Upper Jeuno (1-1), travels to
/// Ru'Lude Gardens through the ordinary host travel and walks to
/// Pherimociel (1-2). The natural saves select save148/journal`max`, and two
/// cold Continues are identical. Returns the Ru'Lude scene for the refusal.
fn cop_walk_case(
    base: &Path,
    candidate_active: &Path,
    root: &Path,
    journal_max: u32,
) -> Result<(String, u64), String> {
    use world_core::cop_missions as cm;
    let profile = create_profile(root, "PackagePromathian")?;
    let a = load(candidate_active, cm::UPPER_JEUNO_AREA, None)?;
    require(
        a.state().cop_available,
        "Candidate lacks the Promathia policy",
    )?;
    let cp = rebind(old_history(base)?, &a);
    require(
        cp.cop == Default::default() && cp.career.campaign().is_some(),
        "Walk fixture must be a campaign character without Promathia history",
    )?;
    let saved = snapshot(a, cp, root)?;
    seed_journal(root, &profile, std::slice::from_ref(&saved))?;
    let journal = Store::new(root, &profile)?;
    let mut h = cold(
        root,
        candidate_active,
        cm::UPPER_JEUNO_AREA,
        WorldSelection::ordinary(saved.zone),
    )?;
    let first = speak_to(&mut h, cm::MONBERAUX.id, 1)?;
    require(
        h.state()
            .key_items
            .has(world_core::key_items::KeyItem::MysteriousAmulet),
        "1-1 did not grant the Mysterious Amulet",
    )?;
    h.save(&SaveStore::new(root, saved.zone), camera())?;
    // Under a live character the journal holds the record; journal{journal_max}
    // is chosen only for a save148 (Promathia) record.
    let jv = journal_version(journal.path())?;
    require(
        jv == journal_max,
        &format!("1-1 save did not select a save148 journal (journal{jv})"),
    )?;
    let expected = Box::new(h.checkpoint());
    drop(h);
    let mut h = cold(
        root,
        candidate_active,
        cm::UPPER_JEUNO_AREA,
        WorldSelection::ordinary(saved.zone),
    )?;
    require(h.checkpoint() == *expected, "1-1 cold Continue differs")?;
    let a = load(candidate_active, cm::RULUDE_AREA, None)?;
    let rulude = a
        .state()
        .area
        .as_ref()
        .ok_or("Ru'Lude area")?
        .binding()
        .scene;
    h.travel(a, SaveStore::new(root, rulude), camera())?;
    let second = speak_to(&mut h, cm::PHERIMOCIEL.id, 2)?;
    h.save(&SaveStore::new(root, rulude), camera())?;
    // Under a live character the journal holds the record; journal{journal_max}
    // is chosen only for a save148 (Promathia) record.
    let jv = journal_version(journal.path())?;
    require(
        jv == journal_max,
        &format!("1-2 save did not keep a save148 journal (journal{jv})"),
    )?;
    for _ in 0..2 {
        let expected = Box::new(h.checkpoint());
        drop(h);
        h = cold(
            root,
            candidate_active,
            cm::RULUDE_AREA,
            WorldSelection::ordinary(rulude),
        )?;
        require(h.checkpoint() == *expected, "1-2 cold Continue differs")?;
        require(h.state().cop.completed() == 2, "1-2 lost on Continue")?;
        h.save(&SaveStore::new(root, rulude), camera())?;
    }
    Ok((
        format!("fresh sample 1-1 Monberaux ({first}) -> host travel -> 1-2 Pherimociel ({second}) through ordinary Interact: journal{journal_max} (save148 record), cold Continues identical"),
        rulude,
    ))
}

/// The walk sample's save148 (Promathia progress) is refused, untouched, by
/// the predecessor's own active catalog (no Promathia policy beside it) and,
/// when given, by the predecessor's packaged Wave C upgrade.
fn cop_predecessor_refusal_case(
    base: &Path,
    base_active: &Path,
    root: &Path,
    rulude: u64,
    packaged: bool,
    proof: &Path,
) -> Result<String, String> {
    use world_core::cop_missions as cm;
    let bytes = tree(root)?;
    require(
        cold(
            root,
            base_active,
            cm::RULUDE_AREA,
            WorldSelection::ordinary(rulude),
        )
        .is_err(),
        "Predecessor catalog continued a Promathia save",
    )?;
    require(
        tree(root)? == bytes,
        "Refused predecessor Continue changed bytes",
    )?;
    let mut tool = "predecessor-tool-not-run";
    if packaged {
        let name = CharacterEntry::load(root)
            .view()
            .profile
            .as_ref()
            .ok_or("Walk profile")?
            .name
            .clone();
        let (b, e) = (
            base.join("world-wave-b.areas"),
            base.join("world-wave-e.areas"),
        );
        let ok = run_tool(
            base,
            "ffxi-upgrade-wave-c",
            root,
            &name,
            (&b, &e),
            proof,
            "cop-predecessor-wave-c",
        )?;
        require(
            tree(root)? == bytes,
            "Predecessor Wave C upgrade changed a Promathia profile",
        )?;
        tool = if ok {
            "predecessor-wave-c-left-bytes-unchanged"
        } else {
            "predecessor-wave-c-refused-unchanged"
        };
    }
    Ok(format!(
        "save148 Promathia profile: predecessor catalog Continue refused-unchanged, {tool}"
    ))
}

/// The three scenarios, each in its own fresh private root.
fn cop_cases(
    base: &Path,
    base_active: &Path,
    candidate_active: &Path,
    tools: Option<&Path>,
    root: &Path,
    proof: &Path,
    journal_max: u32,
) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    for name in ["zilart-era", "walk"] {
        io(fs::create_dir(root.join(name)))?;
    }
    println!("VERIFY cop: a predecessor-era Zilart save Continues unchanged");
    out.push(cop_zilart_save_case(
        base,
        base_active,
        candidate_active,
        tools,
        &root.join("zilart-era"),
        proof,
    )?);
    println!("PASS {}", out[0]);
    println!("VERIFY cop: fresh walk sample 1-1 -> 1-2");
    let (line, rulude) = cop_walk_case(base, candidate_active, &root.join("walk"), journal_max)?;
    println!("PASS {line}");
    out.push(line);
    println!("VERIFY cop: the predecessor refuses a Promathia save unchanged");
    let line = cop_predecessor_refusal_case(
        base,
        base_active,
        &root.join("walk"),
        rulude,
        base.join("ffxi-upgrade-wave-c").is_file(),
        proof,
    )?;
    println!("PASS {line}");
    out.push(line);
    Ok(out)
}

// ---------------------------------------------------------------------------
// Treasures of Aht Urhgan package scenarios (28J). They run only when the
// candidate's active catalog carries toau.rules (toau_available); otherwise
// they are reported as skipped. `base_active` is the predecessor's own active
// catalog (a Chains of Promathia catalog without toau.rules), read in place.
// ---------------------------------------------------------------------------

/// A predecessor-era Chains of Promathia save (written in the predecessor's
/// own active catalog at Tavnazian Safehold with seeded prior Promathia
/// steps, labelled) Continues in the candidate unchanged: exact checkpoint,
/// no Aht Urhgan progress, and its save148/journal130 format stays across a
/// natural re-save and two cold Continues.
fn toau_cop_save_case(
    base: &Path,
    base_active: &Path,
    candidate_active: &Path,
    tools: Option<&Path>,
    root: &Path,
    proof: &Path,
) -> Result<String, String> {
    const SAFEHOLD: u16 = 26;
    let profile = create_profile(root, "PackagePromathiaEra")?;
    let a = load(base_active, SAFEHOLD, None)?;
    require(
        a.state().cop_available && !a.state().toau_available,
        "Predecessor catalog is not a Promathia catalog without Aht Urhgan",
    )?;
    let scene = a
        .state()
        .area
        .as_ref()
        .ok_or("Fixture area")?
        .binding()
        .scene;
    let mut cp = rebind(old_history(base)?, &a);
    // Seeded prior history: the opening Promathia text steps through the
    // line's own `complete` (labelled; no Promathia fight is claimed here).
    let (mut cop, mut keys) = (cp.cop, cp.key_items);
    while cop.completed() < 2 && cop.complete(&mut keys, &cp.cop_battlefields)? {}
    require(cop.completed() > 0, "Seeded prior Promathia steps")?;
    cp.cop = cop;
    cp.key_items = keys;
    let mut a = a;
    a.restore(cp)
        .map_err(|e| format!("Promathia-era fixture restore: {e}"))?;
    let store = SaveStore::new(root, scene);
    let mut h = Host::diagnostic(a);
    h.save(&store, camera())?;
    let expected = Box::new(h.checkpoint());
    drop(h);
    let saved = store.read()?;
    let version = disk_version(root, scene)?;
    require(
        version == 148,
        &format!("Promathia-era fixture selected save{version}, not save148"),
    )?;
    seed_journal(root, &profile, std::slice::from_ref(&saved))?;
    let journal = Store::new(root, &profile)?;
    let jv = journal_version(journal.path())?;
    let upgrades = packaged_upgrades_unchanged(tools, root, &profile.name, proof, "promathia-era")?;
    let selection = WorldSelection::ordinary(scene);
    let mut first = cold(root, candidate_active, SAFEHOLD, selection)?;
    require(
        first.checkpoint() == *expected,
        "Promathia-era save: first cold Continue in the candidate differs",
    )?;
    require(
        !first.state().aht.used(),
        "Continue granted Aht Urhgan progress",
    )?;
    step(&mut first, 1)?;
    first.save(&store, camera())?;
    require(
        disk_version(root, scene)? == version && journal_version(journal.path())? == jv,
        "Promathia-era save: Continue in the candidate changed its format",
    )?;
    let expected = Box::new(first.checkpoint());
    drop(first);
    let second = cold(root, candidate_active, SAFEHOLD, selection)?;
    require(
        second.checkpoint() == *expected,
        "Promathia-era save: second cold Continue differs",
    )?;
    Ok(format!(
        "promathia-era save{version}/journal{jv} (predecessor catalog, Tavnazian Safehold, seeded {} Promathia steps): {upgrades}, two cold Continues in the candidate identical, format unchanged",
        expected.cop.completed()
    ))
}

/// Examine ferry `f`'s device (session actor) through the ordinary Interact
/// packet, close the page and cross on the live exit the host issues into
/// `destination`'s area of the candidate catalog. Returns the approach label.
fn toau_ferry(
    h: &mut LiveSession,
    f: world_core::aht_urhgan_zones::Ferry,
    catalog: &Path,
    root: &Path,
) -> Result<&'static str, String> {
    use world_core::aht_urhgan_zones as az;
    let device = az::ferry_device(f);
    let how = approach(h, device.id)?;
    require(
        h.pending_exit().is_none(),
        "A ferry exit before the examine",
    )?;
    require(send(h, Command::Interact)?, "Ordinary Interact refused")?;
    step(h, 1)?;
    send(h, Command::CloseDialogue)?;
    step(h, 1)?;
    let exit = h
        .pending_exit()
        .ok_or_else(|| format!("{} issued no ferry exit", device.name))?;
    require(
        exit.source() == f.source_scene() && exit.destination() == f.destination_scene(),
        "The ferry exit is not its typed row",
    )?;
    let destination = load(catalog, f.destination_area(), None)?;
    h.cross_world(
        exit,
        destination,
        SaveStore::new(root, f.destination_scene()),
        camera(),
    )?;
    require(
        h.state()
            .area
            .as_ref()
            .is_some_and(|a| a.binding().scene == f.destination_scene()),
        "The ferry did not land in its destination",
    )?;
    step(h, 1)?;
    require(h.pending_exit().is_none(), "A ferry ride carried on")?;
    Ok(how)
}

/// A fresh Aht Urhgan sample: a WAR campaign character (frozen prior
/// history, no Aht Urhgan record) in Mhaura examines Dieh Yamilsiah and
/// takes the ferry (host-only teleport) to Whitegate, speaks to Naja
/// Salaheem through the ordinary Interact packet (mission 1, the Supplies
/// package), saves (journal`max`, a save149 record), Continues cold twice, then rides
/// Tazhaal's ferry back to Mhaura and saves there. Returns Mhaura's scene for
/// the refusal (Mhaura is a predecessor area; Whitegate is not).
fn toau_walk_case(
    base: &Path,
    candidate_active: &Path,
    root: &Path,
    journal_max: u32,
) -> Result<(String, u64), String> {
    use world_core::{aht_urhgan_zones as az, toau_missions as tm};
    let profile = create_profile(root, "PackageMercenary")?;
    let a = load(candidate_active, az::MHAURA_AREA, None)?;
    require(
        a.state().toau_available && a.state().toau_missions,
        "Candidate lacks the Aht Urhgan policy",
    )?;
    let cp = rebind(old_history(base)?, &a);
    require(
        cp.aht == Default::default() && cp.career.campaign().is_some(),
        "Walk fixture must be a campaign character without Aht Urhgan history",
    )?;
    let saved = snapshot(a, cp, root)?;
    require(
        disk_version(root, az::MHAURA_SCENE)? < 148,
        "The fresh fixture is not a pre-Promathia save",
    )?;
    seed_journal(root, &profile, std::slice::from_ref(&saved))?;
    let journal = Store::new(root, &profile)?;
    let mut h = cold(
        root,
        candidate_active,
        az::MHAURA_AREA,
        WorldSelection::ordinary(saved.zone),
    )?;
    let out = toau_ferry(&mut h, az::Ferry::MhauraToWhitegate, candidate_active, root)?;
    let whitegate = az::AHT_URHGAN_WHITEGATE;
    let naja = approach(&mut h, tm::NAJA_SALAHEEM)?;
    require(
        h.state().aht.completed() == 0,
        "Aht Urhgan line already begun",
    )?;
    require(
        send(&mut h, Command::Interact)?,
        "Ordinary Interact refused",
    )?;
    send(&mut h, Command::CloseDialogue)?;
    require(
        h.state().aht.completed() == 1,
        "Speaking to Naja Salaheem did not complete mission 1",
    )?;
    require(send(&mut h, Command::Interact)?, "Second Interact refused")?;
    send(&mut h, Command::CloseDialogue)?;
    require(
        h.state().aht.completed() == 1,
        "A repeated talk advanced the line twice",
    )?;
    require(
        h.state()
            .key_items
            .has(world_core::key_items::KeyItem::SuppliesPackage),
        "Mission 1 did not grant the Supplies package",
    )?;
    h.save(&SaveStore::new(root, whitegate.scene), camera())?;
    // Under a live character the journal holds the record; journal{journal_max}
    // is chosen only for a save149 (Aht Urhgan) record.
    let jv = journal_version(journal.path())?;
    require(
        jv == journal_max,
        &format!("Mission 1 save did not select a save149 journal (journal{jv})"),
    )?;
    for _ in 0..2 {
        let expected = Box::new(h.checkpoint());
        drop(h);
        h = cold(
            root,
            candidate_active,
            whitegate.area,
            WorldSelection::ordinary(whitegate.scene),
        )?;
        require(
            h.checkpoint() == *expected,
            "Mission 1 cold Continue differs",
        )?;
        require(h.state().aht.completed() == 1, "Mission 1 lost on Continue")?;
        h.save(&SaveStore::new(root, whitegate.scene), camera())?;
    }
    let back = toau_ferry(&mut h, az::Ferry::WhitegateToMhaura, candidate_active, root)?;
    h.save(&SaveStore::new(root, az::MHAURA_SCENE), camera())?;
    require(
        journal_version(journal.path())? == journal_max,
        "The Mhaura save after the ride did not keep a save149 journal",
    )?;
    let expected = Box::new(h.checkpoint());
    drop(h);
    let h = cold(
        root,
        candidate_active,
        az::MHAURA_AREA,
        WorldSelection::ordinary(az::MHAURA_SCENE),
    )?;
    require(h.checkpoint() == *expected, "Mhaura cold Continue differs")?;
    Ok((
        format!("fresh sample Mhaura: Dieh Yamilsiah ({out}) -> host-only ferry -> Whitegate: mission 1 Naja Salaheem ({naja}) through ordinary Interact, Supplies package, journal{journal_max} (save149 record), two cold Continues identical; Tazhaal ({back}) -> ferry -> Mhaura, journal{journal_max}, cold Continue identical"),
        az::MHAURA_SCENE,
    ))
}

/// The walk sample's save149 (Aht Urhgan progress, saved in Mhaura) is
/// refused, untouched, by the predecessor's own active catalog (no
/// toau.rules beside it) and, when given, by the predecessor's packaged
/// Wave C upgrade.
fn toau_predecessor_refusal_case(
    base: &Path,
    base_active: &Path,
    root: &Path,
    mhaura: u64,
    packaged: bool,
    proof: &Path,
) -> Result<String, String> {
    use world_core::aht_urhgan_zones as az;
    let bytes = tree(root)?;
    require(
        cold(
            root,
            base_active,
            az::MHAURA_AREA,
            WorldSelection::ordinary(mhaura),
        )
        .is_err(),
        "Predecessor catalog continued an Aht Urhgan save",
    )?;
    require(
        tree(root)? == bytes,
        "Refused predecessor Continue changed bytes",
    )?;
    let mut tool = "predecessor-tool-not-run";
    if packaged {
        let name = CharacterEntry::load(root)
            .view()
            .profile
            .as_ref()
            .ok_or("Walk profile")?
            .name
            .clone();
        let (b, e) = (
            base.join("world-wave-b.areas"),
            base.join("world-wave-e.areas"),
        );
        let ok = run_tool(
            base,
            "ffxi-upgrade-wave-c",
            root,
            &name,
            (&b, &e),
            proof,
            "toau-predecessor-wave-c",
        )?;
        require(
            tree(root)? == bytes,
            "Predecessor Wave C upgrade changed an Aht Urhgan profile",
        )?;
        tool = if ok {
            "predecessor-wave-c-left-bytes-unchanged"
        } else {
            "predecessor-wave-c-refused-unchanged"
        };
    }
    Ok(format!(
        "save149 Aht Urhgan profile (Mhaura): predecessor catalog Continue refused-unchanged, {tool}"
    ))
}

/// The three Aht Urhgan scenarios, each in its own fresh private root.
fn toau_cases(
    base: &Path,
    base_active: &Path,
    candidate_active: &Path,
    tools: Option<&Path>,
    root: &Path,
    proof: &Path,
    journal_max: u32,
) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    for name in ["promathia-era", "walk"] {
        io(fs::create_dir(root.join(name)))?;
    }
    println!("VERIFY toau: a predecessor-era Promathia save Continues unchanged");
    out.push(toau_cop_save_case(
        base,
        base_active,
        candidate_active,
        tools,
        &root.join("promathia-era"),
        proof,
    )?);
    println!("PASS {}", out[0]);
    println!("VERIFY toau: fresh sample, Mhaura ferry -> mission 1 Naja");
    let (line, mhaura) = toau_walk_case(base, candidate_active, &root.join("walk"), journal_max)?;
    println!("PASS {line}");
    out.push(line);
    println!("VERIFY toau: the predecessor refuses an Aht Urhgan save unchanged");
    let line = toau_predecessor_refusal_case(
        base,
        base_active,
        &root.join("walk"),
        mhaura,
        base.join("ffxi-upgrade-wave-c").is_file(),
        proof,
    )?;
    println!("PASS {line}");
    out.push(line);
    Ok(out)
}

// ---------------------------------------------------------------------------
// Per-job admission hooks. Each runs ONLY when the candidate manifest (and the
// verifier's own compiled gate) enables that job; otherwise it is reported as
// skipped. The six scenarios are exercised against the source by world-host's
// admitted_job_acceptance_tests (same selection, Continues and first action).
// ---------------------------------------------------------------------------

type FirstAction = fn(&mut LiveSession) -> Result<(), String>;
struct JobScenario {
    job: Job,
    code: &'static str,
    /// Typed prior earned level for the job (history, not combat-to-level).
    prior_level: Option<u8>,
    first: FirstAction,
    what: &'static str,
}
fn first_bard(h: &mut LiveSession) -> Result<(), String> {
    // AdoptBard needs Endracion within 2.5; in the real catalog he stands 5.0
    // from the job station. Release the post-Continue recovery with a neutral
    // intent, then route to him with the shared grounded navigator (the same
    // walk_to the PUP Starter case uses from this station).
    const ENDRACION: u32 = 0x010e6061;
    let _ = send(h, Command::CloseDialogue)?;
    send(
        h,
        Command::Input {
            movement: glam::Vec2::ZERO,
            yaw: 0.,
        },
    )?;
    step(h, 1)?;
    let target = h
        .state()
        .npcs
        .iter()
        .find(|n| n.id == ENDRACION)
        .map(|n| n.position)
        .ok_or("Endracion is absent from the job-station area")?;
    walk_to(h, target, 2.)?;
    require(
        send(h, Command::AdoptBard)? && h.state().bard_knowledge.adopted(),
        "Actual Bard adoption refused",
    )
}
fn first_ninja(h: &mut LiveSession) -> Result<(), String> {
    use world_core::ninja_runtime::Stance;
    require(
        send(h, Command::UseNinjaStance(Stance::Yonin))?,
        "Actual Yonin refused",
    )?;
    require(
        h.state().ninja_runtime.stance() == Some(Stance::Yonin),
        "Yonin not active",
    )?;
    require(
        !send(h, Command::UseNinjaStance(Stance::Innin))?,
        "Innin ignored the shared stance recast",
    )
}
fn first_blue(h: &mut LiveSession) -> Result<(), String> {
    let foot = world_core::blue_catalog::BLUE_MAGIC
        .iter()
        .find(|s| s.name == "Foot Kick")
        .ok_or("Foot Kick row")?
        .native;
    let before = Box::new(h.checkpoint());
    require(
        !send(h, Command::SetBlueSpell(foot))?,
        "Unlearned Blue Magic was set",
    )?;
    require(
        h.checkpoint() == *before && !h.state().blue_book.used(),
        "Refused Blue Magic set changed state",
    )
}
fn first_corsair(h: &mut LiveSession) -> Result<(), String> {
    const CHAOS: u8 = 2;
    require(
        send(h, Command::PhantomRoll(CHAOS))?,
        "Actual Chaos Roll refused",
    )?;
    require(h.state().corsair_roll.active().is_some(), "Roll not active")?;
    require(
        !send(h, Command::PhantomRoll(CHAOS))?,
        "Phantom Roll ignored its recast",
    )
}
fn first_dancer(h: &mut LiveSession) -> Result<(), String> {
    use world_core::dancer::Waltz;
    let before = Box::new(h.checkpoint());
    require(
        !send(h, Command::UseWaltz(Waltz::CuringWaltz))? && h.checkpoint() == *before,
        "Waltz without TP was paid or changed state",
    )?;
    // Same scenario as world-host admitted_job_acceptance_tests: DNC50 is
    // below Chocobo Jig's level 55, and Trance takes the shared special.
    let before = Box::new(h.checkpoint());
    require(
        !send(h, Command::UseChocoboJig)? && h.checkpoint() == *before,
        "Chocobo Jig below its level was paid or changed state",
    )?;
    require(send(h, Command::UseTrance)?, "Actual Trance refused")?;
    require(
        !send(h, Command::UseTrance)?,
        "Trance ignored the shared special recast",
    )
}
fn first_scholar(h: &mut LiveSession) -> Result<(), String> {
    use world_core::scholar::Arts;
    require(
        send(h, Command::UseArts(Arts::Light))?,
        "Actual Light Arts refused",
    )?;
    require(
        h.state().scholar_state.arts() == Some(Arts::Light),
        "Light Arts not active",
    )?;
    require(
        !send(h, Command::UseArts(Arts::Dark))?,
        "Dark Arts ignored the shared recast",
    )
}
const GATED_JOB_SCENARIOS: [JobScenario; 6] = [
    JobScenario {
        job: Job::Bard,
        code: "brd",
        prior_level: None,
        first: first_bard,
        what: "packet17 BRD1 selection, actual AdoptBard, two cold Continues",
    },
    JobScenario {
        job: Job::Ninja,
        code: "nin",
        prior_level: Some(40),
        first: first_ninja,
        what: "packet17 NIN40 (prior earned) selection, Yonin + shared recast refusal",
    },
    JobScenario {
        job: Job::BlueMage,
        code: "blu",
        prior_level: None,
        first: first_blue,
        what: "packet17 BLU1 selection, unlearned Foot Kick set refused unchanged",
    },
    JobScenario {
        job: Job::Corsair,
        code: "cor",
        prior_level: Some(20),
        first: first_corsair,
        what: "packet17 COR20 (prior earned) selection, Chaos Roll + recast refusal",
    },
    JobScenario {
        job: Job::Dancer,
        code: "dnc",
        prior_level: Some(50),
        first: first_dancer,
        what: "packet17 DNC50 (prior earned) selection, no-TP Waltz and sub-level Jig refusals, Trance + shared recast",
    },
    JobScenario {
        job: Job::Scholar,
        code: "sch",
        prior_level: Some(10),
        first: first_scholar,
        what: "packet17 SCH10 (prior earned) selection, Light Arts + shared recast refusal",
    },
];

/// Generic ordinary main-job admission at the actual San d'Oria job station:
/// actual packet17, no EXP/currency/item grant, no refill, two cold Continues,
/// then the job's first consumer and two more cold Continues.
fn job_case(base: &Path, candidate: &Path, root: &Path, s: &JobScenario) -> Result<(), String> {
    let catalog = active(candidate);
    let profile = create_profile(root, &format!("PackageJob{}", s.code.to_uppercase()))?;
    let identity = profile.identity();
    let mut cp = old_history(base)?;
    require(
        cp.inventory.remove(
            world_core::limit_break::stars::trial(Job::Warrior).testimony,
            1,
        ),
        "Remove prior helper's private WAR testimony",
    )?;
    cp.stars = Default::default();
    let rules = world_core::job_content::rules_for(cp.career)?;
    let ctx = ChangeContext {
        alive: true,
        at_job_change_location: true,
        ..Default::default()
    };
    if let Some(level) = s.prior_level {
        // Labelled prior earned history, then back to the WAR main.
        cp.career.change_main(s.job, ctx, rules)?;
        cp.career.award(
            world_core::campaign::progression()?
                .threshold(level)
                .ok_or("Prior job level")?,
            rules,
        )?;
        cp.career.change_main(Job::Warrior, ctx, rules)?;
    } else {
        require(cp.career.xp_of(s.job) == 0, "Fixture already has job EXP")?;
    }
    {
        let portable_data = cp.data_mut();
        portable_data
            .party_battle
            .reconcile_level(portable_data.career)
    };
    {
        let portable_data = cp.data_mut();
        portable_data.tactical.abilities.reconcile(
            portable_data.career,
            true,
            portable_data.party_battle,
        )
    };
    let a = load(&catalog, 230, None)?;
    // New entry needs the job's catalog policy files beside the candidate
    // catalog (read by the shared loader), not only its enabled row.
    if let Some(reason) = a.state().job_catalog_blocker(s.job) {
        return Err(format!(
            "{} enabled but the candidate catalog lacks its policy: {reason}",
            s.job.label()
        ));
    }
    cp = rebind(cp, &a);
    cp.position = world_core::campaign::job_station(
        world_core::campaign::Campaign::SanDoria,
        a.state().area.as_ref().unwrap().binding().scene,
        230,
    )
    .ok_or("Actual job station")?;
    let saved = snapshot(a, cp, root)?;
    seed_journal(root, &profile, std::slice::from_ref(&saved))?;
    let selection = WorldSelection::ordinary(saved.zone);
    let disk = SaveStore::new(root, saved.zone);
    let mut h = cold(root, &catalog, 230, selection)?;
    let before = Box::new(h.checkpoint());
    require(
        send(&mut h, Command::SelectJob(s.job))?,
        "Actual packet17 entry refused",
    )?;
    require(
        h.state().career.main() == Some(s.job)
            && world_core::melee_skills::career_level(h.state().career)
                == s.prior_level.unwrap_or(1),
        "Actual entry is not the expected main job/level",
    )?;
    require(
        h.state().career.xp_of(Job::Warrior) == before.career.xp_of(Job::Warrior)
            && h.state().career.xp_of(s.job) == before.career.xp_of(s.job)
            && h.state().wallet == before.wallet
            // Selection may unequip a weapon the job cannot use; nothing is added.
            && h.state().inventory.stacks == before.inventory.stacks,
        "Job selection granted EXP/currency/items",
    )?;
    require(
        h.state().health.hp <= before.health.hp
            && h.state().magic.mana <= before.magic.mana
            && h.state().tactical.amount() <= before.tactical.amount(),
        "Job selection refilled resources",
    )?;
    h.save(&disk, camera())?;
    for _ in 0..2 {
        let expected = Box::new(h.checkpoint());
        drop(h);
        h = cold(root, &catalog, 230, selection)?;
        require(
            h.checkpoint() == *expected,
            "Main-job cold Continue differs",
        )?;
    }
    (s.first)(&mut h)?;
    step(&mut h, 1)?;
    h.save(&disk, camera())?;
    for _ in 0..2 {
        let expected = Box::new(h.checkpoint());
        drop(h);
        h = cold(root, &catalog, 230, selection)?;
        require(
            h.checkpoint() == *expected,
            "First-consumer cold Continue differs",
        )?;
        h.save(&disk, camera())?;
    }
    drop(h);
    require(
        CharacterEntry::load(root)
            .view()
            .profile
            .as_ref()
            .is_some_and(|p| p.identity() == identity),
        "Profile identity changed",
    )
}

// ---------------------------------------------------------------------------
// Manifests.
// ---------------------------------------------------------------------------

const MANIFEST_CHECK: &str = r#"
import hashlib,json,os,pathlib,sys
mode=sys.argv[1];root=pathlib.Path(sys.argv[2]).resolve(strict=True)
raw=(root/'manifest.json').read_bytes();digest=hashlib.sha256(raw).hexdigest();m=json.loads(raw)
def need(ok,why):
 if not ok:raise ValueError(why)
def text(v):return isinstance(v,str) and v!='' and all(32<=ord(c)<127 for c in v)
need(isinstance(m,dict) and m.get('format')=='ffxi-private-playable-v1','unknown package format')
rows=m.get('files');need(isinstance(rows,list) and rows,'manifest rows missing')
areas=m.get('areas');need(type(areas) is int and areas>0,'manifest area census missing')
adm=m.get('admission');need(isinstance(adm,dict),'admission metadata missing')
jobs=adm.get('enabled_jobs');need(isinstance(jobs,list) and all(type(j) is int and 1<=j<=20 for j in jobs) and jobs==sorted(set(jobs)),'enabled job list invalid')
if mode=='predecessor':
 files,expect=int(sys.argv[3]),int(sys.argv[4])
 need(len(rows)==files,'predecessor census: manifest lists %d files, expected %d'%(len(rows),files))
 need(areas==expect,'predecessor census: manifest areas %d, expected %d'%(areas,expect))
elif mode=='candidate':
 need(set(m)=={'format','checkpoint','package_label','dry_run','areas','predecessor','source','admission','human_playtest','files'},'candidate manifest keys differ from the successor packager format')
 need(text(m['checkpoint']) and text(m['package_label']) and type(m['dry_run']) is bool,'candidate identity fields invalid')
 p=m['predecessor'];need(isinstance(p,dict) and p.get('manifest_sha256')==sys.argv[3] and p.get('files')==int(sys.argv[4]),'candidate does not name the verified predecessor manifest/census')
 need(m['human_playtest']=='deferred','human playtest must remain deferred')
 for k in ('save_max','journal_max'):need(type(adm.get(k)) is int,'admission '+k+' missing')
 new=adm.get('newly_enabled_jobs');need(isinstance(new,list) and (not m['dry_run'] or new==[]),'dry run must not newly enable jobs')
 need(isinstance(m['source'],dict) and text(m['source'].get('commit')),'source commit missing')
else:raise ValueError('mode')
names=set()
for r in rows:
 need(isinstance(r,dict) and {'path','bytes','sha256'}<=set(r),'row schema')
 p=pathlib.PurePosixPath(r['path'])
 if any(x.lower() in ('profiles','saves') for x in p.parts):raise ValueError('profile payload refused')
 if p.is_absolute() or '..' in p.parts or str(p)!=r['path'] or r['path'] in names:raise ValueError('unsafe/duplicate manifest path')
 names.add(r['path'])
parents={str(p) for n in names for p in pathlib.PurePosixPath(n).parents if str(p)!='.'}
found=set()
def walk(at,prefix=''):
 for e in os.scandir(at):
  n=prefix+e.name
  if e.is_symlink():raise ValueError('symlink payload')
  if e.is_dir(follow_symlinks=False):
   # A played predecessor holds the user's saves in its launcher's default
   # save tree: skipped without entering it; never read, copied or verified.
   # v85's promotion set its earlier saves aside beside it under one exact
   # name; that directory is skipped the same way.
   if mode=='predecessor' and prefix=='' and n in ('profiles','profiles.before-20261115-011249') and n not in parents:continue
   if n not in parents:raise ValueError('unlisted directory '+n)
   walk(e.path,n+'/')
  elif e.is_file(follow_symlinks=False):
   if n not in names|{'manifest.json'}:raise ValueError('unlisted payload '+n)
   found.add(n)
  else:raise ValueError('special payload')
walk(root)
if found!=names|{'manifest.json'}:raise ValueError('missing payload')
for r in rows:
 p=root/r['path'];h=hashlib.sha256()
 with p.open('rb') as f:
  for block in iter(lambda:f.read(1048576),b''):h.update(block)
 if p.stat().st_size!=r['bytes'] or h.hexdigest()!=r['sha256']:raise ValueError('payload hash mismatch '+r['path'])
print(json.dumps({'files':len(rows),'areas':areas,'checkpoint':m.get('checkpoint'),'package_label':m.get('package_label'),'manifest_sha256':digest,'exact_tree':'passed'}))
active=adm.get('policy_catalog','world-wave-e.areas')
need(isinstance(active,str) and '/' not in active and active.endswith('.areas') and active in names,'active catalog must be a listed root .areas payload')
print('\t'.join([str(len(rows)),str(areas),m.get('checkpoint') or '-',m.get('package_label') or '-',str(m.get('dry_run')),','.join(map(str,jobs)),str(adm.get('save_max','-')),str(adm.get('journal_max','-')),digest,active]))
"#;
#[derive(Clone, Debug, PartialEq)]
struct Manifest {
    summary: String,
    files: usize,
    areas: usize,
    checkpoint: String,
    label: String,
    dry_run: String,
    enabled: Vec<u8>,
    save_max: Option<u32>,
    journal_max: Option<u32>,
    sha256: String,
    active: String,
}
fn manifest(root: &Path, mode: &str, a: &str, b: &str) -> Result<Manifest, String> {
    let result = Process::new("python3")
        .args(["-I", "-c", MANIFEST_CHECK, mode])
        .arg(root)
        .args([a, b])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    require(
        result.status.success(),
        &format!(
            "Exact {mode} manifest failed: {}",
            String::from_utf8_lossy(&result.stderr)
        ),
    )?;
    let out = String::from_utf8(result.stdout).map_err(|e| e.to_string())?;
    let mut lines = out.lines();
    let summary = lines.next().ok_or("Manifest summary")?.to_owned();
    let f = lines
        .next()
        .ok_or("Manifest fields")?
        .split('\t')
        .collect::<Vec<_>>();
    require(f.len() == 10, "Manifest field count")?;
    let num = |v: &str| v.parse::<usize>().map_err(|e| e.to_string());
    Ok(Manifest {
        summary,
        files: num(f[0])?,
        areas: num(f[1])?,
        checkpoint: f[2].into(),
        label: f[3].into(),
        dry_run: f[4].into(),
        enabled: if f[5].is_empty() {
            Vec::new()
        } else {
            f[5].split(',')
                .map(|v| v.parse::<u8>().map_err(|e| e.to_string()))
                .collect::<Result<_, _>>()?
        },
        save_max: f[6].parse().ok(),
        journal_max: f[7].parse().ok(),
        sha256: f[8].into(),
        active: f[9].into(),
    })
}
fn flag(args: &[String], name: &str) -> Result<usize, String> {
    let at = args
        .iter()
        .position(|a| a == name)
        .ok_or_else(|| format!("Missing {name}"))?;
    require(
        args.iter().filter(|a| *a == name).count() == 1,
        &format!("Duplicate {name}"),
    )?;
    let v = args
        .get(at + 1)
        .ok_or_else(|| format!("{name} needs a value"))?
        .parse::<usize>()
        .map_err(|e| format!("{name}: {e}"))?;
    require(v > 0, &format!("{name} must be positive"))?;
    Ok(v)
}
fn job_list(jobs: &[u8]) -> String {
    format!(
        "[{}]",
        jobs.iter()
            .map(|j| j.to_string())
            .collect::<Vec<_>>()
            .join(",")
    )
}

/// 27S pre-build evidence: only the Chains of Promathia scenarios, against a
/// STAGE catalog (absolute rows, policies and graph beside it) instead of a
/// package. No packaged binaries exist there, so the packaged-upgrade replay is
/// skipped (labelled). This is a stage sample, never a package proof.
fn cop_stage_sample(args: Vec<String>) -> Result<(), String> {
    const USAGE: &str = "verify_successor_package_upgrade --cop-stage-sample PREDECESSOR_DIR STAGE_CATALOG NEW_PRIVATE_PROFILE_ROOT NEW_PROOF_DIR --predecessor-files N --predecessor-areas N";
    require(args.len() == 8, USAGE)?;
    let predecessor_files = flag(&args, "--predecessor-files")?;
    let predecessor_areas = flag(&args, "--predecessor-areas")?;
    require(args[..4].iter().all(|a| !a.starts_with("--")), USAGE)?;
    let base = io(Path::new(&args[0]).canonicalize())?;
    let catalog = io(Path::new(&args[1]).canonicalize())?;
    let private = PathBuf::from(&args[2]);
    let proof = PathBuf::from(&args[3]);
    let stage = catalog
        .parent()
        .ok_or("Stage catalog parent")?
        .to_path_buf();
    require(
        catalog.is_file()
            && catalog.extension().is_some_and(|e| e == "areas")
            && !stage.starts_with(&base)
            && !base.starts_with(&stage),
        "The stage catalog must be an .areas file outside the predecessor",
    )?;
    require(
        !private.exists()
            && !proof.exists()
            && private != proof
            && !proof.starts_with(&private)
            && !private.starts_with(&proof)
            && ![&base, &stage]
                .iter()
                .any(|d| private.starts_with(d) || proof.starts_with(d)),
        "Both output roots must be distinct, fresh and outside the predecessor and stage",
    )?;
    let old = manifest(
        &base,
        "predecessor",
        &predecessor_files.to_string(),
        &predecessor_areas.to_string(),
    )?;
    let name = catalog
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("Stage catalog name")?;
    require(
        ACTIVE_CATALOG.set(name.to_owned()).is_ok(),
        "Active catalog already selected",
    )?;
    exclusive(&private, true)?;
    exclusive(&proof, false)?;
    let journal_max = source_max(JOURNAL_SOURCE, "JOURNAL_VERSION")?;
    require(
        load(&catalog, 230, None)?.state().cop_available,
        "Stage catalog lacks the Chains of Promathia policy",
    )?;
    let lines = cop_cases(
        &base,
        &base.join(&old.active),
        &catalog,
        None,
        &private,
        &proof,
        journal_max.min(130),
    )?;
    let report = format!(
        "{{\n  \"format\":\"ffxi-cop-stage-sample-v1\",\n  \"scope\":\"stage sample, not a package proof\",\n  \"predecessor_integrity\":{},\n  \"stage_catalog\":{},\n  \"promathia\":[\n    {}\n  ]\n}}\n",
        old.summary,
        json(&catalog.to_string_lossy()),
        lines.iter().map(|l| json(l)).collect::<Vec<_>>().join(",\n    ")
    );
    io(fs::write(proof.join("cop-stage-sample.json"), &report))?;
    println!("{report}");
    Ok(())
}

/// 28J pre-build evidence: only the Treasures of Aht Urhgan scenarios, against
/// a STAGE catalog (absolute rows, policies and graph beside it) over a
/// predecessor whose active catalog carries Promathia without toau.rules. No
/// packaged binaries exist there, so the packaged-upgrade replay is skipped
/// (labelled). This is a stage sample, never a package proof.
fn toau_stage_sample(args: Vec<String>) -> Result<(), String> {
    const USAGE: &str = "verify_successor_package_upgrade --toau-stage-sample PREDECESSOR_DIR STAGE_CATALOG NEW_PRIVATE_PROFILE_ROOT NEW_PROOF_DIR --predecessor-files N --predecessor-areas N";
    require(args.len() == 8, USAGE)?;
    let predecessor_files = flag(&args, "--predecessor-files")?;
    let predecessor_areas = flag(&args, "--predecessor-areas")?;
    require(args[..4].iter().all(|a| !a.starts_with("--")), USAGE)?;
    let base = io(Path::new(&args[0]).canonicalize())?;
    let catalog = io(Path::new(&args[1]).canonicalize())?;
    let private = PathBuf::from(&args[2]);
    let proof = PathBuf::from(&args[3]);
    let stage = catalog
        .parent()
        .ok_or("Stage catalog parent")?
        .to_path_buf();
    require(
        catalog.is_file()
            && catalog.extension().is_some_and(|e| e == "areas")
            && !stage.starts_with(&base)
            && !base.starts_with(&stage),
        "The stage catalog must be an .areas file outside the predecessor",
    )?;
    require(
        !private.exists()
            && !proof.exists()
            && private != proof
            && !proof.starts_with(&private)
            && !private.starts_with(&proof)
            && ![&base, &stage]
                .iter()
                .any(|d| private.starts_with(d) || proof.starts_with(d)),
        "Both output roots must be distinct, fresh and outside the predecessor and stage",
    )?;
    let old = manifest(
        &base,
        "predecessor",
        &predecessor_files.to_string(),
        &predecessor_areas.to_string(),
    )?;
    let name = catalog
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("Stage catalog name")?;
    require(
        ACTIVE_CATALOG.set(name.to_owned()).is_ok(),
        "Active catalog already selected",
    )?;
    exclusive(&private, true)?;
    exclusive(&proof, false)?;
    let journal_max = source_max(JOURNAL_SOURCE, "JOURNAL_VERSION")?;
    require(
        load(&catalog, 230, None)?.state().toau_available,
        "Stage catalog lacks the Treasures of Aht Urhgan policy",
    )?;
    let lines = toau_cases(
        &base,
        &base.join(&old.active),
        &catalog,
        None,
        &private,
        &proof,
        journal_max,
    )?;
    let report = format!(
        "{{\n  \"format\":\"ffxi-toau-stage-sample-v1\",\n  \"scope\":\"stage sample, not a package proof\",\n  \"predecessor_integrity\":{},\n  \"stage_catalog\":{},\n  \"aht_urhgan\":[\n    {}\n  ]\n}}\n",
        old.summary,
        json(&catalog.to_string_lossy()),
        lines.iter().map(|l| json(l)).collect::<Vec<_>>().join(",\n    ")
    );
    io(fs::write(proof.join("toau-stage-sample.json"), &report))?;
    println!("{report}");
    Ok(())
}

fn run(args: Vec<String>) -> Result<(), String> {
    if args.first().is_some_and(|a| a == "--cop-stage-sample") {
        return cop_stage_sample(args[1..].to_vec());
    }
    if args.first().is_some_and(|a| a == "--toau-stage-sample") {
        return toau_stage_sample(args[1..].to_vec());
    }
    const USAGE: &str = "verify_successor_package_upgrade PREDECESSOR_DIR CANDIDATE_DIR NEW_PRIVATE_PROFILE_ROOT NEW_PROOF_DIR --predecessor-files N --predecessor-areas N";
    require(args.len() == 8, USAGE)?;
    let predecessor_files = flag(&args, "--predecessor-files")?;
    let predecessor_areas = flag(&args, "--predecessor-areas")?;
    let positional = args[..4].to_vec();
    require(positional.iter().all(|a| !a.starts_with("--")), USAGE)?;
    let base = io(Path::new(&positional[0]).canonicalize())?;
    let candidate = io(Path::new(&positional[1]).canonicalize())?;
    let private = PathBuf::from(&positional[2]);
    let proof = PathBuf::from(&positional[3]);
    require(base != candidate, "Predecessor/candidate must differ")?;
    require(
        !candidate.starts_with(&base) && !base.starts_with(&candidate),
        "Predecessor/candidate must not nest",
    )?;
    // Verify before creating private profiles. No inherited ambient save root.
    require(
        !private.exists()
            && !private.is_symlink()
            && !proof.exists()
            && !proof.is_symlink()
            && private != proof
            && !proof.starts_with(&private)
            && !private.starts_with(&proof)
            && !private.starts_with(&base)
            && !private.starts_with(&candidate)
            && !proof.starts_with(&base)
            && !proof.starts_with(&candidate),
        "Both output roots must be distinct, fresh and outside both packages",
    )?;
    require(
        base.join("world-rankten.areas").is_file() && base.join("horlais.bin").is_file(),
        "Predecessor lacks the retained historical Stars fixture catalog",
    )?;
    let old = manifest(
        &base,
        "predecessor",
        &predecessor_files.to_string(),
        &predecessor_areas.to_string(),
    )?;
    let new = manifest(
        &candidate,
        "candidate",
        &old.sha256,
        &predecessor_files.to_string(),
    )?;
    // The verifier's own compiled gate and format maxima must be the ones the
    // candidate declares; a verifier from another source cannot vouch for it.
    let gate = (1..=20u8)
        .filter(|j| Job::decode(*j).is_ok_and(world_core::job_access::enabled))
        .collect::<Vec<_>>();
    require(
        new.enabled == gate,
        &format!(
            "Candidate enabled jobs {} differ from this verifier's gate {}",
            job_list(&new.enabled),
            job_list(&gate)
        ),
    )?;
    require(
        old.enabled.iter().all(|j| new.enabled.contains(j)),
        "Candidate disables a predecessor job",
    )?;
    let save_max = source_max(SAVE_SOURCE, "SAVE_VERSION")?;
    let journal_max = source_max(JOURNAL_SOURCE, "JOURNAL_VERSION")?;
    require(
        new.save_max == Some(save_max) && new.journal_max == Some(journal_max),
        &format!("Candidate maxima differ from compiled save{save_max}/journal{journal_max}"),
    )?;
    exclusive(&private, true)?;
    exclusive(&proof, false)?;
    require(
        ACTIVE_CATALOG.set(new.active.clone()).is_ok(),
        "Active catalog already selected",
    )?;
    let catalog = active(&candidate);
    let census = area_catalog::read(&catalog)?
        .into_iter()
        .filter(|c| c.area_paths().is_some())
        .count();
    require(
        census == new.areas,
        &format!(
            "Active catalog has {census} areas; manifest declares {}",
            new.areas
        ),
    )?;
    let started = std::time::Instant::now();
    for name in ["migration", "native141", "formats", "jobs"] {
        io(fs::create_dir(private.join(name)))?;
    }
    println!("VERIFY explicit B/C upgrades, replay, refusal and ordinary Continue");
    let historical = historical_view(&base, &proof)?;
    upgrade_case(
        &base,
        &historical,
        &candidate,
        &private.join("migration"),
        &proof,
    )?;
    println!("VERIFY native141 full remaining paid aim");
    native141_case(&base, &candidate, &private.join("native141"))?;
    let mut formats = Vec::new();
    for (target, tail) in FORMAT_FIXTURES {
        if target > save_max {
            continue;
        }
        let root = private.join("formats").join(fixture_dir(target, tail));
        io(fs::create_dir(&root))?;
        println!("VERIFY save{target} ({tail:?}) fixture");
        let line = if matches!(tail, Tail::Presentation) {
            presentation_case(&base, &candidate, &root, &proof, journal_max)?
        } else {
            format_case(
                &base,
                &candidate,
                &root,
                &proof,
                target,
                tail,
                journal_max,
                old.save_max,
            )?
        };
        println!("PASS {line}");
        formats.push(line);
    }
    require(
        FORMAT_FIXTURES.iter().any(|(v, _)| *v == save_max),
        &format!("No fixture covers compiled save maximum {save_max}"),
    )?;
    // 27S: Chains of Promathia scenarios, only for a candidate with the policy
    // over a predecessor without it (the Zilart-era fixture is written in the
    // predecessor's own Zilart-only catalog). A predecessor that already carries
    // Promathia (v70) has its Promathia-era saves covered by the 28J scenarios.
    let (candidate_cop, candidate_toau) = {
        let a = load(&catalog, 230, None)?;
        (a.state().cop_available, a.state().toau_available)
    };
    let (base_has_cop, base_has_toau) = {
        let a = load(&base.join(&old.active), 230, None)?;
        (a.state().cop_available, a.state().toau_available)
    };
    let promathia = if candidate_cop && base_has_cop {
        println!("SKIP cop: the predecessor already carries the Chains of Promathia policy (its Promathia-era saves are the toau scenarios' first case)");
        vec!["skipped: the predecessor already carries the Chains of Promathia policy".to_owned()]
    } else if candidate_cop {
        let root = private.join("promathia");
        io(fs::create_dir(&root))?;
        cop_cases(
            &base,
            &base.join(&old.active),
            &catalog,
            Some(&candidate),
            &root,
            &proof,
            journal_max.min(130),
        )?
    } else {
        println!("SKIP cop: candidate catalog lacks the Chains of Promathia policy");
        vec!["skipped: candidate catalog lacks the Chains of Promathia policy".to_owned()]
    };
    // 28J: Treasures of Aht Urhgan scenarios, only for a candidate with
    // toau.rules over a predecessor without it. A predecessor that already
    // carries Aht Urhgan (v71) has its Aht Urhgan-era saves covered by the
    // save149 format fixture, Continued in the candidate.
    let aht_urhgan = if candidate_toau && base_has_toau {
        println!("SKIP toau: the predecessor already carries the Treasures of Aht Urhgan policy (its Aht Urhgan-era saves are the save149 format fixture)");
        vec![
            "skipped: the predecessor already carries the Treasures of Aht Urhgan policy"
                .to_owned(),
        ]
    } else if candidate_toau {
        let root = private.join("aht-urhgan");
        io(fs::create_dir(&root))?;
        toau_cases(
            &base,
            &base.join(&old.active),
            &catalog,
            Some(&candidate),
            &root,
            &proof,
            journal_max,
        )?
    } else {
        println!("SKIP toau: candidate catalog lacks the Treasures of Aht Urhgan policy");
        vec!["skipped: candidate catalog lacks the Treasures of Aht Urhgan policy".to_owned()]
    };
    let mut jobs = Vec::new();
    let pup_enabled = new.enabled.contains(&(Job::Puppetmaster as u8));
    if pup_enabled {
        let pup = private.join("jobs").join("pup");
        io(fs::create_dir(&pup))?;
        io(fs::create_dir(pup.join("pup137")))?;
        io(fs::create_dir(pup.join("ordinary")))?;
        println!("VERIFY pup: selected PUP137 entry and two cold sessions");
        pup_case(&base, &candidate, &pup.join("pup137"))?;
        println!("VERIFY pup: actual ordinary PUP main/support admission and paid consumers");
        normal_case(&base, &candidate, &pup.join("ordinary"))?;
        jobs.push(("pup".to_owned(), "passed: selected PUP137 entry/two cold sessions; actual packets17/57, paid Starter, Activate/maneuver, cold Continues".to_owned()));
        println!("PASS pup admission");
    } else {
        println!("SKIP pup: not enabled in candidate");
        jobs.push(("pup".into(), "skipped: not enabled in candidate".into()));
    }
    for s in &GATED_JOB_SCENARIOS {
        if new.enabled.contains(&(s.job as u8)) {
            let root = private.join("jobs").join(s.code);
            io(fs::create_dir(&root))?;
            println!("VERIFY {}: {}", s.code, s.what);
            job_case(&base, &candidate, &root, s)?;
            println!("PASS {} admission", s.code);
            jobs.push((s.code.into(), format!("passed: {}", s.what)));
        } else {
            println!("SKIP {}: not enabled in candidate ({})", s.code, s.what);
            jobs.push((
                s.code.into(),
                format!("skipped: not enabled in candidate (scenario: {})", s.what),
            ));
        }
    }
    require(
        manifest(
            &base,
            "predecessor",
            &predecessor_files.to_string(),
            &predecessor_areas.to_string(),
        )? == old,
        "Predecessor changed during private proof",
    )?;
    require(
        manifest(
            &candidate,
            "candidate",
            &old.sha256,
            &predecessor_files.to_string(),
        )? == new,
        "Candidate changed during private proof",
    )?;
    let formats_json = formats
        .iter()
        .map(|f| json(f))
        .collect::<Vec<_>>()
        .join(",\n    ");
    let promathia_json = promathia
        .iter()
        .map(|f| json(f))
        .collect::<Vec<_>>()
        .join(",\n    ");
    let aht_urhgan_json = aht_urhgan
        .iter()
        .map(|f| json(f))
        .collect::<Vec<_>>()
        .join(",\n    ");
    let jobs_json = jobs
        .iter()
        .map(|(c, v)| format!("{}:{}", json(c), json(v)))
        .collect::<Vec<_>>()
        .join(",\n    ");
    let report = format!(
        "{{\n  \"format\":\"ffxi-successor-private-upgrade-v1\",\n  \"predecessor_integrity\":{},\n  \"candidate_integrity\":{},\n  \"candidate\":{{\"checkpoint\":{},\"package_label\":{},\"dry_run\":{},\"areas\":{},\"enabled_jobs\":{}}},\n  \"compiled_maxima\":{{\"save\":{save_max},\"journal\":{journal_max}}},\n  \"implementation\":\"external-source-suite\",\n  \"upgrade\":\"passed-b-then-c-exact-backups-cas-replay-refusals\",\n  \"continue\":\"passed-ordinary-travel-two-cold-and-native141\",\n  \"format_fixtures\":[\n    {formats_json}\n  ],\n  \"promathia\":[\n    {promathia_json}\n  ],\n  \"aht_urhgan\":[\n    {aht_urhgan_json}\n  ],\n  \"job_admission\":{{\n    {jobs_json}\n  }},\n  \"package\":\"private-upgrade-and-continue-verified\",\n  \"human\":\"deferred\",\n  \"seconds\":{},\n  \"fixture_scope\":\"prior-earned-history and post-141 tail records domain-seeded then naturally saved; actual packets/commands after the fixture; no native quest or roadwalk claim\"\n}}\n",
        old.summary,
        new.summary,
        json(&new.checkpoint),
        json(&new.label),
        new.dry_run.to_lowercase(),
        new.areas,
        job_list(&new.enabled),
        started.elapsed().as_secs()
    );
    io(fs::write(
        proof.join("package-private-verification.json"),
        &report,
    ))?;
    println!("{report}");
    Ok(())
}
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    std::thread::Builder::new()
        .name("private-package-proof".into())
        .stack_size(16 * 1024 * 1024)
        .spawn(move || run(args))
        .map_err(|e| e.to_string())?
        .join()
        .map_err(|_| {
            "Private package verifier panicked; preserve private output for diagnosis".to_owned()
        })?
}

#[cfg(test)]
mod tests {
    use super::*;
    use world_core::other_nations::Nation;
    #[test]
    fn windurst_seed_selects_the_experiment_then_the_orb_formats() {
        let (mut nations, mut keys) = Default::default();
        let mut experiment = world_core::windurst_experiment::State::default();
        seed_windurst(&mut nations, &mut keys, &mut experiment, None).unwrap();
        assert_eq!(
            experiment.phase(),
            world_core::windurst_experiment::Phase::Reported
        );
        assert_eq!(nations.progress(Nation::Windurst).stage(), 3);
        let (mut nations, mut keys) = Default::default();
        let mut experiment = world_core::windurst_experiment::State::default();
        let mut charge = world_core::windurst_charge::State::default();
        seed_windurst(&mut nations, &mut keys, &mut experiment, Some(&mut charge)).unwrap();
        assert!(experiment.used() && charge.used());
        assert_eq!(
            charge.phase(),
            world_core::windurst_charge::Phase::AwaitingBriefing
        );
        assert_eq!(nations.progress(Nation::Windurst).stage(), 4);
        assert_eq!(keys, world_core::key_items::KeyItems::default());
    }
    #[test]
    fn every_post_141_format_has_one_fixture_and_its_production_journal() {
        let versions: Vec<_> = FORMAT_FIXTURES.iter().map(|(v, _)| *v).collect();
        // re808: save161/journal143 (re802's CWQ1) has two fixtures, the
        // Windurst chain's bytes and re806's San d'Oria/Bastok bytes.
        assert_eq!(
            versions,
            (142..=161)
                .chain([161, 162, 163, 164, 165, 166, 167])
                .collect::<Vec<_>>()
        );
        let dirs: std::collections::BTreeSet<_> = FORMAT_FIXTURES
            .iter()
            .map(|(v, t)| fixture_dir(*v, *t))
            .collect();
        assert_eq!(dirs.len(), FORMAT_FIXTURES.len(), "one directory each");
        let journal_max = source_max(JOURNAL_SOURCE, "JOURNAL_VERSION").unwrap();
        assert_eq!(source_max(SAVE_SOURCE, "SAVE_VERSION").unwrap(), 167);
        assert_eq!(
            (150..=167)
                .map(|s| expected_journal(s, journal_max))
                .collect::<Vec<_>>(),
            [
                132, 133, 134, 135, 136, 137, 138, 139, 140, 141, 142, 143, 144, 145, 146, 147,
                148, 149
            ]
        );
    }
    /// re808: the save161 fixtures' logs: the Windurst one keeps re802's
    /// bytes (44-47 zero), the San d'Oria/Bastok one uses re806's; the
    /// strings the predecessor check keys on are the decoders' own.
    #[test]
    fn save161_fixtures_hold_re802_and_re806_crystal_war_bytes() {
        let windurst = crystal_war_log(false).unwrap();
        let nations = crystal_war_log(true).unwrap();
        assert!(windurst.used() && nations.used());
        assert!(windurst.encode()[44..].iter().all(|b| *b == 0));
        assert!(nations.encode()[44..].iter().any(|b| *b != 0));
        assert_eq!(
            world_core::crystal_war::Log::decode(&nations.encode()).unwrap(),
            nations
        );
        const CRYSTAL_WAR: &str = include_str!("../../world-core/src/crystal_war.rs");
        let marker = std::str::from_utf8(RE806_CWQ1_MARKER).unwrap();
        assert!(CRYSTAL_WAR.contains(&format!("\"{marker}\"")));
        assert!(CRYSTAL_WAR.contains(&format!("\"{PRE_RE806_CWQ1_REFUSAL}\"")));
    }
}
