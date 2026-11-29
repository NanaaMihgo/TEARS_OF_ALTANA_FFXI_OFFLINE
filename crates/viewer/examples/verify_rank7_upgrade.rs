//! Private published-format, multi-world upgrade checks; no ordinary saves.
#[path = "support/stars_fixture.rs"]
mod fixture;
use std::{path::Path, sync::Arc};
use world_core::{authority::Authority, jobs::Job, nation_mission::rank_seven as rank};
use world_host::{
    identity::Profile,
    journal::{Journal, Store},
    save::{Camera, SaveStore, Snapshot},
    Host,
};
fn require(ok: bool, why: &str) -> Result<(), String> {
    if ok {
        Ok(())
    } else {
        Err(why.into())
    }
}
fn local(base: &Path, ordinal: u16) -> Result<Authority, String> {
    let (b, a, objective, loot, shop) = match ordinal {
        100 => (
            "ronfaure.bin",
            "ronfaure-mission1.area",
            Some("ronfaure-mission1.objective"),
            Some("ronfaure-mission1.loot"),
            Some("ronfaure-mission1.shop"),
        ),
        139 => ("horlais.bin", "horlais-stars.area", None, None, None),
        230 => (
            "sandoria.bin",
            "southern-sandoria-clouds.area",
            None,
            None,
            Some("southern-sandoria-equipment.shop"),
        ),
        _ => return Err("Unknown fixture area".into()),
    };
    let bundle = asset_cache::bundle::ExplorationBundle::read(&base.join(b))?;
    let area = Arc::new(asset_cache::area::read(&base.join(a))?);
    let collision = world_core::collision::CollisionWorld::new(
        bundle
            .terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
    );
    let mut authority = if let Some(o) = objective {
        Authority::new_area_with_objective(
            collision,
            glam::Vec2::ZERO,
            bundle.zone,
            area.clone(),
            Arc::new(asset_cache::area_objective::read(&base.join(o), &area)?),
        )?
    } else {
        Authority::new_area(collision, glam::Vec2::ZERO, bundle.zone, area.clone())?
    };
    authority = authority
        .with_character_storage()?
        .with_clouds_content(true)?
        .with_control_content(true)?
        .with_royal_content(true)?
        .with_stars_content(true)?
        .with_steal_content(true)?
        .with_special_content(true)?
        .with_item_use_content(true)?;
    if let Some(l) = loot {
        authority = authority.with_area_loot(Arc::new(asset_cache::area_loot::read(
            &base.join(l),
            &area,
        )?))?;
    }
    if let Some(s) = shop {
        authority = authority.with_area_shop(Arc::new(asset_cache::area_shop::read(
            &base.join(s),
            &area,
        )?))?;
    }
    Ok(authority)
}
fn run(
    tool: &Path,
    base: &Path,
    stage: &Path,
    root: &Path,
    name: &str,
) -> Result<std::process::Output, String> {
    if tool
        .file_name()
        .is_some_and(|n| n == "play-sandoria-rank8.sh")
    {
        return std::process::Command::new(tool)
            .args(["--upgrade", name])
            .env("FFXI_SAVE_DIR", root)
            .output()
            .map_err(|e| e.to_string());
    }
    std::process::Command::new(tool)
        .args([
            root.as_os_str(),
            std::ffi::OsStr::new(name),
            base.join("world-item-use.areas").as_os_str(),
            stage.join("world-rank8.areas").as_os_str(),
            stage.join("rank8.connections").as_os_str(),
        ])
        .output()
        .map_err(|e| e.to_string())
}
fn same(before: Snapshot, mut after: Snapshot) -> Result<(), String> {
    require(
        after.rank_seven.enabled() && after.rank_seven.earned_rank_points() == 0,
        "Book missing or mission reward granted",
    )?;
    for id in before.area_combat.ids() {
        require(
            before.area_combat.remaining(id) == after.area_combat.remaining(id),
            "Old enemy recovery reset",
        )?;
        require(
            before.area_motion.pose(id) == after.area_motion.pose(id),
            "Old enemy motion reset",
        )?;
    }
    after.area_identity = before.area_identity;
    after.area_combat = before.area_combat;
    after.area_motion = before.area_motion;
    after.area_objective = before.area_objective;
    after.area_loot = before.area_loot;
    after.area_shop = before.area_shop;
    after.steal_claims = before.steal_claims;
    after.rank_seven = before.rank_seven;
    require(
        before == after,
        "Upgrade changed existing character/world progress or paid resources",
    )
}
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 4 {
        return Err(
            "verify_rank7_upgrade SERVICES_PACKAGE SECRET_STAGE UPGRADE_TOOL NEW_PRIVATE_OUTPUT"
                .into(),
        );
    }
    let (base, stage, tool, out) = (
        Path::new(&args[0]),
        Path::new(&args[1]),
        Path::new(&args[2]),
        Path::new(&args[3]),
    );
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    require(
        !out.parent()
            .ok_or("Output parent")?
            .canonicalize()
            .map_err(|e| e.to_string())?
            .starts_with(repo),
        "Private profiles must be outside repository",
    )?;
    std::fs::create_dir(out).map_err(|e| e.to_string())?;
    let camera = Camera {
        yaw: 0.4,
        pitch: 0.35,
        distance: 6.,
    };
    let (mut advanced, _) = fixture::load(base, base, &base.join("horlais.bin"), Job::Warrior)?;
    advanced = advanced.with_item_use_content(true)?;
    fixture::prepare(&mut advanced, Job::Warrior)?;
    let mut original = advanced.checkpoint();
    {
        let data = original.data_mut();
        data.item_use.adopt(data.career, true)?;
    }
    require(
        original.special.begin(
            0,
            world_core::special_abilities::Ability::MightyStrikes,
            Job::Warrior,
            true,
        ),
        "Paid fixture special failed",
    )?;
    for _ in 0..37 {
        original.special.tick();
    }
    let mut records = Vec::new();
    for ordinal in [100, 139, 230] {
        let a = local(base, ordinal)?;
        let local = a.checkpoint();
        let mut cp = original.clone();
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
        cp.steal_claims =
            world_core::steal::Claims::for_population(cp.area_identity, cp.area_combat);
        let zone = a.state().area.as_ref().unwrap().binding().scene;
        let mut h = Host::diagnostic(a);
        h.restore(cp.clone())?;
        let disk = SaveStore::new(out, zone);
        h.save(&disk, camera)?;
        require(
            std::fs::read(&disk.path).map_err(|e| e.to_string())?[8..12] == 73u32.to_le_bytes(),
            "Expected released save73",
        )?;
        records.push(disk.read()?);
    }
    let profile = Profile::new("RankUpgradeTraveler".into())?;
    let mut roster = world_host::identity::CharacterEntry::load(out);
    roster.create(profile.name.clone())?;
    drop(roster);
    let store = Store::new(out, &profile)?;
    let mut j = Journal::new(&profile, records[0].clone())?;
    store.commit(None, &j)?;
    for s in &records[1..] {
        let r = j.revision();
        let incoming = j.arrive(j.active(), s.clone())?;
        j = j.travel(j.active(), incoming.clone())?;
        store.commit(Some(r), &j)?;
    }
    let records = j.visited_worlds().collect::<Vec<_>>();
    let before = std::fs::read(store.path()).map_err(|e| e.to_string())?;
    require(
        before[8..12] == 59u32.to_le_bytes(),
        "Expected released journal59",
    )?;
    let result = run(tool, base, stage, out, &profile.name)?;
    require(
        result.status.success(),
        &format!(
            "Atomic upgrade failed: {} {}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        ),
    )?;
    let updated = store.load()?.ok_or("Missing upgraded journal")?;
    require(
        updated.revision() == j.revision() + 1 && updated.world_count() == 3,
        "Not one atomic revision / lost visited world",
    )?;
    for old in &records {
        same(
            old.clone(),
            updated
                .visited_worlds()
                .find(|s| s.zone == old.zone)
                .ok_or("Lost world")?,
        )?;
    }
    require(
        updated.population_identity(rank::WEST_RONFAURE)
            != j.population_identity(rank::WEST_RONFAURE)
            && updated.population_identity(rank::HORLAIS) != j.population_identity(rank::HORLAIS),
        "Both additions were not applied",
    )?;
    let backup = store.path().with_extension(format!(
        "journeys.before-migration-r{}-{:016x}.bak",
        j.revision(),
        world_host::save::fingerprint(&before)
    ));
    require(
        std::fs::read(backup).map_err(|e| e.to_string())? == before,
        "Exact predecessor backup missing",
    )?;
    let once = std::fs::read(store.path()).map_err(|e| e.to_string())?;
    let result = run(tool, base, stage, out, &profile.name)?;
    require(
        result.status.success() && std::fs::read(store.path()).map_err(|e| e.to_string())? == once,
        "Repeated upgrade changed journal",
    )?;
    let mut entry = world_host::identity::CharacterEntry::load(out);
    let mut resumed = Host::new(
        local(base, 230)?.with_rank_seven_content(true)?,
        entry.gate(),
        SaveStore::new(out, world_core::campaign::SOUTHERN_SAN_DORIA),
    );
    resumed.continue_character(&mut entry)?;
    require(
        resumed.state().rank_seven.enabled()
            && resumed.state().rank_seven.earned_rank_points() == 0
            && resumed.state().special == updated.active().special
            && resumed.state().health == updated.active().health,
        "Normal Continue lost book or paid state",
    )?;
    require(
        std::fs::read(store.path()).map_err(|e| e.to_string())? == once,
        "Continue rewrote upgraded journal",
    )?;
    // A failure in the second transform must not publish the successful first.
    let rejected_root = out.join("rejected");
    std::fs::create_dir(&rejected_root).map_err(|e| e.to_string())?;
    let rejected = Store::new(&rejected_root, &profile)?;
    let mut reject_j = Journal::new(&profile, records[0].clone())?;
    rejected.commit(None, &reject_j)?;
    for r in &records[1..] {
        let rev = reject_j.revision();
        let incoming = reject_j.arrive(reject_j.active(), r.clone())?;
        reject_j = reject_j.travel(reject_j.active(), incoming)?;
        rejected.commit(Some(rev), &reject_j)?;
    }
    let unchanged = std::fs::read(rejected.path()).map_err(|e| e.to_string())?;
    let west = local(base, 100)?;
    let horlais = local(base, 139)?;
    let old_west = west.state().area.as_ref().unwrap();
    let old_horlais = horlais.state().area.as_ref().unwrap();
    let new_west = asset_cache::area::read(&stage.join("ronfaure-rank8.area"))?;
    let new_horlais = asset_cache::area::read(&stage.join("horlais-rank8.area"))?;
    let mut wrong_actors = new_horlais.actors().to_vec();
    wrong_actors
        .iter_mut()
        .find(|a| a.id == rank::WYVERN)
        .ok_or("Missing pet")?
        .role = world_core::area::Role::Interactable;
    let wrong_horlais = world_core::area::Definition::new_with_spawn(
        new_horlais.binding(),
        wrong_actors,
        new_horlais.spawn().ok_or("Missing private arena spawn")?,
    )?;
    let changes = [
        world_host::population_migration::Change {
            expansion: Some(world_host::population_migration::Expansion::RankSeven),
            before: old_west,
            after: &new_west,
            collision: &west.state().collision,
            objective: west.state().area_objective_def.as_deref(),
            loot: west.state().area_loot_def.as_deref(),
            shop: west.state().area_shop_def.as_deref(),
        },
        world_host::population_migration::Change {
            expansion: Some(world_host::population_migration::Expansion::RankSeven),
            before: old_horlais,
            after: &wrong_horlais,
            collision: &horlais.state().collision,
            objective: None,
            loot: None,
            shop: None,
        },
    ];
    // Full catalog is used only to reach the adoption check; malformed second
    // population must fail earlier, after a valid first in-memory transform.
    let areas = [new_west.clone(), new_horlais.clone()];
    require(
        rejected
            .upgrade_rank_seven(reject_j.revision(), &changes, &areas)
            .is_err(),
        "Accepted malformed second expansion",
    )?;
    require(
        std::fs::read(rejected.path()).map_err(|e| e.to_string())? == unchanged,
        "Later failure partially changed journal",
    )?;
    let mut unknown = records
        .iter()
        .find(|r| r.zone == rank::HORLAIS)
        .cloned()
        .ok_or("Missing old arena")?;
    unknown.area_identity ^= 1;
    unknown.steal_claims =
        world_core::steal::Claims::for_population(unknown.area_identity, unknown.area_combat);
    let unknown_profile = Profile::new("UnknownTraveler".into())?;
    let unknown_store = Store::new(&rejected_root, &unknown_profile)?;
    unknown_store.commit(None, &Journal::new(&unknown_profile, unknown.clone())?)?;
    let unknown_before = std::fs::read(unknown_store.path()).map_err(|e| e.to_string())?;
    let result = run(tool, base, stage, &rejected_root, &unknown_profile.name)?;
    require(
        !result.status.success()
            && std::fs::read(unknown_store.path()).map_err(|e| e.to_string())? == unknown_before,
        "Unknown predecessor was changed",
    )?;
    // A paid live Stars duel is not silently withdrawn or refilled by upgrade.
    advanced.restore(original.clone())?;
    let mut duel = Host::diagnostic(advanced);
    for command in [
        world_core::authority::Command::Interact,
        world_core::authority::Command::UseStarsCircle,
    ] {
        require(
            duel.receive(
                &world_core::authority::Request {
                    sequence: duel.next_sequence(),
                    command,
                }
                .encode()?,
            )?,
            &format!(
                "Private actual Stars command {command:?} failed: {:?}",
                duel.state().battlefield_entry_blocker()
            ),
        )?;
    }
    let duel_disk = SaveStore::new(&rejected_root, rank::HORLAIS);
    duel.save(&duel_disk, camera)?;
    let duel_record = duel_disk.read()?;
    require(duel_record.stars.inside(), "Private duel is not active")?;
    let duel_profile = Profile::new("DuelTraveler".into())?;
    let duel_store = Store::new(&rejected_root, &duel_profile)?;
    duel_store.commit(None, &Journal::new(&duel_profile, duel_record.clone())?)?;
    let duel_before = std::fs::read(duel_store.path()).map_err(|e| e.to_string())?;
    let result = run(tool, base, stage, &rejected_root, &duel_profile.name)?;
    require(
        !result.status.success()
            && std::fs::read(duel_store.path()).map_err(|e| e.to_string())? == duel_before,
        "Upgrade changed a paid live Stars duel",
    )?;
    println!("PASS failed second transformation, unknown predecessor and actual paid Stars duel preserve exact disk bytes");
    println!("PASS atomic rank7 upgrade: published save73/journal59, Ronfaure/Horlais/town visited, both populations plus all books in one revision, exact original backup, paid special/HP/MP/EXP/gil/inventory and prior actor motion retained; byte-idempotent retry. Private output {}",out.display());
    Ok(())
}
