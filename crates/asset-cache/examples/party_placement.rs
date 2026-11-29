//! Bounded companion placement/follow check on an owned cache. The roster is
//! explicitly injected for authoring; this does not test earned progression.
use asset_cache::{area, bundle::ExplorationBundle};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::{path::Path, sync::Arc};
use world_core::{
    authority::{Authority, Command, Request},
    campaign::Campaign,
    collision::CollisionWorld,
    jobs::{Career, Job},
    party::Member,
    party_battle,
};
fn authority(
    bundle: &ExplorationBundle,
    area: Arc<world_core::area::Definition>,
) -> Result<Authority, String> {
    let bounds = bundle.terrain.bounds().ok_or("Empty terrain")?;
    let center = (Vec3::from(bounds.min) + Vec3::from(bounds.max)) * 0.5;
    let collision = CollisionWorld::new(
        bundle
            .terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
    );
    Authority::new_area(collision, center.xz(), bundle.zone, area)
}
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 2 {
        return Err("party_placement <scene.bin> <population.area>".into());
    }
    let bundle = ExplorationBundle::read(Path::new(&args[0]))?;
    let area = Arc::new(area::read(Path::new(&args[1]))?);
    let mut host = authority(&bundle, area.clone())?;
    let mut cp = host.checkpoint();
    cp.career = Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria)?;
    for m in Member::ALL {
        cp.career.recruit_companion(m)?;
    }
    for m in Member::ALL[..5].iter().copied() {
        cp.career.invite_companion(m)?;
    }
    cp.party_battle = party_battle::State::adopt(cp.career)?;
    cp.magic.clamp_to_cap(0);
    host.restore(cp.clone())?;
    for _ in 0..2 {
        host.advance(1. / 60.)?;
    }
    let placed = host
        .state()
        .career
        .party()
        .members()
        .filter(|m| host.state().party_battle.actor(*m).placed)
        .count();
    if placed != 5 {
        return Err(format!(
            "Only {placed}/5 companions fit at the supported spawn"
        ));
    }
    let start = host.checkpoint();
    for yaw in [0., std::f32::consts::FRAC_PI_2] {
        let request = Request {
            sequence: host.next_sequence(),
            command: Command::Input {
                movement: Vec2::Y,
                yaw,
            },
        };
        if !host.request(request)? {
            return Err("Movement rejected".into());
        }
        for _ in 0..60 {
            host.advance(1. / 60.)?;
        }
    }
    // Held keyboard input belongs to the live client, not the character save.
    host.request(Request {
        sequence: host.next_sequence(),
        command: Command::Input {
            movement: Vec2::ZERO,
            yaw: 0.,
        },
    })?;
    host.advance(1. / 60.)?;
    let saved = host.checkpoint();
    let mut continued = authority(&bundle, area)?;
    continued.restore(saved.clone())?;
    for _ in 0..10 {
        host.advance(1. / 60.)?;
        continued.advance(1. / 60.)?;
    }
    if host.checkpoint() != continued.checkpoint() {
        return Err("Companion Continue diverged".into());
    }
    let moved = host
        .state()
        .career
        .party()
        .members()
        .filter(|m| {
            host.state().party_battle.actor(*m).position != start.party_battle.actor(*m).position
        })
        .count();
    println!("scene {:016x}: {placed}/5 placed, {moved}/5 moved; next 10 ticks identical after Continue; no leveling", bundle.zone);
    Ok(())
}
