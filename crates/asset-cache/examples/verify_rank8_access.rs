//! Local route geometry/one-way ledge check only. No profiles, battles, earning
//! or full-route tour. Does not certify the unpublished mission pack playable.
use asset_cache::bundle::ExplorationBundle;
use glam::{Vec2, Vec3};
use std::path::Path;
use world_core::{
    collision::{CollisionWorld, Player},
    nation_mission::{
        journey,
        rank_seven::{self as rank, world as poses},
    },
};
fn load(
    base: &Path,
    stage: &Path,
    scene: u64,
) -> Result<(ExplorationBundle, world_core::area::Definition), String> {
    let (bundle, area) = match scene {
        rank::BOSTAUNIEUX => (
            stage.join("bostaunieux-raw.bin"),
            stage.join("bostaunieux.area"),
        ),
        rank::WEST_RONFAURE => (base.join("ronfaure.bin"), stage.join("ronfaure-rank8.area")),
        journey::CHATEAU => (
            base.join("chateau-play.bin"),
            base.join("chateau-appointment.area"),
        ),
        _ => return Err("Unexpected rank7 route endpoint".into()),
    };
    Ok((
        ExplorationBundle::read(&bundle)?,
        asset_cache::area::read(&area)?,
    ))
}
fn collision(b: &ExplorationBundle) -> CollisionWorld {
    CollisionWorld::new(
        b.terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| b.terrain.vertices[i as usize].position)),
    )
}
fn supported(w: &CollisionWorld, mut p: Vec3) -> Result<Vec3, String> {
    let hit = w
        .ground(Vec2::new(p.x, p.z), p.y + 1.)
        .ok_or(format!("No ground at{p:?}"))?;
    if (hit.height - p.y).abs() > 1. {
        return Err(format!("Wrong floor at{p:?}:{}", hit.height));
    }
    p.y = hit.height;
    if !w.can_stand(p, 0.3) {
        return Err(format!("No body clearance at{p:?}"));
    }
    Ok(p)
}
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 2 {
        return Err("verify_rank8_access SERVICES_PACKAGE RANK8_STAGE".into());
    }
    let (base, stage) = (Path::new(&args[0]), Path::new(&args[1]));
    poses::validate_definition()?;
    let text =
        std::fs::read_to_string(stage.join("world-rank8.areas")).map_err(|e| e.to_string())?;
    if text.len() > 2 * 1024 * 1024 || text.lines().next() != Some("FFXI_AREAS_V1") {
        return Err("Invalid bounded catalog".into());
    }
    let mut scenes = Vec::new();
    for line in text
        .lines()
        .skip(1)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let f = line.split('\t').collect::<Vec<_>>();
        if f.len() != 8 {
            return Err("Invalid staged catalog row".into());
        }
        let area = asset_cache::area::read(&stage.join(f[2]))?;
        world_core::landscapes::validate(&area)?;
        scenes.push(area.binding().scene);
    }
    let graph = world_host::connections::Graph::read(&stage.join("rank8.connections"))?;
    graph.validate_catalog(&scenes)?;
    graph.validate_royal_pack(&scenes)?;
    graph.validate_stars_pack(&scenes)?;
    graph.validate_rank_seven_pack(&scenes)?;
    let mut checked = 0;
    for exit in graph
        .edges()
        .iter()
        .filter(|e| e.source() == rank::BOSTAUNIEUX || e.destination() == rank::BOSTAUNIEUX)
    {
        let (bundle, area) = load(base, stage, exit.source())?;
        let w = collision(&bundle);
        let start = supported(&w, exit.source_approach_hint())?;
        let (_, outward) = exit.map_hint();
        let mut p = Player::new(start);
        let obstacles = area
            .actors()
            .iter()
            .map(|a| world_core::collision::BodyObstacle {
                feet: a.home,
                radius: a.radius,
                height: a.height,
            })
            .collect::<Vec<_>>();
        let mut crossed = false;
        for _ in 0..60 {
            let before = p.position;
            p.tick_with_obstacles(
                &w,
                Vec2::new(outward.x, -outward.z),
                0.,
                1. / 60.,
                &obstacles,
            );
            if exit.crossed(before, p.position) {
                crossed = true;
                break;
            }
        }
        if !crossed {
            return Err(format!(
                "Production motor cannot reach gate{:016x}->{:016x};start{start:?} end{:?}",
                exit.source(),
                exit.destination(),
                p.position
            ));
        }
        let (bundle, area) = load(base, stage, exit.destination())?;
        let w = collision(&bundle);
        let arrival = supported(&w, exit.arrival_hint().0)?;
        if area.actors().iter().any(|a| {
            world_core::collision::BodyObstacle {
                feet: a.home,
                radius: a.radius,
                height: a.height,
            }
            .blocks(arrival)
        }) {
            return Err("Arrival occupied by actor".into());
        }
        checked += 1;
        println!(
            "PASS native local gate{:016x}->{:016x}: actual motor crossing, arrival{arrival:?}",
            exit.source(),
            exit.destination()
        );
    }
    if checked != 3 {
        return Err("Expected three new ordinary exits".into());
    }
    let (bundle, area) = load(base, stage, rank::BOSTAUNIEUX)?;
    let w = collision(&bundle);
    for id in [rank::SEWER_ATTENDANT, rank::SEWER_LID] {
        if area.actor(id).is_none()
            || poses::sewer_destination(rank::BOSTAUNIEUX, id) != Some(poses::LOWER_ARRIVAL)
        {
            return Err("Missing source-bound sewer service".into());
        }
        let p = supported(&w, poses::LOWER_ARRIVAL)?;
        if (p.y - poses::LOWER_ARRIVAL.y).abs() > 0.01 {
            return Err("Sewer target captured upper floor".into());
        }
    }
    if poses::sewer_destination(rank::WEST_RONFAURE, rank::SEWER_LID).is_some() {
        return Err("Sewer service accepted another scene".into());
    }
    let (bundle, _) = load(base, stage, rank::WEST_RONFAURE)?;
    let w = collision(&bundle);
    let start = supported(&w, poses::LEDGE_ARRIVAL)?;
    let mut drop = None;
    for direction in [
        Vec2::new(-1., -1.),
        Vec2::new(-1., 1.),
        Vec2::NEG_X,
        Vec2::Y,
        Vec2::NEG_Y,
        Vec2::X,
        Vec2::new(1., 1.),
        Vec2::new(1., -1.),
    ] {
        let mut p = Player::new(start);
        for _ in 0..1200 {
            p.tick(&w, Vec2::new(direction.x, -direction.y), 0., 1. / 60.);
            if !p.motion.airborne()
                && p.position.y < start.y - 4.
                && p.position.distance(start) < 80.
            {
                break;
            }
        }
        println!(
            "Local drop candidate direction{direction:?} ended{:?} motion{:?}",
            p.position, p.motion
        );
        if !p.motion.airborne() && p.position.y < start.y - 4. && p.position.distance(start) < 80. {
            drop = Some((p, direction));
            break;
        }
    }
    let (mut lower, direction) = drop.ok_or("No safe local ledge drop to ordinary field")?;
    let bottom = lower.position;
    for _ in 0..1800 {
        lower.tick(&w, Vec2::new(-direction.x, direction.y), 0., 1. / 60.);
        if poses::on_ledge(lower.position) {
            return Err("Field walking climbed straight back onto the isolated ledge".into());
        }
    }
    if poses::on_ledge(lower.position) {
        return Err("Field walking climbed straight back onto the isolated ledge".into());
    }
    println!("PASS NPC sewer landing19m below platform; actual local ledge drop{start:?}->{bottom:?}; reverse walking stays off ledge at{:?};{}areas/{}edges structurally connected. Full walks, host services, encounters and publication remain separate.",lower.position,scenes.len(),graph.edges().len());
    Ok(())
}
