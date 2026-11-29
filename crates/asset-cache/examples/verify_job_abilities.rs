//! Private actual-area ability migration and restart checks.
use glam::{Vec2, Vec3};
use std::{path::Path, sync::Arc};
use world_core::{
    authority::{Authority, Command, Request},
    campaign::Campaign,
    collision::CollisionWorld,
    inventory::Item,
    job_abilities::Ability,
    jobs::{Career, Job},
    melee_skills,
};
use world_host::{
    identity::Profile,
    journal::{Journal, Store},
    save::{Camera, SaveStore},
    Host,
};
fn send(h: &mut Host, command: Command) -> Result<bool, String> {
    h.receive(
        &Request {
            sequence: h.next_sequence(),
            command,
        }
        .encode()?,
    )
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
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        return Err("verify_job_abilities PACKAGE LAUNCHER".into());
    }
    let base = Path::new(&args[0]);
    let launcher = Path::new(&args[1])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let root = std::env::temp_dir().join(format!(
        "ffxi-job-abilities-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos()
    ));
    std::fs::create_dir(&root).map_err(|e| e.to_string())?;
    let mut h = field(base)?;
    let mut cp = h.checkpoint();
    cp.career = Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria)?;
    {
        let cp = cp.data_mut();
        cp.career.award(
            world_core::campaign::progression()?.threshold(50).unwrap(),
            world_core::job_content::rules_for(cp.career)?,
        )
    }?;
    cp.career
        .recruit_companion(world_core::party::Member::SanDoriaHealer)?;
    for m in [
        world_core::party::Member::SanDoriaGuardian,
        world_core::party::Member::SanDoriaVanguard,
    ] {
        cp.career.recruit_companion(m)?;
        cp.career.invite_companion(m)?;
    }
    {
        let cp = cp.data_mut();
        cp.inventory.enable_loadout(cp.career, cp.journey)
    }?;
    cp.inventory.add(Item::OnionSword, 1);
    if !{
        let cp = cp.data_mut();
        cp.inventory.equip(Some(Item::OnionSword), cp.career)
    } {
        return Err("Fixture equip failed".into());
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
        cp.real_magic.adopt_support(cp.career)
    }?;
    cp.party_battle = world_core::party_battle::State::adopt(cp.career)?;
    cp.party_battle.adopt_tiered_magic()?;
    cp.tactical = world_core::tactical::Tactical::start(cp.career)?;
    {
        let cp = cp.data_mut();
        cp.tactical.adopt_melee(cp.career, [0; 4])
    }?;
    melee_skills::project_studies(&mut cp);
    // A legitimate support-magic upgrade prepares currency in every record, even at zero gil.
    cp.wallet = cp.wallet.prepare();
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
        .ok_or("Missing floor")?
        .height;
    h.restore(cp.clone())?;
    let camera = Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    };
    let save = SaveStore::new(&root, h.state().area.as_ref().unwrap().binding().scene);
    h.save(&save, camera)?;
    let profile = Profile::new("AbilityFixture".into())?;
    let store = Store::new(&root, &profile)?;
    store.commit(None, &Journal::new(&profile, save.read()?)?)?;
    let original = std::fs::read(store.path()).map_err(|e| e.to_string())?;
    if original[8..12] != 51u32.to_le_bytes() {
        return Err("Expected journal51".into());
    }
    let upgrade = || -> Result<(), String> {
        let result = std::process::Command::new(&launcher)
            .args(["--upgrade", &profile.name])
            .env("FFXI_SAVE_DIR", &root)
            .output()
            .map_err(|e| e.to_string())?;
        if !result.status.success() {
            return Err(format!(
                "Upgrade failed: {} {}",
                String::from_utf8_lossy(&result.stdout),
                String::from_utf8_lossy(&result.stderr)
            ));
        }
        Ok(())
    };
    upgrade()?;
    let migrated = store.load()?.ok_or("Missing upgraded journal")?;
    let mut expected = save.read()?;
    {
        let expected = expected.data_mut();
        expected.tactical.abilities.adopt(expected.career, true)
    }?;
    if migrated.active() != expected {
        return Err("Migration changed earned state/resources".into());
    }
    let backup = store.path().with_extension(format!(
        "journeys.before-migration-r1-{:016x}.bak",
        world_host::save::fingerprint(&original)
    ));
    if std::fs::read(backup).map_err(|e| e.to_string())? != original {
        return Err("Exact backup missing".into());
    }
    save.write(migrated.active())?;
    h.load(&save)?;
    if send(&mut h, Command::UseJobAbility(Ability::Focus))?
        || !send(&mut h, Command::UseJobAbility(Ability::Berserk))?
        || send(&mut h, Command::UseJobAbility(Ability::Berserk))?
    {
        return Err("Ability eligibility/cooldown enforcement failed".into());
    }
    for _ in 0..37 {
        h.advance(1. / 60.)?;
    }
    h.save(&save, camera)?;
    let mid = save.read()?;
    let mut restored = field(base)?;
    restored.load(&save)?;
    for _ in 0..64 {
        h.advance(1. / 60.)?;
        restored.advance(1. / 60.)?;
    }
    if h.checkpoint() != restored.checkpoint() {
        return Err("Exact timer continuation failed".into());
    }
    if !send(&mut h, Command::TogglePause)? {
        return Err("Pause failed".into());
    }
    let frozen = h.checkpoint();
    h.advance(1.)?;
    if h.checkpoint() != frozen {
        return Err("Pause advanced ability clocks".into());
    }
    send(&mut h, Command::TogglePause)?;
    let mut journal = migrated.checkpoint(mid)?;
    store.commit(Some(migrated.revision()), &journal)?;
    let bytes = std::fs::read(store.path()).map_err(|e| e.to_string())?;
    upgrade()?;
    if std::fs::read(store.path()).map_err(|e| e.to_string())? != bytes {
        return Err("Repeat adoption changed active timers".into());
    }
    let recast = h.state().tactical.abilities.recast(0, Ability::Berserk);
    if !send(&mut h, Command::CancelJobAbility(Ability::Berserk))?
        || h.state().tactical.abilities.recast(0, Ability::Berserk) != recast
    {
        return Err("Cancellation reset cooldown".into());
    }
    // Real cached area identities, logical travel only (not a full walk).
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
    let arrival = journal.arrive(journal.active(), other.clone())?;
    if arrival.tactical.abilities != journal.active().tactical.abilities {
        return Err("Travel lost ability timers".into());
    }
    journal = journal.travel(journal.active(), arrival.clone())?;
    if !journal.active().tactical.abilities.enabled() {
        return Err("Travel disabled abilities".into());
    }
    println!("PASS actual West Ronfaure actor/terrain; five-ability adoption exact backup/no grants; eligibility/cooldown/cancel; save66 exact phase; pause; journal52 travel and repeat-safe active-timer adoption. Private fixture {}",root.display());
    Ok(())
}
