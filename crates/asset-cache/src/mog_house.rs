//! re775: the private Mog House list (`FFXI_MOG_HOUSES`).
//!
//! Two kinds of rows, both from owned files:
//! - `entrance`: a town's residential trigger (`zmr*`) that
//!   `world_core::mog_house` knows as a LandSandBoat Mog House line, with
//!   its box and the arrival marker it names in the same zone file (the
//!   street outside the door). The viewer hands these to the host as trusted
//!   session configuration (`world_core::mog_house::Catalog`).
//! - `room`: a room model id and its baked landscape bundle (the owned
//!   file at file-table slot 100 + model, baked with `viewer --bake-zone`),
//!   which the viewer draws while the player is inside.
//!
//! Format (UTF-8, `#` comments): the header `FFXI_MOG_HOUSES_V1`, then
//! `entrance <zone> <entrance> <tag> <cx> <cy> <cz> <yaw> <sx> <sy> <sz>
//! <ax> <ay> <az> <heading>` (engine frame) and `room <model> <bundle>`
//! rows, tab separated; a relative bundle resolves against the list's
//! directory. `bake_mog_houses` writes it.
use std::path::{Path, PathBuf};
use world_core::mog_house::{Catalog, Entrance};

pub const HEADER: &str = "FFXI_MOG_HOUSES_V1";
const MAX_BYTES: u64 = 64 * 1024;

/// One drawn room.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Room {
    pub model: u16,
    pub bundle: PathBuf,
}

/// A read list.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct List {
    pub catalog: Catalog,
    pub rooms: Vec<Room>,
}

impl List {
    pub fn room(&self, model: u16) -> Option<&Room> {
        self.rooms.iter().find(|r| r.model == model)
    }
}

/// The file-table slot of a room model's owned file.
pub fn room_slot(model: u16) -> usize {
    100 + usize::from(model)
}

/// The entrances of one owned zone file of `zone`: every trigger whose tag
/// is a Mog House line of the zone, with the marker it names in the file.
pub fn entrances(zone: u16, bytes: &[u8]) -> Result<Vec<Entrance>, String> {
    let records = formats::zone_line::zone_lines(bytes)?;
    let mut out = Vec::new();
    for t in records.iter().filter(|r| r.is_trigger()) {
        let Some(exit) = world_core::mog_house::exit_for_line(zone, t.tag) else {
            continue;
        };
        let target = t.target.unwrap();
        let Some(marker) = records.iter().find(|r| !r.is_trigger() && r.tag == target) else {
            return Err(format!(
                "zone {zone}: Mog House line {} names no marker in its own file",
                formats::zone_line::tag_text(&t.tag)
            ));
        };
        out.push(Entrance {
            zone,
            entrance: exit.entrance,
            tag: t.tag,
            centre: glam::Vec3::from_array(t.centre_engine()),
            yaw: t.yaw,
            scale: glam::Vec3::from_array(t.scale),
            arrival: glam::Vec3::from_array(marker.centre_engine()),
            arrival_heading: crate::zone_lines::arrival_heading(marker),
        });
    }
    Ok(out)
}

/// The list text of these entrances and rooms.
pub fn format(entrances: &[Entrance], rooms: &[Room]) -> String {
    let mut out = format!(
        "{HEADER}\n# FFXI New Engine Mog House list (re775): owned entrance triggers and room bundles.\n"
    );
    for e in entrances {
        let f = [
            e.centre.x,
            e.centre.y,
            e.centre.z,
            e.yaw,
            e.scale.x,
            e.scale.y,
            e.scale.z,
            e.arrival.x,
            e.arrival.y,
            e.arrival.z,
            e.arrival_heading,
        ]
        .iter()
        .map(|v| format!("{v}"))
        .collect::<Vec<_>>()
        .join("\t");
        out.push_str(&format!(
            "entrance\t{}\t{}\t{}\t{f}\n",
            e.zone,
            e.entrance,
            String::from_utf8_lossy(&e.tag)
        ));
    }
    for r in rooms {
        out.push_str(&format!("room\t{}\t{}\n", r.model, r.bundle.display()));
    }
    out
}

