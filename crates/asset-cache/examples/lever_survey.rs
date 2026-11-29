//! Owned-data survey for levers and switches (re744; private
//! SPEC-field-levers-re744): `lever_survey <zone>...` (FFXI_DATA_DIR).
//!
//! For every zone with a lever-like entity name it prints the zone's
//! lever-like entities and door actors (id, name, whether it has its own
//! event), every door object (tag with `door/<tag>/open` and `clos`
//! programs) with its box, and the `_` boxes with no program. Each lever
//! entity's own events run headlessly (every page confirmed, the default of
//! every choice, at most 40 s) and every door status any actor receives is
//! printed with the camera target at that frame and its nearest boxes.
use engine::event::{Actor, CameraView, Player, Setup};
use formats::event::script::{ANY_EVENT, LABEL_ENTRY};
use formats::event::PLAYER_ACTOR;
use glam::Vec3;
use std::path::PathBuf;

const WORDS: [&str; 10] = [
    "lever",
    "switch",
    "apparatus",
    "crank",
    "valve",
    "handle",
    "mechanism",
    "wheel",
    "chain",
    "panel",
];

fn lever_like(name: &str) -> bool {
    name.split(|c: char| !c.is_ascii_alphanumeric())
        .any(|w| WORDS.iter().any(|x| w.eq_ignore_ascii_case(x)))
}

