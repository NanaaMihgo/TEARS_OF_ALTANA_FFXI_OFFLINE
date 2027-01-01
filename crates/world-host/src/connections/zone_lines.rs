//! Owned zone lines layered over the authored walking graph (re701).
//!
//! The authored graph (`FFXI_CONNECTIONS_V1/V2`) fixes *which* walking links
//! exist; mission, pack and passage validators check its rows exactly. Its
//! planes and arrivals, however, were authored stand-ins: many sat far from
//! the client's zone lines (some in open field, so ordinary walking threw the
//! player into another area), and many arrivals were hundreds of metres from
//! where the client puts the player.
//!
//! A baked `FFXI_ZONE_LINES_V1` file (from the owned zone files'
//! `formats::zone_line` records, by `asset-cache`'s `bake_zone_lines`) gives
//! the client's trigger boxes and arrival markers for each authored link the
//! client also has. With it, a link the client has is crossed only through
//! its owned trigger boxes and arrives at the owned marker of the line taken,
//! facing into the area; the authored row stays the link's identity (so every
//! validator, passage blocker and typed passage is unchanged). Links the
//! client does not have (doors, ferries, maws, teleports, arena entrances and
//! other engine-dictated passages) keep their authored plane.
//!
//! re727: `FFXI_ZONE_LINES_V2` rows also carry the owned zone of the trigger
//! and of the arrival marker (each record's word +0x2C), so a catalog check
//! can confirm without the zone files that every bound line leaves from its
//! source area's zone and arrives in the zone that holds its marker. V1 files
//! (no zone fields) still load.
//!
//! Hit rule: the client hits a trigger when either end of the movement
//! segment is inside the box or the segment crosses a face. The engine keeps
//! one deviation from its authored planes: a segment that *starts* inside a
//! trigger does not travel (loading or continuing inside a box never moves the
//! player); every owned arrival marker is outside every trigger.
use super::{Exit, Graph};
use glam::Vec3;

/// One owned zone line in the engine frame (Y up).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZoneLine {
    pub source: u64,
    pub destination: u64,
    /// The trigger record's tag in the source zone file.
    pub tag: [u8; 4],
    /// The arrival marker's tag in the destination zone file.
    pub marker: [u8; 4],
    /// Trigger box centre.
    pub centre: Vec3,
    /// Trigger box turn about the vertical axis (client convention).
    pub yaw: f32,
    /// Trigger box full extents (x, y, z).
    pub scale: Vec3,
    /// Arrival feet position (marker centre on its supported ground).
    pub arrival: Vec3,
    /// Arrival heading (`atan2(x, z)` of the facing), into the area.
    pub heading: f32,
    /// re727 (`FFXI_ZONE_LINES_V2`): the owned zone of the trigger record and
    /// of the arrival marker record (word +0x2C of each); `None` from V1.
    pub zones: Option<[u16; 2]>,
}

/// A zone line bound to the authored edge it replaces the geometry of.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Bound {
    pub(crate) edge: usize,
    pub(crate) line: ZoneLine,
    /// Engine-dictated passages (authored links the client has no line for)
    /// whose plane lies inside this trigger. The box is not hit where it is
    /// entered within such a passage's band, so the passage stays reachable
    /// through its strip of the gate (the San d'Oria [S] stand-ins).
    pub(crate) carved: Vec<usize>,
}

/// How far around a carved passage's band the trigger stays open to it.
const CARVE_MARGIN: f32 = 1.;

pub const HEADER: &str = "FFXI_ZONE_LINES_V1";
/// re727: rows with the trigger's and the marker's owned zone appended.
pub const HEADER_V2: &str = "FFXI_ZONE_LINES_V2";

