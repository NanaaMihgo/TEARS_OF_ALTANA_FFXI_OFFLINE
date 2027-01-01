//! Every walking exit of an area catalog, and where it really sends the player
//! (re727).
//!
//! `audit_zone_exits <NEW out dir> <catalog .areas> <connections> [zone.lines]`
//! with `FFXI_DATA_DIR` set. Nothing outside the new directory is written.
//!
//! The connections (with the baked zone lines layered on, as play has them)
//! are the engine side: every authored row of every catalog scene, how it is
//! crossed (owned trigger boxes, an authored plane, a local portal), where it
//! is, and the arrival it gives. The owned side is the zone files themselves:
//!
//! - every zone file the client addresses as `100 + zone id` is read, and the
//!   word +0x2C of each of its zone-line records (the zone the record belongs
//!   to) must be that zone id; the catalog's verified landscapes must be those
//!   same files;
//! - a bound line's destination is the zone whose file holds its arrival
//!   marker, so it must be the engine destination's zone id;
//! - the owned area-name table names each zone.
//!
//! Each exit is also *walked*: a segment through its trigger or plane is given
//! to the bound graph's crossing query (the host's), which must return that
//! exit.
//!
//! Every arrival is checked (re730) on its destination's collision, loaded
//! from the catalog's bundle: the camera must start behind the player (yaw =
//! heading + half a circle), the arrival must stand on supported ground and
//! outside every trigger and plane of its area, and holding the forward key
//! through the player's own collision motor (original rules, the host's
//! crossing query on every tick) must walk 25 m, or to a wall, without
//! crossing anything; so must a fan of ±30° for 15 m. An engine-authored
//! arrival must also face away from its own return crossing (at least 90°;
//! a local portal's return is its area's nearest crossing), not straight at
//! any other crossing within 25 m (30°), and not into a wall nearer than
//! 5 m. An owned line's marker is the client's, so for it those last three
//! are reported only. Any problem makes the run fail (exit 1) after the
//! tables are written.
//!
//! `exits.tsv` is the full table, `triggers.tsv` every owned trigger of the
//! catalog's zones with its marker's zone and the engine exit (if any) that
//! carries it, `records.tsv` every zone-line record read, and `summary.txt`
//! the counts and every mismatch.
//!
//! Authoring aid: with `AUDIT_SWEEP="row[@x,y,z];..."` only those rows'
//! arrivals are checked, at 24 headings 15° apart (optionally moved), one
//! printed line each; nothing is written.
use formats::zone_line::{tag_text, ZoneLineRecord};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use world_core::collision::{CollisionWorld, Player, Rules, RUN_SPEED};
use world_host::connections::{zone_lines::ZoneLine, Exit, Graph};

struct Area {
    name: String,
    scene: u64,
    bin: PathBuf,
}

fn catalog(path: &Path) -> Result<Vec<Area>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let parent = path.parent().unwrap_or(Path::new("."));
    let mut out = Vec::new();
    for row in text
        .lines()
        .skip(1)
        .filter(|r| !r.is_empty() && !r.starts_with('#'))
    {
        let f: Vec<_> = row.split('\t').collect();
        let bin = parent.join(f.get(1).ok_or("catalog row without bundle")?);
        let scene = asset_cache::bundle::ExplorationBundle::zone_hint(&bin)?;
        out.push(Area {
            name: f[0].to_owned(),
            scene,
            bin,
        });
    }
    Ok(out)
}

fn row_numbers(text: &str) -> Vec<usize> {
    text.lines()
        .enumerate()
        .skip(1)
        .filter(|(_, l)| !l.is_empty() && !l.starts_with('#'))
        .map(|(i, _)| i + 1)
        .collect()
}

/// One owned zone file read through the client's file tables.
struct OwnedZone {
    zone: u16,
    path: String,
    records: Vec<ZoneLineRecord>,
}

fn v3(v: Vec3) -> String {
    format!("{:.2},{:.2},{:.2}", v.x, v.y, v.z)
}

/// The engine walking direction of a heading (`atan2(x, z)`).
fn along(heading: f32) -> Vec3 {
    Vec3::new(heading.sin(), 0., heading.cos())
}

/// The heading a player walks on arrival with the forward key: away from the
/// play camera, whose eye sits along its yaw from the player.
fn forward(camera_yaw: f32) -> f32 {
    camera_yaw + std::f32::consts::PI
}

