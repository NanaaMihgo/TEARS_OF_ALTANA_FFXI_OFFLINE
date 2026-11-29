//! Exercise the converted standalone zone through own intent packets, without a window.
use glam::{Vec2, Vec3, Vec3Swizzles};
use world_core::authority::{Authority, Command, Request};
fn send(server: &mut Authority, command: Command) -> Result<bool, String> {
    let packet = Request {
        sequence: server.next_sequence(),
        command,
    }
    .encode()?;
    server.receive(&packet)
}
fn walk_to(server: &mut Authority, target: Vec3) -> Result<(), String> {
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
        .ok_or("authority_route_check <bundle>")?;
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
    let mut server = build()?;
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
    let saved = server.checkpoint();
    let mut restarted = build()?;
    restarted.restore(saved.clone())?;
    walk_to(&mut restarted, guide)?;
    if !send(&mut restarted, Command::Interact)? || restarted.state().journey.tokens() != 1 {
        return Err("restarted trail completion failed".into());
    }
    send(&mut restarted, Command::CloseDialogue)?;
    send(&mut restarted, Command::Interact)?;
    if restarted.state().journey.tokens() != 1 {
        return Err("duplicate reward".into());
    }
    println!("standalone authority route/restart passed: {:.2}m walked, {} token, {} ticks, {} ordered requests",
        restarted.state().player.distance_walked, restarted.state().journey.tokens(),
        restarted.state().clock.ticks(), restarted.next_sequence());
    Ok(())
}
