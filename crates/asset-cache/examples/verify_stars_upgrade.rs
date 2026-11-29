//! Packaged Stars upgrade against five private owned-world records. No grinding
//! or ordinary profiles; verifies exact earned state, backups and repeat safety.
use std::{path::Path, sync::Arc};
use world_core::{
    authority::Authority,
    jobs::{Career, Job},
};
use world_host::{
    identity::Profile,
    journal::{Journal, Store},
    save::{Camera, SaveStore, Snapshot},
    Host,
};

const WORLDS: [(&str, &str, &str); 5] = [
    (
        "beadeaux-play.bin",
        "beadeaux-magicite.area",
        "beadeaux-stars.area",
    ),
    (
        "oztroja-play.bin",
        "oztroja-crests.area",
        "oztroja-stars.area",
    ),
    (
        "waughroon-play.bin",
        "waughroon.area",
        "waughroon-stars.area",
    ),
    ("balga-play.bin", "balga.area", "balga-stars.area"),
    (
        "sandoria.bin",
        "southern-sandoria-clouds.area",
        "southern-sandoria-clouds.area",
    ),
];
fn require(ok: bool, why: &str) -> Result<(), String> {
    if ok {
        Ok(())
    } else {
        Err(why.into())
    }
}
fn make(base: &Path, index: usize, after: bool) -> Result<Host, String> {
    let (bundle, before, next) = WORLDS[index];
    let bundle = asset_cache::bundle::ExplorationBundle::read(&base.join(bundle))?;
    let area = Arc::new(asset_cache::area::read(&base.join(if after {
        next
    } else {
        before
    }))?);
    let collision = world_core::collision::CollisionWorld::new(
        bundle
            .terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
    );
    let a = Authority::new_area(collision, glam::Vec2::ZERO, bundle.zone, area)?
        .with_character_storage()?
        .with_clouds_content(true)?
        .with_control_content(true)?
        .with_royal_content(true)?
        .with_special_content(true)?
        .with_stars_content(after)?
        .with_steal_content(after)?;
    Ok(Host::diagnostic(a))
}
fn fixture(h: &mut Host) -> Result<(), String> {
    let mut c = h.checkpoint();
    c.career =
        Career::start_campaign_encounters(Job::RedMage, world_core::campaign::Campaign::SanDoria)?;
    {
        let c = c.data_mut();
        c.career.award(
            world_core::campaign::progression()?
                .threshold(50)
                .ok_or("Level50 fixture")?,
            world_core::job_content::rules_for(c.career)?,
        )
    }?;
    c.wallet = c.wallet.prepare();
    let mut gil = c.wallet.encode();
    gil[16..20].copy_from_slice(&321u32.to_le_bytes());
    c.wallet = world_core::currency::Wallet::decode(&gil)?;
    {
        let c = c.data_mut();
        c.inventory.enable_loadout(c.career, c.journey)
    }?;
    require(
        c.inventory.add(world_core::inventory::Item::BatWing, 2),
        "Private inventory fixture",
    )?;
    {
        let c = c.data_mut();
        c.real_magic.adopt(c.career)
    }?;
    {
        let c = c.data_mut();
        c.real_magic.adopt_party(c.career)
    }?;
    c.party_battle.adopt_tiered_magic()?;
    c.tactical = world_core::tactical::Tactical::start(c.career)?;
    {
        let c = c.data_mut();
        c.tactical.adopt_melee(c.career, [0; 4])
    }?;
    world_core::melee_skills::project_studies(&mut c);
    {
        let c = c.data_mut();
        c.real_magic.adopt_support(c.career)
    }?;
    {
        let c = c.data_mut();
        c.tactical.abilities.adopt(c.career, true)
    }?;
    {
        let c = c.data_mut();
        c.real_magic.adopt_control(c.career, true)
    }?;
    c.royal_mission.adopt(true, true)?;
    {
        let c = c.data_mut();
        c.special.adopt(c.career, true)
    }?;
    require(
        c.special.begin(
            0,
            world_core::special_abilities::Ability::Chainspell,
            Job::RedMage,
            true,
        ),
        "Paid special fixture",
    )?;
    for _ in 0..37 {
        c.special.tick();
    }
    c.health.hp = 23;
    c.magic.mana = 7;
    c.walked = 321.75;
    h.restore(c.clone())
}
fn same(before: Snapshot, mut after: Snapshot) -> Result<(), String> {
    require(
        after.stars.enabled() && after.steal.enabled(),
        "Omitted a visited record's Stars/Steal adoption",
    )?;
    for id in before.area_combat.ids() {
        require(
            before.area_combat.remaining(id) == after.area_combat.remaining(id),
            "Old enemy recovery changed",
        )?;
        require(
            before.area_motion.pose(id) == after.area_motion.pose(id),
            "Old enemy pose changed",
        )?;
    }
    after.area_identity = before.area_identity;
    after.area_combat = before.area_combat;
    after.area_motion = before.area_motion;
    after.stars = before.stars;
    after.steal = before.steal;
    after.steal_claims = before.steal_claims;
    require(
        after == before,
        "Upgrade changed pre-existing character/world state",
    )
}
fn run(launcher: &Path, root: &Path, name: &str) -> Result<(), String> {
    let output = std::process::Command::new(launcher)
        .args(["--upgrade", name])
        .env("FFXI_SAVE_DIR", root)
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(format!(
            "Packaged Stars upgrade: {} {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    println!("{}", String::from_utf8_lossy(&output.stdout).trim());
    Ok(())
}
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 3 {
        return Err("verify_stars_upgrade SPECIAL_PACKAGE STARS_PREVIEW NEW_PRIVATE_OUTPUT".into());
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
        .starts_with(repo)
    {
        return Err("Private fixture saves must remain outside repository".into());
    }
    std::fs::create_dir(root).map_err(|e| e.to_string())?;
    let profile = Profile::new("StarsUpgradeFixture".into())?;
    let store = Store::new(root, &profile)?;
    let camera = Camera {
        yaw: 0.4,
        pitch: 0.35,
        distance: 6.,
    };
    let mut records = Vec::new();
    for index in 0..WORLDS.len() {
        let mut host = make(base, index, false)?;
        fixture(&mut host)?;
        let disk = SaveStore::new(root, host.state().area.as_ref().unwrap().binding().scene);
        host.save(&disk, camera)?;
        let s = disk.read()?;
        require(
            u32::from_le_bytes(
                std::fs::read(&disk.path).map_err(|e| e.to_string())?[8..12]
                    .try_into()
                    .unwrap(),
            ) == 71,
            "Expected predecessor save71",
        )?;
        records.push(s);
    }
    let mut journal = Journal::new(&profile, records[0].clone())?;
    store.commit(None, &journal)?;
    for r in &records[1..] {
        let incoming = journal.arrive(journal.active(), r.clone())?;
        let expected = journal.revision();
        journal = journal.travel(journal.active(), incoming.clone())?;
        store.commit(Some(expected), &journal)?;
    }
    let original = std::fs::read(store.path()).map_err(|e| e.to_string())?;
    require(
        u32::from_le_bytes(original[8..12].try_into().unwrap()) == 57,
        "Expected predecessor journal57",
    )?;
    let launcher = package
        .join("play-sandoria-stars-preview.sh")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    run(&launcher, root, &profile.name)?;
    let upgraded = store.load()?.ok_or("Missing upgraded journal")?;
    require(upgraded.world_count() == 5, "Upgrade lost a visited area")?;
    same(records.last().unwrap().clone(), upgraded.active())?;
    for (index, old) in records.iter().enumerate().take(4) {
        let mut host = make(package, index, true)?;
        let disk = SaveStore::new(root, old.zone);
        host.save(&disk, camera)?;
        let back = upgraded.arrive(upgraded.active(), disk.read()?)?;
        same(old.clone(), back)?;
    }
    let backup = store.path().with_extension(format!(
        "journeys.before-migration-r{}-{:016x}.bak",
        journal.revision(),
        world_host::save::fingerprint(&original)
    ));
    require(
        std::fs::read(backup).map_err(|e| e.to_string())? == original,
        "Exact pre-upgrade backup missing",
    )?;
    let once = std::fs::read(store.path()).map_err(|e| e.to_string())?;
    run(&launcher, root, &profile.name)?;
    require(
        std::fs::read(store.path()).map_err(|e| e.to_string())? == once,
        "Repeated upgrade changed journal",
    )?;
    println!("PASS packaged Stars upgrade: five owned-world save71/journal57 records; all four additive populations, exact initial backup, paid Chainspell/HP/MP/EXP/gil/inventory retention and byte-idempotent retry; private output {}", root.display());
    Ok(())
}
