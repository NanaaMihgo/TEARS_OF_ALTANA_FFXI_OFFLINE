//! Short cache integration check: conditional room admission and midbattle restore.
//! No profiles, earned leveling, source installation or automatic fight/grind.
use asset_cache::{area, bundle::ExplorationBundle};
use glam::{Vec2, Vec3};
use std::{path::Path, sync::Arc};
use world_core::{
    authority::{Authority, Command, Request},
    collision::CollisionWorld,
    jobs::{Career, Job},
};

fn make(
    bundle: &ExplorationBundle,
    definition: Arc<world_core::area::Definition>,
) -> Result<Authority, String> {
    let collision = CollisionWorld::new(
        bundle
            .terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
    );
    Authority::new_area(collision, Vec2::ZERO, bundle.zone, definition)
}
fn send(host: &mut Authority, command: Command) -> Result<bool, String> {
    host.request(Request {
        sequence: host.next_sequence(),
        command,
    })
}
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 3 {
        return Err("battlefield_admission <bundle> <population> <journey-route:1|2>".into());
    }
    let route = args[2].parse::<u8>().map_err(|e| e.to_string())?;
    if !matches!(route, 1 | 2) {
        return Err("Expected route 1 or 2".into());
    }
    let bundle = ExplorationBundle::read(Path::new(&args[0]))?;
    let area = Arc::new(area::read(Path::new(&args[1]))?);
    let mut host = make(&bundle, area.clone())?;
    let mut cp = host.checkpoint();
    cp.career =
        Career::start_campaign_encounters(Job::Warrior, world_core::campaign::Campaign::SanDoria)?;
    cp.magic.mana = world_core::resources::caps(cp.career).mp;
    cp.inventory.add(world_core::inventory::Item::OnionSword, 1);
    {
        let cp = cp.data_mut();
        cp.inventory
            .equip(Some(world_core::inventory::Item::OnionSword), cp.career)
    };
    let healer = world_core::party::Member::SanDoriaHealer;
    cp.career.recruit_companion(healer)?;
    cp.career.invite_companion(healer)?;
    cp.party_battle = world_core::party_battle::State::adopt(cp.career)?;
    let mut mission = [0; 24];
    mission[..8].copy_from_slice(b"FFXIMISS");
    mission[8..12].copy_from_slice(&5u32.to_le_bytes());
    mission[12..16].copy_from_slice(&31u32.to_le_bytes());
    mission[16] = 6;
    mission[17] = 10;
    mission[18..20].copy_from_slice(&5u16.to_le_bytes());
    mission[23] = route;
    cp.nation_mission = world_core::nation_mission::Progress::decode(&mission)?;
    let circle = area
        .actors()
        .iter()
        .find(|a| a.name == "Burning Circle")
        .ok_or("Missing Circle")?;
    let mut placed = false;
    for offset in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
        let expected = circle.home + offset * 1.5;
        if let Some(ground) = host
            .state()
            .collision
            .ground(Vec2::new(expected.x, expected.z), expected.y + 0.6)
        {
            cp.position = Vec3::new(expected.x, ground.height, expected.z);
            if host.restore(cp.clone()).is_ok() {
                placed = true;
                break;
            }
        }
    }
    if !placed || !send(&mut host, Command::Interact)? {
        return Err("Cannot approach/talk to the Circle".into());
    }
    if let Some(reason) = host.state().battlefield_entry_blocker() {
        return Err(format!("Admission blocked: {reason}"));
    }
    let resources = (host.state().health.hp, host.state().magic.mana);
    if !send(&mut host, Command::EnterBattlefield)? {
        return Err("Admission rejected".into());
    }
    if resources != (host.state().health.hp, host.state().magic.mana) {
        return Err("Admission refilled resources".into());
    }
    let saved = host.checkpoint();
    let mut restarted = make(&bundle, area)?;
    restarted.restore(saved.clone())?;
    if restarted.checkpoint() != saved || !saved.battle_group.room_transport() {
        return Err("Room restore mismatch".into());
    }
    println!("PASS conditional admission and exact midbattle restore; scene={:016x} arena={:?}; no profiles/grind", bundle.zone, saved.position);
    Ok(())
}
