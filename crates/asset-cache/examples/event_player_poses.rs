//! Private, read-only probe (re747): every place a zone's own events put
//! the player.
//!
//! `event_player_poses <zone>...` (FFXI_DATA_DIR for the owned install).
//! Every event of every block of the zone's owned scripts runs headlessly
//! (every page confirmed, the default of every choice, at most 40 s) from
//! a far-away start, and the probe prints each distinct player placement
//! (position and heading) the script gives, in order.
use asset_cache::events;
use engine::event::{Actor, CameraView, Player, Setup};
use formats::event::PLAYER_ACTOR;
use glam::Vec3;
use std::path::PathBuf;

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.is_empty() {
        return Err("event_player_poses <zone>...".into());
    }
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR")?)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let home = Vec3::new(9999., 0., 9999.);
    for zone in &a {
        let zone: u32 = zone.parse().map_err(|_| "zone")?;
        let cache = events::bake(&root, &[zone]).and_then(|c| c.load())?;
        let z = cache
            .zone(zone)
            .ok_or(format!("zone {zone} has no events"))?;
        for block in &z.data.script.blocks {
            let name = z.names.get(&block.actor).cloned().unwrap_or_default();
            for entry in &block.entries {
                if entry.id == formats::event::script::LABEL_ENTRY
                    || entry.id == formats::event::script::ANY_EVENT
                {
                    continue;
                }
                let event = entry.id;
                let actors = z
                    .data
                    .participants(event)
                    .into_iter()
                    .filter(|id| *id != PLAYER_ACTOR)
                    .map(|id| Actor {
                        id,
                        spawned: false,
                        name: z.names.get(&id).cloned().unwrap_or_default(),
                        position: home,
                        heading: 0.,
                    })
                    .collect();
                let setup = Setup {
                    player: Actor {
                        id: PLAYER_ACTOR,
                        name: "Traveler".into(),
                        position: home,
                        heading: 0.,
                        spawned: false,
                    },
                    female: false,
                    actors,
                    camera: CameraView {
                        eye: home + Vec3::new(0., 2., -6.),
                        target: home,
                        fov: 0.9,
                        roll: 0.,
                    },
                    params: [0; 8],
                };
                let Ok(mut player) = Player::start(z.data.clone(), event, setup) else {
                    continue;
                };
                let mut poses: Vec<(Vec3, f32)> = Vec::new();
                let mut frames = 0u32;
                while !player.finished() && frames < 40 * 60 {
                    player.step(1. / 60., &|_| None);
                    frames += 1;
                    if player.dialogue().is_some() {
                        player.confirm();
                    }
                    if player.choice().is_some() {
                        player.choose(true);
                    }
                    if let Some(p) = player.actors().find(|a| a.id == PLAYER_ACTOR) {
                        if p.position.distance(home) > 0.01
                            && poses.last().is_none_or(|q| {
                                q.0.distance(p.position) > 0.05 || (q.1 - p.heading).abs() > 0.01
                            })
                        {
                            poses.push((p.position, p.heading));
                        }
                    }
                }
                if poses.is_empty() {
                    continue;
                }
                print!("zone {zone} {:#010x} {name} event {event}:", block.actor);
                for (p, h) in poses.iter().take(6) {
                    print!(" ({:.2}, {:.2}, {:.2}) h {:.2};", p.x, p.y, p.z, h);
                }
                if poses.len() > 6 {
                    print!(" ... {} placements", poses.len());
                }
                println!();
            }
        }
    }
    Ok(())
}
