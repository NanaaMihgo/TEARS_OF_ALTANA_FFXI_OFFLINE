//! Prove host character entry and durable task restart from a private bundle/profile.
use glam::{Vec2, Vec3, Vec3Swizzles};
use world_core::authority::{Authority, Command, Request};
use world_host::{
    identity::CharacterEntry,
    save::{Camera, SaveStore},
    Host,
};
fn send(server: &mut Host, command: Command) -> Result<bool, String> {
    let packet = Request {
        sequence: server.next_sequence(),
        command,
    }
    .encode()?;
    server.receive(&packet)
}
fn walk_to(server: &mut Host, target: Vec3) -> Result<(), String> {
    for _ in 0..1800 {
        let delta = (target - server.state().player.position).xz();
        if delta.length() < 1.2 {
            return Ok(());
        }
        send(
            server,
            Command::Input {
                movement: Vec2::new(delta.x, -delta.y).normalize_or_zero(),
                yaw: 0.,
            },
        )?;
        server.advance(1. / 60.)?;
        let feet = server.state().player.position;
        let support = server
            .state()
            .collision
            .ground(feet.xz(), feet.y + 0.01)
            .ok_or("authority lost ground support")?;
        if (support.height - feet.y).abs() > 0.02 || !server.state().collision.can_stand(feet, 0.3)
        {
            return Err("authority left valid walkable ground".into());
        }
    }
    Err("standalone authority route blocked".into())
}
fn main() -> Result<(), String> {
    let path = std::env::args()
        .nth(1)
        .ok_or("host_route_check <bundle> <private profile directory>")?;
    let root = std::env::args()
        .nth(2)
        .ok_or("missing private profile directory")?;
    let root = std::path::Path::new(&root);
    let bundle = asset_cache::bundle::ExplorationBundle::read(std::path::Path::new(&path))?;
    let center = bundle.terrain.bounds().ok_or("empty terrain")?.center();
    let build = || {
        Authority::new(
            world_core::collision::CollisionWorld::new(
                bundle
                    .terrain
                    .indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
            ),
            Vec2::new(center[0], center[2]),
        )
    };
    let store = SaveStore::new(root, bundle.zone);
    let mut entry = CharacterEntry::load(root);
    let mut server = Host::new(build()?, entry.gate(), store.clone());
    let camera = Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    };
    if send(&mut server, Command::Interact).is_ok() || server.save(&store, camera).is_ok() {
        return Err("host accepted gameplay before character entry".into());
    }
    entry.enter("Explorer".into())?;
    let guide = server.state().npcs[0].position;
    let scout = server.state().npcs[1].position;
    if send(&mut server, Command::Interact)? {
        return Err("distant dialogue accepted".into());
    }
    walk_to(&mut server, guide)?;
    if !send(&mut server, Command::Interact)? {
        return Err("Guide interaction rejected".into());
    }
    send(&mut server, Command::CloseDialogue)?;
    walk_to(&mut server, scout)?;
    if !send(&mut server, Command::Interact)? {
        return Err("Scout interaction rejected".into());
    }
    server.save(&store, camera)?;
    let partial = store.read()?;
    drop(entry);
    if send(&mut server, Command::Interact).is_ok() {
        return Err("closed character session still accepted intent".into());
    }
    let mut selected = CharacterEntry::load(root);
    let mut restarted = Host::new(build()?, selected.gate(), store.clone());
    if restarted.load(&store).is_ok() {
        return Err("host loaded gameplay before character selection".into());
    }
    selected.enter(String::new())?;
    if restarted.load(&store)? != camera
        || restarted.state().journey != partial.journey
        || restarted.state().clock != partial.clock
    {
        return Err("host durable restart lost state".into());
    }
    walk_to(&mut restarted, guide)?;
    if !send(&mut restarted, Command::Interact)? || restarted.state().journey.tokens() != 1 {
        return Err("restarted trail completion failed".into());
    }
    send(&mut restarted, Command::CloseDialogue)?;
    send(&mut restarted, Command::Interact)?;
    if restarted.state().journey.tokens() != 1 {
        return Err("duplicate reward".into());
    }
    restarted.save(&store, camera)?;
    let completed = store.read()?;
    drop(selected);
    let mut final_entry = CharacterEntry::load(root);
    let mut final_host = Host::new(build()?, final_entry.gate(), store.clone());
    final_entry.enter(String::new())?;
    final_host.load(&store)?;
    if final_host.state().journey.tokens() != 1 || final_host.state().clock != completed.clock {
        return Err("completed host restart lost reward/time".into());
    }
    println!("host character entry/durable task/restarts passed: {:.2}m walked, {} token, {} ticks, {} ordered requests",
        restarted.state().player.distance_walked, restarted.state().journey.tokens(),
        restarted.state().clock.ticks(), restarted.next_sequence());
    Ok(())
}
