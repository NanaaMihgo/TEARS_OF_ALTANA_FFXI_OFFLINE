//! Main-thread and host cost of walking an area, without a window: at
//! standing points spread over its floor, the player is pushed in every
//! direction for a while, as with a movement key held, and each frame's wall
//! slide search (`play::slide`, the picture's thread) and movement step (the
//! host's thread) are timed.
//!
//! `walk_cost BUNDLE [--points N] [--headings N] [--frames N] [--speed X]
//!   [--unlimited]`
//!
//! Prints the median, 99th percentile and longest time of both, and the
//! places of the slowest frames. `walked` is a fingerprint of every pose and
//! direction; with `--unlimited`, which lifts the slide search's time limit
//! (`slide::BUDGET`), it is the same in every run, and a change that only
//! makes the searches faster keeps it. Nothing is written. Development only:
//! it measures, it does not check.
use glam::{Vec2, Vec3};
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;
use world_core::collision::{CollisionWorld, Player, Rules};

#[path = "../src/play/slide.rs"]
mod slide;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let usage =
        "walk_cost BUNDLE [--points N] [--headings N] [--frames N] [--speed X] [--unlimited]";
    let path = args.first().ok_or(usage)?;
    let option = |name: &str, default: f32| -> Result<f32, String> {
        match args.iter().position(|a| a == name) {
            Some(i) => args
                .get(i + 1)
                .and_then(|v| v.parse().ok())
                .ok_or(format!("{name} needs a number\n{usage}")),
            None => Ok(default),
        }
    };
    let points = option("--points", 60.)? as usize;
    let headings = option("--headings", 12.)? as usize;
    let frames = option("--frames", 60.)? as usize;
    let speed = option("--speed", 1.)?;
    let unlimited = args.iter().any(|a| a == "--unlimited");
    let bundle = asset_cache::bundle::ExplorationBundle::read(Path::new(path))?;
    let mesh = &bundle.terrain;
    let world = Arc::new(CollisionWorld::new(
        mesh.indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| [t[0], t[1], t[2]].map(|i| mesh.vertices[i as usize].position)),
    ));
    let last = slide::Last::default();
    let rules = Rules {
        speed: Rules::ORIGINAL.speed * speed,
        ..Rules::ORIGINAL
    };
    let (mut slides, mut steps) = (Vec::new(), Vec::new());
    let mut walked: u64 = 0xcbf2_9ce4_8422_2325;
    let mut went = 0.;
    let mut worst: Vec<(f64, Vec3, f32)> = Vec::new();
    for p in 0..points {
        let at = mesh.vertices[mesh.vertices.len() * (2 * p + 1) / (2 * points)].position;
        let Some(start) = world.spawn_near(Vec2::new(at[0], at[2])) else {
            continue;
        };
        for h in 0..headings {
            let yaw = h as f32 * std::f32::consts::TAU / headings as f32;
            let mut player = Player::new(start);
            for _ in 0..frames {
                let now = Instant::now();
                let way = if unlimited {
                    let until = Instant::now() + std::time::Duration::from_secs(60);
                    slide::intent_within(&world, player, Vec2::Y, yaw, rules, until)
                } else {
                    last.intent(&world, player, Vec2::Y, yaw, rules)
                };
                let slide_ms = now.elapsed().as_secs_f64() * 1e3;
                worst.push((slide_ms, player.position, yaw));
                slides.push(slide_ms);
                let before = player.position;
                let now = Instant::now();
                player.tick_with_rules(&world, way, (yaw, 1.), 1. / 60., &[], rules);
                steps.push(now.elapsed().as_secs_f64() * 1e3);
                went += player.position.distance(before);
                for v in player.position.to_array().into_iter().chain(way.to_array()) {
                    walked = (walked ^ u64::from(v.to_bits())).wrapping_mul(0x100_0000_01b3);
                }
            }
        }
    }
    for (name, times) in [("slide", &mut slides), ("step", &mut steps)] {
        times.sort_by(f64::total_cmp);
        let n = times.len();
        if n == 0 {
            return Err("no place to stand".into());
        }
        println!(
            "{name}_ms p50 {:.3} p99 {:.3} max {:.1} | over 5 ms: {:.2} % of {n}",
            times[n / 2],
            times[n * 99 / 100],
            times[n - 1],
            100. * times.iter().filter(|t| **t > 5.).count() as f64 / n as f64
        );
    }
    println!("walked {walked:016x} for {went:.0} m");
    worst.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (ms, at, yaw) in worst.iter().take(3) {
        println!(
            "  {ms:.1} ms at {:.2} {:.2} {:.2} yaw {yaw:.2}",
            at.x, at.y, at.z
        );
    }
    Ok(())
}
