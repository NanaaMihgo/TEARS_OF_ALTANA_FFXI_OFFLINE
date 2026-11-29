//! Short native-cache Shadow Lord phase/collision/save check. No ordinary profiles,
//! earned leveling route, renderer, or source-install reads.
use asset_cache::{area, bundle::ExplorationBundle};
use glam::{Vec2, Vec3};
use std::{path::Path, sync::Arc};
use world_core::{
    authority::{Authority, Command, Request},
    campaign::Campaign,
    collision::CollisionWorld,
    jobs::{Career, Job},
    nation_mission::{shadow_lord as sl, Id, Progress},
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
        return Err("verify_shadow_lord <cached Throne Room bundle> <population>".into());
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

    cp.wallet = cp.wallet.prepare();
    let mut m = vec![0; 32];
    m[..8].copy_from_slice(b"FFXIMISS");
    m[8..12].copy_from_slice(&10u32.to_le_bytes());
    m[12..16].copy_from_slice(&2047u32.to_le_bytes());
    m[18..20].copy_from_slice(&11u16.to_le_bytes());
    m[23] = 1;
    m[26] = 1;
    m[27..29].copy_from_slice(&1663u16.to_le_bytes());
    m[29] = 7;
    cp.nation_mission = Progress::decode(&m)?;
    cp.nation_mission.accept(Id::ShadowLord);
    {
        let cp = cp.data_mut();
        cp.nation_mission.visit_shadow(
            world_core::nation_mission::journey::CHATEAU,
            world_core::nation_mission::journey::HALVER,
            &mut cp.wallet,
        )
    }
    .ok_or("Halver briefing")?;
    {
        let cp = cp.data_mut();
        cp.nation_mission.visit_shadow(
            world_core::nation_mission::journey::CHATEAU,
            world_core::nation_mission::rank_three::PRINCE_DOOR,
            &mut cp.wallet,
        )
    }
    .ok_or("Trion briefing")?;
    let entrance = a.actor(sl::ENTRANCE).ok_or("Missing native entrance")?;
    cp.position = entrance.home + Vec3::NEG_Z * 1.5;
    h.restore(cp.clone())?;
    if !send(&mut h, Command::Interact)? || !send(&mut h, Command::EnterBattlefield)? {
        return Err(format!(
            "Native admission {:?}",
            h.state().battlefield_entry_blocker()
        ));
    }
    if h.state().npc_visible(sl::SECOND)
        || h.state().battle_group.living(h.state().practice) != 1
        || h.state().battle_group.remaining_ticks() != Some(108000)
    {
        return Err("Native phase-one visibility/deadline".into());
    }
    let mut first = h.checkpoint();
    first.position = a.actor(sl::FIRST).unwrap().home + Vec3::Z * 1.5;
    first.practice.as_mut().unwrap().enemy_hp = 1;
    h.restore(first.clone())?;
    send(&mut h, Command::SelectTarget(Some(sl::FIRST)))?;
    if !send(&mut h, Command::Attack)? {
        return Err(format!(
            "Native first finishing strike {:?}",
            h.state()
                .action_blocker(world_core::authority::Action::Strike)
        ));
    }
    for _ in 0..31 {
        h.advance(1. / 60.)?;
    }
    let phase = h.checkpoint();
    if phase.practice.unwrap().opponent.npc_id() != sl::SECOND
        || phase.practice.unwrap().enemy_hp
            != world_core::shadow_battle::scaled_hp(sl::SECOND, 4000)
        || phase.progression.wins != 0
        || phase.nation_mission.stage() != 4
        || !h.state().npc_visible(sl::SECOND)
        || h.state().npc_visible(sl::FIRST)
    {
        return Err("Native phase transition/reward/visibility failed".into());
    }
    let root = Path::new("target/owned-zone-discovery").join(format!(
        "shadow-save-check-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).map_err(|e| e.to_string())?;
    let store = world_host::save::SaveStore::new(&root, b.zone);
    let camera = world_host::save::Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    };
    let mut host = world_host::Host::diagnostic(h);
    host.save(&store, camera)?;
    let bytes = std::fs::read(&store.path).map_err(|e| e.to_string())?;
    if bytes[8..12] != 57u32.to_le_bytes() {
        return Err("Native save57 version".into());
    }
    let saved = host.saved_record(&store)?;
    let profile = world_host::identity::Profile::new("ShadowFixture".into())?;
    let journal = world_host::journal::Journal::new(&profile, saved.clone())?;
    let journal_store = world_host::journal::Store::new(&root, &profile)?;
    journal_store.commit(None, &journal)?;
    let bytes = std::fs::read(journal_store.path()).map_err(|e| e.to_string())?;
    if bytes[8..12] != 43u32.to_le_bytes()
        || journal_store.load()?.ok_or("Missing journal")?.active() != saved
    {
        return Err("Native journal43 phase mismatch".into());
    }
    let mut restarted = world_host::Host::diagnostic(make(&b, a.clone())?);
    restarted.load(&store)?;
    if restarted.checkpoint() != phase {
        return Err("Native phase-two save changed".into());
    }
    // Trusted age fixture checks the actual Implosion edge without a grind.
    let mut impact = phase;
    let mut g = impact.battle_group.encode();
    let start = u32::from_le_bytes(g[32..36].try_into().unwrap());
    let elapsed = start + 599;
    g[12..14].copy_from_slice(&((elapsed >> 16) as u16).to_le_bytes());
    g[14..16].copy_from_slice(&(elapsed as u16).to_le_bytes());
    impact.battle_group = world_core::battle_group::Group::decode(&g, impact.career)?;
    let hp = impact.health.hp;
    restarted.restore(impact.clone())?;
    restarted.advance(1. / 60.)?;
    if restarted.state().health.hp
        != hp.saturating_sub(world_core::shadow_battle::move_damage(
            world_core::shadow_battle::Move::Implosion,
        ))
        || restarted.state().practice.unwrap().enemy_swing.is_some()
    {
        return Err("Native Implosion edge/phase-two melee suppression".into());
    }
    let mut last = restarted.checkpoint();
    last.practice.as_mut().unwrap().enemy_hp = 1;
    last.practice.as_mut().unwrap().cooldown = 0; // Trusted finishing-transaction fixture.
    restarted.restore(last.clone())?;
    let request = world_core::authority::Request {
        sequence: restarted.next_sequence(),
        command: Command::SelectTarget(Some(sl::SECOND)),
    };
    restarted.receive(&request.encode()?)?;
    let request = world_core::authority::Request {
        sequence: restarted.next_sequence(),
        command: Command::Attack,
    };
    if !restarted.receive(&request.encode()?)? {
        return Err("Native phase-two finishing strike".into());
    }
    for _ in 0..31 {
        restarted.advance(1. / 60.)?;
    }
    let won = restarted.checkpoint();
    if won.nation_mission.stage() != 5
        || !won.nation_mission.has_shadow_fragment()
        || won.battle_group.active()
        || won.wallet.gil() != 0
        || won.progression.wins != 1
        || restarted.state().party_battle.actor(healer).mp != 7
    {
        return Err("Native final victory attribution/resources".into());
    }
    restarted.save(&store, camera)?;
    let mut final_host = world_host::Host::diagnostic(make(&b, a)?);
    final_host.load(&store)?;
    if final_host.checkpoint() != won {
        return Err("Native final victory restart".into());
    }
    std::fs::remove_dir_all(root).map_err(|e| e.to_string())?;
    println!("PASS native admission, two owned forms, phase-one no reward, exact phase-two save57/journal43, Implosion120/no melee, second-form fragment/once-only victory/MP7 retained; private trusted level/time/HP fixtures, no ordinary profile or earned grind");
    Ok(())
}