/// Parse a list (bundles resolved against `parent`).
pub fn parse(text: &str, parent: &Path) -> Result<List, String> {
    let mut lines = text.lines();
    if lines.next() != Some(HEADER) {
        return Err(format!("Expected {HEADER} Mog House list header."));
    }
    let mut list = List::default();
    for line in lines.filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let f: Vec<&str> = line.split('\t').collect();
        match f[..] {
            ["entrance", zone, entrance, tag, ref rest @ ..] if rest.len() == 11 => {
                let n = rest
                    .iter()
                    .map(|v| {
                        v.parse::<f32>()
                            .map_err(|_| format!("Mog House row: {line}"))
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                let tag: [u8; 4] = tag
                    .as_bytes()
                    .try_into()
                    .map_err(|_| format!("Mog House tag: {line}"))?;
                list.catalog.entrances.push(Entrance {
                    zone: zone.parse().map_err(|_| format!("zone: {line}"))?,
                    entrance: entrance.parse().map_err(|_| format!("entrance: {line}"))?,
                    tag,
                    centre: glam::Vec3::new(n[0], n[1], n[2]),
                    yaw: n[3],
                    scale: glam::Vec3::new(n[4], n[5], n[6]),
                    arrival: glam::Vec3::new(n[7], n[8], n[9]),
                    arrival_heading: n[10],
                });
            }
            ["room", model, bundle] => {
                if bundle.is_empty() || bundle.chars().any(char::is_control) {
                    return Err(format!("Mog House room path: {line}"));
                }
                let path = Path::new(bundle);
                let model: u16 = model.parse().map_err(|_| format!("model: {line}"))?;
                if list.rooms.iter().any(|r| r.model == model) {
                    return Err(format!("Mog House room {model} is listed twice"));
                }
                list.rooms.push(Room {
                    model,
                    bundle: if path.is_absolute() {
                        path.to_path_buf()
                    } else {
                        parent.join(path)
                    },
                });
            }
            _ => return Err(format!("Mog House row: {line}")),
        }
    }
    list.catalog.validate()?;
    Ok(list)
}

/// Read a list file.
pub fn read(path: &Path) -> Result<List, String> {
    use std::io::Read;
    let mut text = String::new();
    std::fs::File::open(path)
        .map_err(|e| format!("Open Mog House list {}: {e}", path.display()))?
        .take(MAX_BYTES + 1)
        .read_to_string(&mut text)
        .map_err(|e| e.to_string())?;
    if text.len() as u64 > MAX_BYTES {
        return Err("Mog House list exceeds 64 KiB.".into());
    }
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    parse(&text, parent)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_round_trips_and_refuses_unknown_lines() {
        let e = Entrance {
            zone: 230,
            entrance: 1,
            tag: *b"zmr0",
            centre: glam::Vec3::new(1.5, -2., 3.25),
            yaw: 0.5,
            scale: glam::Vec3::new(2., 4., 1.),
            arrival: glam::Vec3::new(1., -2., 1.),
            arrival_heading: -1.,
        };
        let rooms = vec![Room {
            model: 0x121,
            bundle: PathBuf::from("rooms/mh-sandoria.bin"),
        }];
        let text = format(&[e], &rooms);
        let list = parse(&text, Path::new("/pkg")).unwrap();
        assert_eq!(list.catalog.entrances, vec![e]);
        assert_eq!(
            list.room(0x121).unwrap().bundle,
            PathBuf::from("/pkg/rooms/mh-sandoria.bin")
        );
        let bad = text.replace("zmr0", "zmr9");
        assert!(parse(&bad, Path::new("/pkg")).is_err());
        assert!(parse("nope\n", Path::new("/")).is_err());
    }

    /// Owned data: every LandSandBoat Mog House line of the engine's towns
    /// is a trigger of its zone's owned file whose marker stands in the
    /// same file, and every room model's file is a zone file.
    #[test]
    fn owned_towns_hold_their_mog_house_lines_and_rooms() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let root = PathBuf::from(root);
        let tables = formats::ftable::FileTables::open(&root).unwrap();
        let read = |slot: usize| {
            let r = tables.resolve(slot)?;
            std::fs::read(formats::ftable::FileTables::path_for(&root, &r)).ok()
        };
        let mut found = 0;
        for exit in world_core::mog_house::exits() {
            let bytes = read(100 + usize::from(exit.zone)).unwrap();
            let e = entrances(exit.zone, &bytes).unwrap();
            let mine: Vec<_> = e.iter().filter(|x| x.entrance == exit.entrance).collect();
            assert_eq!(mine.len(), exit.lines.len(), "zone {}", exit.zone);
            for x in mine {
                println!(
                    "zone {} {} arrival {} LandSandBoat exit {} ({:.1} m) box {} {}",
                    exit.zone,
                    String::from_utf8_lossy(&x.tag),
                    x.arrival,
                    exit.position,
                    x.arrival.distance(exit.position),
                    x.centre,
                    x.scale
                );
                assert!(x.arrival.is_finite() && x.scale.min_element() > 0.);
                found += 1;
            }
            for model in [exit.own_model, exit.other_model] {
                match read(room_slot(model)) {
                    Some(room) => assert!(formats::zone_line::zone_lines(&room).is_ok()),
                    // The nation and Jeuno rooms are in every install.
                    None => {
                        assert!(!(0x100..=0x123).contains(&model), "room {model:#x}");
                        println!("room {model} (slot {}) is not installed", room_slot(model));
                    }
                }
            }
        }
        assert!(found >= 20, "{found}");
    }
}
