//! Real packaged launcher migration against a private two-world save67 fixture.
//! This does not read normal profiles or simulate earned leveling.
use std::{path::Path, sync::Arc};
use world_core::{
    authority::Authority,
    campaign::Campaign,
    collision::CollisionWorld,
    jobs::{Career, Job},
};
use world_host::{
    identity::Profile,
    journal::{Journal, Store},
    save::{Camera, SaveStore, Snapshot},
    Host,
};
#[path = "support/population_catalog.rs"]
mod population_catalog;
fn require(ok: bool, why: &str) -> Result<(), String> {
    if ok {
        Ok(())
    } else {
        Err(why.into())
    }
}
fn make(base: &Path, town: bool) -> Result<Host, String> {
    let extended = !town && base.join("ranperre-royal-v2.area").is_file();
    let bundle = asset_cache::bundle::ExplorationBundle::read(&base.join(if town {
        "sandoria.bin"
    } else {
        "ranperre-tomb.bin"
    }))?;
    let area = Arc::new(asset_cache::area::read(&base.join(if town {
        "southern-sandoria-clouds.area"
    } else {
        if extended {
            "ranperre-royal-v2.area"
        } else {
            "ranperre-tomb.area"
        }
    }))?);
    let world = CollisionWorld::new(
        bundle
            .terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
    );
    let mut a = Authority::new_area(world, glam::Vec2::ZERO, bundle.zone, area.clone())?
        .with_character_storage()?
        .with_control_content(true)?;
    if !town {
        a = a.with_area_loot(Arc::new(asset_cache::area_loot::read(
            &base.join(if extended {
                "ranperre-royal-v2.loot"
            } else {
                "ranperre-tomb.loot"
            }),
            &area,
        )?))?;
    }
    Ok(Host::diagnostic(a))
}
fn read_bytes(p: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(p).map_err(|e| e.to_string())
}
fn run_upgrade(launcher: &Path, root: &Path, name: &str) -> Result<(), String> {
    let output = std::process::Command::new(launcher)
        .args(["--upgrade", name])
        .env("FFXI_SAVE_DIR", root)
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(format!(
            "Packaged upgrade failed: {} {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    println!("{}", String::from_utf8_lossy(&output.stdout).trim());
    Ok(())
}
fn same_old_record(before: Snapshot, mut after: Snapshot) -> Result<(), String> {
    require(
        after.royal_mission.enabled(),
        "Royal adoption omitted a visited record",
    )?;
    require(
        after.royal_mission.earned_rank_points() == 0,
        "Upgrade granted mission completion",
    )?;
    for id in before.area_combat.ids() {
        require(
            before.area_combat.remaining(id) == after.area_combat.remaining(id),
            "Old enemy respawn changed",
        )?;
        require(
            before.area_motion.pose(id) == after.area_motion.pose(id),
            "Old enemy pose changed",
        )?;
    }
    // Only these additive content bindings are permitted to change. All character
    // fields, old encounter state, poses, clocks and earned progress compare exact.
    after.area_identity = before.area_identity;
    after.area_combat = before.area_combat;
    after.area_motion = before.area_motion;
    after.area_loot = before.area_loot;
    after.royal_mission = before.royal_mission;
    require(
        after == before,
        "Upgrade changed existing character/world fields",
    )
}
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 3 {
        return Err("verify_royal_upgrade PREDECESSOR ROYAL_PACKAGE NEW_PRIVATE_OUTPUT".into());
    }
    let (base, package, root) = (
        Path::new(&args[0]),
        Path::new(&args[1]),
        Path::new(&args[2]),
    );
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if root
        .parent()
        .ok_or("Output parent")?
        .canonicalize()
        .map_err(|e| e.to_string())?
        .starts_with(&repo)
    {
        return Err("Fixture saves must be outside repository".into());
    }
    std::fs::create_dir(root).map_err(|e| e.to_string())?;
    let camera = Camera {
        yaw: 0.4,
        pitch: 0.35,
        distance: 6.,
    };
    let mut old = make(base, false)?;
    let mut cp = old.checkpoint();
    cp.career = Career::start_campaign_encounters(Job::RedMage, Campaign::SanDoria)?;
    cp.wallet = cp.wallet.prepare();
    {
        let cp = cp.data_mut();
        cp.inventory.enable_loadout(cp.career, cp.journey)
    }?;
    {
        let cp = cp.data_mut();
        cp.real_magic.adopt(cp.career)
    }?;
    {
        let cp = cp.data_mut();
        cp.real_magic.adopt_party(cp.career)
    }?;
    cp.party_battle.adopt_tiered_magic()?;
    cp.tactical = world_core::tactical::Tactical::start(cp.career)?;
    {
        let cp = cp.data_mut();
        cp.tactical.adopt_melee(cp.career, [0; 4])
    }?;
    world_core::melee_skills::project_studies(&mut cp);
    {
        let cp = cp.data_mut();
        cp.real_magic.adopt_support(cp.career)
    }?;
    {
        let cp = cp.data_mut();
        cp.tactical.abilities.adopt(cp.career, true)
    }?;
    {
        let cp = cp.data_mut();
        cp.real_magic.adopt_control(cp.career, true)
    }?;
    cp.health.hp = 17;
    cp.magic.mana = 3;
    cp.walked = 123.5;
    old.restore(cp.clone())?;
    let save = SaveStore::new(root, world_core::nation_mission::TOMB_SCENE);
    old.save(&save, camera)?;
    let tomb_before = save.read()?;
    let raw = read_bytes(&save.path)?;
    require(
        u32::from_le_bytes(raw[8..12].try_into().unwrap()) == 67,
        "Expected actual predecessor save67",
    )?;
    let profile = Profile::new("RoyalUpgradeFixture".into())?;
    let store = Store::new(root, &profile)?;
    let journal = Journal::new(&profile, tomb_before.clone())?;
    store.commit(None, &journal)?;
    let mut town = make(base, true)?;
    let town_save = SaveStore::new(root, town.state().area.as_ref().unwrap().binding().scene);
    town.save(&town_save, camera)?;
    let town_before = journal.arrive(tomb_before.clone(), town_save.read()?)?;
    let journal = journal.travel(tomb_before.clone(), town_before.clone())?;
    store.commit(Some(1), &journal)?;
    let original = read_bytes(store.path())?;
    require(
        u32::from_le_bytes(original[8..12].try_into().unwrap()) == 53,
        "Expected predecessor journal53",
    )?;
    let launcher = package
        .join("play-sandoria-royal-missions.sh")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let areas = population_catalog::areas(&package.join("world-royal.areas"))?;
    require(
        world_core::nation_mission::royal::available_in(&areas)?,
        "Incomplete packaged Royal actors",
    )?;
    run_upgrade(&launcher, root, &profile.name)?;
    let upgraded = store.load()?.ok_or("Missing upgraded journal")?;
    population_catalog::check(&upgraded, &[&package.join("world-royal.areas")])?;
    require(upgraded.world_count() == 2, "Upgrade lost visited area")?;
    same_old_record(town_before.clone(), upgraded.active())?;
    let mut successor = make(package, false)?;
    let successor_save = SaveStore::new(root, tomb_before.zone);
    successor.save(&successor_save, camera)?;
    let back = upgraded.arrive(upgraded.active(), successor_save.read()?)?;
    same_old_record(tomb_before.clone(), back)?;
    let backup = store.path().with_extension(format!(
        "journeys.before-migration-r{}-{:016x}.bak",
        journal.revision(),
        world_host::save::fingerprint(&original)
    ));
    require(
        read_bytes(&backup)? == original,
        "Exact predecessor backup missing",
    )?;
    let after = read_bytes(store.path())?;
    require(
        u32::from_le_bytes(after[8..12].try_into().unwrap()) == 54,
        "Expected upgraded journal54",
    )?;
    run_upgrade(&launcher, root, &profile.name)?;
    require(
        read_bytes(store.path())? == after,
        "Repeat upgrade changed journal bytes",
    )?;
    println!("PASS packaged save67/journal53 ->68/54; two visited populations, exact backup, no grants/refills and byte-idempotent upgrade; private fixture {}", root.display());
    Ok(())
}
