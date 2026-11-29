//! Bake and audit the owned zone lines of an area catalog (re701).
//!
//! `bake_zone_lines <NEW out dir> <catalog .areas> <connections>` with
//! `FFXI_DATA_DIR` set. For every catalog area whose scene is a verified
//! landscape, the owned zone file's `z` records (formats::zone_line) are
//! paired across the catalog (asset_cache::zone_lines). Each owned line whose
//! source and destination are an authored walking link of `<connections>`
//! is checked against the baked collision of both areas:
//!
//! - the arrival (the marker on supported, standable ground) lies outside
//!   every owned trigger of the destination and away from its authored
//!   stand-in planes;
//! - the trigger has walkable ground inside its footprint;
//! - the link has an owned return line beside the arrival marker.
//!
//! Lines that pass are written to `zone.lines` (`FFXI_ZONE_LINES_V1`, read by
//! `world_host::connections::zone_lines`); `audit.tsv` lists every authored
//! row of the connections with what was found for it, `lines.tsv` every owned
//! line, and `summary.txt` the counts. Nothing is written outside the new
//! directory; the catalog and connections are only read.
//!
//! re702: the owned lines with no authored link are listed in `unlinked.tsv`,
//! each with a candidate connections row (`candidates.connections`): an
//! authored plane through the trigger box (its thin axis, the nearer engine
//! axis), crossed outward away from the return line's marker, with its
//! approach on supported, standable ground, and the arrival at the line's
//! marker facing in. A candidate is only a proposal: which of them become
//! links is a packaging decision (some links are deliberately one way, and
//! typed passages are fixed by their validators). `unpaired.tsv` lists the
//! triggers whose marker is outside the catalog or in their own zone.
//!
//! re727: `zone.lines` is written as `FFXI_ZONE_LINES_V2`: each row also
//! carries the owned zone of its trigger and of its arrival marker (word
//! +0x2C of each record), which `--check-catalog` compares with the catalog.
//!
//! re706: a link none of whose lines has supported, standable ground at the
//! midpoint approach takes its first line's offset approach instead (the
//! nearest such point across the box, the plane moved half a metre beyond
//! it); its `unlinked.tsv` row says so.
use asset_cache::zone_lines::{self, Pairing};
use formats::zone_line::tag_text;
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use world_host::connections::{zone_lines::ZoneLine, Exit, Graph};

struct Area {
    name: String,
    bin: PathBuf,
    scene: u64,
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
            bin,
            scene,
        });
    }
    Ok(out)
}

/// Data-row line numbers of a connections file, in edge order.
fn row_numbers(text: &str) -> Vec<usize> {
    text.lines()
        .enumerate()
        .skip(1)
        .filter(|(_, l)| !l.is_empty() && !l.starts_with('#'))
        .map(|(i, _)| i + 1)
        .collect()
}

/// An authored plane: (axis, plane, outward, lateral, height band).
type Plane = (char, f32, f32, [f32; 2], [f32; 2]);

/// A candidate authored row for an owned line without an authored link.
#[derive(Default)]
struct Candidate {
    arrival: Option<Vec3>,
    arrival_note: String,
    /// (axis, plane, outward, lateral, height) of the authored stand-in.
    plane: Option<Plane>,
    plane_note: String,
    /// re706: when the midpoint approach fails, the nearest supported,
    /// standable approach elsewhere across the box ([`offset_plane`]). It is
    /// used only for a link none of whose lines has a midpoint candidate.
    fallback: Option<Plane>,
}

/// re706: an authored plane for a trigger whose midpoint approach has no
/// supported, standable ground: the first point that has, trying lateral
/// fractions of the box's extent nearest the middle first and then up to 2 m
/// further inside. The plane moves to half a metre beyond that point and the
/// lateral range narrows to stay centred on it inside the box's extent.
fn offset_plane(
    (axis, plane, outward, lateral): (char, f32, f32, [f32; 2]),
    ceiling: f32,
    ground: impl Fn(Vec2, f32) -> Option<f32>,
    stand: impl Fn(Vec3) -> bool,
) -> Option<Plane> {
    let width = lateral[1] - lateral[0];
    for depth in [0.5f32, 1.0, 1.5, 2.0, 2.5] {
        for t in [0.5f32, 0.375, 0.625, 0.25, 0.75] {
            let at = lateral[0] + t * width;
            let approach = plane - outward * depth;
            let xz = if axis == 'X' {
                Vec2::new(approach, at)
            } else {
                Vec2::new(at, approach)
            };
            let Some(g) = ground(xz, ceiling) else {
                continue;
            };
            if !stand(Vec3::new(xz.x, g, xz.y)) {
                continue;
            }
            let half = (at - lateral[0]).min(lateral[1] - at);
            return Some((
                axis,
                approach + outward * 0.5,
                outward,
                [at - half, at + half],
                [g - 2., g + 2.],
            ));
        }
    }
    None
}

