//! Native private-fixture party magic, actual Port shop and migration checks.
use glam::{Vec2, Vec3};
use std::{path::Path, sync::Arc};
use world_core::{
    authority::{Authority, Command, Request},
    campaign::Campaign,
    collision::CollisionWorld,
    jobs::{Career, Job},
    party::Member,
    party_battle::{Order, State as PartyBattle},
    spellbook::{Scroll, Spell},
};
use world_host::{
    identity::Profile,
    journal::{Journal, Store},
    save::{Camera, SaveStore},
    Host,
};
fn make(base: &Path, new: bool) -> Result<Host, String> {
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
    {
        a = a.with_area_shop(Arc::new(asset_cache::area_shop::read(
            &base.join(if new {
                "port-sandoria-party-magic.shop"
            } else {
                "port-sandoria-magic75.shop"
            }),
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

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        return Err("verify_party_magic <party-magic package> <packaged launcher>".into());
    }
    let base = Path::new(&args[0]);
    let launcher = Path::new(&args[1])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let root = std::env::temp_dir().join(format!(
        "ffxi-party-magic-native-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos()
    ));
    std::fs::create_dir(&root).map_err(|e| e.to_string())?;
    let mut h = make(base, false)?;
    let mut cp = h.checkpoint();
    cp.career = Career::start_campaign_encounters(Job::WhiteMage, Campaign::SanDoria)?;
    {
        let cp = cp.data_mut();
        cp.career.award(
            world_core::campaign::progression()?.threshold(50).unwrap(),
            world_core::job_content::rules_for(cp.career)?,
        )
    }?;
    cp.career.recruit_companion(Member::SanDoriaHealer)?;
    for m in [Member::SanDoriaGuardian, Member::SanDoriaHealer] {
        cp.career.recruit_companion(m)?;
        cp.career.invite_companion(m)?;
    }
    cp.party_battle = PartyBattle::adopt(cp.career)?;
    cp.party_battle.set_order(Order::Hold);
    {
        let cp = cp.data_mut();
        cp.real_magic.adopt(cp.career)
    }?;
    {
        let cp = cp.data_mut();
        cp.inventory.enable_loadout(cp.career, cp.journey)
    }?;
    cp.inventory.add(Scroll::CureII.item(), 1);
    {
        let cp = cp.data_mut();
        cp.real_magic.learn_scroll(
            &mut cp.career,
            &mut cp.inventory,
            Scroll::CureII,
            cp.journey,
        )
    }?;
    cp.magic.mana = world_core::resources::caps(cp.career).mp;
    cp.health.hp = 40;
    cp.wallet = cp.wallet.prepare();
    let mut wallet = cp.wallet.encode();
    wallet[16..20].copy_from_slice(&10000u32.to_le_bytes());
    cp.wallet = world_core::currency::Wallet::decode(&wallet)?;
    h.restore(cp.clone())?;
    h.advance(1. / 60.)?;
    let camera = Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    };
    let save = SaveStore::new(&root, h.state().area.as_ref().unwrap().binding().scene);
    h.save(&save, camera)?;
    let before = save.read()?;
    let profile = Profile::new("PartyFixture".into())?;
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
        expected.real_magic.adopt_party(expected.career)
    }?;
    expected.party_battle.adopt_shared_spells()?;
    let area = asset_cache::area::read(&base.join("port-sandoria-clouds.area"))?;
    let shop = asset_cache::area_shop::read(&base.join("port-sandoria-party-magic.shop"), &area)?;
    expected.area_shop = world_core::area_shop::Binding::new(&shop);
    if migrated.active() != expected {
        return Err("Party magic upgrade changed earned state/resources/party".into());
    }
    let backup = store.path().with_extension(format!(
        "journeys.before-migration-r1-{:016x}.bak",
        world_host::save::fingerprint(&original)
    ));
    if std::fs::read(backup).map_err(|e| e.to_string())? != original {
        return Err("Missing exact migration backup".into());
    }
    let bytes = std::fs::read(store.path()).map_err(|e| e.to_string())?;
    upgrade()?;
    if std::fs::read(store.path()).map_err(|e| e.to_string())? != bytes {
        return Err("Repeated upgrade changed bytes".into());
    }
    save.write(migrated.active())?;
    h = make(base, true)?;
    h.load(&save)?;
    interact(&mut h, shop.actor())?;
    send(&mut h, Command::OpenShop(shop.actor()))?;
    for s in [Scroll::Curaga, Scroll::Raise] {
        if !send(
            &mut h,
            Command::BuyShop {
                actor: shop.actor(),
                item: s.item(),
                count: 1,
            },
        )? {
            return Err("Party scroll purchase rejected".into());
        }
    }
    if h.state().wallet.gil() != 2600 {
        return Err("Party scroll purchase cost mismatch".into());
    }
    send(&mut h, Command::CloseShop)?;
    send(&mut h, Command::CloseDialogue)?;
    for s in [Scroll::Curaga, Scroll::Raise] {
        if !send(&mut h, Command::LearnRealScroll(s))? || h.state().inventory.count(s.item()) != 0 {
            return Err("Owned party scroll learning failed".into());
        }
    }
    let initial = h.checkpoint();
    let mut cp = initial.clone();
    for m in [Member::SanDoriaGuardian, Member::SanDoriaHealer] {
        let max = cp.party_battle.member_caps(m).hp;
        cp.party_battle.hurt(m, max - 20);
    }
    h.restore(cp.clone())?;
    let mp = h.state().magic.mana;
    if !send(
        &mut h,
        Command::CastFriendly {
            spell: Spell::CureII,
            member: Some(Member::SanDoriaGuardian),
        },
    )? {
        return Err(format!(
            "Native friendly CureII rejected {:?}",
            h.state()
                .real_spell_blocker_for(Spell::CureII, Some(Member::SanDoriaGuardian))
        ));
    }
    for _ in 0..135 {
        h.advance(1. / 60.)?;
    }
    if h.state().party_battle.actor(Member::SanDoriaGuardian).hp != 110
        || h.state().health.hp != 40
        || h.state().magic.mana != mp - 24
    {
        return Err("Native friendly CureII effect/target/cost mismatch".into());
    }
    if !send(
        &mut h,
        Command::CastFriendly {
            spell: Spell::Curaga,
            member: None,
        },
    )? {
        return Err("Native Curaga rejected".into());
    }
    for _ in 0..37 {
        h.advance(1. / 60.)?;
    }
    h.save(&save, camera)?;
    let check = h.checkpoint();
    let mut resumed = make(base, true)?;
    resumed.load(&save)?;
    if resumed.checkpoint() != check {
        return Err("Curaga restart changed state".into());
    }
    for _ in 37..270 {
        resumed.advance(1. / 60.)?;
    }
    if resumed.state().health.hp != 130
        || resumed
            .state()
            .party_battle
            .actor(Member::SanDoriaHealer)
            .hp
            != 110
        || resumed.state().magic.mana != mp - 84
    {
        return Err("Native Curaga effect/cost mismatch".into());
    }
    // Separate advanced-state branch checks Raise without a synthetic resource refill.
    let mut raised = make(base, true)?;
    let mut cp = initial.clone();
    cp.party_battle.hurt(Member::SanDoriaHealer, u16::MAX);
    raised.restore(cp.clone())?;
    if !send(
        &mut raised,
        Command::CastFriendly {
            spell: Spell::Raise,
            member: Some(Member::SanDoriaHealer),
        },
    )? {
        return Err(format!(
            "Native Raise rejected {:?}",
            raised
                .state()
                .real_spell_blocker_for(Spell::Raise, Some(Member::SanDoriaHealer))
        ));
    }
    for _ in 0..37 {
        raised.advance(1. / 60.)?;
    }
    raised.save(&save, camera)?;
    let check = raised.checkpoint();
    let mut next = make(base, true)?;
    next.load(&save)?;
    if next.checkpoint() != check {
        return Err("Raise restart changed state".into());
    }
    for _ in 37..900 {
        next.advance(1. / 60.)?;
    }
    let m = Member::SanDoriaHealer;
    let actor = next.state().party_battle.actor(m);
    if (actor.hp, actor.mp, actor.tp) != (1, 0, 0)
        || next.state().party_battle.weakness_ticks(m) != 18000
        || next.state().magic.mana != mp - 150
    {
        return Err("Native Raise effect/weakness/cost mismatch".into());
    }
    next.save(&save, camera)?;
    let check = next.checkpoint();
    let mut after = make(base, true)?;
    after.load(&save)?;
    if after.checkpoint() != check {
        return Err("Weakness restart changed state".into());
    }
    let journal = migrated.checkpoint(save.read()?)?;
    store.commit(Some(migrated.revision()), &journal)?;
    let bytes = std::fs::read(store.path()).map_err(|e| e.to_string())?;
    upgrade()?;
    if std::fs::read(store.path()).map_err(|e| e.to_string())? != bytes {
        return Err("Upgrade replay reset weakness/resources".into());
    }
    println!("PASS actual Port31-offer stock/purchases/learning, friendly CureII90HP, Curaga area heal after save62 restart, Raise after15s with1HP/zeroMP-TP/300s weakness and exact restart, original backup/idempotence. Private fixtures {}",root.display());
    Ok(())
}
