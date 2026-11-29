//! Prove independently scheduled runtime against a private bundle with no DAT reads.
use glam::Vec2;
use std::{path::Path, thread, time::Duration};
use world_core::{authority::Authority, collision::CollisionWorld};
use world_host::{
    save::{Camera, SaveStore},
    transport::Client,
};
fn main() -> Result<(), String> {
    let path = std::env::args()
        .nth(1)
        .ok_or("runtime_clock_check <bundle> <private profile directory>")?;
    let root = std::env::args()
        .nth(2)
        .ok_or("missing private profile directory")?;
    let root = Path::new(&root);
    let bundle = asset_cache::bundle::ExplorationBundle::read(Path::new(&path))?;
    let center = bundle.terrain.bounds().ok_or("empty terrain")?.center();
    let build = || {
        Authority::new(
            CollisionWorld::new(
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
    let mut client = Client::spawn(build()?, root.to_path_buf(), store.clone())?;
    client.active(true)?;
    let initial = client.state().unwrap().clock;
    thread::sleep(Duration::from_millis(50));
    client.refresh()?;
    if client.state().unwrap().clock != initial {
        return Err("clock bypassed entry".into());
    }
    client.enter("Explorer".into())?;
    let start = client.state().unwrap().player.position;
    client.frame(Vec2::X, 0.)?;
    thread::sleep(Duration::from_millis(120));
    client.refresh()?;
    let ticks = client.state().unwrap().clock.ticks() - initial.ticks();
    if ticks < 4 || client.state().unwrap().player.position.distance(start) < 0.1 {
        return Err("runtime did not advance without rendered frames".into());
    }
    let sequence = client.next_sequence();
    if client.step(Vec2::X, 0., 100.).is_ok() || client.next_sequence() != sequence {
        return Err("runtime accepted client elapsed".into());
    }
    thread::sleep(Duration::from_millis(300));
    client.refresh()?;
    let stopped = client.state().unwrap().player.position;
    let clock = client.state().unwrap().clock;
    thread::sleep(Duration::from_millis(80));
    client.refresh()?;
    if client.state().unwrap().player.position != stopped
        || client.state().unwrap().clock.ticks() <= clock.ticks()
    {
        return Err("input lease/independent clock failed".into());
    }
    client.active(false)?;
    let frozen = client.state().unwrap().clock;
    thread::sleep(Duration::from_millis(80));
    client.refresh()?;
    if client.state().unwrap().clock != frozen {
        return Err("inactive runtime advanced".into());
    }
    let camera = Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    };
    client.save(&store, camera)?;
    drop(client);
    let mut restarted = Client::spawn(build()?, root.to_path_buf(), store.clone())?;
    restarted.enter(String::new())?;
    restarted.load(&store)?;
    if restarted.state().unwrap().player.position != stopped
        || restarted.state().unwrap().clock != frozen
    {
        return Err("runtime durable restart mismatch".into());
    }
    println!("Runtime host clock/entry/frame independence/input expiry/inactivity/save/restart passed: {ticks} ticks without frames, {:.2}m walked.",stopped.distance(start));
    Ok(())
}