/// The authored plane through `trigger`'s box: its thin horizontal axis
/// rounded to the nearer engine axis, its lateral extent the box's, crossed
/// outward away from `inside` (the return line's marker in the same zone).
/// Returns (axis, plane, outward, lateral, box centre height).
fn trigger_plane(
    trigger: &formats::zone_line::ZoneLineRecord,
    inside: Vec3,
) -> Option<(char, f32, f32, [f32; 2], f32)> {
    let c = Vec3::from(trigger.centre_engine());
    let (s, co) = trigger.yaw.sin_cos();
    let x_axis = Vec2::new(co, -s);
    let z_axis = Vec2::new(s, co);
    let thin = if trigger.scale[0] <= trigger.scale[2] {
        x_axis
    } else {
        z_axis
    };
    let along_x = thin.x.abs() >= thin.y.abs();
    let (axis, plane, lateral_centre, toward) = if along_x {
        ('X', c.x, c.z, c.x - inside.x)
    } else {
        ('Z', c.z, c.x, c.z - inside.z)
    };
    if toward.abs() < 0.01 {
        return None;
    }
    let lat = |v: Vec2| if along_x { v.y.abs() } else { v.x.abs() };
    let half = 0.5 * (trigger.scale[0] * lat(x_axis) + trigger.scale[2] * lat(z_axis));
    Some((
        axis,
        plane,
        toward.signum(),
        [lateral_centre - half, lateral_centre + half],
        c.y,
    ))
}

