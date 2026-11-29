//! Bounded native inventory/launcher migration check. Private fixtures only;
//! no ordinary profiles, earned leveling or route replay.
use glam::{Vec2, Vec3};
use std::{path::Path, sync::Arc};
use world_core::{
    authority::{Authority, Command, Request},
    campaign::Campaign,
    collision::CollisionWorld,
    inventory::Item,
    jobs::{Career, Job},
};
use world_host::{
    identity::Profile,
    journal::{Journal, Store},
    save::{Camera, SaveStore},
    Host,
};
fn make(base: &Path, armor: bool) -> Result<Host, String> {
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
        &base.join(if armor {
            "southern-sandoria-equipment.shop"
        } else {
            "southern-sandoria-clouds.shop"
        }),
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
fn interact(h: &mut Host, id: u32) -> Result<(), String> {
    send(h, Command::CloseDialogue)?;
    let home = h
        .state()
        .area
        .as_ref()
        .unwrap()
        .actor(id)
        .ok_or("Missing native interaction actor")?
        .home;
    let initial = h.checkpoint();
    let mut found = false;
    for radius in [1.2, 1.8, 2.2] {
        for n in 0..16 {
            let angle = n as f32 * std::f32::consts::TAU / 16.;
            let mut p = home + Vec3::new(angle.cos(), 0., angle.sin()) * radius;
            let Some(hit) = h.state().collision.ground(Vec2::new(p.x, p.z), home.y + 1.) else {
                continue;
            };
            p.y = hit.height;
            if (p.y - home.y).abs() > 1.2 || !h.state().collision.can_stand(p, 0.3) {
                continue;
            }
            let mut cp = initial.clone();
            cp.position = p;
            if h.restore(cp.clone()).is_err() {
                continue;
            }
            if world_core::interaction::Conversation::nearest(
                &h.state().collision,
                p,
                &h.state().npcs,
            )
            .is_some_and(|npc| npc.id == id)
            {
                found = true;
                break;
            }
        }
        if found {
            break;
        }
    }
    if !found {
        return Err(format!(
            "Native interaction {id:08x} lacks a supported visible approach"
        ));
    }
    if !send(h, Command::Interact)? {
        return Err(format!("Native interaction {id:08x} rejected"));
    }
    Ok(())
}
fn field(base: &Path) -> Result<Host, String> {
    let b = asset_cache::bundle::ExplorationBundle::read(&base.join("ronfaure.bin"))?;
    let a = Arc::new(asset_cache::area::read(
        &base.join("ronfaure-mission1.area"),
    )?);
    let c = CollisionWorld::new(
        b.terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| b.terrain.vertices[i as usize].position)),
    );
    let loot = Arc::new(asset_cache::area_loot::read(
        &base.join("ronfaure-mission1.loot"),
        &a,
    )?);
    Ok(Host::diagnostic(
        Authority::new_area(c, Vec2::ZERO, b.zone, a)?.with_area_loot(loot)?,
    ))
}
fn physical_hit(base: &Path, root: &Path, armored: bool) -> Result<u16, String> {
    use world_core::loadout::Slot;
    let mut h = field(base)?;
    let mut cp = h.checkpoint();
    cp.career = Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria)?;
    {
        let cp = cp.data_mut();
        cp.inventory.enable_loadout(cp.career, cp.journey)
    }?;
    cp.inventory.add(Item::OnionSword, 1);
    {
        let cp = cp.data_mut();
        cp.inventory.equip(Some(Item::OnionSword), cp.career)
    };
    if armored {
        cp.inventory.add(Item::BronzeHarness, 1);
        {
            let cp = cp.data_mut();
            cp.inventory
                .equip_slot(Slot::Body, Some(Item::BronzeHarness), cp.career)
        };
    }
    cp.health.hp = world_core::resources::caps(cp.career).hp;
    cp.magic.mana = 0;
    let actor = 0x01064007;
    cp.position = h
        .state()
        .area
        .as_ref()
        .unwrap()
        .actor(actor)
        .ok_or("Missing rabbit")?
        .home
        + Vec3::Z * 1.5;
    cp.position.y = h
        .state()
        .collision
        .ground(Vec2::new(cp.position.x, cp.position.z), cp.position.y + 1.)
        .ok_or("Missing rabbit approach floor")?
        .height;
    h.restore(cp.clone())?;
    send(&mut h, Command::SelectTarget(Some(actor)))?;
    if !send(&mut h, Command::Engage)? {
        return Err("Native field engagement rejected".into());
    }
    let initial = h.state().health.hp;
    let mut restarted = false;
    for _ in 0..240 {
        h.advance(1. / 60.)?;
        if !restarted
            && h.state()
                .practice
                .is_some_and(|r| r.enemy_swing == Some(10))
        {
            let store = SaveStore::new(root, h.state().area.as_ref().unwrap().binding().scene);
            h.save(
                &store,
                Camera {
                    yaw: 0.,
                    pitch: 0.35,
                    distance: 6.,
                },
            )?;
            let before = h.checkpoint();
            let mut next = field(base)?;
            next.load(&store)?;
            if next.checkpoint() != before {
                return Err("Armor midfight restart changed state".into());
            }
            h = next;
            restarted = true;
        }
        if h.state().health.hp < initial {
            if !restarted {
                return Err("Missing midfight restart fixture".into());
            }
            return Ok(initial - h.state().health.hp);
        }
    }
    Err("Native rabbit produced no physical impact".into())
}
fn main() -> Result<(), String> {
    use world_core::loadout::Slot;
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        return Err("verify_equipment <equipment package> <packaged launcher>".into());
    }
    let base = Path::new(&args[0]);
    let launcher = Path::new(&args[1])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let root = std::env::temp_dir().join(format!(
        "ffxi-equipment-native-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos()
    ));
    std::fs::create_dir(&root).map_err(|e| e.to_string())?;
    let mut old = make(base, false)?;
    let mut cp = old.checkpoint();
    cp.career = Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria)?;
    {
        let cp = cp.data_mut();
        cp.inventory.expand(cp.career, cp.journey)
    }?;
    cp.inventory.add(Item::OnionSword, 1);
    {
        let cp = cp.data_mut();
        cp.inventory.equip(Some(Item::OnionSword), cp.career)
    };
    cp.health.hp = 17;
    cp.magic.mana = 0;
    old.restore(cp.clone())?;
    let scene = old.state().area.as_ref().unwrap().binding().scene;
    let save = SaveStore::new(&root, scene);
    let camera = Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    };
    old.save(&save, camera)?;
    let before = save.read()?;
    let profile = Profile::new("EquipmentFixture".into())?;
    let store = Store::new(&root, &profile)?;
    let journal = Journal::new(&profile, before.clone())?;
    store.commit(None, &journal)?;
    let original = std::fs::read(store.path()).map_err(|e| e.to_string())?;
    let upgrade = || -> Result<(), String> {
        let o = std::process::Command::new(&launcher)
            .args(["--upgrade", &profile.name])
            .env("FFXI_SAVE_DIR", &root)
            .output()
            .map_err(|e| e.to_string())?;
        if !o.status.success() {
            return Err(format!(
                "Upgrade failed: {} {}",
                String::from_utf8_lossy(&o.stdout),
                String::from_utf8_lossy(&o.stderr)
            ));
        }
        Ok(())
    };
    upgrade()?;
    let migrated = store.load()?.ok_or("Missing migrated journal")?;
    let mut expected = before.clone();
    {
        let expected = expected.data_mut();
        expected
            .inventory
            .enable_loadout(expected.career, expected.journey)
    }?;
    let area = asset_cache::area::read(&base.join("southern-sandoria-clouds.area"))?;
    let shop = asset_cache::area_shop::read(&base.join("southern-sandoria-equipment.shop"), &area)?;
    expected.area_shop = world_core::area_shop::Binding::new(&shop);
    if migrated.active() != expected {
        return Err("Equipment migration changed earned state or main weapon".into());
    }
    let backup = store.path().with_extension(format!(
        "journeys.before-migration-r1-{:016x}.bak",
        world_host::save::fingerprint(&original)
    ));
    if std::fs::read(backup).map_err(|e| e.to_string())? != original {
        return Err("Missing exact backup".into());
    }
    let bytes = std::fs::read(store.path()).map_err(|e| e.to_string())?;
    upgrade()?;
    if std::fs::read(store.path()).map_err(|e| e.to_string())? != bytes {
        return Err("Repeated upgrade rewrote journal".into());
    }
    let mut h = make(base, true)?;
    save.write(migrated.active())?;
    h.load(&save)?;
    let actor = shop.actor();
    interact(&mut h, actor)?;
    send(&mut h, Command::OpenShop(actor))?;
    let purchase = Command::BuyShop {
        actor,
        item: Item::BronzeHarness,
        count: 1,
    };
    let unchanged = h.state().inventory;
    if send(&mut h, purchase)? || h.state().inventory != unchanged || h.state().wallet.gil() != 0 {
        return Err("Insufficient-gil purchase was not atomic".into());
    }
    // Private funds fixture tests the normal price/cost path, not earned pacing.
    let mut cp = h.checkpoint();
    let mut wallet = cp.wallet.encode();
    wallet[16..20].copy_from_slice(&1000u32.to_le_bytes());
    cp.wallet = world_core::currency::Wallet::decode(&wallet)?;
    h.restore(cp.clone())?;
    interact(&mut h, actor)?;
    send(&mut h, Command::OpenShop(actor))?;
    if !send(&mut h, purchase)?
        || h.state().wallet.gil()
            != 1000
                - world_core::loadout::definition(Item::BronzeHarness)
                    .unwrap()
                    .buy
    {
        return Err("Native armor purchase cost mismatch".into());
    }
    let bag = h.state().inventory;
    let gil = h.state().wallet;
    if send(&mut h, purchase)? || h.state().inventory != bag || h.state().wallet != gil {
        return Err("Duplicate ownership purchase changed state".into());
    }
    send(&mut h, Command::CloseShop)?;
    send(&mut h, Command::CloseDialogue)?;
    if !send(
        &mut h,
        Command::EquipSlot {
            slot: Slot::Body,
            item: Some(Item::BronzeHarness),
        },
    )? || h.state().inventory.loadout.defense() != 4
        || h.state().health.hp != 17
        || h.state().magic.mana != 0
    {
        return Err("Armor equip changed resources or failed DEF".into());
    }
    if send(
        &mut h,
        Command::DiscardItem {
            item: Item::BronzeHarness,
            count: 1,
            expected: 1,
        },
    )? {
        return Err("Equipped armor was discarded".into());
    }
    h.save(&save, camera)?;
    let checkpoint = h.checkpoint();
    let mut next = make(base, true)?;
    next.load(&save)?;
    if next.checkpoint() != checkpoint {
        return Err("Native armor restart changed state".into());
    }
    let updated = migrated.checkpoint(save.read()?)?;
    store.commit(Some(migrated.revision()), &updated)?;
    upgrade()?;
    if store.load()?.ok_or("Missing final journal")?.active() != save.read()? {
        return Err("Repeat upgrade changed equipped armor".into());
    }
    let bare = physical_hit(base, &root.join("bare"), false)?;
    let armored = physical_hit(base, &root.join("armored"), true)?;
    if armored >= bare || armored != world_core::loadout::physical_damage(bare, 4) {
        return Err(format!("Armor physical hit mismatch {bare}/{armored}"));
    }
    println!("PASS native Southern purchase/cost/duplicate/equip/protection/restart, exact upgrade backup/idempotence, West Ronfaure first physical hit {bare}->{armored} after midfight save60 restart; private fixtures {}",root.display());
    Ok(())
}
