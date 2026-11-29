//! Owned-data survey for the field-door binding (re737; private
//! SPEC-field-doors §7): where a door entity's own events stand the player
//! and the door, measured against the zone's door collision boxes.
//!
//! `door_event_poses <events.cache> <zone>...` (FFXI_DATA_DIR for the zone
//! files). For every event block whose actor's owned name names a door
//! (`asset_cache::field_doors::is_door_actor_name`), each of the block's own
//! events runs headlessly (every page confirmed, the default of every
//! choice, at most 40 s) and the survey prints, for the first placement the
//! script gives the player and every placement it gives the door actor
//! itself, the two nearest `_` boxes (tag, distance from the box footprint
//! and its height band).
//! The talk that starts a door's event stands at that door, so a placement
//! within talk reach of exactly one box is the door's own evidence.
use asset_cache::events;
use engine::event::{Actor, CameraView, Player, Setup};
use formats::event::PLAYER_ACTOR;
use glam::{Vec2, Vec3};
use std::path::{Path, PathBuf};

fn footprint(b: &formats::sub_area::DoorBox, p: Vec3) -> f32 {
    let c = b.centre_engine();
    let d = Vec2::new(p.x - c[0], p.z - c[2]);
    let (s, co) = b.yaw.sin_cos();
    let l = Vec2::new(d.x * co - d.y * s, d.x * s + d.y * co);
    let half = Vec2::new(b.scale[0], b.scale[2]) * 0.5;
    let flat = (l.abs() - half).max(Vec2::ZERO).length();
    // Feet (or a camera target) within the doorway's height band.
    let (bottom, top) = (c[1] - b.scale[1] * 0.5, c[1] + b.scale[1] * 0.5);
    let dy = (bottom - 0.5 - p.y).max(p.y - top - 0.5).max(0.);
    (flat * flat + dy * dy).sqrt()
}

fn nearest(boxes: &[formats::sub_area::DoorBox], p: Vec3) -> String {
    let mut all: Vec<(f32, String)> = boxes
        .iter()
        .map(|b| (footprint(b, p), String::from_utf8_lossy(&b.tag).to_string()))
        .collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    all.iter()
        .take(2)
        .map(|(d, t)| format!("{t} {d:.1} m"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.len() < 2 {
        return Err("door_event_poses <events.cache> <zone>...".into());
    }
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR")?)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let tables = formats::ftable::FileTables::open(&root).map_err(|e| e.to_string())?;
    let cache = events::read(Path::new(&a[0]))?;
    let home = Vec3::from_array(world_core::campaign::INITIAL_HOME);
    for zone in &a[1..] {
        let zone: u32 = zone.parse().map_err(|_| "zone")?;
        let z = cache
            .zone(zone)
            .ok_or(format!("zone {zone} not in cache"))?;
        let slot = tables
            .resolve(100 + zone as usize)
            .ok_or("zone file not in the tables")?;
        let bytes = std::fs::read(formats::ftable::FileTables::path_for(&root, &slot))
            .map_err(|e| e.to_string())?;
        let boxes = formats::sub_area::zone_door_boxes(&bytes)?;
        for block in &z.data.script.blocks {
            let name = z.names.get(&block.actor).cloned().unwrap_or_default();
            if !asset_cache::field_doors::is_door_actor_name(name.as_bytes()) {
                continue;
            }
            println!("zone {zone} {:#010x} {name}", block.actor);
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
                    println!("  event {event}: does not start");
                    continue;
                };
                let mut first_player = None;
                let mut door_poses: Vec<Vec3> = Vec::new();
                let mut frames = 0u32;
                let mut seen = 0usize;
                let mut at_open: Vec<String> = Vec::new();
                while !player.finished() && frames < 40 * 60 {
                    player.step(1. / 60., &|_| None);
                    frames += 1;
                    let statuses = player.door_statuses();
                    for s in &statuses[seen.min(statuses.len())..] {
                        if s.actor == block.actor && s.opens() && at_open.len() < 3 {
                            let mut text = String::from("open:");
                            if let Some(c) = player.camera() {
                                text += &format!(
                                    " camera target ({:.1}, {:.1}, {:.1}) nearest {}",
                                    c.target.x,
                                    c.target.y,
                                    c.target.z,
                                    nearest(&boxes, c.target)
                                );
                            }
                            if let Some(p) = player.actors().find(|a| a.id == PLAYER_ACTOR) {
                                text += &format!(" player nearest {}", nearest(&boxes, p.position));
                            }
                            at_open.push(text);
                        }
                    }
                    seen = statuses.len();
                    if player.dialogue().is_some() {
                        player.confirm();
                    }
                    if player.choice().is_some() {
                        player.choose(true);
                    }
                    for actor in player.actors() {
                        if actor.position.distance(home) < 0.01 {
                            continue;
                        }
                        if actor.id == PLAYER_ACTOR && first_player.is_none() {
                            first_player = Some(actor.position);
                        }
                        if actor.id == block.actor
                            && door_poses
                                .last()
                                .is_none_or(|p| p.distance(actor.position) > 0.1)
                        {
                            door_poses.push(actor.position);
                        }
                    }
                }
                let opens = player
                    .door_statuses()
                    .iter()
                    .filter(|s| s.actor == block.actor && s.opens())
                    .count();
                print!("  event {event}: door opens {opens}");
                if let Some(p) = first_player {
                    print!(
                        "; player first at ({:.1}, {:.1}, {:.1}) nearest {}",
                        p.x,
                        p.y,
                        p.z,
                        nearest(&boxes, p)
                    );
                }
                for t in &at_open {
                    print!("; {t}");
                }
                for p in door_poses.iter().take(3) {
                    print!(
                        "; door at ({:.1}, {:.1}, {:.1}) nearest {}",
                        p.x,
                        p.y,
                        p.z,
                        nearest(&boxes, *p)
                    );
                }
                println!();
            }
        }
    }
    Ok(())
}
