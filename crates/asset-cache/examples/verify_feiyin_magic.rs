//! Short native-cache casting/status/save check. No ordinary profiles,
//! earned leveling route, renderer, or source-install reads.
use asset_cache::{area, bundle::ExplorationBundle};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::{path::Path, sync::Arc};
use world_core::{
    authority::{Authority, Command, Request},
    campaign::Campaign,
    collision::CollisionWorld,
    jobs::{Career, Job},
    nation_mission::{feiyin, Progress},
};
fn make(b: &ExplorationBundle, a: Arc<world_core::area::Definition>) -> Result<Authority, String> {
    let c = CollisionWorld::new(
        b.terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| b.terrain.vertices[i as usize].position)),
    );
    Authority::new_area(c, Vec2::ZERO, b.zone, a)
}
fn send(h: &mut Authority, c: Command) -> Result<bool, String> {
    h.request(Request {
        sequence: h.next_sequence(),
        command: c,
    })
}
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 2 {
        return Err("verify_feiyin_magic <cached QuBia bundle> <population>".into());
    }
    let b = ExplorationBundle::read(Path::new(&args[0]))?;
    let a = Arc::new(area::read(Path::new(&args[1]))?);
    let mut h = make(&b, a.clone())?;
    let mut cp = h.checkpoint();
    cp.career = Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria)?;
    // Trusted fixture level, not an earned grind or a production grant.
    {
        let cp = cp.data_mut();
        cp.career.award(
            world_core::campaign::progression()?.threshold(50).unwrap(),
            world_core::job_content::rules_for(cp.career)?,
        )
    }?;
    cp.health.hp = world_core::resources::caps(cp.career).hp;
    cp.magic.mana = 0;
    cp.inventory.add(world_core::inventory::Item::Longsword, 1);
    {
        let data = cp.data_mut();
        data.inventory
            .equip(Some(world_core::inventory::Item::Longsword), data.career);
    }
    let healer = world_core::party::Member::SanDoriaHealer;
    cp.career.recruit_companion(healer)?;
    cp.career.invite_companion(healer)?;
    let mut roster = cp.career.party();
    roster.restore_healer_resources(7, 60)?;
    cp.career.restore_party(roster)?;
    cp.party_battle = world_core::party_battle::State::adopt(cp.career)?;
    cp.party_battle
        .set_order(world_core::party_battle::Order::Hold);
    let mut m = vec![0; 32];
    m[..8].copy_from_slice(b"FFXIMISS");
    m[8..12].copy_from_slice(&10u32.to_le_bytes());
    m[12..16].copy_from_slice(&1023u32.to_le_bytes());
    m[16] = 11;
    m[17] = 2;
    m[18..20].copy_from_slice(&10u16.to_le_bytes());
    m[23] = 1;
    m[26] = 1;
    m[27..29].copy_from_slice(&1663u16.to_le_bytes());
    m[29] = 7;
    cp.nation_mission = Progress::decode(&m)?;
    let circle = a.actor(feiyin::CIRCLE).ok_or("Missing Circle")?;
    let at = circle.home + Vec3::NEG_Z * 1.5;
    cp.position = Vec3::new(
        at.x,
        h.state()
            .collision
            .ground(at.xz(), at.y + 0.6)
            .ok_or("Circle floor")?
            .height,
        at.z,
    );
    h.restore(cp.clone())?;
    if !send(&mut h, Command::Interact)? || !send(&mut h, Command::EnterBattlefield)? {
        return Err(format!(
            "Admission: {:?}",
            h.state().battlefield_entry_blocker()
        ));
    }
    if h.state().battle_group.living(h.state().practice) != 3
        || h.state().npc_visible(feiyin::ENEMIES[3])
    {
        return Err("Dormant warriors appeared on admission".into());
    }

    h.advance(1. / 60.)?; // Place the companion with ordinary area physics.
    let mut cp = h.checkpoint();
    let mut record = cp.battle_magic.encode();
    record[32 + 4..32 + 6].copy_from_slice(&542u16.to_le_bytes());
    record[32 + 6] = 2;
    record[32 + 8..32 + 10].copy_from_slice(&209u16.to_le_bytes());
    record[32 + 10..32 + 12].copy_from_slice(&0u16.to_le_bytes());
    cp.battle_magic = world_core::battle_magic::State::decode(&record)?;
    h.restore(cp.clone())?;
    h.advance(1. / 60.)?;
    let sleeping = h.checkpoint();
    if !sleeping.battle_magic.asleep(0)
        || !sleeping.battle_magic.asleep(healer as u8)
        || h.state()
            .action_blocker(world_core::authority::Action::Strike)
            != Some("You are asleep")
        || send(&mut h, Command::Attack)?
        || send(
            &mut h,
            Command::Input {
                movement: Vec2::Y,
                yaw: 0.,
            },
        )?
    {
        return Err("Native Sleep/action/party gate failed".into());
    }
    send(&mut h, Command::TogglePause)?;
    let paused = h.checkpoint().battle_magic;
    h.advance(2.)?;
    if h.checkpoint().battle_magic != paused {
        return Err("Pause advanced enemy casts/statuses".into());
    }
    send(&mut h, Command::TogglePause)?;
    let root = Path::new("target/owned-zone-discovery")
        .join(format!("magic-save-check-{}", std::process::id()));
    std::fs::create_dir(&root).map_err(|e| e.to_string())?;
    let store = world_host::save::SaveStore::new(&root, b.zone);
    let mut host = world_host::Host::diagnostic(h);
    host.save(
        &store,
        world_host::save::Camera {
            yaw: 0.,
            pitch: 0.35,
            distance: 6.,
        },
    )?;
    let bytes = std::fs::read(&store.path).map_err(|e| e.to_string())?;
    if bytes[8..12] != 56u32.to_le_bytes() {
        return Err("Native enemy spell save version".into());
    }
    let saved = host.saved_record(&store)?;
    let profile = world_host::identity::Profile::new("MagicFixture".into())?;
    let journal = world_host::journal::Journal::new(&profile, saved.clone())?;
    let journal_store = world_host::journal::Store::new(&root, &profile)?;
    journal_store.commit(None, &journal)?;
    let bytes = std::fs::read(journal_store.path()).map_err(|e| e.to_string())?;
    if bytes[8..12] != 42u32.to_le_bytes()
        || journal_store
            .load()?
            .ok_or("Missing native magic journal")?
            .active()
            != saved
    {
        return Err("Native spell journal42 mismatch".into());
    }
    let mut restarted = world_host::Host::diagnostic(make(&b, a.clone())?);
    restarted.load(&store)?;
    if restarted.checkpoint() != sleeping {
        return Err("Sleeping native save56 restore changed state".into());
    }
    let mut cp = restarted.checkpoint();
    let mut record = cp.battle_magic.encode();
    record[36..38].copy_from_slice(&235u16.to_le_bytes());
    record[38] = 1;
    record[40..42].copy_from_slice(&1064u16.to_le_bytes());
    record[42..44].copy_from_slice(&0u16.to_le_bytes());
    record[55] = 1;
    cp.battle_magic = world_core::battle_magic::State::decode(&record)?;
    let hp = cp.health.hp;
    restarted.restore(cp.clone())?;
    restarted.advance(1. / 60.)?;
    let frozen = restarted.checkpoint();
    if frozen.health.hp != hp.saturating_sub(240)
        || frozen.battle_magic.asleep(0)
        || frozen.battle_magic.casting(feiyin::ENEMIES[0]).is_some()
    {
        return Err("Native Freeze damage/wake/timing failed".into());
    }
    let mut cp = frozen;
    cp.practice.as_mut().unwrap().enemy_hp = 2000;
    let mut record = cp.battle_magic.encode();
    record[44..46].copy_from_slice(&2000u16.to_le_bytes());
    cp.battle_magic = world_core::battle_magic::State::decode(&record)?;
    restarted.restore(cp.clone())?;
    restarted.advance(1. / 60.)?;
    let mut cp = restarted.checkpoint();
    if cp.battle_magic.manafont_ticks(feiyin::ENEMIES[0]) != 1800 {
        return Err("Native Manafont trigger failed".into());
    }
    let mut record = cp.battle_magic.encode();
    record[36..38].copy_from_slice(&0u16.to_le_bytes());
    record[42..44].copy_from_slice(&0u16.to_le_bytes());
    record[46..48].copy_from_slice(&0u16.to_le_bytes());
    record[55] = 1;
    cp.battle_magic = world_core::battle_magic::State::decode(&record)?;
    restarted.restore(cp.clone())?;
    restarted.advance(1. / 60.)?;
    let font = restarted.checkpoint();
    if font.battle_magic.casting(feiyin::ENEMIES[0]).is_none()
        || font.battle_magic.mp(feiyin::ENEMIES[0]) != Some(0)
    {
        return Err("Native Manafont MP-free cast failed".into());
    }
    restarted.save(
        &store,
        world_host::save::Camera {
            yaw: 0.,
            pitch: 0.35,
            distance: 6.,
        },
    )?;
    let mut fresh = world_host::Host::diagnostic(make(&b, a)?);
    fresh.load(&store)?;
    if fresh.checkpoint() != font {
        return Err("Native pending font cast did not resume exactly".into());
    }
    let mut cp = font;
    let mut record = cp.battle_group.encode();
    record[14..16].copy_from_slice(&53999u16.to_le_bytes());
    cp.battle_group = world_core::battle_group::Group::decode(&record, cp.career)?;
    fresh.restore(cp.clone())?;
    fresh.advance(1. / 60.)?;
    if fresh.state().battle_magic.active()
        || fresh.state().battle_magic.asleep(healer as u8)
        || fresh
            .state()
            .battle_magic
            .casting(feiyin::ENEMIES[0])
            .is_some()
    {
        return Err("Timeout retained enemy cast/statuses".into());
    }
    std::fs::remove_dir_all(&root).map_err(|e| e.to_string())?;
    println!("PASS native Sleepga II party/actions/pause, exact save56/journal42, Freeze damage/wake, Manafont free pending cast/restart, timeout; trusted level/time/spell fixtures, no ordinary profile or earned grind");
    Ok(())
}