impl ZoneLine {
    fn local(&self, p: Vec3) -> Vec3 {
        // The client's box frame: Y down, turn by minus the yaw.
        let d = Vec3::new(
            p.x - self.centre.x,
            self.centre.y - p.y,
            p.z - self.centre.z,
        );
        let (s, c) = self.yaw.sin_cos();
        Vec3::new(
            (d.x * c - d.z * s) / self.scale.x,
            d.y / self.scale.y,
            (d.x * s + d.z * c) / self.scale.z,
        )
    }
    /// Whether the engine-frame point lies inside the trigger box.
    pub fn contains(&self, p: Vec3) -> bool {
        let l = self.local(p);
        l.abs().max_element() <= 0.5
    }
    /// The fraction along `before`→`after` at which the segment enters the
    /// box, when it starts outside and touches it.
    pub fn entry(&self, before: Vec3, after: Vec3) -> Option<f32> {
        if !before.is_finite() || !after.is_finite() || self.contains(before) {
            return None;
        }
        let (a, b) = (self.local(before), self.local(after));
        let (mut t0, mut t1) = (0f32, 1f32);
        for axis in 0..3 {
            let d = b[axis] - a[axis];
            if d.abs() < 1e-12 {
                if a[axis].abs() > 0.5 {
                    return None;
                }
                continue;
            }
            let (mut near, mut far) = ((-0.5 - a[axis]) / d, (0.5 - a[axis]) / d);
            if near > far {
                std::mem::swap(&mut near, &mut far);
            }
            t0 = t0.max(near);
            t1 = t1.min(far);
            if t0 > t1 {
                return None;
            }
        }
        Some(t0)
    }
    /// The arrival pose `(position, heading, camera yaw)`; the camera starts
    /// behind the player (the play camera's eye sits along its yaw from the
    /// player, so behind is the heading turned half a circle).
    pub fn arrival_pose(&self) -> (Vec3, f32, f32) {
        let mut yaw = self.heading + std::f32::consts::PI;
        if yaw > std::f32::consts::PI {
            yaw -= std::f32::consts::TAU;
        }
        (self.arrival, self.heading, yaw)
    }
    /// A point just outside the box on its long-axis-normal side nearest
    /// `toward` (display and approach checks only).
    pub fn approach_from(&self, toward: Vec3) -> Vec3 {
        let (s, c) = self.yaw.sin_cos();
        // Local axes in the engine (x, z) plane.
        let x_axis = Vec3::new(c, 0., -s);
        let z_axis = Vec3::new(s, 0., c);
        let (axis, half) = if self.scale.x < self.scale.z {
            (x_axis, self.scale.x * 0.5)
        } else {
            (z_axis, self.scale.z * 0.5)
        };
        let side = if (toward - self.centre).dot(axis) >= 0. {
            1.
        } else {
            -1.
        };
        self.centre + axis * side * (half + 0.5)
    }
    /// A 5 x 5 grid over the box's ground footprint (90 % of its extent),
    /// for checking that the line can be walked into.
    pub fn footprint(&self) -> impl Iterator<Item = glam::Vec2> + '_ {
        let (s, c) = self.yaw.sin_cos();
        let x_axis = glam::Vec2::new(c, -s);
        let z_axis = glam::Vec2::new(s, c);
        (0..25).map(move |k| {
            let u = ((k / 5) as f32 / 4. - 0.5) * 0.9 * self.scale.x;
            let v = ((k % 5) as f32 / 4. - 0.5) * 0.9 * self.scale.z;
            glam::Vec2::new(self.centre.x, self.centre.z) + x_axis * u + z_axis * v
        })
    }
    pub fn tag_text(&self) -> String {
        text(&self.tag)
    }
    pub fn marker_text(&self) -> String {
        text(&self.marker)
    }
    /// One row: `FFXI_ZONE_LINES_V1` without zones, `FFXI_ZONE_LINES_V2`
    /// (two more fields) with them.
    pub fn row(&self) -> String {
        let zones = self
            .zones
            .map(|[from, to]| format!("\t{from}\t{to}"))
            .unwrap_or_default();
        format!(
            "{:016x}\t{:016x}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}{zones}",
            self.source,
            self.destination,
            self.tag_text(),
            self.marker_text(),
            self.centre.x,
            self.centre.y,
            self.centre.z,
            self.yaw,
            self.scale.x,
            self.scale.y,
            self.scale.z,
            self.arrival.x,
            self.arrival.y,
            self.arrival.z,
            self.heading
        )
    }
}

fn text(tag: &[u8; 4]) -> String {
    tag.iter().map(|&b| b as char).collect()
}

