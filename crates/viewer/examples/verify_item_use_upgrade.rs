//! Private all-record timed-item adoption with an actually visited supplier.
//! Uses owned geometry and the real migration CLI; never reads ordinary saves.
#[path = "support/stars_fixture.rs"]
mod fixture;
use std::{path::Path, sync::Arc};
use world_core::{authority::Authority, jobs::Job};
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
fn make(base: &Path, stage: &Path, port: bool, after: bool) -> Result<Host, String> {
    let bundle = asset_cache::bundle::ExplorationBundle::read(&base.join(if port {
        "port-sandoria-raw.bin"
    } else {
        "ronfaure.bin"
    }))?;
    let area = Arc::new(asset_cache::area::read(&base.join(if port {
        "port-sandoria-clouds.area"
    } else {
        "ronfaure-mission1.area"
    }))?);
    let world = world_core::collision::CollisionWorld::new(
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
        .with_clouds_content(true)?
        .with_control_content(true)?
        .with_royal_content(true)?
        .with_stars_content(true)?
        .with_steal_content(true)?
        .with_special_content(true)?
        .with_item_use_content(after)?;
    if port {
        a = a.with_area_shop(Arc::new(asset_cache::area_shop::read(
            &if after {
                stage.join("port-sandoria-item-use.shop")
            } else {
                base.join("port-sandoria-party-magic.shop")
            },
            &area,
        )?))?;
    }
    Ok(Host::diagnostic(a))
}
fn prepare(base: &Path, h: &mut Host) -> Result<(), String> {
    let (mut a, _) = fixture::load(base, base, &base.join("horlais.bin"), Job::RedMage)?;
    fixture::prepare(&mut a, Job::RedMage)?;
    let mut cp = a.checkpoint();
    let old = h.checkpoint();
    let area = h.state().area.as_ref().unwrap();
    cp.area_identity = old.area_identity;
    cp.area_combat = old.area_combat;
    cp.area_motion = old.area_motion;
    cp.area_shop = old.area_shop;
    cp.area_loot = old.area_loot;
    cp.loot = old.loot;
    cp.steal_claims = world_core::steal::Claims::new(area);
    cp.position = h.state().spawn;
    let mut gil = cp.wallet.encode();
    gil[16..20].copy_from_slice(&321u32.to_le_bytes());
    cp.wallet = world_core::currency::Wallet::decode(&gil)?;
    require(
        cp.inventory
            .add(world_core::inventory::Item::InstantWarp, 1),
        "Private owned scroll fixture",
    )?;
    require(
        cp.special.begin(
            0,
            world_core::special_abilities::Ability::Chainspell,
            Job::RedMage,
            true,
        ),
        "Paid special fixture",
    )?;
    for _ in 0..19 {
        cp.special.tick();
    }
    if h.state().item_use_available {
        {
            let cp = cp.data_mut();
            cp.item_use.adopt(cp.career, true)
        }?;
    }
    h.restore(cp.clone())
}
fn same(before: Snapshot, mut after: Snapshot, port: bool) -> Result<(), String> {
    require(
        after.item_use.enabled() && !after.item_use.busy(),
        "Item adoption missing or granted a cast",
    )?;
    if port {
        after.area_shop = before.area_shop;
    }
    after.item_use = before.item_use;
    require(
        after == before,
        "Item upgrade changed earned, inventory, cooldown, resource or world state",
    )
}
fn run(root: &Path, base: &Path, stage: &Path, profile: &Profile) -> Result<(), String> {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let migrator = std::env::var_os("FFXI_PRIVATE_ITEM_MIGRATOR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| repo.join("target/release/examples/migrate_population"));
    let output = std::process::Command::new(migrator)
        .arg("adopt-item-use")
        .arg(root)
        .arg(&profile.name)
        .arg(stage.join("world-item-use.areas"))
        .arg(stage.join("stars.connections"))
        .arg(base.join("port-sandoria-party-magic.shop"))
        .arg(stage.join("port-sandoria-item-use.shop"))
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(format!(
            "Upgrade failed: {} {}",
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
        return Err("verify_item_use_upgrade STARS_PREVIEW ITEM_STAGE NEW_PRIVATE_OUTPUT".into());
    }
    let (base, stage, root) = (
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
        return Err("Private fixtures outside repository".into());
    }
    std::fs::create_dir(root).map_err(|e| e.to_string())?;
    let profile = Profile::new("ItemUpgradeFixture".into())?;
    let store = Store::new(root, &profile)?;
    let camera = Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    };
    let mut originals = Vec::new();
    for port in [true, false] {
        let mut host = make(base, stage, port, false)?;
        prepare(base, &mut host)?;
        let save = SaveStore::new(root, host.state().area.as_ref().unwrap().binding().scene);
        host.save(&save, camera)?;
        originals.push(save.read()?);
    }
    let mut journal = Journal::new(&profile, originals[0].clone())?;
    store.commit(None, &journal)?;
    let incoming = journal.arrive(journal.active(), originals[1].clone())?;
    journal = journal.travel(journal.active(), incoming.clone())?;
    store.commit(Some(1), &journal)?;
    let original = std::fs::read(store.path()).map_err(|e| e.to_string())?;
    require(
        original[8..12] == 57u32.to_le_bytes(),
        "Expected published journal57 predecessor",
    )?;
    let invalid = root.join("incomplete-pack");
    std::fs::create_dir(&invalid).map_err(|e| e.to_string())?;
    for file in std::fs::read_dir(stage).map_err(|e| e.to_string())? {
        let file = file.map_err(|e| e.to_string())?;
        if file.file_type().map_err(|e| e.to_string())?.is_file()
            && (file.path().extension().is_some_and(|s| s == "rules")
                || file.file_name() == "stars.connections"
                || file.file_name() == "port-sandoria-item-use.shop")
        {
            std::fs::copy(file.path(), invalid.join(file.file_name()))
                .map_err(|e| e.to_string())?;
        }
    }
    let catalog =
        std::fs::read_to_string(stage.join("world-item-use.areas")).map_err(|e| e.to_string())?;
    let stage_absolute = stage.canonicalize().map_err(|e| e.to_string())?;
    let catalog = catalog
        .lines()
        .map(|line| {
            if line.is_empty() || line.starts_with('#') || line == "FFXI_AREAS_V1" {
                return Ok(line.to_owned());
            }
            let mut fields = line.split('\t').map(str::to_owned).collect::<Vec<_>>();
            for field in &mut fields[1..] {
                if field != "-" {
                    *field = stage_absolute
                        .join(&*field)
                        .to_str()
                        .ok_or("UTF8 catalog path")?
                        .to_owned();
                }
            }
            Ok::<_, String>(fields.join("\t"))
        })
        .collect::<Result<Vec<_>, _>>()?
        .join("\n")
        + "\n";
    std::fs::write(
        invalid.join("world-item-use.areas"),
        catalog.replace(
            stage_absolute
                .join("port-sandoria-item-use.shop")
                .to_str()
                .ok_or("UTF8 shop path")?,
            base.canonicalize()
                .map_err(|e| e.to_string())?
                .join("port-sandoria-party-magic.shop")
                .to_str()
                .ok_or("UTF8 shop path")?,
        ),
    )
    .map_err(|e| e.to_string())?;
    require(
        run(root, base, &invalid, &profile).is_err_and(|e| e.contains("supplier")),
        "Upgrade accepted missing catalog acquisition",
    )?;
    require(
        std::fs::read(store.path()).map_err(|e| e.to_string())? == original,
        "Rejected incomplete pack changed save",
    )?;
    std::fs::write(invalid.join("world-item-use.areas"), catalog).map_err(|e| e.to_string())?;
    std::fs::write(invalid.join("item-use.rules"), b"unknown revision")
        .map_err(|e| e.to_string())?;
    require(
        run(root, base, &invalid, &profile).is_err_and(|e| e.contains("Unknown item-use pack")),
        "Upgrade accepted unknown rules",
    )?;
    require(
        std::fs::read(store.path()).map_err(|e| e.to_string())? == original,
        "Rejected unknown rules changed save",
    )?;
    run(root, base, stage, &profile)?;
    let upgraded = store.load()?.ok_or("Missing upgraded journal")?;
    require(upgraded.world_count() == 2, "Lost visited supplier/field")?;
    same(originals[1].clone(), upgraded.active(), false)?;
    let mut port = make(base, stage, true, true)?;
    let port_save = SaveStore::new(root, originals[0].clone().zone);
    port.save(&port_save, camera)?;
    let back = upgraded.arrive(upgraded.active(), port_save.read()?)?;
    same(originals[0].clone(), back, true)?;
    let current = std::fs::read(store.path()).map_err(|e| e.to_string())?;
    require(
        current[8..12] == 59u32.to_le_bytes(),
        "Timed items did not select journal59",
    )?;
    let backup = store.path().with_extension(format!(
        "journeys.before-migration-r2-{:016x}.bak",
        world_host::save::fingerprint(&original)
    ));
    require(
        std::fs::read(backup).map_err(|e| e.to_string())? == original,
        "Missing exact original journal backup",
    )?;
    run(root, base, stage, &profile)?;
    require(
        std::fs::read(store.path()).map_err(|e| e.to_string())? == current,
        "Repeated item upgrade changed bytes",
    )?;

    // Ordinary purchase path, with real source-bound vendor/geometry and costs.
    let mut merchant = make(base, stage, true, true)?;
    prepare(base, &mut merchant)?;
    let mut cp = merchant.checkpoint();
    assert!(cp
        .inventory
        .remove(world_core::inventory::Item::InstantWarp, 1));
    let home = merchant
        .state()
        .npcs
        .iter()
        .find(|n| n.id == world_core::item_use::SUPPLIER)
        .ok_or("Supplier missing")?
        .position;
    cp.position = [
        glam::Vec3::X,
        glam::Vec3::NEG_X,
        glam::Vec3::Z,
        glam::Vec3::NEG_Z,
    ]
    .into_iter()
    .find_map(|v| {
        let mut p = home + v * 1.5;
        p.y = merchant
            .state()
            .collision
            .ground(glam::Vec2::new(p.x, p.z), home.y + 1.)?
            .height;
        (merchant.state().collision.can_stand(p, 0.3)
            && merchant
                .state()
                .collision
                .segment_hit(p + glam::Vec3::Y, home + glam::Vec3::Y)
                .is_none())
        .then_some(p)
    })
    .ok_or("No clear vendor approach")?;
    merchant.restore(cp.clone())?;
    let send = |h: &mut Host, command| {
        h.receive(
            &world_core::authority::Request {
                sequence: h.next_sequence(),
                command,
            }
            .encode()?,
        )
    };
    require(
        send(&mut merchant, world_core::authority::Command::Interact)?,
        "Native supplier dialogue failed",
    )?;
    require(
        merchant
            .state()
            .shop_open_blocker(world_core::item_use::SUPPLIER)
            .is_none(),
        merchant
            .state()
            .shop_open_blocker(world_core::item_use::SUPPLIER)
            .unwrap_or(""),
    )?;
    require(
        send(
            &mut merchant,
            world_core::authority::Command::OpenShop(world_core::item_use::SUPPLIER),
        )?,
        "Native supplier open failed",
    )?;
    let before = merchant.checkpoint();
    require(
        send(
            &mut merchant,
            world_core::authority::Command::BuyShop {
                actor: world_core::item_use::SUPPLIER,
                item: world_core::inventory::Item::InstantWarp,
                count: 1,
            },
        )?,
        "Ordinary Warp purchase failed",
    )?;
    require(
        merchant
            .state()
            .inventory
            .count(world_core::inventory::Item::InstantWarp)
            == 1
            && merchant.state().wallet.gil() == before.wallet.gil() - 100,
        "Wrong Warp purchase cost",
    )?;
    let paid = merchant.checkpoint();
    require(
        !send(
            &mut merchant,
            world_core::authority::Command::BuyShop {
                actor: world_core::item_use::SUPPLIER,
                item: world_core::inventory::Item::InstantWarp,
                count: 1,
            },
        )?,
        "Rare Warp duplicate purchase succeeded",
    )?;
    require(
        !send(
            &mut merchant,
            world_core::authority::Command::SellShop {
                actor: world_core::item_use::SUPPLIER,
                item: world_core::inventory::Item::InstantWarp,
                count: 1,
            },
        )?,
        "Offline Warp supplier allowed resale",
    )?;
    require(
        merchant.checkpoint() == paid,
        "Failed trade changed paid state",
    )?;
    println!("PASS native two-world timed-item upgrade: visited31->32 supplier, all records adopted, no grants/refills/cooldown resets, exact backup, journal57->59 and byte-idempotence; private root {}",root.display());
    Ok(())
}
