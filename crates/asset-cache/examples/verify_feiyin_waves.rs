//! Short native-cache reinforcement/collision/save check. No ordinary profiles,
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
        return Err("verify_feiyin_waves <cached QuBia bundle> <population>".into());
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
        let cp = cp.data_mut();
        cp.inventory
            .equip(Some(world_core::inventory::Item::Longsword), cp.career)
    };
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
    let mut before = h.checkpoint();
    let mut group = before.battle_group.encode();
    group[14..16].copy_from_slice(&899u16.to_le_bytes());
    before.battle_group = world_core::battle_group::Group::decode(&group, before.career)?;
    h.restore(before.clone())?;
    h.advance(1. / 60.)?;
    let spawned = h.checkpoint();
    let first = feiyin::ENEMIES[3];
    if !h.state().npc_visible(first) || spawned.battle_group.enemy(first).is_none() {
        return Err("First reinforcement missing".into());
    }
    let entry = spawned.battle_group.reinforcement_entry(first).unwrap();
    let pose = spawned
        .area_motion
        .pose(first)
        .ok_or("Missing native entry pose")?;
    if pose.position.distance(entry) > 0.01 {
        return Err("Wrong reinforcement entry".into());
    }
    let mut restarted = make(&b, a.clone())?;
    restarted.restore(spawned.clone())?;
    if restarted.checkpoint() != spawned {
        return Err("Native entry checkpoint changed".into());
    }
    for _ in 0..420 {
        restarted.advance(1. / 60.)?;
    }
    let marched = restarted.checkpoint();
    let p = marched.area_motion.pose(first).unwrap();
    if !marched.battle_group.active() || p.position.distance(entry) < 5. || p.position.z > 18. {
        return Err(format!(
            "Native hallway march failed: {:?}, active={}",
            p.position,
            marched.battle_group.active()
        ));
    }
    if marched.battle_group.enemy(feiyin::ENEMIES[4]).is_none() {
        return Err("Staggered second warrior missing".into());
    }
    let mut restored = make(&b, a.clone())?;
    restored.restore(marched.clone())?;
    if restored.checkpoint() != marched || restored.state().party_battle.actor(healer).mp != 7 {
        return Err("March restore/resource mismatch".into());
    }
    let root = Path::new("target/owned-zone-discovery")
        .join(format!("wave-save-check-{}", std::process::id()));
    std::fs::create_dir(&root).map_err(|e| e.to_string())?;
    let store = world_host::save::SaveStore::new(&root, b.zone);
    let mut host = world_host::Host::diagnostic(restored);
    host.save(
        &store,
        world_host::save::Camera {
            yaw: 0.,
            pitch: 0.35,
            distance: 6.,
        },
    )?;
    let saved = host.saved_record(&store)?;
    let bytes = std::fs::read(&store.path).map_err(|e| e.to_string())?;
    if bytes[8..12]
        != (if saved.battle_magic.used() {
            56u32
        } else {
            55u32
        })
        .to_le_bytes()
        || host.checkpoint() != marched
    {
        return Err("Active reinforcement save55 mismatch".into());
    }
    let profile = world_host::identity::Profile::new("WaveFixture".into())?;
    let journal = world_host::journal::Journal::new(&profile, saved.clone())?;
    let journal_store = world_host::journal::Store::new(&root, &profile)?;
    journal_store.commit(None, &journal)?;
    let bytes = std::fs::read(journal_store.path()).map_err(|e| e.to_string())?;
    if bytes[8..12]
        != (if saved.battle_magic.used() {
            42u32
        } else {
            41u32
        })
        .to_le_bytes()
        || journal_store
            .load()?
            .ok_or("Missing active journal")?
            .active()
            != saved
    {
        return Err("Active reinforcement journal41 mismatch".into());
    }
    std::fs::remove_dir_all(&root).map_err(|e| e.to_string())?;
    let mut expiry = marched;
    let mut record = expiry.battle_group.encode();
    record[14..16].copy_from_slice(&53999u16.to_le_bytes());
    expiry.battle_group = world_core::battle_group::Group::decode(&record, expiry.career)?;
    let mut retry = make(&b, a.clone())?;
    retry.restore(expiry.clone())?;
    retry.advance(1. / 60.)?;
    if retry.state().battle_group.active() || retry.state().npc_visible(feiyin::ENEMIES[4]) {
        return Err("Expired reinforcement fight remained active/visible".into());
    }
    for _ in 0..600 {
        retry.advance(1. / 60.)?;
    }
    let returned = retry.checkpoint();
    if returned
        .area_motion
        .pose(first)
        .unwrap()
        .position
        .distance(a.actor(first).unwrap().home)
        > 0.01
    {
        return Err("Hidden reinforcement did not return home after timeout".into());
    }
    let mut check = make(&b, a)?;
    check.restore(returned.clone())?;

    println!("PASS native hallway march {:?}->{:?}; staggered waves, exact restore/versioned save/journal, timeout return, MP7 retained; trusted level/time fixtures, no ordinary profile or earned grind",entry,p.position);
    Ok(())
}