/// Straight forward walk an arrival must give without a crossing (or to a
/// wall).
const CLEAR_WALK: f32 = 25.;
/// A wall closer than this straight ahead is an arrival facing a wall.
const NEAR_WALL: f32 = 5.;
/// How far a crossing counts as near an arrival.
const NEAR_CROSSING: f32 = 30.;

/// What the arrival checks found for one exit (re730).
struct Arrival {
    camera: String,
    ret: String,
    clearance: String,
    walk: String,
    fan: String,
    violations: Vec<String>,
}

/// One crossing of a scene: an owned trigger box or an authored plane.
enum Crossing {
    Box(Exit, ZoneLine),
    Plane(Exit),
}
impl Crossing {
    fn exit(&self) -> Exit {
        match self {
            Self::Box(e, _) | Self::Plane(e) => *e,
        }
    }
    fn name(&self, area_name: &dyn Fn(u64) -> String) -> String {
        match self {
            Self::Box(e, l) => format!("{} to {}", l.tag_text(), area_name(e.destination())),
            Self::Plane(e) => format!("the plane to {}", area_name(e.destination())),
        }
    }
    /// The point of the crossing's footprint nearest `p` (horizontal), and
    /// whether `p`'s height lies within its band (with a metre's margin).
    fn nearest(&self, p: Vec3) -> (Vec3, bool) {
        match self {
            Self::Box(_, l) => {
                let (s, c) = l.yaw.sin_cos();
                let (dx, dz) = (p.x - l.centre.x, p.z - l.centre.z);
                let lx = (dx * c - dz * s).clamp(-0.5 * l.scale.x, 0.5 * l.scale.x);
                let lz = (dx * s + dz * c).clamp(-0.5 * l.scale.z, 0.5 * l.scale.z);
                let q = Vec3::new(
                    l.centre.x + c * lx + s * lz,
                    p.y,
                    l.centre.z - s * lx + c * lz,
                );
                (q, (p.y - l.centre.y).abs() <= 0.5 * l.scale.y + 1.)
            }
            Self::Plane(e) => {
                let ([a, b], [lo, hi]) = e.plane_ends();
                let ab = b - a;
                let t = ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0., 1.);
                let q = a + ab * t;
                (Vec3::new(q.x, p.y, q.z), p.y >= lo - 1. && p.y <= hi + 1.)
            }
        }
    }
}

fn crossings_of(graph: &Graph, bound: &[(Exit, ZoneLine)], scene: u64) -> Vec<Crossing> {
    let mut out = Vec::new();
    for &e in graph.edges().iter().filter(|e| e.source() == scene) {
        if graph.owned(e) {
            out.extend(
                bound
                    .iter()
                    .filter(|(b, _)| b.source() == scene && b.destination() == e.destination())
                    .map(|(b, l)| Crossing::Box(*b, *l)),
            );
        } else {
            out.push(Crossing::Plane(e));
        }
    }
    out
}

fn wrap(a: f32) -> f32 {
    let t = std::f32::consts::TAU;
    (a + std::f32::consts::PI).rem_euclid(t) - std::f32::consts::PI
}

/// Holds the forward key with the camera at `yaw` from `from` through the
/// player's own collision motor (original rules, 1/60 s ticks), until it has
/// walked `metres`, crossed a link (the host's crossing query on every tick's
/// segment), or stopped against a wall. Returns the crossing, the distance
/// walked and whether it stopped at a wall.
fn motor_walk(
    world: &CollisionWorld,
    graph: &Graph,
    dest: u64,
    from: Vec3,
    yaw: f32,
    metres: f32,
    area_name: &dyn Fn(u64) -> String,
) -> (Option<String>, f32, bool) {
    let mut p = Player::new(from);
    let dt = 1. / 60.;
    let mut walked = 0f32;
    let mut mark = (0usize, 0f32);
    let ticks = (metres / RUN_SPEED * 60. * 4.) as usize;
    for tick in 0..ticks {
        let before = p.position;
        p.tick_with_rules(
            world,
            Vec2::new(0., 1.),
            (yaw, 1.),
            dt,
            &[],
            Rules::ORIGINAL,
        );
        let after = p.position;
        if let Some((e, l)) = graph.crossing_line(dest, before, after) {
            walked += (after - before).xz().length();
            return (
                Some(format!(
                    "crosses {} to {} after {walked:.1} m",
                    l.map(|l| l.tag_text())
                        .unwrap_or_else(|| "an authored plane".into()),
                    area_name(e.destination()),
                )),
                walked,
                false,
            );
        }
        walked += (after - before).xz().length();
        if walked >= metres {
            return (None, walked, false);
        }
        if tick - mark.0 >= 60 {
            if walked - mark.1 < 0.25 {
                return (None, walked, true);
            }
            mark = (tick, walked);
        }
    }
    (None, walked, true)
}

