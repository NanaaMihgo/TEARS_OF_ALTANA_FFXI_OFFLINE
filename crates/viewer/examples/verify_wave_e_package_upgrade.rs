//! Isolated portable-package proof. Never accepts an existing profile directory.
//! Old eligibility/history uses the existing published Stars fixture; PUP history
//! below is an explicitly seeded prior-save domain fixture, not ordinary PUP
//! selection, earned quests or a native source victory. Admission/aims after the
//! fixture are actual authority commands. No save version/header is rewritten.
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
        if catalog
            .file_name()
            .is_some_and(|n| n == "world-wave-e.areas")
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
        .with_kazham_services(&areas)?,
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
fn upgrade_case(base: &Path, candidate: &Path, root: &Path, proof: &Path) -> Result<(), String> {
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
        let a = load(&base.join("world-rankten.areas"), ordinal, None)?;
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
    let mut h = cold(root, &e, 106, WorldSelection::ordinary(active.zone))?;
    require(
        h.checkpoint().career == active.career
            && h.checkpoint().inventory == active.inventory
            && h.checkpoint().health == active.health,
        "Cold Continue refilled/shared mutation",
    )?;
    let a = load(&e, 230, None)?;
    let scene = a.state().area.as_ref().unwrap().binding().scene;
    h.travel(a, SaveStore::new(root, scene), camera())?;
    h.save(&SaveStore::new(root, scene), camera())?;
    let expected = Box::new(h.checkpoint());
    let resumed = cold(root, &e, 230, WorldSelection::ordinary(scene))?;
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
    let catalog = candidate.join("world-wave-e.areas");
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
    let catalog = candidate.join("world-wave-e.areas");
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
    let catalog = candidate.join("world-wave-e.areas");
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

const MANIFEST_CHECK: &str = r#"
import hashlib,json,os,pathlib,sys
root=pathlib.Path(sys.argv[1]).resolve(strict=True)
m=json.loads((root/'manifest.json').read_text());rows=m['files'];names=set()
if m.get('checkpoint')=='sandoria-rankten-candidate-v63-complete-magic':
 if len(rows)!=903 or m.get('areas')!=84 or hashlib.sha256((root/'manifest.json').read_bytes()).hexdigest()!='6c3f029699bd200f8dfcf7eba7a66408af75431abef7f1dff9bd385902fb2440':raise ValueError('unexpected v63 census/digest')
elif m.get('checkpoint')!='wave-e-source-candidate':raise ValueError('unknown package checkpoint')
for r in rows:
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
 if p.stat().st_size!=r['bytes'] or h.hexdigest()!=r['sha256']:raise ValueError('payload hash mismatch')
print(json.dumps({'files':len(rows),'manifest_sha256':hashlib.sha256((root/'manifest.json').read_bytes()).hexdigest(),'exact_tree':'passed'}))
"#;
fn manifest(root: &Path) -> Result<String, String> {
    let result = Process::new("python3")
        .args(["-I", "-c", MANIFEST_CHECK])
        .arg(root)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    require(
        result.status.success(),
        &format!(
            "Exact package manifest failed: {}",
            String::from_utf8_lossy(&result.stderr)
        ),
    )?;
    String::from_utf8(result.stdout)
        .map(|s| s.trim().to_owned())
        .map_err(|e| e.to_string())
}
fn run(args: Vec<String>) -> Result<(), String> {
    require(args.len()==4,"verify_wave_e_package_upgrade V63_DIR CANDIDATE_DIR NEW_PRIVATE_PROFILE_ROOT NEW_PROOF_DIR")?;
    let base = io(Path::new(&args[0]).canonicalize())?;
    let candidate = io(Path::new(&args[1]).canonicalize())?;
    let private = PathBuf::from(&args[2]);
    let proof = PathBuf::from(&args[3]);
    require(base != candidate, "Predecessor/candidate must differ")?;
    // Verify before creating private profiles. No inherited ambient save root.
    require(
        !private.exists()
            && !private.is_symlink()
            && !proof.exists()
            && !proof.is_symlink()
            && private != proof
            && !proof.starts_with(&private)
            && !private.starts_with(&proof),
        "Both output roots must be distinct, fresh and separate",
    )?;
    require(
        base.join("world-rankten.areas").is_file(),
        "Retained v63 predecessor catalog missing",
    )?;
    let old_integrity = manifest(&base)?;
    let integrity = manifest(&candidate)?;
    exclusive(&private, true)?;
    exclusive(&proof, false)?;
    for name in ["migration", "pup137", "native141"] {
        io(fs::create_dir(private.join(name)))?;
    }
    println!("VERIFY explicit B/C upgrades, replay, refusal and ordinary Continue");
    upgrade_case(&base, &candidate, &private.join("migration"), &proof)?;
    println!("VERIFY selected PUP137 entry and two cold sessions");
    pup_case(&base, &candidate, &private.join("pup137"))?;
    println!("VERIFY native141 full remaining paid aim");
    native141_case(&base, &candidate, &private.join("native141"))?;
    let normal = if world_core::job_access::enabled(Job::Puppetmaster) {
        let ordinary = private.join("ordinary");
        io(fs::create_dir(&ordinary))?;
        println!("VERIFY actual ordinary PUP main/support admission and paid consumers");
        normal_case(&base, &candidate, &ordinary)?;
        "passed_actual_content_loaded_packets17_57_and_cold_continues"
    } else {
        "not_run_gated"
    };
    require(
        manifest(&base)? == old_integrity,
        "Predecessor changed during private proof",
    )?;
    require(
        manifest(&candidate)? == integrity,
        "Candidate changed during private proof",
    )?;
    let report=format!("{{\n  \"format\":\"ffxi-wave-e-private-upgrade-v1\",\n  \"candidate_integrity\":{integrity},\n  \"implementation\":\"external-source-suite\",\n  \"assets\":\"actual-shared-loader-decodes24\",\n  \"upgrade\":\"passed-b-then-c-exact-backups-cas-replay-refusals\",\n  \"continue\":\"passed-ordinary-travel-two-cold-and-labelled137-141\",\n  \"native\":\"separate-parent-ScenePet-report\",\n  \"normal_pup_admission\":{},\n  \"package\":\"private-upgrade-and-continue-verified\",\n  \"human\":\"deferred\",\n  \"fixture_scope\":\"prior-earned-history-and-PUP-source-witness-domain-seeded; actual-entry-pending-and-release; no-native-quest-or-roadwalk-claim\"\n}}\n",json(normal));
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
