//! Private native Port supply, paid CureII restart and exact upgrade checks.
use glam::{Vec2, Vec3};
use std::{path::Path, sync::Arc};
use world_core::{
    authority::{Authority, Command, Request},
    campaign::Campaign,
    collision::CollisionWorld,
    jobs::{Career, Job},
    spellbook::{Scroll, Spell},
};
use world_host::{
    identity::Profile,
    journal::{Journal, Store},
    save::{Camera, SaveStore},
    Host,
};
fn make(base: &Path, supplier: bool) -> Result<Host, String> {
    let b = asset_cache::bundle::ExplorationBundle::read(&base.join("port-sandoria-raw.bin"))?;
    let area = Arc::new(asset_cache::area::read(
        &base.join("port-sandoria-clouds.area"),
    )?);
    let collision = CollisionWorld::new(
        b.terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| b.terrain.vertices[i as usize].position)),
    );
    let mut a = Authority::new_area(collision, Vec2::ZERO, b.zone, area.clone())?
        .with_character_storage()?;
    if supplier {
        a = a.with_area_shop(Arc::new(asset_cache::area_shop::read(
            &base.join("port-sandoria-magic75.shop"),
            &area,
        )?))?;
    }
    Ok(Host::diagnostic(a))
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
fn elemental_impact(base: &Path, root: &Path) -> Result<(), String> {
    let mut h = field(base)?;
    let mut cp = h.checkpoint();
    cp.career = Career::start_campaign_encounters(Job::BlackMage, Campaign::SanDoria)?;
    {
        let cp = cp.data_mut();
        cp.career.award(
            world_core::campaign::progression()?.threshold(5).unwrap(),
            world_core::job_content::rules_for(cp.career)?,
        )
    }?;
    {
        let cp = cp.data_mut();
        cp.inventory.enable_loadout(cp.career, cp.journey)
    }?;
    {
        let cp = cp.data_mut();
        cp.real_magic.adopt(cp.career)
    }?;
    cp.inventory.add(Scroll::Water.item(), 1);
    cp.health.hp = world_core::resources::caps(cp.career).hp;
    cp.magic.mana = world_core::resources::caps(cp.career).mp;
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
        .ok_or("Missing rabbit floor")?
        .height;
    h.restore(cp.clone())?;
    if !send(&mut h, Command::LearnRealScroll(Scroll::Water))?
        || !send(&mut h, Command::Manafont)?
        || !send(&mut h, Command::SelectTarget(Some(actor)))?
        || !send(&mut h, Command::CastReal(Spell::Water))?
    {
        return Err("Native Water/Manafont acceptance failed".into());
    }
    let enemy = h
        .state()
        .practice
        .ok_or("Missing Water encounter")?
        .enemy_hp;
    let mp = h.state().magic.mana;
    for _ in 0..25 {
        h.advance(1. / 60.)?;
    }
    let store = SaveStore::new(
        &root.join("field"),
        h.state().area.as_ref().unwrap().binding().scene,
    );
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
        return Err("Native Water restart changed state".into());
    }
    for _ in 25..105 {
        next.advance(1. / 60.)?;
    }
    if next.state().practice.is_none_or(|r| {
        r.enemy_hp != enemy - world_core::campaign_magic::entry(Spell::Water).potency
    }) || next.state().magic.mana != mp
        || next.state().real_magic.event() != world_core::real_magic::Event::Hit
    {
        return Err("Native Water damage/protected-cast/resource mismatch".into());
    }
    println!("PASS native West Ronfaure Water damage30 at105 ticks after save61 restart; Manafont uses shared free-cast/interruption rules");
    Ok(())
}
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        return Err("verify_magic75 <magic package> <packaged launcher>".into());
    }
    let base = Path::new(&args[0]);
    let launcher = Path::new(&args[1])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let root = std::env::temp_dir().join(format!(
        "ffxi-magic75-native-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos()
    ));
    std::fs::create_dir(&root).map_err(|e| e.to_string())?;
    let mut old = make(base, false)?;
    let mut cp = old.checkpoint();
    cp.career = Career::start_campaign_encounters(Job::RedMage, Campaign::SanDoria)?;
    let rules = world_core::job_content::rules_for(cp.career)?;
    cp.career.award(
        world_core::campaign::progression()?.threshold(14).unwrap(),
        rules,
    )?;
    {
        let cp = cp.data_mut();
        cp.inventory.enable_loadout(cp.career, cp.journey)
    }?;
    cp.health.hp = 17;
    cp.magic.mana = world_core::resources::caps(cp.career).mp;
    cp.wallet = cp.wallet.prepare();
    old.restore(cp.clone())?;
    let save = SaveStore::new(&root, old.state().area.as_ref().unwrap().binding().scene);
    let camera = Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    };
    old.save(&save, camera)?;
    let before = save.read()?;
    let profile = Profile::new("MagicFixture".into())?;
    let store = Store::new(&root, &profile)?;
    store.commit(None, &Journal::new(&profile, before.clone())?)?;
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
    let migrated = store.load()?.ok_or("Missing upgraded journal")?;
    let mut expected = before.clone();
    {
        let expected = expected.data_mut();
        expected.real_magic.adopt(expected.career)
    }?;
    let area = asset_cache::area::read(&base.join("port-sandoria-clouds.area"))?;
    let shop = asset_cache::area_shop::read(&base.join("port-sandoria-magic75.shop"), &area)?;
    expected.area_shop = world_core::area_shop::Binding::new(&shop);
    if migrated.active() != expected {
        return Err("Magic upgrade changed progress/resources/items".into());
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
        return Err("Repeated magic upgrade rewrote journal".into());
    }
    let mut h = make(base, true)?;
    save.write(migrated.active())?;
    h.load(&save)?;
    let actor = shop.actor();
    interact(&mut h, actor)?;
    send(&mut h, Command::OpenShop(actor))?;
    let purchase = Command::BuyShop {
        actor,
        item: Scroll::CureII.item(),
        count: 1,
    };
    let bag = h.state().inventory;
    if send(&mut h, purchase)? || h.state().inventory != bag || h.state().wallet.gil() != 0 {
        return Err("Insufficient-gil scroll purchase changed state".into());
    }
    let mut cp = h.checkpoint();
    let mut wallet = cp.wallet.encode();
    wallet[16..20].copy_from_slice(&10000u32.to_le_bytes());
    cp.wallet = world_core::currency::Wallet::decode(&wallet)?;
    h.restore(cp.clone())?;
    interact(&mut h, actor)?;
    send(&mut h, Command::OpenShop(actor))?;
    if !send(&mut h, purchase)?
        || h.state().wallet.gil() != 10000 - world_core::campaign_magic::entry(Spell::CureII).buy
    {
        return Err("Ordinary scroll purchase cost mismatch".into());
    }
    send(&mut h, Command::CloseShop)?;
    send(&mut h, Command::CloseDialogue)?;
    if !send(&mut h, Command::LearnRealScroll(Scroll::CureII))?
        || h.state().inventory.count(Scroll::CureII.item()) != 0
    {
        return Err("Owned scroll learning failed".into());
    }
    let before_mp = h.state().magic.mana;
    if !send(&mut h, Command::CastReal(Spell::CureII))? || h.state().magic.mana != before_mp - 24 {
        return Err("Paid CureII cast failed".into());
    }
    for _ in 0..37 {
        h.advance(1. / 60.)?;
    }
    h.save(&save, camera)?;
    let before_restart = h.checkpoint();
    let mut resumed = make(base, true)?;
    resumed.load(&save)?;
    if resumed.checkpoint() != before_restart {
        return Err("Native midcast restart changed state".into());
    }
    for _ in 37..135 {
        resumed.advance(1. / 60.)?;
    }
    if resumed.state().health.hp != 107
        || resumed.state().magic.mana != before_mp - 24
        || resumed.state().real_magic.remaining(Spell::CureII) != 195
    {
        return Err(format!(
            "Native CureII effect/cost/recast differs HP={} MP={} recast={}",
            resumed.state().health.hp,
            resumed.state().magic.mana,
            resumed.state().real_magic.remaining(Spell::CureII)
        ));
    }
    if send(&mut resumed, Command::CastReal(Spell::CureII))? {
        return Err("CureII ignored recast".into());
    }
    resumed.save(&save, camera)?;
    let next = migrated.checkpoint(save.read()?)?;
    store.commit(Some(migrated.revision()), &next)?;
    upgrade()?;
    if store.load()?.unwrap().active() != save.read()? {
        return Err("Upgrade replay changed learned spell/effect".into());
    }
    elemental_impact(base, &root)?;
    println!("PASS actual Port approach/stock/paid purchase/scroll learning, paid CureII90HP after save61 midcast restart, recast rejection, exact backed-up upgrade/idempotence. Private fixtures {}",root.display());
    Ok(())
}
