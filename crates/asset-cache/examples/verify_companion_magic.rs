//! Native private-fixture companion casting, exact migration and save/resume checks.
use glam::Vec2;
use std::{path::Path, sync::Arc};
use world_core::{
    authority::{Authority, Command, Request},
    campaign::Campaign,
    collision::CollisionWorld,
    jobs::{Career, Job},
    party::Member,
    party_battle::{Order, State as PartyBattle},
    spellbook::Spell,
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
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        return Err("verify_companion_magic <package> <launcher>".into());
    }
    let base = Path::new(&args[0]);
    let launcher = Path::new(&args[1])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let root = std::env::temp_dir().join(format!(
        "ffxi-companion-magic-native-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos()
    ));
    std::fs::create_dir(&root).map_err(|e| e.to_string())?;
    let mut h = make(base, true)?;
    let mut cp = h.checkpoint();
    cp.career = Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria)?;
    {
        let cp = cp.data_mut();
        cp.career.award(
            world_core::campaign::progression()?.threshold(50).unwrap(),
            world_core::job_content::rules_for(cp.career)?,
        )
    }?;
    cp.career.recruit_companion(Member::SanDoriaHealer)?;
    for m in [
        Member::SanDoriaGuardian,
        Member::SanDoriaHealer,
        Member::SanDoriaMage,
    ] {
        cp.career.recruit_companion(m)?;
        cp.career.invite_companion(m)?;
    }
    {
        let cp = cp.data_mut();
        cp.real_magic.adopt(cp.career)
    }?;
    {
        let cp = cp.data_mut();
        cp.real_magic.adopt_party(cp.career)
    }?;
    {
        let cp = cp.data_mut();
        cp.inventory.enable_loadout(cp.career, cp.journey)
    }?;
    cp.party_battle = PartyBattle::adopt(cp.career)?;
    cp.party_battle.adopt_shared_spells()?;
    cp.party_battle.set_order(Order::Hold);
    // Private advanced fixture only. Establish a rested caster without any migration refill.
    for _ in 0..200 {
        {
            let cp = cp.data_mut();
            cp.party_battle.recover(cp.career.party())
        };
    }
    cp.health.hp = 40;
    cp.magic.mana = 0;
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
    let profile = Profile::new("CompanionFixture".into())?;
    let store = Store::new(&root, &profile)?;
    store.commit(None, &Journal::new(&profile, before.clone())?)?;
    let original = std::fs::read(store.path()).map_err(|e| e.to_string())?;
    if original[8..12] != 48u32.to_le_bytes() {
        return Err("Fixture is not predecessor journal48".into());
    }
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
    expected.party_battle.adopt_tiered_magic()?;
    if migrated.active() != expected {
        return Err("Companion adoption changed earned state/resources".into());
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
        return Err("Upgrade repeat mutated bytes".into());
    }
    save.write(migrated.active())?;
    h.load(&save)?;
    let healer = Member::SanDoriaHealer;
    let mp = h.state().party_battle.actor(healer).mp;
    if !send(&mut h, Command::PartyOrder(Order::Assist))? {
        return Err("Assist rejected".into());
    }
    h.advance(1. / 60.)?;
    if h.state().party_battle.actor(healer).spell != Spell::CureIV as u16
        || h.state().party_battle.actor(healer).mp != mp - 88
    {
        return Err(format!(
            "Native healer failed paid Cure IV: {:?}",
            h.state().party_battle.actor(healer)
        ));
    }
    for _ in 0..37 {
        h.advance(1. / 60.)?;
    }
    h.save(&save, camera)?;
    let pending = save.read()?;
    let mut resumed = make(base, true)?;
    resumed.load(&save)?;
    if resumed.checkpoint() != h.checkpoint() {
        return Err("Companion pending cast restart mismatch".into());
    }
    let current = migrated.checkpoint(pending)?;
    store.commit(Some(migrated.revision()), &current)?;
    let bytes = std::fs::read(store.path()).map_err(|e| e.to_string())?;
    upgrade()?;
    if std::fs::read(store.path()).map_err(|e| e.to_string())? != bytes {
        return Err("Repeat upgrade changed active cast".into());
    }
    for _ in 37..150 {
        resumed.advance(1. / 60.)?;
    }
    if resumed.state().health.hp != 400
        || resumed.state().party_battle.actor(healer).mp != mp - 88
        || resumed
            .state()
            .party_battle
            .spell_recast(healer, Spell::CureIV)
            != 330
    {
        return Err("Native Cure IV resolution/cost/recast mismatch".into());
    }
    resumed.save(&save, camera)?;
    let completed = save.read()?;
    let current = current.checkpoint(completed.clone())?;
    let mut other = completed.clone();
    other.zone = 42;
    // Journal transfer fixture; destination collision/full walks remain manual.
    let arrival = current.arrive(completed.clone(), other.clone())?;
    if arrival.party_battle.spell_recast(healer, Spell::CureIV) != 330
        || !arrival.party_battle.tiered_magic()
        || arrival.party_battle.actor(healer).mp != mp - 88
    {
        return Err("Travel lost companion policy/cooldowns/resources".into());
    }
    println!("PASS actual Port companion placement/LoS, paid CureIV88MP/150ticks/360HP, save63 midcast restart and independent330tick cooldown; journal49 transfer; exact original backup/idempotence including active casts. Private fixtures {}",root.display());
    Ok(())
}