/// Parse an `FFXI_ZONE_LINES_V1` file.
pub fn parse(bytes: &[u8]) -> Result<Vec<ZoneLine>, String> {
    if bytes.len() > 1024 * 1024 {
        return Err("Zone lines exceed 1 MiB.".into());
    }
    let text = std::str::from_utf8(bytes).map_err(|_| "Zone lines must be UTF-8.")?;
    let mut rows = text.lines();
    let fields = match rows.next() {
        Some(HEADER) => 15,
        Some(HEADER_V2) => 17,
        _ => return Err(format!("Expected {HEADER} or {HEADER_V2}.")),
    };
    let mut out: Vec<ZoneLine> = Vec::new();
    for (index, row) in rows.enumerate() {
        if row.is_empty() || row.starts_with('#') {
            continue;
        }
        if out.len() == 4096 {
            return Err("Zone lines hold at most 4096 rows.".into());
        }
        let at = index + 2;
        let f: Vec<_> = row.split('\t').collect();
        if f.len() != fields {
            return Err(format!(
                "Zone line row {at} needs {fields} tab-separated fields."
            ));
        }
        let scene = |s: &str| -> Result<u64, String> {
            if s.len() != 16 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(format!(
                    "Zone line row {at}: scenes need 16 hexadecimal digits."
                ));
            }
            u64::from_str_radix(s, 16).map_err(|e| e.to_string())
        };
        let tag = |s: &str| -> Result<[u8; 4], String> {
            let b = s.as_bytes();
            if b.len() != 4
                || !b.iter().all(u8::is_ascii_alphanumeric)
                || !matches!(b[0], b'z' | b'Z')
            {
                return Err(format!(
                    "Zone line row {at}: tags are four alphanumerics starting z."
                ));
            }
            Ok([b[0], b[1], b[2], b[3]])
        };
        let n = |i: usize| -> Result<f32, String> {
            let v: f32 = f[i]
                .parse()
                .map_err(|_| format!("Zone line row {at}: invalid number."))?;
            if !v.is_finite() || v.abs() > 100_000. {
                return Err(format!(
                    "Zone line row {at}: numbers must be finite and bounded."
                ));
            }
            Ok(v)
        };
        let line = ZoneLine {
            source: scene(f[0])?,
            destination: scene(f[1])?,
            tag: tag(f[2])?,
            marker: tag(f[3])?,
            centre: Vec3::new(n(4)?, n(5)?, n(6)?),
            yaw: n(7)?,
            scale: Vec3::new(n(8)?, n(9)?, n(10)?),
            arrival: Vec3::new(n(11)?, n(12)?, n(13)?),
            heading: n(14)?,
            zones: if fields == 17 {
                let zone = |i: usize| -> Result<u16, String> {
                    f[i].parse::<u16>()
                        .ok()
                        .filter(|z| *z < 1024)
                        .ok_or_else(|| format!("Zone line row {at}: zones are 0..1023."))
                };
                Some([zone(15)?, zone(16)?])
            } else {
                None
            },
        };
        if line.source == 0
            || line.destination == 0
            || line.source == line.destination
            || line.scale.min_element() <= 0.
            || line.scale.max_element() > 1024.
            || line.yaw.abs() > 8.
            || line.heading.abs() > std::f32::consts::PI + 1e-4
        {
            return Err(format!("Zone line row {at} has invalid bounds."));
        }
        if line.contains(line.arrival) {
            return Err(format!(
                "Zone line row {at} arrives inside its own trigger."
            ));
        }
        if out
            .iter()
            .any(|o| o.source == line.source && o.tag == line.tag)
        {
            return Err(format!("Zone line row {at} repeats a trigger."));
        }
        out.push(line);
    }
    Ok(out)
}

impl Exit {
    /// Whether `at` lies within `margin` of this link's authored plane band
    /// (its lateral and height bounds; any distance along the plane normal).
    fn in_band(self, at: Vec3, margin: f32) -> bool {
        let b = self.boundary();
        let lateral = match b.axis {
            super::Axis::X | super::Axis::Pad => at.z,
            super::Axis::Z => at.x,
        };
        (b.lateral[0] - margin..=b.lateral[1] + margin).contains(&lateral)
            && (b.height[0] - margin..=b.height[1] + margin).contains(&at.y)
    }
}

