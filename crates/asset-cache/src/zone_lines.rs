//! Owned zone lines of the installed zone files, paired across zones (re701).
//!
//! `formats::zone_line` decodes one zone file's trigger boxes and arrival
//! markers. Here the files of several zones are put together: each trigger
//! names the tag of its arrival marker, which occurs in exactly one installed
//! zone file, so the pair gives the line's source and destination zones, the
//! trigger volume and the arrival point. The checks below are the ones the
//! engine relies on: every marker outside every trigger, each line with a
//! return line beside its marker, the marker facing away from that return
//! line, and (given the baked collision) supported ground at the arrival and
//! inside the trigger.
use formats::zone_line::{tag_text, ZoneLineRecord};
use glam::{Vec2, Vec3};
use std::path::Path;

/// The zone-line records of one zone file.
#[derive(Clone, Debug)]
pub struct ZoneFile {
    pub scene: u64,
    pub area: u16,
    pub source: String,
    pub records: Vec<ZoneLineRecord>,
}

/// One cross-zone line: a trigger in `source` and the marker it names in
/// `destination`.
#[derive(Clone, Copy, Debug)]
pub struct Pairing {
    pub source: u64,
    pub destination: u64,
    pub trigger: ZoneLineRecord,
    pub marker: ZoneLineRecord,
}

/// The furthest an arrival marker sits from its return trigger's centre in
/// the owned data is 25.5 m (median 3.5 m).
pub const RETURN_LINE_REACH: f32 = 30.;

/// Read the zone lines of each landscape's owned zone file under `root`.
pub fn read_landscapes(
    root: &Path,
    landscapes: &[world_core::landscapes::Landscape],
) -> Result<Vec<ZoneFile>, String> {
    landscapes
        .iter()
        .map(|l| {
            let bytes = std::fs::read(root.join(l.source))
                .map_err(|e| format!("Read {}: {e}", l.source))?;
            Ok(ZoneFile {
                scene: l.scene,
                area: l.area,
                source: l.source.to_owned(),
                records: formats::zone_line::zone_lines(&bytes)
                    .map_err(|e| format!("{}: {e}", l.source))?,
            })
        })
        .collect()
}

/// A trigger left unpaired: its zone's scene and its tag.
pub type Unpaired = (u64, [u8; 4]);

/// Every trigger whose marker is in one of `files` and in another zone, and
/// the triggers whose marker is in none of them (a zone outside the set) or
/// in their own zone (residential lines). Markers repeated across files are
/// refused.
pub fn pair(files: &[ZoneFile]) -> Result<(Vec<Pairing>, Vec<Unpaired>), String> {
    let mut markers = std::collections::HashMap::new();
    for f in files {
        for m in f.records.iter().filter(|r| !r.is_trigger()) {
            if markers.insert(m.tag, (f.scene, *m)).is_some() {
                return Err(format!("marker {} occurs twice", tag_text(&m.tag)));
            }
        }
    }
    let mut lines = Vec::new();
    let mut other = Vec::new();
    for f in files {
        for t in f.records.iter().filter(|r| r.is_trigger()) {
            match markers.get(&t.target.unwrap()) {
                Some(&(scene, marker)) if scene != f.scene => lines.push(Pairing {
                    source: f.scene,
                    destination: scene,
                    trigger: *t,
                    marker,
                }),
                _ => other.push((f.scene, t.tag)),
            }
        }
    }
    Ok((lines, other))
}

/// The engine heading (`atan2(x, z)` of the facing) of an arrival marker:
/// along its local +X axis, into the zone.
pub fn arrival_heading(marker: &ZoneLineRecord) -> f32 {
    let [x, z] = marker.facing_xz();
    x.atan2(z)
}