/// re730: every arrival starts with the camera behind the player, outside
/// every trigger and plane of its area, and pressing forward walks
/// [`CLEAR_WALK`] (or to a wall) without crossing anything, straight on and
/// in a fan of ±30° for 15 m. An engine-authored arrival (`!owned`) must
/// also face away from its own return crossing and not into a wall nearer
/// than [`NEAR_WALL`]; an owned line's marker is the client's, so for it
/// those two are reported only.
#[allow(clippy::too_many_arguments)]
fn check_arrival(
    world: &CollisionWorld,
    graph: &Graph,
    bound: &[(Exit, ZoneLine)],
    exit: Exit,
    arrival: Vec3,
    heading: f32,
    camera_yaw: f32,
    owned: bool,
    area_name: &dyn Fn(u64) -> String,
) -> Arrival {
    let dest = exit.destination();
    let mut violations = Vec::new();
    // The host puts the arrival on its supported ground (1 m band).
    let feet = match world.ground(arrival.xz(), arrival.y + 1.) {
        Some(g) if (g.height - arrival.y).abs() <= 1. => Vec3::new(arrival.x, g.height, arrival.z),
        _ => {
            violations.push("arrival has no supported ground".to_owned());
            arrival
        }
    };
    let off = wrap(camera_yaw - heading - std::f32::consts::PI);
    let camera = if off.abs() <= 0.02 {
        "behind".to_owned()
    } else {
        violations.push(format!(
            "camera not behind the player ({:.0} deg off)",
            off.to_degrees()
        ));
        format!("{:+.0} deg off behind", off.to_degrees())
    };
    let walking = forward(camera_yaw);
    let crossings = crossings_of(graph, bound, dest);
    // Outside every trigger and plane.
    for c in &crossings {
        let (q, level) = c.nearest(feet);
        let inside = match c {
            Crossing::Box(_, l) => l.contains(feet),
            Crossing::Plane(_) => false,
        };
        let d = q.xz().distance(feet.xz());
        if inside || (level && d < 1.) {
            violations.push(format!(
                "arrival {} {} ({d:.1} m)",
                if inside { "inside" } else { "on" },
                c.name(area_name)
            ));
        }
    }
    // Its own return: the links back to where it came from (a local portal:
    // the nearest crossing of its area).
    let returns: Vec<&Crossing> = if exit.local_portal() {
        crossings
            .iter()
            .min_by(|a, b| {
                let da = a.nearest(feet).0.xz().distance(feet.xz());
                let db = b.nearest(feet).0.xz().distance(feet.xz());
                da.total_cmp(&db)
            })
            .into_iter()
            .collect()
    } else {
        crossings
            .iter()
            .filter(|c| c.exit().destination() == exit.source())
            .collect()
    };
    let mut ret = Vec::new();
    for c in returns {
        let (q, _) = c.nearest(feet);
        let to = (q - feet).xz();
        if to.length() > NEAR_CROSSING {
            continue;
        }
        let angle = if to.length() < 1e-3 {
            0.
        } else {
            along(walking).xz().angle_to(to).abs().to_degrees()
        };
        ret.push(format!(
            "{} {:.0} m at {angle:.0} deg",
            c.name(area_name),
            to.length()
        ));
        if angle < 89.5 && !owned {
            violations.push(format!(
                "arrival faces its return {} ({angle:.0} deg, {:.0} m)",
                c.name(area_name),
                to.length()
            ));
        }
    }
    // Nor straight at any other crossing near it (one a wall stops the walk
    // short of still lies ahead of the player).
    if !owned {
        for c in &crossings {
            let (q, level) = c.nearest(feet);
            let to = (q - feet).xz();
            if !level || to.length() > CLEAR_WALK || to.length() < 1e-3 {
                continue;
            }
            let angle = along(walking).xz().angle_to(to).abs().to_degrees();
            if angle < 30. {
                violations.push(format!(
                    "arrival faces {} ({angle:.0} deg, {:.0} m)",
                    c.name(area_name),
                    to.length()
                ));
            }
        }
    }
    let ret = if ret.is_empty() {
        "none near".to_owned()
    } else {
        ret.join(" | ")
    };
    // Straight on, then the fan.
    let (crossed, walked, wall) =
        motor_walk(world, graph, dest, feet, camera_yaw, CLEAR_WALK, area_name);
    let walk = match &crossed {
        Some(c) => {
            violations.push(format!("arrival {c}"));
            c.clone()
        }
        None if wall => format!("wall after {walked:.1} m"),
        None => format!("clear {walked:.0} m"),
    };
    let clearance = format!("{:.1}", walked.min(CLEAR_WALK));
    if crossed.is_none() && wall && walked < NEAR_WALL && !owned {
        violations.push(format!("arrival faces a wall ({walked:.1} m)"));
    }
    let mut fan: Vec<(String, Vec<f32>)> = Vec::new();
    for k in -12i32..=12 {
        if k == 0 {
            continue;
        }
        let deg = k as f32 * 2.5;
        if let (Some(c), _, _) = motor_walk(
            world,
            graph,
            dest,
            feet,
            camera_yaw + deg.to_radians(),
            15.,
            area_name,
        ) {
            let to = c.split(" after").next().unwrap().to_owned();
            match fan.iter_mut().find(|(t, _)| *t == to) {
                Some((_, d)) => d.push(deg),
                None => fan.push((to, vec![deg])),
            }
        }
    }
    let fan = if fan.is_empty() {
        "clear".to_owned()
    } else {
        let text = fan
            .iter()
            .map(|(t, d)| {
                format!(
                    "{t} at {:+.1}..{:+.1} deg",
                    d.iter().copied().fold(f32::INFINITY, f32::min),
                    d.iter().copied().fold(f32::NEG_INFINITY, f32::max)
                )
            })
            .collect::<Vec<_>>()
            .join(" | ");
        if crossed.is_none() {
            violations.push(format!("arrival fan {text}"));
        }
        text
    };
    Arrival {
        camera,
        ret,
        clearance,
        walk,
        fan,
        violations,
    }
}

