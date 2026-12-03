//! Bounded native inventory/launcher migration check. Private fixtures only;
//! no ordinary profiles, earned leveling or route replay.
use std::{path::Path, sync::Arc};
use world_core::{
    authority::{Authority, Command, Request},
    campaign::Campaign,
    collision::CollisionWorld,
    inventory::{Item, Stack},
    jobs::{Career, Job},
};
use world_host::{
    identity::Profile,
    journal::{Journal, Store},
    save::{Camera, SaveStore},
    Host,
};
fn make(base: &Path) -> Result<Host, String> {
    let bundle = asset_cache::bundle::ExplorationBundle::read(&base.join("sandoria.bin"))?;
    let area = Arc::new(asset_cache::area::read(
        &base.join("southern-sandoria-clouds.area"),
    )?);
    let collision = CollisionWorld::new(
        bundle
            .terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
    );
    let shop = Arc::new(asset_cache::area_shop::read(
        &base.join("southern-sandoria-clouds.shop"),
        &area,
    )?);
    Ok(Host::diagnostic(
        Authority::new_area(collision, glam::Vec2::ZERO, bundle.zone, area)?
            .with_character_storage()?
            .with_area_shop(shop)?,
    ))
}
fn send(host: &mut Host, command: Command) -> Result<bool, String> {
    host.receive(
        &Request {
            sequence: host.next_sequence(),
            command,
        }
        .encode()?,
    )
}
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        return Err("verify_inventory <inventory package> <packaged launcher>".into());
    }
    let base = Path::new(&args[0]);
    let launcher = Path::new(&args[1])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let root = std::env::temp_dir().join(format!(
        "ffxi-inventory-native-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos()
    ));
    std::fs::create_dir(&root).map_err(|e| e.to_string())?;
    let mut host = make(base)?;
    let mut cp = host.checkpoint();
    cp.career = Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria)?;
    cp.health.hp = 17;
    cp.magic.mana = 0;
    cp.inventory.add(Item::OnionSword, 1);
    {
        let cp = cp.data_mut();
        cp.inventory.equip(Some(Item::OnionSword), cp.career)
    };
    host.restore(cp.clone())?;
    let zone = host
        .state()
        .area
        .as_ref()
        .ok_or("Missing town")?
        .binding()
        .scene;
    let save = SaveStore::new(&root, zone);
    let camera = Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    };
    host.save(&save, camera)?;
    let before = save.read()?;
    let profile = Profile::new("InventoryFixture".into())?;
    let store = Store::new(&root, &profile)?;
    let journal = Journal::new(&profile, before.clone())?;
    store.commit(None, &journal)?;
    let original = std::fs::read(store.path()).map_err(|e| e.to_string())?;
    let upgrade = || -> Result<(), String> {
        let output = std::process::Command::new(&launcher)
            .args(["--upgrade", &profile.name])
            .env("FFXI_SAVE_DIR", &root)
            .output()
            .map_err(|e| e.to_string())?;
        if !output.status.success() {
            return Err(format!(
                "Launcher upgrade failed: {} {}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            ));
        }
        Ok(())
    };
    upgrade()?;
    let migrated = store.load()?.ok_or("Missing migrated journal")?;
    let mut expected = before.clone();
    {
        let expected = expected.data_mut();
        expected.inventory.expand(expected.career, expected.journey)
    }?;
    if migrated.active() != expected {
        return Err("Capacity migration changed earned state".into());
    }
    let backup = store.path().with_extension(format!(
        "journeys.before-migration-r1-{:016x}.bak",
        world_host::save::fingerprint(&original)
    ));
    if std::fs::read(backup).map_err(|e| e.to_string())? != original {
        return Err("Missing exact predecessor backup".into());
    }
    let bytes = std::fs::read(store.path()).map_err(|e| e.to_string())?;
    upgrade()?;
    if std::fs::read(store.path()).map_err(|e| e.to_string())? != bytes {
        return Err("Repeated upgrade rewrote progress".into());
    }
    save.write(migrated.active())?;
    host.load(&save)?;
    let mut cp = host.checkpoint();
    for weapon in world_core::equipment::all_weapons().filter(|w| {
        !matches!(w.item, Item::AshStaff | Item::BronzeSword)
            && !world_core::puppetmaster_stringing::is_weapon(w.item)
            && !world_core::progression_gear::contains(w.item)
            && world_core::family_weapons::definition(w.item).is_none()
            && !world_core::kept_gear::is_gear(w.item)
    }) {
        if cp.inventory.count(weapon.item) == 0 && !cp.inventory.add(weapon.item, 1) {
            return Err("Expanded weapon fixture overflow".into());
        }
    }
    cp.inventory.stacks[29] = Stack {
        item: Some(Item::BronzeSword),
        count: 1,
    };
    host.restore(cp.clone())?;
    if !send(&mut host, Command::EquipWeapon(Some(Item::BronzeSword)))? {
        return Err("Later-slot weapon equip rejected".into());
    }
    let before_discard = host.state().inventory;
    if send(
        &mut host,
        Command::DiscardItem {
            item: Item::BronzeSword,
            count: 1,
            expected: 1,
        },
    )? || host.state().inventory != before_discard
    {
        return Err("Equipped later-slot weapon lost protection".into());
    }
    host.save(&save, camera)?;
    let expected = host.checkpoint();
    let mut restarted = make(base)?;
    restarted.load(&save)?;
    if restarted.checkpoint() != expected || restarted.state().inventory.capacity() != 30 {
        return Err("Native restart lost later-slot equipment or character state".into());
    }
    let updated = migrated.checkpoint(save.read()?)?;
    store.commit(Some(migrated.revision()), &updated)?;
    upgrade()?;
    if store.load()?.ok_or("Missing final journal")?.active() != save.read()? {
        return Err("Repeated upgrade changed later-slot state".into());
    }
    println!("PASS native Southern San d'Oria capacity-only launcher migration, exact backup, idempotence, later-slot equip/protection and save59 restart; fixtures retained at {}", root.display());
    Ok(())
}
