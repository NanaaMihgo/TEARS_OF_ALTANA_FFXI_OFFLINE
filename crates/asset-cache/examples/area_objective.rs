//! Explicit authored plan authoring and headless cached-terrain integration.
//! Fixture poses/healing are trusted setup, not gameplay commands or rewards.
use asset_cache::{area, area_objective, bundle::ExplorationBundle};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};
use world_core::{
    area::Definition as Area,
    area_objective::{Definition, Phase},
    authority::{Authority, Command, Request},
    collision::CollisionWorld,
    jobs::{Career, Job},
    practice::Outcome,
};
use world_host::{
    save::{Camera, SaveStore},
    Host,
};

fn id(s: &str) -> Result<u32, String> {
    if let Some(hex) = s.strip_prefix("0x") {
        u32::from_str_radix(hex, 16)
    } else {
        s.parse()
    }
    .map_err(|e| format!("Invalid actor ID: {e}"))
}
fn private_parent(path: &Path) -> Result<PathBuf, String> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if parent.starts_with(repo)
        || parent
            .ancestors()
            .any(|p| p.join("FTABLE.DAT").is_file() && p.join("VTABLE.DAT").is_file())
        || std::env::var_os("FFXI_DATA_DIR")
            .and_then(|p| std::fs::canonicalize(p).ok())
            .is_some_and(|p| parent.starts_with(p))
    {
        return Err(
            "Objective output must be outside the repository and owned installation.".into(),
        );
    }
    Ok(parent)
}
fn authority(
    bundle: &ExplorationBundle,
    area: Arc<Area>,
    def: Arc<Definition>,
) -> Result<Authority, String> {
    let bounds = bundle.terrain.bounds().ok_or("Empty terrain")?;
    let center = (Vec3::from(bounds.min) + Vec3::from(bounds.max)) * 0.5;
    let world = CollisionWorld::new(
        bundle
            .terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
    );
    Authority::new_area_with_objective(world, center.xz(), bundle.zone, area, def)
}
fn send(host: &mut Host, command: Command) -> Result<(), String> {
    if host.receive(
        &Request {
            sequence: host.next_sequence(),
            command,
        }
        .encode()?,
    )? {
        Ok(())
    } else {
        Err(format!("Rejected objective integration intent {command:?}"))
    }
}
fn pose(host: &mut Host, id: u32) -> Result<(), String> {
    let home = host
        .state()
        .npcs
        .iter()
        .find(|a| a.id == id)
        .ok_or("Missing fixture actor")?
        .position;
    let mut cp = host.checkpoint();
    if cp.practice.is_some_and(|r| r.active()) {
        return Err("Fixture pose cannot move an active encounter".into());
    }
    cp.practice = None;
    cp.health.hp = world_core::resources::caps(cp.career).hp;
    for offset in [Vec2::Y, Vec2::X, Vec2::NEG_Y, Vec2::NEG_X] {
        let xz = home.xz() + offset * 1.2;
        if let Some(ground) = host.state().collision.ground(xz, home.y + 0.6) {
            cp.position = Vec3::new(xz.x, ground.height, xz.y);
            if host.restore(cp.clone()).is_ok() {
                return Ok(());
            }
        }
    }
    Err(format!("No supported clear fixture pose for {id:#010x}"))
}
fn persist(
    host: &mut Host,
    store: &SaveStore,
    name: &str,
    bundle: &ExplorationBundle,
    area: &Arc<Area>,
    def: &Arc<Definition>,
) -> Result<(), String> {
    let cp = host.checkpoint();
    host.save(
        store,
        Camera {
            yaw: 0.,
            pitch: 0.35,
            distance: 6.,
        },
    )?;
    let parent = store.path.parent().ok_or("Missing save directory")?;
    std::fs::copy(&store.path, parent.join(format!("{name}.save"))).map_err(|e| e.to_string())?;
    let saved = store.read()?;
    let mut fresh = Host::diagnostic(authority(bundle, area.clone(), def.clone())?);
    fresh.load(store)?;
    if fresh.checkpoint() != cp || fresh.state().auto_attack.is_some() || store.read()? != saved {
        return Err(format!("Objective {name} disk restart changed state/input"));
    }
    println!(
        "PASS phase={name} kills={} wins={} objective={:016x} save_bytes={} restart_exact=true",
        cp.area_objective.kills(),
        cp.progression.wins,
        cp.area_objective.identity(),
        std::fs::metadata(&store.path)
            .map_err(|e| e.to_string())?
            .len()
    );
    *host = fresh;
    Ok(())
}
fn exercise(cache: &Path, population: &Path, plan: &Path, directory: &Path) -> Result<(), String> {
    let bundle = ExplorationBundle::read(cache)?;
    let area = Arc::new(area::read(population)?);
    let def = Arc::new(area_objective::read(plan, &area)?);
    let mut host = Host::diagnostic(authority(&bundle, area.clone(), def.clone())?);
    private_parent(directory)?;
    std::fs::create_dir(directory).map_err(|e| format!("Exclusive objective output: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(directory, std::fs::Permissions::from_mode(0o700))
            .map_err(|e| e.to_string())?;
    }
    let store = SaveStore::new(directory, bundle.zone);
    let mut cp = host.checkpoint();
    cp.career = Career::start_timed(Job::Warrior)?;
    cp.magic.mana = world_core::resources::caps(cp.career).mp;
    let item = world_core::equipment::starter(Job::Warrior);
    if !cp.inventory.add(item, 1)
        || !{
            let cp = cp.data_mut();
            cp.inventory.equip(Some(item), cp.career)
        }
    {
        return Err("Cannot prepare real starting weapon".into());
    }
    host.restore(cp.clone())?;
    pose(&mut host, def.giver())?;
    send(&mut host, Command::Interact)?;
    send(&mut host, Command::Interact)?;
    if host.state().area_objective.phase() != Phase::Active {
        return Err("Plan not accepted".into());
    }
    persist(&mut host, &store, "accepted", &bundle, &area, &def)?;
    for n in 0..def.required() {
        let target = def.targets()[usize::from(n) % def.targets().len()];
        for _ in 0..world_core::area_combat::RESPAWN {
            if host.state().area_combat.available(target) {
                break;
            }
            host.advance(1. / 60.)?;
        }
        pose(&mut host, target)?;
        send(&mut host, Command::SelectTarget(Some(target)))?;
        send(&mut host, Command::Engage)?;
        for _ in 0..1200 {
            if host.state().practice.is_some_and(|r| !r.active()) {
                break;
            }
            host.advance(1. / 60.)?;
        }
        if host
            .state()
            .practice
            .is_none_or(|r| r.outcome != Outcome::Won)
            || host.state().area_objective.kills() != n + 1
        {
            return Err("Eligible victory not counted exactly once".into());
        }
        if n == 0 && def.required() > 1 {
            persist(&mut host, &store, "partial", &bundle, &area, &def)?;
        }
    }
    if host.state().area_objective.phase() != Phase::Ready {
        return Err("Plan not ready".into());
    }
    persist(&mut host, &store, "ready", &bundle, &area, &def)?;
    pose(&mut host, def.giver())?;
    let before = host.checkpoint();
    send(&mut host, Command::Interact)?;
    send(&mut host, Command::Interact)?;
    let after = host.checkpoint();
    let rules = world_core::job_content::rules_for(after.career)?;
    let total = after.career.progress(Job::Warrior, rules)?.total_xp;
    let reward = total - before.career.progress(Job::Warrior, rules)?.total_xp;
    if after.area_objective.phase() != Phase::Claimed
        || reward != def.reward()
        || after.inventory != before.inventory
        || after.health != before.health
    {
        return Err("Objective claim reward/context mismatch".into());
    }
    persist(&mut host, &store, "claimed", &bundle, &area, &def)?;
    send(&mut host, Command::Interact)?;
    send(&mut host, Command::Interact)?;
    if host.checkpoint() != after {
        return Err("Claimed objective replay changed state".into());
    }
    if def.equipment_reward() {
        send(&mut host, Command::Interact)?;
        let item = host
            .state()
            .area_equipment_offer()
            .ok_or("Missing authored equipment offer")?;
        send(&mut host, Command::ClaimAreaEquipment(item))?;
        let earned = host.checkpoint();
        let rules = world_core::job_content::rules_for(earned.career)?;
        if earned.area_objective.equipment_claimed() != Some(item)
            || earned.inventory.count(item) != 1
            || earned.inventory.weapon != after.inventory.weapon
            || earned.career.progress(Job::Warrior, rules)?.total_xp != total
        {
            return Err("Equipment reward changed resources or ownership".into());
        }
        send(&mut host, Command::CloseDialogue)?;
        send(&mut host, Command::EquipWeapon(Some(item)))?;
        persist(&mut host, &store, "equipment", &bundle, &area, &def)?;
        send(&mut host, Command::Interact)?;
        let before = host.checkpoint();
        if host.receive(
            &Request {
                sequence: host.next_sequence(),
                command: Command::ClaimAreaEquipment(item),
            }
            .encode()?,
        )? || host.checkpoint() != before
        {
            return Err("Equipment reward repeated after disk restart".into());
        }
        println!("PASS equipment={} owned=1 equipped=true restart_exact=true claim_replay=false unchanged_xp={total}", item.label());
    }
    println!("PASS scene={:016x} population={:016x} giver={:#010x} required={} reward_xp={} total_xp={} claim_replay=false source_reads=false; authored plan, trusted fixture poses/healing, no retail quest/model/renderer acceptance claimed",
        bundle.zone,area.identity(),def.giver(),def.required(),reward,total);
    Ok(())
}
/// Explicit private copied-profile acceptance. Does not read installation assets.
fn exercise_migration(
    cache: &Path,
    population: &Path,
    plan: &Path,
    directory: &Path,
) -> Result<(), String> {
    private_parent(directory)?;
    let bundle = ExplorationBundle::read(cache)?;
    let area = Arc::new(area::read(population)?);
    let def = Arc::new(area_objective::read(plan, &area)?);
    if !def.equipment_reward() {
        return Err("Migration requires an explicit equipment plan".into());
    }
    let base = Arc::new(Definition::new(
        &area,
        def.giver(),
        def.targets().to_vec(),
        def.required(),
        def.reward(),
    )?);
    let store = SaveStore::new(directory, bundle.zone);
    let mut entry = world_host::identity::CharacterEntry::load(directory);
    let mut old = Host::new(
        authority(&bundle, area.clone(), base)?,
        entry.gate(),
        store.clone(),
    );
    let camera = old.continue_character(&mut entry)?;
    let before = old.checkpoint();
    if before.area_objective.equipment_enabled() || before.area_objective.phase() != Phase::Claimed
    {
        return Err("Migration fixture must be a completed v1 plan".into());
    }
    let path = old
        .character_save_path()
        .ok_or("Missing character path")?
        .to_owned();
    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
    drop(old);
    drop(entry);
    let mut entry = world_host::identity::CharacterEntry::load(directory);
    let mut host = Host::new(
        authority(&bundle, area.clone(), def.clone())?,
        entry.gate(),
        store.clone(),
    );
    if host.continue_character(&mut entry)? != camera {
        return Err("Migration changed camera".into());
    }
    let mut expected = before.clone();
    expected.area_objective =
        before
            .area_objective
            .prepare(&def, before.progression.wins, before.career)?;
    if host.checkpoint() != expected || std::fs::read(&path).map_err(|e| e.to_string())? != bytes {
        return Err("Continue migration altered character/world state or disk".into());
    }
    host.save(&store, camera)?;
    if host.saved_record(&store)?.area_objective != expected.area_objective {
        return Err("Migrated save failed to persist explicit extension".into());
    }
    send(&mut host, Command::Interact)?;
    let item = host
        .state()
        .area_equipment_offer()
        .ok_or("Missing migrated reward")?;
    send(&mut host, Command::ClaimAreaEquipment(item))?;
    send(&mut host, Command::CloseDialogue)?;
    send(&mut host, Command::EquipWeapon(Some(item)))?;
    host.save(&store, camera)?;
    let earned = host.checkpoint();
    drop(host);
    drop(entry);
    let mut entry = world_host::identity::CharacterEntry::load(directory);
    let mut host = Host::new(authority(&bundle, area, def)?, entry.gate(), store.clone());
    if host.continue_character(&mut entry)? != camera || host.checkpoint() != earned {
        return Err("Migrated equipment disk restart changed state".into());
    }
    send(&mut host, Command::Interact)?;
    if host.receive(
        &Request {
            sequence: host.next_sequence(),
            command: Command::ClaimAreaEquipment(item),
        }
        .encode()?,
    )? || host.checkpoint() != earned
    {
        return Err("Migrated equipment was re-awarded".into());
    }
    let job = earned.career.main().ok_or("Missing migrated job")?;
    let rules = world_core::job_content::rules_for(earned.career)?;
    if earned.career.progress(job, rules)?.total_xp
        != before
            .career
            .progress(job, world_core::job_content::rules_for(before.career)?)?
            .total_xp
    {
        return Err("Migration duplicated EXP".into());
    }
    println!("PASS real_cached_migration scene={:016x} only_objective_extension_changed=true continue_disk_unchanged=true camera_exact=true reward={} owned={} equipped=true restart_exact=true claim_replay=false job_xp={}; copied fixture profile, no terrain/DAT copy or renderer acceptance claimed", bundle.zone,item.label(),earned.inventory.count(item),earned.career.progress(job,rules)?.total_xp);
    Ok(())
}
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("rebind") if args.len() == 5 => {
            let before = area::read(Path::new(&args[1]))?;
            let previous = area_objective::read(Path::new(&args[2]), &before)?;
            let after = area::read(Path::new(&args[3]))?;
            let next = previous.rebind(&after)?;
            private_parent(Path::new(&args[4]))?;
            area_objective::write(Path::new(&args[4]), &next)?;
            println!(
                "PASS objective={:016x} predecessor={:016x} population={:016x} required={} reward_xp={} terms_preserved=true",
                next.identity(), previous.identity(), after.identity(), next.required(), next.reward()
            );
            Ok(())
        }
        Some("bake" | "bake-equipment") if args.len()>=7 => {
            let area = area::read(Path::new(&args[1]))?;
            let targets = args[6..].iter().map(|s| id(s)).collect::<Result<Vec<_>,_>>()?;
            let def = Definition::new(&area,id(&args[2])?,targets,
                args[3].parse().map_err(|_| "Invalid required count")?,
                args[4].parse().map_err(|_| "Invalid reward EXP")?)?;
            let def = if args[0] == "bake-equipment" { def.with_equipment_reward()? } else { def };
            private_parent(Path::new(&args[5]))?;
            area_objective::write(Path::new(&args[5]),&def)?;
            println!("PASS objective={:016x} population={:016x} bytes={} authored=true",def.identity(),area.identity(),def.encode().len());
            Ok(())
        }
        Some("check") if args.len()==3 => {
            let area = area::read(Path::new(&args[1]))?;
            let def = area_objective::read(Path::new(&args[2]),&area)?;
            println!("PASS objective={:016x} population={:016x} required={} reward_xp={} authored=true",def.identity(),area.identity(),def.required(),def.reward());
            Ok(())
        }
        Some("exercise-migration") if args.len()==5 => exercise_migration(Path::new(&args[1]),Path::new(&args[2]),Path::new(&args[3]),Path::new(&args[4])),
        Some("exercise") if args.len()==5 => exercise(Path::new(&args[1]),Path::new(&args[2]),Path::new(&args[3]),Path::new(&args[4])),
        _ => Err("area_objective bake|bake-equipment <area> <giver-id> <required> <reward-exp> <exclusive-private-output> <target-id>... | rebind <before-area> <before-objective> <after-area> <exclusive-private-output> | check <area> <objective> | exercise|exercise-migration <scene.bin> <area> <objective> <exclusive-private-output-directory>".into()),
    }
}