fn main() {
    if let Err(e) = run() {
        eprintln!("FAIL {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("set FFXI_DATA_DIR")?);
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (out, catalog_path, connections_path, lines_path) =
        match args.as_slice() {
            [o, c, n] => (o, c, n, None),
            [o, c, n, l] => (o, c, n, Some(l)),
            _ => return Err(
                "Use audit_zone_exits <NEW out dir> <catalog .areas> <connections> [zone.lines]"
                    .into(),
            ),
        };
    let out = PathBuf::from(out);
    if out.exists() {
        return Err("Output directory must be new".into());
    }
    let areas = catalog(Path::new(catalog_path))?;
    let text = std::fs::read_to_string(connections_path).map_err(|e| e.to_string())?;
    let rows = row_numbers(&text);
    let graph = Graph::parse(text.as_bytes())?;
    let lines = match lines_path {
        Some(p) => world_host::connections::zone_lines::parse(
            &std::fs::read(p).map_err(|e| format!("{p}: {e}"))?,
        )?,
        None => Vec::new(),
    };
    let (graph, bound) = graph.with_zone_lines(&lines)?;

    // The owned side: area names and every zone file `100 + zone id`.
    let tables = formats::ftable::FileTables::open(&root).map_err(|e| e.to_string())?;
    let names_ref = tables
        .resolve(formats::entity_names::AREA_NAME_SLOT)
        .ok_or("area-name slot missing")?;
    let names_bytes = std::fs::read(formats::ftable::FileTables::path_for(&root, &names_ref))
        .map_err(|e| e.to_string())?;
    let names =
        formats::entity_names::AreaNames::decode(&names_bytes).map_err(|e| e.to_string())?;
    let owned_name = |zone: u16| {
        names
            .get(zone)
            .map(|b| String::from_utf8_lossy(b).into_owned())
            .unwrap_or_else(|| format!("zone {zone}"))
    };
    let mut zones: Vec<OwnedZone> = Vec::new();
    let mut summary = String::new();
    let mut problems: Vec<String> = Vec::new();
    let mut zone_files: HashMap<u16, String> = HashMap::new();
    let mut residential_words = 0;
    for zone in 0u16..298 {
        let Some(r) = tables.resolve(100 + usize::from(zone)) else {
            continue;
        };
        let path = r.relative_path();
        zone_files.insert(zone, path.clone());
        let Ok(bytes) = std::fs::read(formats::ftable::FileTables::path_for(&root, &r)) else {
            continue;
        };
        let Ok(records) = formats::zone_line::zone_lines(&bytes) else {
            continue;
        };
        if records.is_empty() {
            continue;
        }
        // Word +0x2C names the record's zone; the residential (`zm`) records
        // name the residential area instead.
        for rec in &records {
            if rec.zone != i32::from(zone) && rec.tag.starts_with(b"zm") {
                residential_words += 1;
            } else if rec.zone != i32::from(zone) {
                problems.push(format!(
                    "{path} (zone {zone}): record {} names zone {}",
                    tag_text(&rec.tag),
                    rec.zone
                ));
            }
        }
        zones.push(OwnedZone {
            zone,
            path,
            records,
        });
    }
    let _ = writeln!(
        summary,
        "owned zone files read (slot 100 + zone id, with zone-line records): {}",
        zones.len()
    );
    // Marker tag -> owned zone.
    let mut marker_zone: HashMap<[u8; 4], (u16, ZoneLineRecord)> = HashMap::new();
    for z in &zones {
        for m in z.records.iter().filter(|r| !r.is_trigger()) {
            if let Some((other, _)) = marker_zone.insert(m.tag, (z.zone, *m)) {
                problems.push(format!(
                    "marker {} occurs in zones {other} and {}",
                    tag_text(&m.tag),
                    z.zone
                ));
            }
        }
    }
    // Catalog scenes -> verified landscape (owned zone id and file).
    let landscape = |scene: u64| {
        world_core::landscapes::VERIFIED
            .iter()
            .find(|l| l.scene == scene)
    };
    let mut scenes: Vec<u64> = Vec::new();
    for a in &areas {
        if !scenes.contains(&a.scene) {
            scenes.push(a.scene);
        }
    }
    for &s in &scenes {
        let Some(l) = landscape(s) else { continue };
        match zone_files.get(&l.area) {
            Some(p) if p == l.source => {}
            Some(p) => problems.push(format!(
                "landscape {} (zone {}) but the client's zone file is {p}",
                l.source, l.area
            )),
            None => problems.push(format!(
                "landscape {} (zone {}): the client has no zone file",
                l.source, l.area
            )),
        }
    }
    let area_name = |scene: u64| {
        areas
            .iter()
            .find(|a| a.scene == scene)
            .map(|a| a.name.clone())
            .unwrap_or_else(|| format!("{scene:016x}"))
    };
    let zone_of = |scene: u64| landscape(scene).map(|l| l.area);
    let zone_text = |scene: u64| {
        zone_of(scene)
            .map(|z| z.to_string())
            .unwrap_or_else(|| "-".into())
    };

    // Each exit: kind, place, engine destination, arrival, owned destination
    // and the crossing query on a segment through it. The arrivals are then
    // checked (re730) one destination at a time, so only one collision world
    // is loaded at once.
    struct Row {
        source: u64,
        row: usize,
        exit: Exit,
        kind: &'static str,
        line: String,
        position: Vec3,
        arrival: Vec3,
        heading: f32,
        camera_yaw: f32,
        owned_zone: Option<u16>,
        query: String,
        report: Option<Arrival>,
    }
    let bound_lines: Vec<(Exit, ZoneLine)> = graph.zone_lines().map(|(e, l)| (e, *l)).collect();
    let mut rows_out: Vec<Row> = Vec::new();
    for &s in &scenes {
        for (i, &e) in graph.edges().iter().enumerate() {
            if e.source() != s {
                continue;
            }
            let row = rows.get(i).copied().unwrap_or(0);
            let mine: Vec<&ZoneLine> = bound_lines
                .iter()
                .filter(|(b, _)| *b == e)
                .map(|(_, l)| l)
                .collect();
            if graph.owned(e) && !mine.is_empty() {
                for l in mine {
                    // A segment from just outside the box (on the side of the
                    // return line's marker) through its centre.
                    let inside = lines
                        .iter()
                        .filter(|r| r.source == l.destination && r.destination == l.source)
                        .map(|r| r.arrival)
                        .min_by(|a, b| a.distance(l.centre).total_cmp(&b.distance(l.centre)))
                        .unwrap_or(l.centre + Vec3::X * 10.);
                    let before = l.approach_from(inside);
                    let before = Vec3::new(before.x, l.centre.y - 0.25 * l.scale.y, before.z);
                    let at = Vec3::new(l.centre.x, before.y, l.centre.z);
                    let query = match graph.crossing_line(s, before, at) {
                        Some((x, Some(t))) if x == e && t.tag == l.tag => "self".to_owned(),
                        Some((x, t)) => format!(
                            "{} to {}",
                            t.map(|t| t.tag_text()).unwrap_or_else(|| "plane".into()),
                            area_name(x.destination())
                        ),
                        None => "nothing".into(),
                    };
                    // A marker in no owned zone reads as zone 0 (a mismatch).
                    let owned_zone = Some(marker_zone.get(&l.marker).map(|(z, _)| *z).unwrap_or(0));
                    let (arrival, heading, camera_yaw) = l.arrival_pose();
                    rows_out.push(Row {
                        source: s,
                        row,
                        exit: e,
                        kind: "owned line",
                        line: format!("{}->{}", l.tag_text(), l.marker_text()),
                        position: l.centre,
                        arrival,
                        heading,
                        camera_yaw,
                        owned_zone,
                        query,
                        report: None,
                    });
                }
            } else {
                let (plane, outward) = e.map_hint();
                let (arrival, heading, camera_yaw) = e.arrival_hint();
                let before = plane - outward * 0.5;
                let after = plane + outward * 0.5;
                let query = match graph.crossing_line(s, before, after) {
                    Some((x, None)) if x == e => "self".to_owned(),
                    Some((x, t)) => format!(
                        "{} to {}",
                        t.map(|t| t.tag_text()).unwrap_or_else(|| "plane".into()),
                        area_name(x.destination())
                    ),
                    None => "nothing".into(),
                };
                // An authored plane on an owned trigger of its zone leading
                // elsewhere would send the player somewhere the client does not.
                let src_zone = zones.iter().find(|z| Some(z.zone) == zone_of(s));
                let on: Vec<String> = src_zone
                    .map(|z| {
                        z.records
                            .iter()
                            .filter(|r| r.is_trigger() && r.contains_engine(plane.to_array()))
                            .map(|r| {
                                let to = marker_zone.get(&r.target.unwrap()).map(|(z, _)| *z);
                                format!(
                                    "{}->{}",
                                    tag_text(&r.tag),
                                    to.map(owned_name).unwrap_or_else(|| "?".into())
                                )
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let kind = if e.local_portal() {
                    "local portal"
                } else if !lines
                    .iter()
                    .any(|l| l.source == s && l.destination == e.destination())
                {
                    "authored plane (no client line)"
                } else {
                    "authored plane (client line unbound)"
                };
                rows_out.push(Row {
                    source: s,
                    row,
                    exit: e,
                    kind,
                    line: if on.is_empty() {
                        "-".into()
                    } else {
                        format!("plane inside {}", on.join(","))
                    },
                    position: plane,
                    arrival,
                    heading,
                    camera_yaw,
                    owned_zone: None,
                    query,
                    report: None,
                });
            }
        }
    }

    // The arrival checks, destination by destination.
    //
    // Authoring aid: `AUDIT_SWEEP="row[@x,y,z];row..."` checks only those
    // rows' arrivals (optionally moved), each at 24 headings 15 degrees
    // apart with the camera behind, prints one line per heading and stops.
    let sweep: Vec<(usize, Option<Vec3>)> = std::env::var("AUDIT_SWEEP")
        .ok()
        .map(|v| {
            v.split(';')
                .filter(|s| !s.is_empty())
                .map(|s| {
                    let (row, at) = s.split_once('@').unwrap_or((s, ""));
                    let at: Vec<f32> = at.split(',').filter_map(|n| n.parse().ok()).collect();
                    (
                        row.parse().unwrap_or(0),
                        (at.len() == 3).then(|| Vec3::new(at[0], at[1], at[2])),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    let mut order: Vec<usize> = (0..rows_out.len())
        .filter(|&i| sweep.is_empty() || sweep.iter().any(|(r, _)| *r == rows_out[i].row))
        .collect();
    order.sort_by_key(|&i| rows_out[i].exit.destination());
    let mut loaded: Option<(u64, CollisionWorld)> = None;
    for i in order {
        let dest = rows_out[i].exit.destination();
        if loaded.as_ref().map(|(s, _)| *s) != Some(dest) {
            let bin = areas
                .iter()
                .find(|a| a.scene == dest)
                .map(|a| a.bin.clone())
                .ok_or_else(|| format!("{}: destination not in the catalog", area_name(dest)))?;
            let bundle = asset_cache::bundle::ExplorationBundle::read(&bin)?;
            let world = CollisionWorld::new(
                bundle
                    .terrain
                    .indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
            )
            .for_scene(dest);
            loaded = Some((dest, world));
        }
        let world = &loaded.as_ref().unwrap().1;
        let r = &rows_out[i];
        if !sweep.is_empty() {
            let at = sweep
                .iter()
                .find(|(row, _)| *row == r.row)
                .and_then(|(_, a)| *a)
                .unwrap_or(r.arrival);
            for k in 0..24 {
                let heading = wrap((k as f32 * 15.).to_radians());
                let a = check_arrival(
                    world,
                    &graph,
                    &bound_lines,
                    r.exit,
                    at,
                    heading,
                    wrap(heading + std::f32::consts::PI),
                    r.kind == "owned line",
                    &area_name,
                );
                println!(
                    "SWEEP row {} {} @{} heading {:+.0} deg ({heading} yaw {}): {} | return {} | fan {} | {}",
                    r.row,
                    area_name(r.exit.destination()),
                    v3(at),
                    heading.to_degrees(),
                    wrap(heading + std::f32::consts::PI),
                    a.walk,
                    a.ret,
                    a.fan,
                    if a.violations.is_empty() {
                        "OK".to_owned()
                    } else {
                        a.violations.join("; ")
                    }
                );
            }
            continue;
        }
        let report = check_arrival(
            world,
            &graph,
            &bound_lines,
            r.exit,
            r.arrival,
            r.heading,
            r.camera_yaw,
            r.kind == "owned line",
            &area_name,
        );
        rows_out[i].report = Some(report);
    }

    if !sweep.is_empty() {
        return Ok(());
    }
    let mut exits_tsv = String::from(
        "source\tsource_zone\trow\tkind\tline\tposition\tengine_destination\tengine_zone\tarrival\theading\tcamera_yaw\towned_marker_zone\towned_destination\tcrossing_query\tcamera\treturn\tclearance\twalk_on\twalk_fan\tverdict\n",
    );
    let mut verdicts: BTreeMap<String, usize> = BTreeMap::new();
    for r in &rows_out {
        let a = r.report.as_ref().unwrap();
        let e = r.exit;
        let s = r.source;
        let engine_zone = zone_of(e.destination());
        let mut v = Vec::new();
        if let Some(z) = r.owned_zone {
            if Some(z) != engine_zone {
                v.push("WRONG DESTINATION".to_owned());
            }
        }
        if r.query != "self" {
            v.push(format!("crossing returns {}", r.query));
        }
        v.extend(a.violations.iter().cloned());
        let verdict = if v.is_empty() {
            "ok".to_owned()
        } else {
            v.join("; ")
        };
        *verdicts
            .entry(
                verdict
                    .split(';')
                    .next()
                    .unwrap()
                    .split(" after")
                    .next()
                    .unwrap()
                    .split(" (")
                    .next()
                    .unwrap()
                    .to_owned(),
            )
            .or_default() += 1;
        if verdict != "ok" {
            problems.push(format!(
                "{} row {} ({} {}) -> {}: {verdict}",
                area_name(s),
                r.row,
                r.kind,
                r.line,
                area_name(e.destination())
            ));
        }
        let _ = writeln!(
            exits_tsv,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.3}\t{:.3}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{verdict}",
            area_name(s),
            zone_text(s),
            r.row,
            r.kind,
            r.line,
            v3(r.position),
            area_name(e.destination()),
            zone_text(e.destination()),
            v3(r.arrival),
            r.heading,
            r.camera_yaw,
            r.owned_zone
                .map(|z| z.to_string())
                .unwrap_or_else(|| "-".into()),
            r.owned_zone.map(owned_name).unwrap_or_else(|| "-".into()),
            r.query,
            a.camera,
            a.ret,
            a.clearance,
            a.walk,
            a.fan,
        );
    }

    // Every owned trigger of the catalog's zones: where its marker is, and
    // which engine exit (if any) carries it.
    let mut triggers_tsv = String::from(
        "zone\tarea\ttrigger\tcentre\tyaw\tscale\tmarker\tmarker_zone\tmarker_area\tengine\n",
    );
    let mut trig_counts: BTreeMap<&str, usize> = BTreeMap::new();
    for &s in &scenes {
        let Some(z) = zone_of(s).and_then(|z| zones.iter().find(|o| o.zone == z)) else {
            continue;
        };
        for t in z.records.iter().filter(|r| r.is_trigger()) {
            let target = t.target.unwrap();
            let to = marker_zone.get(&target).map(|(z, _)| *z);
            let carried = bound_lines
                .iter()
                .find(|(_, l)| l.source == s && l.tag == t.tag)
                .map(|(e, _)| e.destination());
            let engine = match (carried, to) {
                (Some(d), Some(to)) if zone_of(d) == Some(to) => "bound".to_owned(),
                (Some(d), _) => format!("BOUND TO {}", area_name(d)),
                (None, Some(to)) if to == z.zone => "residential (same zone)".into(),
                (None, Some(to)) if !scenes.iter().any(|&c| zone_of(c) == Some(to)) => {
                    "destination outside the catalog".into()
                }
                (None, Some(_)) => "no engine exit".into(),
                (None, None) => "marker in no owned zone".into(),
            };
            *trig_counts
                .entry(match engine.as_str() {
                    "bound" => "bound",
                    "residential (same zone)" => "residential",
                    "destination outside the catalog" => "outside catalog",
                    "no engine exit" => "no engine exit",
                    _ => "MISMATCH",
                })
                .or_default() += 1;
            if engine.starts_with("BOUND TO") {
                problems.push(format!(
                    "{} trigger {} {engine} but its marker is in zone {}",
                    area_name(s),
                    tag_text(&t.tag),
                    to.map(|z| z.to_string()).unwrap_or("?".into())
                ));
            }
            let c = Vec3::from(t.centre_engine());
            let _ = writeln!(
                triggers_tsv,
                "{}\t{}\t{}\t{}\t{:.3}\t{:.1}x{:.1}x{:.1}\t{}\t{}\t{}\t{engine}",
                z.zone,
                area_name(s),
                tag_text(&t.tag),
                v3(c),
                t.yaw,
                t.scale[0],
                t.scale[1],
                t.scale[2],
                tag_text(&target),
                to.map(|z| z.to_string()).unwrap_or("-".into()),
                to.map(owned_name).unwrap_or("-".into()),
            );
        }
    }
    let mut records_tsv =
        String::from("zone\tfile\ttag\trole\ttarget\tcentre\tyaw\tscale\tzone_word\tflags\n");
    for z in &zones {
        for r in &z.records {
            let c = Vec3::from(r.centre_engine());
            let _ = writeln!(
                records_tsv,
                "{}\t{}\t{}\t{}\t{}\t{}\t{:.4}\t{:.2},{:.2},{:.2}\t{}\t{}",
                z.zone,
                z.path,
                tag_text(&r.tag),
                if r.is_trigger() { "trigger" } else { "marker" },
                r.target.map(|t| tag_text(&t)).unwrap_or("-".into()),
                v3(c),
                r.yaw,
                r.scale[0],
                r.scale[1],
                r.scale[2],
                r.zone,
                r.flags
            );
        }
    }
    // The catalog's own names against the owned area names.
    let mut names_tsv = String::from("catalog_area\tscene\tzone\towned_name\n");
    for a in &areas {
        let z = zone_of(a.scene);
        let _ = writeln!(
            names_tsv,
            "{}\t{:016x}\t{}\t{}",
            a.name,
            a.scene,
            z.map(|z| z.to_string()).unwrap_or("-".into()),
            z.map(owned_name).unwrap_or("-".into())
        );
    }
    let _ = writeln!(
        summary,
        "record zone words: every record names its file's zone except {residential_words} residential (zm) records naming their residential area"
    );
    let _ = writeln!(
        summary,
        "catalog areas {} on {} scenes",
        areas.len(),
        scenes.len()
    );
    let _ = writeln!(
        summary,
        "authored rows {}; owned lines given {}; bound {bound}",
        graph.edges().len(),
        lines.len()
    );
    let _ = writeln!(summary, "exits by verdict: {verdicts:?}");
    let _ = writeln!(
        summary,
        "owned triggers of the catalog zones: {trig_counts:?}"
    );
    let _ = writeln!(summary, "problems {}", problems.len());
    for p in &problems {
        let _ = writeln!(summary, "  {p}");
    }
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    for (name, body) in [
        ("exits.tsv", &exits_tsv),
        ("triggers.tsv", &triggers_tsv),
        ("records.tsv", &records_tsv),
        ("names.tsv", &names_tsv),
        ("summary.txt", &summary),
    ] {
        std::fs::write(out.join(name), body).map_err(|e| e.to_string())?;
    }
    print!("{summary}");
    if problems.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "{} problems (see {})",
            problems.len(),
            out.display()
        ))
    }
}
