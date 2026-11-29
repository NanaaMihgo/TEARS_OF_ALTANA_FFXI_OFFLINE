//! Native support acquisition, party effects and exact migration. Private fixtures.
use glam::{Vec2, Vec3};
use std::{path::Path, sync::Arc};
use world_core::authority::{Command, Request};
use world_core::{
    authority::Authority,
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
    let b = asset_cache::bundle::ExplorationBundle::read(&base.join("mhaura-raw.bin"))?;
    let area = Arc::new(asset_cache::area::read(&base.join("mhaura-clouds.area"))?);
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
    if new {
        a = a.with_area_shop(Arc::new(asset_cache::area_shop::read(
            &base.join("mhaura-support-magic.shop"),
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

fn advance(h: &mut Host, ticks: u32) -> Result<(), String> {
    for _ in 0..ticks {
        h.advance(1. / 60.)?;
    }
    Ok(())
}
fn require(value: bool, message: &str) -> Result<(), String> {
    if value {
        Ok(())
    } else {
        Err(message.into())
    }
}
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        return Err("verify_support_magic <package> <launcher>".into());
    }
    let base = Path::new(&args[0]);
    let launcher = Path::new(&args[1])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let root = std::env::temp_dir().join(format!(
        "ffxi-support-native-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos()
    ));
    std::fs::create_dir(&root).map_err(|e| e.to_string())?;
    let mut h = make(base, false)?;
    let mut cp = h.checkpoint();
    cp.career = Career::start_campaign_encounters(Job::RedMage, Campaign::SanDoria)?;
    {
        let cp = cp.data_mut();
        cp.career.award(
            world_core::campaign::progression()?.threshold(50).unwrap(),
            world_core::job_content::rules_for(cp.career)?,
        )
    }?;
    for m in [Member::SanDoriaHealer, Member::SanDoriaGuardian] {
        cp.career.recruit_companion(m)?;
        cp.career.invite_companion(m)?;
    }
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
    cp.party_battle = PartyBattle::adopt(cp.career)?;
    cp.party_battle.adopt_tiered_magic()?;
    cp.party_battle.set_order(Order::Hold);
    cp.tactical = world_core::tactical::Tactical::start(cp.career)?;
    {
        let cp = cp.data_mut();
        cp.tactical.adopt_melee(cp.career, [0; 4])
    }?;
    world_core::melee_skills::project_studies(&mut cp);
    cp.health.hp = 100;
    cp.magic.mana = world_core::resources::caps(cp.career).mp;
    // Private advanced correctness fixture: money/level are not earned-session proof.
    let mut money = cp.wallet.prepare().encode();
    money[16..20].copy_from_slice(&100000u32.to_le_bytes());
    cp.wallet = world_core::currency::Wallet::decode(&money)?;
    h.restore(cp.clone())?;
    advance(&mut h, 1)?;
    let camera = Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    };
    let save = SaveStore::new(&root, world_core::support_magic::MHAURA);
    h.save(&save, camera)?;
    let before = save.read()?;
    let profile = Profile::new("SupportFixture".into())?;
    let store = Store::new(&root, &profile)?;
    store.commit(None, &Journal::new(&profile, before.clone())?)?;
    let original = std::fs::read(store.path()).map_err(|e| e.to_string())?;
    require(
        original[8..12] == 50u32.to_le_bytes(),
        "Not predecessor journal50",
    )?;
    let upgrade = |name: &str| -> Result<(), String> {
        let o = std::process::Command::new(&launcher)
            .args(["--upgrade", name])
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
    upgrade(&profile.name)?;
    let migrated = store.load()?.ok_or("Missing migrated journal")?;
    let mut expected = before.clone();
    {
        let expected = expected.data_mut();
        expected.real_magic.adopt_support(expected.career)
    }?;
    let area = asset_cache::area::read(&base.join("mhaura-clouds.area"))?;
    let shop = asset_cache::area_shop::read(&base.join("mhaura-support-magic.shop"), &area)?;
    expected.area_shop = world_core::area_shop::Binding::new(&shop);
    require(
        migrated.active() == expected,
        "Migration changed earned state/resources",
    )?;
    let backup = store.path().with_extension(format!(
        "journeys.before-migration-r1-{:016x}.bak",
        world_host::save::fingerprint(&original)
    ));
    require(
        std::fs::read(backup).map_err(|e| e.to_string())? == original,
        "Exact predecessor backup missing",
    )?;
    let bytes = std::fs::read(store.path()).map_err(|e| e.to_string())?;
    upgrade(&profile.name)?;
    require(
        std::fs::read(store.path()).map_err(|e| e.to_string())? == bytes,
        "Repeat upgrade changed bytes",
    )?;
    let zero_profile = Profile::new("SupportZeroWallet".into())?;
    let zero_store = Store::new(&root, &zero_profile)?;
    let mut zero = before.clone();
    zero.wallet = Default::default();
    zero_store.commit(None, &Journal::new(&zero_profile, zero.clone())?)?;
    upgrade(&zero_profile.name)?;
    let mut zero_expected = zero.clone();
    zero_expected.real_magic.adopt_support(zero.career)?;
    zero_expected.area_shop = world_core::area_shop::Binding::new(&shop);
    zero_expected.wallet = zero.wallet.prepare();
    require(
        zero_store
            .load()?
            .ok_or("Missing zero-wallet adoption")?
            .active()
            == zero_expected,
        "Zero-wallet adoption changed earned state or granted gil",
    )?;
    h = make(base, true)?;
    save.write(migrated.active())?;
    h.load(&save)?;
    let actor = world_core::support_magic::SUPPLIER;
    interact(&mut h, actor)?;
    require(
        send(&mut h, Command::OpenShop(actor))?,
        "Native support shop unavailable",
    )?;
    let gil = h.state().wallet.gil();
    let mut spent = 0;
    for scroll in [Scroll::Refresh, Scroll::Regen, Scroll::ProtectII] {
        spent += shop.offer(scroll.item()).unwrap().buy;
        require(
            send(
                &mut h,
                Command::BuyShop {
                    actor,
                    item: scroll.item(),
                    count: 1,
                },
            )?,
            "Support scroll purchase failed",
        )?;
    }
    require(
        h.state().wallet.gil() == gil - spent,
        "Support purchase price mismatch",
    )?;
    send(&mut h, Command::CloseShop)?;
    send(&mut h, Command::CloseDialogue)?;
    for scroll in [Scroll::Refresh, Scroll::Regen, Scroll::ProtectII] {
        require(
            send(&mut h, Command::LearnRealScroll(scroll))?,
            "Learning support scroll failed",
        )?;
        require(
            h.state().inventory.count(scroll.item()) == 0,
            "Scroll not consumed",
        )?;
    }
    let mp = h.state().magic.mana;
    require(
        send(
            &mut h,
            Command::CastFriendly {
                spell: Spell::Refresh,
                member: None,
            },
        )?,
        "Native Refresh rejected",
    )?;
    require(h.state().magic.mana == mp - 40, "Refresh didn't charge40MP")?;
    advance(&mut h, 37)?;
    h.save(&save, camera)?;
    let mut resumed = make(base, true)?;
    resumed.load(&save)?;
    require(
        resumed.checkpoint() == h.checkpoint(),
        "Pending support cast restart differs",
    )?;
    for _ in 37..300 {
        h.advance(1. / 60.)?;
        resumed.advance(1. / 60.)?;
        require(
            resumed.checkpoint() == h.checkpoint(),
            "Pending support cast diverged",
        )?;
    }
    require(
        h.state().real_magic.effects.power(0, 3) == 3,
        "Refresh effect missing",
    )?;
    let cap = world_core::resources::caps(h.state().career).mp;
    for _ in 0..3000 {
        if h.state().magic.mana == cap {
            break;
        }
        h.advance(1. / 60.)?;
    }
    require(
        h.state().magic.mana == cap,
        "Refresh failed to restore actual MP",
    )?;
    require(
        send(
            &mut h,
            Command::CastFriendly {
                spell: Spell::Regen,
                member: None,
            },
        )?,
        "Native Regen rejected",
    )?;
    advance(&mut h, 37)?;
    h.save(&save, camera)?;
    resumed = make(base, true)?;
    resumed.load(&save)?;
    for _ in 37..240 {
        h.advance(1. / 60.)?;
        resumed.advance(1. / 60.)?;
        require(
            h.checkpoint() == resumed.checkpoint(),
            "MP recovery during paid cast diverged",
        )?;
    }
    require(
        h.state().magic.mana > cap - 15,
        "No MP pulse during paid Regen cast",
    )?;
    let hp = h.state().health.hp;
    advance(&mut h, 180)?;
    require(h.state().health.hp == hp + 5, "Regen HP pulse mismatch")?;
    let guardian = Member::SanDoriaGuardian;
    require(
        send(
            &mut h,
            Command::CastFriendly {
                spell: Spell::ProtectII,
                member: Some(guardian),
            },
        )?,
        "Native party Protect rejected",
    )?;
    advance(&mut h, 75)?;
    require(
        h.state().real_magic.effects.power(guardian as u8, 0) == 25,
        "Party Protect missing",
    )?;
    let healer = Member::SanDoriaHealer;
    require(
        send(
            &mut h,
            Command::CastFriendly {
                spell: Spell::Refresh,
                member: Some(healer),
            },
        )?,
        "Native party Refresh rejected",
    )?;
    advance(&mut h, 300)?;
    let party_mp = h.state().party_battle.actor(healer).mp;
    advance(&mut h, 180)?;
    require(
        h.state().party_battle.actor(healer).mp == party_mp + 3,
        "Party Refresh MP pulse mismatch",
    )?;
    // The existing companion policy uses10m Cure range. Bring the held caster
    // closer through the ordinary Follow order before testing its paid cast.
    require(
        send(&mut h, Command::PartyOrder(Order::Follow))?,
        "Follow failed",
    )?;
    for _ in 0..600 {
        if h.state().party_battle.healing_reach(
            &h.state().collision,
            h.state().career.party(),
            h.state().player.position,
        )[healer as usize - 1][0]
        {
            break;
        }
        h.advance(1. / 60.)?;
    }
    require(
        h.state().party_battle.healing_reach(
            &h.state().collision,
            h.state().career.party(),
            h.state().player.position,
        )[healer as usize - 1][0],
        "Native healer cannot follow into Cure range",
    )?;
    require(
        send(&mut h, Command::PartyOrder(Order::Hold))?,
        "Hold failed",
    )?;
    while h.state().clock.ticks() % 180 != 178 {
        h.advance(1. / 60.)?;
    }
    let before_cast = h.state().party_battle.actor(healer).mp;
    require(
        send(&mut h, Command::PartyOrder(Order::Assist))?,
        "Assist failed",
    )?;
    advance(&mut h, 1)?;
    let caster = h.state().party_battle.actor(healer);
    require(caster.spell != 0, "Native healer did not begin its cure")?;
    let spell = Spell::decode(caster.spell)?;
    let cost = world_core::party_magic::definition(spell).mp;
    require(
        caster.cast != u16::MAX && caster.mp == before_cast - cost,
        "Existing NPC cure did not pay its MP",
    )?;
    advance(&mut h, 1)?;
    require(
        h.state().party_battle.actor(healer).mp == before_cast - cost + 3,
        "Refresh failed during a companion paid cast",
    )?;
    h.save(&save, camera)?;
    let mut resumed_npc = make(base, true)?;
    resumed_npc.load(&save)?;
    require(
        resumed_npc.checkpoint() == h.checkpoint(),
        "Refreshed companion cast restart mismatch",
    )?;
    h.save(&save, camera)?;
    let completed = save.read()?;
    let current = migrated.checkpoint(completed.clone())?;
    store.commit(Some(migrated.revision()), &current)?;
    let bytes = std::fs::read(store.path()).map_err(|e| e.to_string())?;
    upgrade(&profile.name)?;
    require(
        std::fs::read(store.path()).map_err(|e| e.to_string())? == bytes,
        "Repeat upgrade changed active effects",
    )?;
    // Use a real cached destination record, not an empty synthetic population.
    // This checks journal transfer; complete walking routes remain manual.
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
    let shop = Arc::new(asset_cache::area_shop::read(
        &base.join("port-sandoria-party-magic.shop"),
        &area,
    )?);
    let mut destination = Host::diagnostic(
        Authority::new_area(collision, Vec2::ZERO, b.zone, area)?
            .with_character_storage()?
            .with_area_shop(shop)?,
    );
    let destination_save = SaveStore::new(&root.join("destination"), b.zone);
    destination.save(&destination_save, camera)?;
    let other = destination_save.read()?;
    let arrival = current.arrive(completed.clone(), other.clone())?;
    require(
        arrival.real_magic == completed.real_magic,
        "Travel lost effects or spell state",
    )?;
    send(&mut h, Command::TogglePause)?;
    let paused = h.checkpoint();
    h.advance(0.5)?;
    require(h.checkpoint() == paused, "Pause advanced support durations")?;
    println!("PASS actual Mhaura support shop/party placement; purchases and scroll consumption; Refresh40MP/300ticks; exact save65 midcast; global player/NPC pulses including player/NPC MP recovery during paid casts; ProtectII party effect; journal51 transfer; journal50 exact backup/repeat-safe adoption. Private fixture {}",root.display());
    Ok(())
}