#[derive(Default)]
struct LineCheck {
    arrival: Option<Vec3>,
    arrival_note: String,
    support: usize,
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
    let [out, catalog_path, connections_path] = args.as_slice() else {
        return Err("Use bake_zone_lines <NEW out dir> <catalog .areas> <connections>".into());
    };
    let out = PathBuf::from(out);
    if out.exists() {
        return Err("Output directory must be new".into());
    }
    let areas = catalog(Path::new(catalog_path))?;
    let text = std::fs::read_to_string(connections_path).map_err(|e| e.to_string())?;
    let graph = Graph::parse(text.as_bytes())?;
    let rows = row_numbers(&text);
    let name = |scene: u64| {
        areas
            .iter()
            .find(|a| a.scene == scene)
            .map(|a| a.name.clone())
            .unwrap_or_else(|| format!("{scene:016x}"))
    };
    // Owned zone files of the catalog's verified landscapes.
    let mut landscapes = Vec::new();
    let mut unverified = Vec::new();
    for a in &areas {
        match world_core::landscapes::VERIFIED
            .iter()
            .find(|l| l.scene == a.scene)
        {
            Some(l)
                if !landscapes
                    .iter()
                    .any(|x: &world_core::landscapes::Landscape| x.scene == l.scene) =>
            {
                landscapes.push(*l)
            }
            Some(_) => {}
            None => unverified.push(a.name.clone()),
        }
    }
    let files = zone_lines::read_landscapes(&root, &landscapes)?;
    let (pairings, unpaired) = zone_lines::pair(&files)?;
    let mut census = zone_lines::census_problems(&files, &pairings);
    // re727: every line leads into the zone that holds its marker.
    census.extend(zone_lines::destination_problems(&files, &pairings));
    // Owned lines carrying an authored (non-local) link.
    let authored_link = |p: &Pairing| {
        graph.edges().iter().any(|e| {
            matches!(e, Exit::Authored(_))
                && e.source() == p.source
                && e.destination() == p.destination
        })
    };
    let linked: Vec<&Pairing> = pairings.iter().filter(|p| authored_link(p)).collect();
    let covered = |s: u64, d: u64| linked.iter().any(|p| p.source == s && p.destination == d);
    // re702: owned lines with no authored link, and their candidate rows.
    let unlinked: Vec<&Pairing> = pairings.iter().filter(|p| !authored_link(p)).collect();
    let mut candidates: HashMap<(u64, [u8; 4]), Candidate> = HashMap::new();
    // One pass over the catalog's collision.
    let mut checks: HashMap<(u64, [u8; 4]), LineCheck> = HashMap::new();
    let mut authored_ground: HashMap<usize, String> = HashMap::new();
    for a in &areas {
        let wanted_here = linked
            .iter()
            .any(|p| p.source == a.scene || p.destination == a.scene)
            || graph.edges().iter().any(|e| e.destination() == a.scene)
            || unlinked
                .iter()
                .any(|p| p.source == a.scene || p.destination == a.scene);
        if !wanted_here {
            continue;
        }
        let bundle = asset_cache::bundle::ExplorationBundle::read(&a.bin)?;
        let mesh = &bundle.terrain;
        let collision = world_core::collision::CollisionWorld::new(
            mesh.indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
        )
        .for_scene(a.scene);
        let ground = |xz: Vec2, ceiling: f32| collision.ground(xz, ceiling).map(|g| g.height);
        let stand = |feet: Vec3| collision.can_stand(feet, 0.3);
        let file = files.iter().find(|f| f.scene == a.scene);
        for p in linked.iter().filter(|p| p.destination == a.scene) {
            let c = checks.entry((p.source, p.trigger.tag)).or_default();
            match zone_lines::supported_arrival(&p.marker, ground, stand) {
                Some(feet) => {
                    let inside = file
                        .map(|f| {
                            f.records
                                .iter()
                                .filter(|r| r.is_trigger())
                                .filter(|r| r.contains_engine(feet.to_array()))
                                .map(|r| tag_text(&r.tag))
                                .collect::<Vec<_>>()
                        })
                        .unwrap_or_default();
                    let near_plane = graph
                        .edges()
                        .iter()
                        .filter(|e| e.source() == a.scene && !covered(e.source(), e.destination()))
                        .filter(|e| !e.local_portal())
                        .any(|e| e.map_hint().0.xz().distance(feet.xz()) < 2.);
                    if !inside.is_empty() {
                        c.arrival_note = format!("arrival inside trigger {}", inside.join(","));
                    } else if near_plane {
                        c.arrival_note = "arrival beside an authored passage plane".into();
                    } else {
                        c.arrival = Some(feet);
                        let centre = Vec3::from(p.marker.centre_engine());
                        c.arrival_note = format!(
                            "ok ({:.2} m from marker centre, ground {:.2})",
                            Vec2::new(feet.x - centre.x, feet.z - centre.z).length(),
                            feet.y
                        );
                    }
                }
                None => c.arrival_note = "no supported standable ground at the marker".into(),
            }
        }
        for p in linked.iter().filter(|p| p.source == a.scene) {
            checks.entry((p.source, p.trigger.tag)).or_default().support =
                zone_lines::trigger_support(&p.trigger, ground);
        }
        for p in unlinked.iter().filter(|p| p.destination == a.scene) {
            let c = candidates.entry((p.source, p.trigger.tag)).or_default();
            match zone_lines::supported_arrival(&p.marker, ground, stand) {
                Some(feet) => {
                    let inside = file
                        .map(|f| {
                            f.records
                                .iter()
                                .filter(|r| r.is_trigger())
                                .filter(|r| r.contains_engine(feet.to_array()))
                                .map(|r| tag_text(&r.tag))
                                .collect::<Vec<_>>()
                        })
                        .unwrap_or_default();
                    if inside.is_empty() {
                        c.arrival = Some(feet);
                    } else {
                        c.arrival_note = format!("arrival inside trigger {}", inside.join(","));
                    }
                }
                None => c.arrival_note = "no supported standable ground at the marker".into(),
            }
        }
        for p in unlinked.iter().filter(|p| p.source == a.scene) {
            let c = candidates.entry((p.source, p.trigger.tag)).or_default();
            // The return line's marker beside this trigger marks the inside.
            let t = Vec3::from(p.trigger.centre_engine());
            let inside = pairings
                .iter()
                .filter(|r| r.source == p.destination && r.destination == p.source)
                .map(|r| Vec3::from(r.marker.centre_engine()))
                .min_by(|x, y| x.distance(t).total_cmp(&y.distance(t)));
            let Some(inside) = inside else {
                c.plane_note = "no client return line".into();
                continue;
            };
            let Some((axis, plane, outward, lateral, top)) = trigger_plane(&p.trigger, inside)
            else {
                c.plane_note = "return marker level with the trigger".into();
                continue;
            };
            let mid = 0.5 * (lateral[0] + lateral[1]);
            let xz = if axis == 'X' {
                Vec2::new(plane - outward * 0.5, mid)
            } else {
                Vec2::new(mid, plane - outward * 0.5)
            };
            let ceiling = top + p.trigger.scale[1] * 0.5;
            match ground(xz, ceiling) {
                Some(g) if stand(Vec3::new(xz.x, g, xz.y)) => {
                    c.plane = Some((axis, plane, outward, lateral, [g - 2., g + 2.]));
                }
                Some(_) => c.plane_note = "no standing clearance at the approach".into(),
                None => c.plane_note = "no supported ground at the approach".into(),
            }
            if c.plane.is_none() {
                c.fallback = offset_plane((axis, plane, outward, lateral), ceiling, ground, stand);
            }
        }
        // Authored arrivals into this area (the pre-re701 behaviour).
        for (i, e) in graph.edges().iter().enumerate() {
            if e.destination() != a.scene {
                continue;
            }
            let (pos, _, _) = e.arrival_hint();
            let mut notes = Vec::new();
            match collision.ground(pos.xz(), pos.y + 1.) {
                Some(g) if (g.height - pos.y).abs() <= 1. => {}
                _ => notes.push("no ground".to_owned()),
            }
            if let Some(f) = file {
                for t in f.records.iter().filter(|r| r.is_trigger()) {
                    if t.contains_engine(pos.to_array()) {
                        notes.push(format!("inside owned trigger {}", tag_text(&t.tag)));
                    }
                }
            }
            authored_ground.insert(i, notes.join("; "));
        }
        eprintln!("checked {}", a.name);
    }
    // The lines that pass, as engine rows.
    let mut good: Vec<ZoneLine> = Vec::new();
    let mut lines_tsv = String::from(
        "source\tdestination\ttrigger\tmarker\tcentre\tyaw\tscale\tarrival\theading\tfloor_samples\treturn_line\tverdict\n",
    );
    for p in &linked {
        let c = &checks[&(p.source, p.trigger.tag)];
        // The client's return line (it need not be an authored link: some
        // links are one way in the engine, such as the Oubliette ledge).
        let back = pairings
            .iter()
            .filter(|r| r.source == p.destination && r.destination == p.source)
            .map(|r| Vec3::from(r.trigger.position).distance(Vec3::from(p.marker.position)))
            .fold(f32::INFINITY, f32::min);
        let verdict = if c.arrival.is_none() {
            c.arrival_note.clone()
        } else if c.support == 0 {
            "trigger has no walkable ground".into()
        } else if back > zone_lines::RETURN_LINE_REACH {
            "no client return line beside the arrival".into()
        } else {
            "ok".into()
        };
        let centre = Vec3::from(p.trigger.centre_engine());
        let heading = zone_lines::arrival_heading(&p.marker);
        let _ = writeln!(
            lines_tsv,
            "{}\t{}\t{}\t{}\t{:.2},{:.2},{:.2}\t{:.3}\t{:.1}x{:.1}x{:.1}\t{}\t{heading:.3}\t{}\t{}\t{verdict}; {}",
            name(p.source),
            name(p.destination),
            tag_text(&p.trigger.tag),
            tag_text(&p.marker.tag),
            centre.x,
            centre.y,
            centre.z,
            p.trigger.yaw,
            p.trigger.scale[0],
            p.trigger.scale[1],
            p.trigger.scale[2],
            c.arrival
                .map(|a| format!("{:.2},{:.2},{:.2}", a.x, a.y, a.z))
                .unwrap_or("-".into()),
            c.support,
            if back.is_finite() { format!("{back:.1} m") } else { "none".into() },
            c.arrival_note
        );
        if verdict == "ok" {
            good.push(ZoneLine {
                source: p.source,
                destination: p.destination,
                tag: p.trigger.tag,
                marker: p.marker.tag,
                centre,
                yaw: p.trigger.yaw,
                scale: Vec3::from(p.trigger.scale),
                arrival: c.arrival.unwrap(),
                heading,
                zones: Some([
                    u16::try_from(p.trigger.zone).map_err(|_| "trigger zone out of range")?,
                    u16::try_from(p.marker.zone).map_err(|_| "marker zone out of range")?,
                ]),
            });
        }
    }
    // Every authored row, with what the owned data says about it.
    let (bound_graph, bound) = graph.clone().with_zone_lines(&good)?;
    let mut audit = String::from(
        "row\tsource\tdestination\tkind\tauthored_plane\tauthored_arrival\towned_lines\tplane_to_owned_trigger_m\tarrival_to_owned_marker_m\tauthored_arrival_notes\tfinding\n",
    );
    let mut findings: BTreeMap<String, usize> = BTreeMap::new();
    for (i, e) in graph.edges().iter().enumerate() {
        let (plane, outward) = e.map_hint();
        let (arr, heading, _) = e.arrival_hint();
        let owned: Vec<&Pairing> = linked
            .iter()
            .copied()
            .filter(|p| p.source == e.source() && p.destination == e.destination())
            .collect();
        let kind = if e.local_portal() {
            "local portal"
        } else if owned.is_empty() {
            "authored passage (no client zone line)"
        } else if bound_graph.owned(*e) {
            "owned zone line"
        } else {
            "client line not usable (authored kept)"
        };
        let trigger_d = owned
            .iter()
            .map(|p| {
                let c = Vec3::from(p.trigger.centre_engine());
                Vec2::new(plane.x - c.x, plane.z - c.z).length()
            })
            .fold(f32::INFINITY, f32::min);
        let marker_d = owned
            .iter()
            .map(|p| Vec3::from(p.marker.centre_engine()).distance(arr))
            .fold(f32::INFINITY, f32::min);
        let notes = authored_ground.get(&i).cloned().unwrap_or_default();
        let mut finding = Vec::new();
        if !owned.is_empty() {
            if trigger_d > 20. {
                finding.push("trigger in the wrong place");
            } else if trigger_d > 3. {
                finding.push("trigger offset");
            }
            if marker_d > 30. {
                finding.push("arrives in the wrong place");
            } else if marker_d > 5. {
                finding.push("arrival offset");
            }
            // Heading: the owned marker's facing against the authored one.
            let best = owned
                .iter()
                .min_by(|a, b| {
                    Vec3::from(a.marker.centre_engine())
                        .distance(arr)
                        .total_cmp(&Vec3::from(b.marker.centre_engine()).distance(arr))
                })
                .unwrap();
            let f = Vec2::from(best.marker.facing_xz());
            if Vec2::new(heading.sin(), heading.cos()).dot(f) < 0. {
                finding.push("faces back toward the line");
            }
        } else if !e.local_portal() {
            let src = files.iter().find(|f| f.scene == e.source());
            let on_line = src.is_some_and(|f| {
                f.records.iter().filter(|r| r.is_trigger()).any(|r| {
                    let c = Vec3::from(r.centre_engine());
                    Vec2::new(plane.x - c.x, plane.z - c.z).length()
                        < 0.5 * r.scale[0].max(r.scale[2]) + 2.
                })
            });
            if on_line {
                finding.push("sits on a client zone line");
            }
        }
        if notes.contains("inside owned trigger") {
            finding.push("authored arrival inside a client trigger");
        }
        if notes.contains("no ground") {
            finding.push("authored arrival without ground");
        }
        for f in &finding {
            *findings.entry(format!("{kind}: {f}")).or_default() += 1;
        }
        if finding.is_empty() {
            *findings.entry(format!("{kind}: consistent")).or_default() += 1;
        }
        let _ = writeln!(
            audit,
            "{}\t{}\t{}\t{kind}\t{:.1},{:.1},{:.1} out {:.0},{:.0}\t{:.1},{:.1},{:.1} h {heading:.2}\t{}\t{}\t{}\t{notes}\t{}",
            rows[i],
            name(e.source()),
            name(e.destination()),
            plane.x,
            plane.y,
            plane.z,
            outward.x,
            outward.z,
            arr.x,
            arr.y,
            arr.z,
            owned
                .iter()
                .map(|p| format!("{}->{}", tag_text(&p.trigger.tag), tag_text(&p.marker.tag)))
                .collect::<Vec<_>>()
                .join(","),
            if trigger_d.is_finite() { format!("{trigger_d:.1}") } else { "-".into() },
            if marker_d.is_finite() { format!("{marker_d:.1}") } else { "-".into() },
            finding.join("; ")
        );
    }
    // re702: the unlinked lines and their candidate rows.
    let mut unlinked_tsv = String::from(
        "source\tdestination\tsource_scene\tdestination_scene\ttrigger\tmarker\tcentre\tyaw\tscale\treverse_authored\tcandidate\n",
    );
    let mut candidate_rows = String::from("FFXI_CONNECTIONS_V2\n");
    let mut candidate_count = 0;
    let mut seen_links: Vec<(u64, u64)> = Vec::new();
    // re706: a link none of whose lines has a midpoint candidate takes the
    // first line's offset approach instead.
    let with_row: Vec<(u64, u64)> = unlinked
        .iter()
        .filter(|p| {
            let c = &candidates[&(p.source, p.trigger.tag)];
            c.plane.is_some() && c.arrival.is_some()
        })
        .map(|p| (p.source, p.destination))
        .collect();
    let mut offset_links: Vec<(u64, u64)> = Vec::new();
    for p in &unlinked {
        let link = (p.source, p.destination);
        if with_row.contains(&link) || offset_links.contains(&link) {
            continue;
        }
        let c = candidates.get_mut(&(p.source, p.trigger.tag)).unwrap();
        if c.arrival.is_some() {
            if let Some(f) = c.fallback {
                c.plane = Some(f);
                c.plane_note = format!(
                    "{}; offset approach (plane {}, lateral {}..{})",
                    c.plane_note, f.1, f.3[0], f.3[1]
                );
                offset_links.push(link);
            }
        }
    }
    for p in &unlinked {
        let c = &candidates[&(p.source, p.trigger.tag)];
        let reverse = graph.edges().iter().any(|e| {
            !e.local_portal() && e.source() == p.destination && e.destination() == p.source
        });
        let centre = Vec3::from(p.trigger.centre_engine());
        let candidate = match (c.plane, c.arrival) {
            (Some((axis, plane, outward, lateral, height)), Some(arrival))
                if !seen_links.contains(&(p.source, p.destination)) =>
            {
                seen_links.push((p.source, p.destination));
                let heading = zone_lines::arrival_heading(&p.marker);
                let mut yaw = heading + std::f32::consts::PI;
                if yaw > std::f32::consts::PI {
                    yaw -= std::f32::consts::TAU;
                }
                let _ = writeln!(
                    candidate_rows,
                    "# {} -> {} (owned line {} -> {})",
                    name(p.source),
                    name(p.destination),
                    tag_text(&p.trigger.tag),
                    tag_text(&p.marker.tag)
                );
                let _ = writeln!(
                    candidate_rows,
                    "{:016x}\t{:016x}\t{axis}\t{plane}\t{outward}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{heading}\t{yaw}",
                    p.source,
                    p.destination,
                    lateral[0],
                    lateral[1],
                    height[0],
                    height[1],
                    arrival.x,
                    arrival.y,
                    arrival.z
                );
                candidate_count += 1;
                if offset_links.contains(&(p.source, p.destination)) {
                    format!("row ({})", c.plane_note)
                } else {
                    "row".to_owned()
                }
            }
            (Some(_), Some(_)) => "same link as an earlier line (bound by the bake)".to_owned(),
            _ => [c.plane_note.as_str(), c.arrival_note.as_str()]
                .into_iter()
                .filter(|n| !n.is_empty())
                .collect::<Vec<_>>()
                .join("; "),
        };
        let _ = writeln!(
            unlinked_tsv,
            "{}\t{}\t{:016x}\t{:016x}\t{}\t{}\t{:.2},{:.2},{:.2}\t{:.3}\t{:.1}x{:.1}x{:.1}\t{}\t{candidate}",
            name(p.source),
            name(p.destination),
            p.source,
            p.destination,
            tag_text(&p.trigger.tag),
            tag_text(&p.marker.tag),
            centre.x,
            centre.y,
            centre.z,
            p.trigger.yaw,
            p.trigger.scale[0],
            p.trigger.scale[1],
            p.trigger.scale[2],
            if reverse { "yes" } else { "no" },
        );
    }
    // The candidates must parse beside the authored rows (no plane overlaps).
    let candidate_parse = {
        let mut all = text.clone();
        for row in candidate_rows.lines().skip(1) {
            all.push_str(row);
            all.push('\n');
        }
        match Graph::parse(all.as_bytes()) {
            Ok(_) => "they parse beside the authored rows".to_owned(),
            Err(e) => format!("they do not parse beside the authored rows: {e}"),
        }
    };
    let mut unpaired_tsv = String::from("zone\ttrigger\ttarget_marker\tcentre\n");
    for (scene, tag) in &unpaired {
        let record = files
            .iter()
            .find(|f| f.scene == *scene)
            .and_then(|f| f.records.iter().find(|r| r.tag == *tag));
        let (target, centre) = record
            .map(|r| {
                let c = r.centre_engine();
                (
                    r.target.map(|t| tag_text(&t)).unwrap_or_default(),
                    format!("{:.2},{:.2},{:.2}", c[0], c[1], c[2]),
                )
            })
            .unwrap_or_default();
        let _ = writeln!(
            unpaired_tsv,
            "{}\t{}\t{target}\t{centre}",
            name(*scene),
            tag_text(tag)
        );
    }
    let mut summary = String::new();
    let _ = writeln!(
        summary,
        "catalog areas {} (unverified scenes: {})",
        areas.len(),
        unverified.join(", ")
    );
    let _ = writeln!(summary, "owned zone files {} with {} cross-zone lines ({} unpaired: residential or outside the catalog)", files.len(), pairings.len(), unpaired.len());
    let _ = writeln!(summary, "census problems {}", census.len());
    for p in &census {
        let _ = writeln!(summary, "  {p}");
    }
    let _ = writeln!(
        summary,
        "authored rows {} ({} local portals)",
        graph.edges().len(),
        graph.edges().iter().filter(|e| e.local_portal()).count()
    );
    let _ = writeln!(
        summary,
        "owned lines on authored links {}; usable {}; bound {}",
        linked.len(),
        good.len(),
        bound
    );
    let _ = writeln!(
        summary,
        "owned lines without an authored link {}; candidate rows {candidate_count} ({candidate_parse})",
        unlinked.len()
    );
    for (line, passage) in bound_graph.carved_passages() {
        let _ = writeln!(
            summary,
            "engine passage {} -> {} lies inside owned trigger {} ({} -> {}): kept reachable through its strip",
            name(passage.source()),
            name(passage.destination()),
            line.tag_text(),
            name(line.source),
            name(line.destination)
        );
    }
    let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
    for row in audit.lines().skip(1) {
        *kinds
            .entry(row.split('\t').nth(3).unwrap_or(""))
            .or_default() += 1;
    }
    let _ = writeln!(summary, "authored rows by kind: {kinds:?}");
    let _ = writeln!(summary, "authored rows by finding:");
    for (k, v) in &findings {
        let _ = writeln!(summary, "  {v:4}  {k}");
    }
    let areas_of: Vec<_> = files.iter().map(|f| (f.area, name(f.scene))).collect();
    let _ = writeln!(summary, "areas: {areas_of:?}");
    std::fs::create_dir(&out).map_err(|e| e.to_string())?;
    let mut zl = String::from(world_host::connections::zone_lines::HEADER_V2);
    zl.push('\n');
    let _ = writeln!(
        zl,
        "# Owned zone lines (re701): {} lines of {} on the links of {}; baked from FFXI_DATA_DIR zone files.",
        good.len(),
        linked.len(),
        Path::new(connections_path).file_name().unwrap().to_string_lossy()
    );
    for l in &good {
        zl.push_str(&l.row());
        zl.push('\n');
    }
    // The written file must load as written.
    let reread = world_host::connections::zone_lines::parse(zl.as_bytes())?;
    assert_eq!(reread.len(), good.len());
    std::fs::write(out.join("zone.lines"), zl).map_err(|e| e.to_string())?;
    std::fs::write(out.join("audit.tsv"), audit).map_err(|e| e.to_string())?;
    std::fs::write(out.join("lines.tsv"), lines_tsv).map_err(|e| e.to_string())?;
    std::fs::write(out.join("summary.txt"), &summary).map_err(|e| e.to_string())?;
    std::fs::write(out.join("unlinked.tsv"), unlinked_tsv).map_err(|e| e.to_string())?;
    std::fs::write(out.join("candidates.connections"), candidate_rows)
        .map_err(|e| e.to_string())?;
    std::fs::write(out.join("unpaired.tsv"), unpaired_tsv).map_err(|e| e.to_string())?;
    print!("{summary}");
    Ok(())
}