fn nearest(boxes: &[formats::sub_area::DoorBox], p: Vec3) -> String {
    let mut all: Vec<(f32, String)> = boxes
        .iter()
        .map(|b| {
            (
                asset_cache::field_doors::box_distance(b, p.to_array()),
                String::from_utf8_lossy(&b.tag).to_string(),
            )
        })
        .collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    all.iter()
        .take(3)
        .map(|(d, t)| format!("{t} {d:.1}"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR")?)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let tables = formats::ftable::FileTables::open(&root).map_err(|e| e.to_string())?;
    let read = |slot: usize| -> Result<Vec<u8>, String> {
        let r = tables.resolve(slot).ok_or("not in tables")?;
        std::fs::read(formats::ftable::FileTables::path_for(&root, &r)).map_err(|e| e.to_string())
    };
    let literal = std::fs::read(root.join("ROM/0/75.DAT")).map_err(|e| e.to_string())?;
    let calibration = std::fs::read(root.join("ROM/0/126.DAT")).map_err(|e| e.to_string())?;
    let all_names = std::env::var_os("LEVER_SURVEY_ALL").is_some();
    let home = Vec3::from_array(world_core::campaign::INITIAL_HOME);
    for zone in &a {
        let zone: u16 = zone.parse().map_err(|_| "zone")?;
        let (Ok(bytes), Ok(name_file)) = (
            read(100 + usize::from(zone)),
            read(6720 + usize::from(zone)),
        ) else {
            continue;
        };
        let Ok(names) = formats::entity_names::EntityNames::decode(&name_file) else {
            continue;
        };
        let names: Vec<(u32, String)> = names
            .rows()
            .iter()
            .map(|r| (r.id, String::from_utf8_lossy(r.name_bytes).to_string()))
            .collect();
        if !names.iter().any(|(_, n)| lever_like(n))
            && std::env::var_os("LEVER_SURVEY_ANY").is_none()
        {
            continue;
        }
        let boxes = formats::sub_area::zone_door_boxes(&bytes).unwrap_or_default();
        let mut log = Vec::new();
        let doors = asset_cache::event_doors::bake_zone_with(
            zone,
            &bytes,
            (&literal, &calibration),
            &[],
            true,
            &mut log,
        )
        .ok();
        let events = asset_cache::events::bake(&root, &[u32::from(zone)])
            .and_then(|c| c.load())
            .ok();
        let ev = events.as_ref().and_then(|e| e.zone(u32::from(zone)));
        let has_event = |id: u32| {
            ev.is_some_and(|z| {
                z.data.script.blocks.iter().any(|b| {
                    b.actor == id
                        && b.entries
                            .iter()
                            .any(|en| en.id != LABEL_ENTRY && en.id != ANY_EVENT)
                })
            })
        };
        println!("== zone {zone}");
        for (id, n) in &names {
            let door = asset_cache::field_doors::is_door_actor_name(n.as_bytes());
            if lever_like(n) || door || all_names {
                println!(
                    "  entity {id:#010x} {:?}{}{}{}",
                    n,
                    if lever_like(n) { " LEVER" } else { "" },
                    if door { " DOOR" } else { "" },
                    if has_event(*id) { " event" } else { "" }
                );
            }
        }
        let programmed: Vec<[u8; 4]> = doors
            .as_ref()
            .map(|d| d.doors.iter().map(|d| d.tag).collect())
            .unwrap_or_default();
        for d in doors.iter().flat_map(|d| &d.doors) {
            let b = boxes.iter().find(|b| b.tag == d.tag);
            println!(
                "  object {} parts {} open {}t{}",
                String::from_utf8_lossy(&d.tag),
                d.parts.len(),
                d.open.length,
                b.map_or(" no box".to_string(), |b| {
                    let c = b.centre_engine();
                    format!(
                        " box ({:.1}, {:.1}, {:.1}) ext ({:.2}, {:.2}, {:.2}) yaw {:.2}",
                        c[0], c[1], c[2], b.scale[0], b.scale[1], b.scale[2], b.yaw
                    )
                })
            );
        }
        for b in boxes.iter().filter(|b| !programmed.contains(&b.tag)) {
            let c = b.centre_engine();
            println!(
                "  box-only {} ({:.1}, {:.1}, {:.1}) ext ({:.2}, {:.2}, {:.2})",
                String::from_utf8_lossy(&b.tag),
                c[0],
                c[1],
                c[2],
                b.scale[0],
                b.scale[1],
                b.scale[2]
            );
        }
        let Some(z) = ev else {
            println!("  no events");
            continue;
        };
        for (id, n) in names.iter().filter(|(_, n)| lever_like(n)) {
            for block in z.data.script.blocks.iter().filter(|b| b.actor == *id) {
                for entry in &block.entries {
                    if entry.id == LABEL_ENTRY || entry.id == ANY_EVENT {
                        continue;
                    }
                    let parts = z.data.participants(entry.id);
                    let actors = parts
                        .iter()
                        .copied()
                        .filter(|a| *a != PLAYER_ACTOR)
                        .map(|a| Actor {
                            id: a,
                            spawned: false,
                            name: z.names.get(&a).cloned().unwrap_or_default(),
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
                    println!(
                        "  lever {id:#010x} {n:?} event {} participants {:?}",
                        entry.id,
                        parts
                            .iter()
                            .map(|p| format!(
                                "{p:#x}={}",
                                z.names.get(p).cloned().unwrap_or_default()
                            ))
                            .collect::<Vec<_>>()
                    );
                    let Ok(mut player) = Player::start(z.data.clone(), entry.id, setup) else {
                        println!("    does not start");
                        continue;
                    };
                    let (mut frames, mut seen) = (0u32, 0usize);
                    while !player.finished() && frames < 40 * 60 {
                        player.step(1. / 60., &|_| None);
                        frames += 1;
                        let statuses = player.door_statuses();
                        for s in &statuses[seen.min(statuses.len())..] {
                            let cam = player.camera().map(|c| c.target);
                            println!(
                                "    frame {frames} status {:#x} on {:#x} {:?} camera {}",
                                s.status,
                                s.actor,
                                z.names.get(&s.actor).cloned().unwrap_or_default(),
                                cam.map_or("-".into(), |c| format!(
                                    "({:.1}, {:.1}, {:.1}) near {}",
                                    c.x,
                                    c.y,
                                    c.z,
                                    nearest(&boxes, c)
                                ))
                            );
                        }
                        seen = statuses.len();
                        if let Some(d) = player.dialogue() {
                            let _ = d;
                            player.confirm();
                        }
                        if player.choice().is_some() {
                            player.choose(true);
                        }
                    }
                    println!("    ran {frames} frames");
                }
            }
        }
    }
    Ok(())
}