/// Structural problems of the paired owned lines, independent of collision.
pub fn census_problems(files: &[ZoneFile], lines: &[Pairing]) -> Vec<String> {
    let mut problems = Vec::new();
    let file = |scene: u64| files.iter().find(|f| f.scene == scene).unwrap();
    for l in lines {
        let d = file(l.destination);
        let triggers = || d.records.iter().filter(|r| r.is_trigger());
        if let Some(t) = triggers().find(|t| t.contains(l.marker.position)) {
            problems.push(format!(
                "{} -> {}: marker inside trigger {}",
                tag_text(&l.trigger.tag),
                tag_text(&l.marker.tag),
                tag_text(&t.tag)
            ));
        }
        // The return line: a trigger of the destination leading back to the
        // source, beside the marker.
        let back = lines
            .iter()
            .filter(|r| r.source == l.destination && r.destination == l.source)
            .map(|r| {
                let p = Vec3::from(r.trigger.position);
                (p.distance(Vec3::from(l.marker.position)), r)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        match back {
            None => problems.push(format!(
                "{} -> {}: no return line",
                tag_text(&l.trigger.tag),
                tag_text(&l.marker.tag)
            )),
            Some((distance, _)) if distance > RETURN_LINE_REACH => problems.push(format!(
                "{} -> {}: return line {distance:.1} m from the marker",
                tag_text(&l.trigger.tag),
                tag_text(&l.marker.tag)
            )),
            Some((_, r)) => {
                let away = Vec2::new(
                    l.marker.position[0] - r.trigger.position[0],
                    l.marker.position[2] - r.trigger.position[2],
                )
                .normalize_or_zero();
                if Vec2::from(l.marker.facing_xz()).dot(away) < 0.5 {
                    problems.push(format!(
                        "{} -> {}: marker does not face away from its return line",
                        tag_text(&l.trigger.tag),
                        tag_text(&l.marker.tag)
                    ));
                }
            }
        }
    }
    problems
}

/// re727: every line must lead into the zone whose file holds its arrival
/// marker. Each record's word +0x2C names the zone it belongs to, so a
/// trigger must name its own file's zone and its marker the destination
/// file's zone: a landscape mapped to the wrong zone file, or a line paired
/// with a marker of another zone, is reported here.
pub fn destination_problems(files: &[ZoneFile], lines: &[Pairing]) -> Vec<String> {
    let area = |scene: u64| files.iter().find(|f| f.scene == scene).map(|f| f.area);
    lines
        .iter()
        .filter_map(|l| {
            let (from, to) = (area(l.source)?, area(l.destination)?);
            (i32::from(from) != l.trigger.zone || i32::from(to) != l.marker.zone).then(|| {
                format!(
                    "{} -> {}: areas {from} -> {to}, owned zone words {} -> {}",
                    tag_text(&l.trigger.tag),
                    tag_text(&l.marker.tag),
                    l.trigger.zone,
                    l.marker.zone
                )
            })
        })
        .collect()
}

/// How far below its box a marker's ground may lie. Owned markers usually
/// rest on the ground; a few tall ones (10 m) float a few metres above a
/// slope.
pub const MARKER_DROP: f32 = 3.;

/// The supported arrival feet position for `marker`: walkable ground under
/// the marker box (no higher than its top, no lower than `MARKER_DROP` below
/// its bottom) where `stand` accepts the feet. The marker centre is tried first,
/// then points further into the zone along the marker's facing and across it.
pub fn supported_arrival(
    marker: &ZoneLineRecord,
    ground: impl Fn(Vec2, f32) -> Option<f32>,
    stand: impl Fn(Vec3) -> bool,
) -> Option<Vec3> {
    let c = Vec3::from(marker.centre_engine());
    let half = marker.scale[1] * 0.5;
    let facing = Vec2::from(marker.facing_xz());
    let across = Vec2::new(-facing.y, facing.x);
    let offsets = [0., 0.5, 1., 1.5, 2., 3.];
    let sides = [0., 0.5, -0.5, 1., -1.];
    for along in offsets {
        for side in sides {
            let xz = Vec2::new(c.x, c.z) + facing * along + across * side;
            let Some(y) = ground(xz, c.y + half) else {
                continue;
            };
            if y < c.y - half - MARKER_DROP {
                continue;
            }
            let feet = Vec3::new(xz.x, y, xz.y);
            if stand(feet) {
                return Some(feet);
            }
        }
    }
    None
}

/// How many points of a grid over the trigger's ground footprint have
/// walkable ground within the box's height (the line can be walked into).
pub fn trigger_support(
    trigger: &ZoneLineRecord,
    ground: impl Fn(Vec2, f32) -> Option<f32>,
) -> usize {
    let c = Vec3::from(trigger.centre_engine());
    let half = trigger.scale[1] * 0.5;
    let (s, co) = trigger.yaw.sin_cos();
    // Box local axes in the engine (x, z) plane (inverse of the box turn).
    let x_axis = Vec2::new(co, -s);
    let z_axis = Vec2::new(s, co);
    let mut n = 0;
    for i in 0..=4 {
        for j in 0..=4 {
            let u = (i as f32 / 4. - 0.5) * 0.9 * trigger.scale[0];
            let v = (j as f32 / 4. - 0.5) * 0.9 * trigger.scale[2];
            let xz = Vec2::new(c.x, c.z) + x_axis * u + z_axis * v;
            if ground(xz, c.y + half).is_some_and(|y| y >= c.y - half) {
                n += 1;
            }
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(
        tag: &[u8; 4],
        target: Option<&[u8; 4]>,
        pos: [f32; 3],
        yaw: f32,
        scale: [f32; 3],
    ) -> ZoneLineRecord {
        ZoneLineRecord {
            tag: *tag,
            target: target.copied(),
            position: pos,
            yaw,
            scale,
            zone: 0,
            flags: u32::from(target.is_none()),
        }
    }

    fn files() -> Vec<ZoneFile> {
        // Two zones joined by one gate at x = 100 (A) / x = -100 (B); each
        // marker sits 4 m inside its zone, facing in.
        let a = ZoneFile {
            scene: 1,
            area: 1,
            source: "a".into(),
            records: vec![
                rec(
                    b"za00",
                    Some(b"zb01"),
                    [100., -2., 0.],
                    std::f32::consts::FRAC_PI_2,
                    [10., 6., 2.],
                ),
                rec(
                    b"za01",
                    None,
                    [96., -2., 0.],
                    std::f32::consts::PI,
                    [1., 4., 5.],
                ),
                rec(b"zmr0", Some(b"zmr1"), [0., 0., 0.], 0., [2., 2., 2.]),
                rec(b"zmr1", None, [0., 0., 5.], 0., [1., 1., 1.]),
            ],
        };
        let b = ZoneFile {
            scene: 2,
            area: 2,
            source: "b".into(),
            records: vec![
                rec(
                    b"zb00",
                    Some(b"za01"),
                    [-100., -2., 0.],
                    std::f32::consts::FRAC_PI_2,
                    [10., 6., 2.],
                ),
                rec(b"zb01", None, [-96., -2., 0.], 0., [1., 4., 5.]),
                rec(b"zb02", Some(b"zc01"), [0., 0., 50.], 0., [10., 6., 2.]),
            ],
        };
        vec![a, b]
    }

    #[test]
    fn lines_pair_across_zones_and_residential_or_absent_targets_are_set_aside() {
        let f = files();
        let (lines, other) = pair(&f).unwrap();
        assert_eq!(lines.len(), 2);
        assert_eq!((lines[0].source, lines[0].destination), (1, 2));
        assert_eq!(lines[0].marker.tag, *b"zb01");
        assert_eq!(other, vec![(1, *b"zmr0"), (2, *b"zb02")]);
        assert!(census_problems(&f, &lines).is_empty());
        // Marker headings face into their zones: B's marker faces +x, A's -x.
        assert!((arrival_heading(&lines[0].marker) - std::f32::consts::FRAC_PI_2).abs() < 1e-5);
        assert!((arrival_heading(&lines[1].marker) + std::f32::consts::FRAC_PI_2).abs() < 1e-5);
    }

    #[test]
    fn a_marker_facing_its_return_line_or_inside_a_trigger_is_reported() {
        let mut f = files();
        f[1].records[1].yaw = std::f32::consts::PI;
        let (lines, _) = pair(&f).unwrap();
        let p = census_problems(&f, &lines);
        assert_eq!(p.len(), 1, "{p:?}");
        assert!(p[0].contains("face away"));
        let mut f = files();
        f[1].records[1].position = [-100., -2., 0.];
        let (lines, _) = pair(&f).unwrap();
        assert!(census_problems(&f, &lines)
            .iter()
            .any(|p| p.contains("inside trigger")));
        let mut f = files();
        f[1].records.retain(|r| r.tag != *b"zb00");
        let (lines, _) = pair(&f).unwrap();
        assert!(census_problems(&f, &lines)
            .iter()
            .any(|p| p.contains("no return line")));
        let mut f = files();
        f[0].records.push(rec(b"zb01", None, [0.; 3], 0., [1.; 3]));
        assert!(pair(&f).is_err());
    }

    #[test]
    fn arrivals_and_triggers_need_supported_ground() {
        let marker = rec(b"zb01", None, [-96., -2., 0.], 0., [1., 4., 5.]);
        // Flat ground at y = 0.
        let flat = |_: Vec2, ceiling: f32| (ceiling >= 0.).then_some(0.);
        assert_eq!(
            supported_arrival(&marker, flat, |_| true),
            Some(Vec3::new(-96., 0., 0.))
        );
        // A hole under the marker centre: the next point inward is taken.
        let holed = |xz: Vec2, _: f32| (xz.x > -95.9).then_some(0.);
        let got = supported_arrival(&marker, holed, |_| true).unwrap();
        assert!(got.x > -95.9 && got.x < -95.);
        // Ground a little below the box is the arrival; far below it is not.
        assert_eq!(
            supported_arrival(&marker, |_, _| Some(-2.5), |_| true),
            Some(Vec3::new(-96., -2.5, 0.))
        );
        assert_eq!(
            supported_arrival(&marker, |_, _| Some(-10.), |_| true),
            None
        );
        let trigger = rec(b"za00", Some(b"zb01"), [100., -2., 0.], 0.5, [10., 6., 2.]);
        assert_eq!(trigger_support(&trigger, flat), 25);
        assert_eq!(trigger_support(&trigger, |_, _| None), 0);
    }

    /// Owned data: across every verified landscape, every trigger's marker is
    /// unique, every marker lies outside every trigger, and every cross-zone
    /// line has a return line beside its marker, which faces away from it.
    #[test]
    fn owned_every_verified_zone_line_pairs_with_a_return_line() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let files = read_landscapes(Path::new(&root), &world_core::landscapes::VERIFIED).unwrap();
        let (lines, other) = pair(&files).unwrap();
        // re814: La Vaule [S] -> Jugner Forest [S] has no client return line
        // beside its arrival (the bake reports it unusable and keeps the
        // authored row). Each known client gap must still occur, so the list
        // cannot hide a fixed or new problem.
        // re839: Rala Waterways -> Eastern Adoulin (z768) likewise.
        const CLIENT_GAPS: [&str; 2] = [
            "z2d0 -> z2ab: return line 107.7 m from the marker",
            "z768 -> z757: return line 197.6 m from the marker",
        ];
        let mut problems = census_problems(&files, &lines);
        for gap in CLIENT_GAPS {
            let before = problems.len();
            problems.retain(|p| p != gap);
            assert_eq!(before - problems.len(), 1, "known gap {gap:?} not found");
        }
        assert!(problems.is_empty(), "{problems:?}");
        assert!(lines.len() > 500, "{} lines", lines.len());
        // Only residential lines (own zone) and lines into zones outside the
        // verified set are unpaired.
        assert!(other.len() < 150, "{} unpaired", other.len());
    }

    #[test]
    fn a_line_into_the_wrong_zone_is_reported() {
        let mut files = files();
        for f in &mut files {
            for r in &mut f.records {
                r.zone = i32::from(f.area);
            }
        }
        let (lines, _) = pair(&files).unwrap();
        assert!(destination_problems(&files, &lines).is_empty());
        // The second zone file mapped to another area: the line into it and
        // the line out of it are both reported.
        let mut moved = files.clone();
        moved[1].area = 101;
        let problems = destination_problems(&moved, &lines);
        assert_eq!(problems.len(), 2, "{problems:?}");
        assert!(problems.iter().all(|p| p.contains("101")), "{problems:?}");
        // A marker that names another zone than its file's.
        let mut paired = lines.clone();
        paired[0].marker.zone = 7;
        assert_eq!(destination_problems(&files, &paired).len(), 1);
    }

    /// Owned data (re727): every verified landscape is the client's own zone
    /// file for its zone (file-table slot `zone_slot`), and every line
    /// leaves from its zone and arrives in the zone whose file holds its
    /// marker (each record's zone word): no line is mapped to a wrong area.
    #[test]
    fn owned_every_line_arrives_in_the_zone_holding_its_marker() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let root = Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        for l in &world_core::landscapes::VERIFIED {
            let slot = tables
                .resolve(formats::ftable::zone_slot(u32::from(l.area)))
                .unwrap();
            assert_eq!(slot.relative_path(), l.source, "zone {}", l.area);
        }
        let files = read_landscapes(root, &world_core::landscapes::VERIFIED).unwrap();
        let (lines, _) = pair(&files).unwrap();
        assert!(lines.len() > 500, "{} lines", lines.len());
        let problems = destination_problems(&files, &lines);
        assert!(problems.is_empty(), "{problems:?}");
    }
}