impl Graph {
    /// Layer owned zone lines over this graph: each line whose (source,
    /// destination) is an authored walking link replaces that link's crossing
    /// geometry and arrival. Lines without an authored link are not added
    /// (they never create travel the graph does not allow). Returns the graph
    /// and the number of lines bound.
    pub fn with_zone_lines(mut self, lines: &[ZoneLine]) -> Result<(Self, usize), String> {
        let mut bound = Vec::new();
        for line in lines {
            let candidates = self
                .edges
                .iter()
                .enumerate()
                .filter(|(_, e)| {
                    matches!(e, Exit::Authored(_))
                        && e.source() == line.source
                        && e.destination() == line.destination
                })
                .collect::<Vec<_>>();
            // The link's identity: the authored row arriving nearest the
            // owned marker (several authored rows may share a link).
            let Some((edge, _)) = candidates.into_iter().min_by(|a, b| {
                let da = a.1.arrival_hint().0.distance(line.arrival);
                let db = b.1.arrival_hint().0.distance(line.arrival);
                da.total_cmp(&db)
            }) else {
                continue;
            };
            bound.push(Bound {
                edge,
                line: *line,
                carved: Vec::new(),
            });
        }
        for b in &mut bound {
            b.carved = self
                .edges
                .iter()
                .enumerate()
                .filter(|(_, e)| {
                    matches!(e, Exit::Authored(_))
                        && e.source() == b.line.source
                        && !lines
                            .iter()
                            .any(|l| l.source == e.source() && l.destination == e.destination())
                })
                .filter(|(_, e)| b.line.contains(e.map_hint().0))
                .map(|(i, _)| i)
                .collect();
        }
        let count = bound.len();
        self.lines = bound;
        Ok((self, count))
    }
    /// The owned zone lines bound to this graph's links.
    pub fn zone_lines(&self) -> impl Iterator<Item = (Exit, &ZoneLine)> {
        self.lines.iter().map(|b| (self.edges[b.edge], &b.line))
    }
    /// Engine-dictated passages whose plane lies inside an owned trigger,
    /// with that trigger (the passage keeps its strip of the gate).
    pub fn carved_passages(&self) -> impl Iterator<Item = (&ZoneLine, Exit)> {
        let edges = &self.edges;
        self.lines
            .iter()
            .flat_map(move |b| b.carved.iter().map(move |&i| (&b.line, edges[i])))
    }
    /// Whether an owned zone line carries the authored link `exit`.
    pub fn owned(&self, exit: Exit) -> bool {
        self.lines.iter().any(|b| {
            let e = self.edges[b.edge];
            e.source() == exit.source()
                && e.destination() == exit.destination()
                && !exit.local_portal()
        })
    }
    /// The first crossing of `before`→`after` in `source`: owned trigger
    /// boxes for the links they carry, authored planes for every other link.
    /// Returns the link and, for an owned line, the line taken.
    pub fn crossing_line(
        &self,
        source: u64,
        before: Vec3,
        after: Vec3,
    ) -> Option<(Exit, Option<ZoneLine>)> {
        let planes = self
            .edges
            .iter()
            .copied()
            .filter(|e| e.source() == source && !self.owned(*e))
            .filter_map(|e| e.cross_fraction(before, after).map(|t| (t, e, None)))
            .filter(|(_, e, _)| e.walked());
        let boxes = self
            .lines
            .iter()
            .filter(|b| b.line.source == source)
            .filter_map(|b| {
                let t = b.line.entry(before, after)?;
                let at = before.lerp(after, t);
                if b.carved
                    .iter()
                    .any(|&i| self.edges[i].in_band(at, CARVE_MARGIN))
                {
                    return None;
                }
                Some((t, self.edges[b.edge], Some(b.line)))
            });
        planes
            .chain(boxes)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, e, l)| (e, l))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: u64 = 0x10;
    const DEST: u64 = 0x20;

    fn graph() -> Graph {
        // An authored plane at x = 50 (stand-in) and an engine-dictated
        // passage at z = 30 that the client has no line for.
        Graph::parse(
            format!(
                "FFXI_CONNECTIONS_V1\n\
                 {SOURCE:016x}\t{DEST:016x}\tX\t50\t1\t-5\t5\t-1\t1\t300\t0\t0\t0\t0\n\
                 {SOURCE:016x}\t{:016x}\tZ\t30\t1\t-5\t5\t-1\t1\t0\t0\t0\t0\t0\n\
                 {DEST:016x}\t{SOURCE:016x}\tX\t250\t-1\t-5\t5\t-1\t1\t40\t0\t0\t0\t0\n\
                 {:016x}\t{SOURCE:016x}\tX\t9\t1\t-5\t5\t-1\t1\t0\t0\t-3\t0\t0\n",
                0x30u64, 0x30u64
            )
            .as_bytes(),
        )
        .unwrap()
    }

    fn line() -> ZoneLine {
        // A thin wall at x = 10, turned 45 degrees, 8 wide, 6 tall.
        ZoneLine {
            source: SOURCE,
            destination: DEST,
            tag: *b"z2s0",
            marker: *b"z6e3",
            centre: Vec3::new(10., 2., 0.),
            yaw: std::f32::consts::FRAC_PI_4,
            scale: Vec3::new(8., 6., 2.),
            arrival: Vec3::new(196., 0., 4.),
            heading: 1.,
            zones: None,
        }
    }

    #[test]
    fn rows_round_trip_and_damaged_rows_are_refused() {
        let text = format!("{HEADER}\n{}\n", line().row());
        assert_eq!(parse(text.as_bytes()).unwrap(), vec![line()]);
        assert!(parse(b"FFXI_ZONE_LINES_V0\n").is_err());
        let mut inside = line();
        inside.arrival = inside.centre;
        assert!(parse(format!("{HEADER}\n{}\n", inside.row()).as_bytes()).is_err());
        let twice = format!("{HEADER}\n{}\n{}\n", line().row(), line().row());
        assert!(parse(twice.as_bytes()).is_err());
        let bad = format!("{HEADER}\n{}\n", line().row().replace("z2s0", "m2s0"));
        assert!(parse(bad.as_bytes()).is_err());
    }

    #[test]
    fn v2_rows_carry_the_trigger_and_marker_zones() {
        let mut zoned = line();
        zoned.zones = Some([100, 230]);
        let text = format!("{HEADER_V2}\n{}\n", zoned.row());
        assert!(text.contains("\t100\t230\n"));
        assert_eq!(parse(text.as_bytes()).unwrap(), vec![zoned]);
        // Each header takes exactly its own row shape.
        assert!(parse(format!("{HEADER}\n{}\n", zoned.row()).as_bytes()).is_err());
        assert!(parse(format!("{HEADER_V2}\n{}\n", line().row()).as_bytes()).is_err());
        let bad = format!("{HEADER_V2}\n{}\n", zoned.row().replace("\t230", "\t-2"));
        assert!(parse(bad.as_bytes()).is_err());
    }

    #[test]
    fn an_owned_line_replaces_the_authored_plane_of_its_link_only() {
        let (g, n) = graph().with_zone_lines(&[line()]).unwrap();
        assert_eq!(n, 1);
        let authored = g.edges()[0];
        // The authored stand-in plane at x = 50 no longer travels...
        assert!(g
            .crossing_line(SOURCE, Vec3::new(45., 0., 0.), Vec3::new(55., 0., 0.))
            .is_none());
        // ...the owned box does, as the authored link, arriving at the marker.
        let (exit, taken) = g
            .crossing_line(SOURCE, Vec3::new(0., 0., 0.), Vec3::new(15., 0., 0.))
            .unwrap();
        assert_eq!(exit, authored);
        let (at, heading, yaw) = taken.unwrap().arrival_pose();
        assert_eq!(at, Vec3::new(196., 0., 4.));
        // Facing heading 1 into the area, the camera behind (half a turn).
        assert_eq!(heading, 1.);
        assert!((yaw - (1. - std::f32::consts::PI)).abs() < 1e-6);
        // The passage the client has no line for keeps its authored plane.
        let (exit, taken) = g
            .crossing_line(SOURCE, Vec3::new(0., 0., 25.), Vec3::new(0., 0., 35.))
            .unwrap();
        assert_eq!(exit.destination(), 0x30);
        assert!(taken.is_none());
        // Without lines nothing changes.
        assert!(graph()
            .crossing_line(SOURCE, Vec3::new(45., 0., 0.), Vec3::new(55., 0., 0.))
            .is_some());
    }

    #[test]
    fn the_box_is_hit_on_entry_from_any_side_but_not_from_inside_or_above() {
        let l = line();
        // Crossing the thin wall in one step, neither end inside.
        assert!(l
            .entry(Vec3::new(0., 0., 0.), Vec3::new(20., 0., 0.))
            .is_some());
        // From the far side too: a zone line is a box, not a directed plane.
        assert!(l
            .entry(Vec3::new(20., 0., 0.), Vec3::new(0., 0., 0.))
            .is_some());
        // Passing well beside it.
        assert!(l
            .entry(Vec3::new(0., 0., 12.), Vec3::new(20., 0., 12.))
            .is_none());
        // Starting inside (loaded or continued in the box) never travels.
        assert!(l
            .entry(Vec3::new(10., 0., 0.), Vec3::new(11., 0., 0.))
            .is_none());
        // Above the box.
        assert!(l
            .entry(Vec3::new(0., 6., 0.), Vec3::new(20., 6., 0.))
            .is_none());
        // The box is turned: 45 degrees off its axis it is 2 thick, so a
        // point 2 m along x from the centre is outside.
        assert!(!l.contains(Vec3::new(12., 2., 0.)));
        assert!(l.contains(Vec3::new(10.5, 2., 0.)));
    }

    #[test]
    fn the_nearest_authored_arrival_names_the_link_and_unpaired_lines_are_dropped() {
        let mut other = line();
        other.destination = 0x99;
        other.tag = *b"z2s2";
        let (g, n) = graph().with_zone_lines(&[line(), other]).unwrap();
        assert_eq!(n, 1);
        assert_eq!(g.zone_lines().count(), 1);
        assert!(g.owned(g.edges()[0]));
        assert!(!g.owned(g.edges()[1]));
        assert!(!g.owned(g.edges()[2]));
    }

    #[test]
    fn a_passage_plane_inside_a_trigger_keeps_its_strip_of_the_gate() {
        // The client line is a wall at x = 10 (8 m along z, 2 m thick); an
        // engine-dictated passage to 0x30 has its plane inside it, 1 m wide.
        let text = format!(
            "FFXI_CONNECTIONS_V1\n\
             {SOURCE:016x}\t{DEST:016x}\tX\t50\t1\t-5\t5\t-1\t1\t300\t0\t0\t0\t0\n\
             {SOURCE:016x}\t{:016x}\tX\t10\t1\t1.5\t2.5\t-1\t1\t0\t0\t0\t0\t0\n",
            0x30u64
        );
        let mut l = line();
        l.yaw = std::f32::consts::FRAC_PI_2;
        let (g, _) = Graph::parse(text.as_bytes())
            .unwrap()
            .with_zone_lines(&[l])
            .unwrap();
        // Walking east through the passage's strip reaches the passage plane.
        let at = |z: f32| {
            let mut p = Vec3::new(7., 0., z);
            for _ in 0..40 {
                let next = p + Vec3::new(0.2, 0., 0.);
                if let Some((e, _)) = g.crossing_line(SOURCE, p, next) {
                    return Some(e.destination());
                }
                p = next;
            }
            None
        };
        assert_eq!(at(2.), Some(0x30));
        assert_eq!(g.carved_passages().count(), 1);
        // Elsewhere along the wall the client line is taken.
        assert_eq!(at(-2.), Some(DEST));
        assert_eq!(at(3.6), Some(DEST));
    }

    #[test]
    fn the_approach_point_is_just_outside_the_thin_side() {
        let l = line();
        let p = l.approach_from(Vec3::new(0., 0., 0.));
        assert!(!l.contains(p));
        assert!(p.distance(l.centre) < 2.5);
        assert!(p.x < l.centre.x);
        let grid: Vec<_> = l.footprint().collect();
        assert_eq!(grid.len(), 25);
        assert!(grid
            .iter()
            .all(|g| l.contains(Vec3::new(g.x, l.centre.y, g.y))));
    }
}
