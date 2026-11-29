//! Native ordinary melee and exact backed-up migration; private fixtures only.
use glam::{Vec2, Vec3};
use std::{path::Path, sync::Arc};
use world_core::{
    authority::{Authority, Command, Request},
    campaign::Campaign,
    collision::CollisionWorld,
    inventory::Item,
    jobs::{Career, Job},
    melee_skills::{self, Skill},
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
        return Err("verify_melee <package> <launcher>".into());
    }
    let base = Path::new(&args[0]);
    let launcher = Path::new(&args[1])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let root = std::env::temp_dir().join(format!(
        "ffxi-melee-native-{}-{}",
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
    // This is an advanced correctness fixture, not an earned-level acceptance run.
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
    cp.inventory.add(Item::OnionSword, 1);
    if !{
        let cp = cp.data_mut();
        cp.inventory.equip(Some(Item::OnionSword), cp.career)
    } {
        return Err("Cannot equip fixture sword".into());
    }
    {
        let cp = cp.data_mut();
        cp.real_magic.adopt(cp.career)
    }?;
    {
        let cp = cp.data_mut();
        cp.real_magic.adopt_party(cp.career)
    }?;
    cp.party_battle.adopt_tiered_magic()?;
    cp.tactical = world_core::tactical::Tactical::start(cp.career)?;
    cp.sword_study = world_core::sword_study::Study::from_skill_projection(4);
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
    let before = save.read()?;
    let profile = Profile::new("MeleeFixture".into())?;
    let store = Store::new(&root, &profile)?;
    store.commit(None, &Journal::new(&profile, before.clone())?)?;
    let original = std::fs::read(store.path()).map_err(|e| e.to_string())?;
    if original[8..12] != 49u32.to_le_bytes() {
        return Err("Not predecessor journal49".into());
    }
    let upgrade = || -> Result<(), String> {
        let output = std::process::Command::new(&launcher)
            .args(["--upgrade", &profile.name])
            .env("FFXI_SAVE_DIR", &root)
            .output()
            .map_err(|e| e.to_string())?;
        if !output.status.success() {
            return Err(format!(
                "Upgrade failed: {} {}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            ));
        }
        Ok(())
    };
    upgrade()?;
    let migrated = store.load()?.ok_or("Missing journal")?;
    let mut expected = cp.clone();
    {
        let expected = expected.data_mut();
        expected.tactical.adopt_melee(expected.career, [4, 0, 0, 0])
    }?;
    melee_skills::project_studies(&mut expected);
    save.write(migrated.active())?;
    h.load(&save)?;
    if h.checkpoint() != expected {
        return Err("Upgrade mutated earned progress/resources".into());
    }
    let backup = store.path().with_extension(format!(
        "journeys.before-migration-r1-{:016x}.bak",
        world_host::save::fingerprint(&original)
    ));
    if std::fs::read(backup).map_err(|e| e.to_string())? != original {
        return Err("Exact backup missing".into());
    }
    let bytes = std::fs::read(store.path()).map_err(|e| e.to_string())?;
    upgrade()?;
    if std::fs::read(store.path()).map_err(|e| e.to_string())? != bytes {
        return Err("Repeat upgrade changed bytes".into());
    }
    if !send(&mut h, Command::SelectTarget(Some(actor)))? || !send(&mut h, Command::Engage)? {
        return Err("Native melee not reachable".into());
    }
    if !send(&mut h, Command::Attack)? {
        return Err(format!(
            "Cannot strike native fixture: {:?}; player {:?}; npc {:?}",
            h.state()
                .action_blocker(world_core::authority::Action::Strike),
            h.state().player.position,
            h.state()
                .npcs
                .iter()
                .find(|n| n.id == actor)
                .map(|n| n.position)
        ));
    }
    send(&mut h, Command::SetAutoAttack(false))?;
    for _ in 0..7 {
        h.advance(1. / 60.)?;
    }
    h.save(&save, camera)?;
    save.read()?;
    if std::fs::read(&save.path).map_err(|e| e.to_string())?[8..12] != 64u32.to_le_bytes() {
        return Err("Not save64".into());
    }
    let mut resumed = field(base)?;
    resumed.load(&save)?;
    if resumed.checkpoint() != h.checkpoint() {
        return Err("Pending swing restart differs".into());
    }
    send(&mut h, Command::TogglePause)?;
    let paused = h.checkpoint();
    h.advance(0.5)?;
    if h.checkpoint() != paused {
        return Err("Pause consumed combat randomness".into());
    }
    send(&mut h, Command::TogglePause)?;
    let mut impacts = 0;
    let mut incoming = 0;
    for _ in 0..900 {
        if !h.state().practice.is_some_and(|r| r.active()) {
            break;
        }
        if h.state()
            .action_blocker(world_core::authority::Action::Strike)
            .is_none()
            && (!send(&mut h, Command::Attack)? || !send(&mut resumed, Command::Attack)?)
        {
            return Err("Matched native follow-up attack rejected".into());
        }
        let prior = h.checkpoint();
        h.advance(1. / 60.)?;
        resumed.advance(1. / 60.)?;
        if h.checkpoint() != resumed.checkpoint() {
            return Err("Saved hit/skill random stream diverged".into());
        }
        let state = h.state();
        let dealt = prior
            .practice
            .unwrap()
            .enemy_hp
            .saturating_sub(state.practice.unwrap().enemy_hp);
        let taken = prior.health.hp.saturating_sub(state.health.hp);
        if dealt > 0 {
            impacts += 1;
        }
        if taken > 0 {
            incoming += 1;
        }
        if state.health.hp > 0 {
            let gain = if dealt > 0 {
                melee_skills::tp_for_delay(melee_skills::player_delay(
                    state.career,
                    state.inventory,
                ))
            } else {
                0
            } + if taken > 0 {
                melee_skills::tp_for_delay(240) / 3
            } else {
                0
            };
            if state.tactical.amount() != prior.tactical.amount().saturating_add(gain).min(3000) {
                return Err(format!(
                    "Native delay TP mismatch dealt={dealt} taken={taken}"
                ));
            }
        }
    }
    if impacts == 0 || h.state().tactical.skills.raw(Skill::Sword) < 40 {
        return Err(format!(
            "No native impact/preserved skill: hits={impacts}, sword={}, round={:?}, blocker={:?}",
            h.state().tactical.skills.raw(Skill::Sword),
            h.state().practice,
            h.state()
                .action_blocker(world_core::authority::Action::Strike)
        ));
    }
    let after = h.checkpoint();
    h.save(&save, camera)?;
    let current = migrated.checkpoint(save.read()?)?;
    store.commit(Some(migrated.revision()), &current)?;
    let bytes = std::fs::read(store.path()).map_err(|e| e.to_string())?;
    upgrade()?;
    if std::fs::read(store.path()).map_err(|e| e.to_string())? != bytes {
        return Err("Repeat adoption mutated trained skill".into());
    }
    let mut other = current.active();
    other.zone = 42;
    let arrival = current.arrive(current.active(), other.clone())?;
    if arrival.tactical != after.tactical {
        return Err("Travel lost numeric skills or TP".into());
    }
    println!("PASS native West Ronfaure melee: {impacts} outgoing/{incoming} incoming impacts; exact delay TP, save64 mid-swing/random stream, pause, journal50 transfer, predecessor49 exact backup and idempotent adoption. Private fixture {}",root.display());
    Ok(())
}
