//! Zone lifts (the Metalworks elevators) baked from the owned install.
//!
//! In a zone file a lift is a zone object with an `@` tag (`@6l0`):
//! - its platform: the zone placements carrying the tag (drawn in the
//!   zone's visual mesh at the lift's resting stop);
//! - its shaft: the zone's region box with the same tag, tall enough to
//!   hold both stops;
//! - its event folder `even/<tag>/`: four type-7 schedulers `mv00`, `mv01`,
//!   `mv10`, `mv11` and two type-5 effects. `mv01` and `mv10` (the rides)
//!   each start one of the effects (command 0x02 names it) and last the
//!   scheduler's length; `mv00` and `mv11` hold.
//! - Each ride's effect is a sound emitter that moves with the platform:
//!   command 0x01 places it (its position in data words 4-6, client frame)
//!   and command 0x02 gives its velocity per tick (data words 0-2). The
//!   velocity times the ride's length is the platform's travel.
//!
//! The bake keeps, per lift, the shaft box, the floor height of each stop
//! (the resting one from the placement, the other from the ride that
//! leaves it), the ride's length in ticks, the platform's triangle corners
//! in the order the zone's visual mesh emits them (so the viewer can find
//! and move them, as it does door parts) and the landing gates.
//!
//! Gates (engine policy): the client has no link from a lift to its gates.
//! A gate is a `_` region box within [`GATE_REACH`] of the shaft's
//! footprint whose height holds one of the stops (Metalworks' `_6ls` ..
//! `_6lv`, which have no door program and are not drawn). Which lifts run,
//! and when, is server data the client does not hold (`world_core::lifts`).
use std::path::Path;

const MAGIC: &[u8; 8] = b"FFXILIFT";
const VERSION: u32 = 1;
const MAX_ZONES: usize = 300;
const MAX_LIFTS: usize = 16;
const MAX_GATES: usize = 4;
const MAX_PARTS: usize = 4;
const MAX_CORNERS: usize = 3 * 65536;
/// Engine policy: a gate box may stand this far outside the shaft's
/// footprint (Metalworks' gates stand about 0.3 m outside it).
pub const GATE_REACH: f32 = 2.;
/// A ride's emitter starts this close to the stop it leaves, and the two
/// rides' travels agree to this (metres).
const MATCH: f32 = 2.;

/// One landing gate: a collision box that is solid unless the lift stands
/// at its stop.
#[derive(Debug, Clone, PartialEq)]
pub struct Gate {
    pub tag: [u8; 4],
    /// Engine-frame (Y up) box centre.
    pub centre: [f32; 3],
    /// Box extents (full size) and turn about the vertical axis.
    pub extent: [f32; 3],
    pub yaw: f32,
    /// The stop the gate opens onto: 0 the resting stop, 1 the other.
    pub stop: u8,
}

/// One lift.
#[derive(Debug, Clone, PartialEq)]
pub struct Lift {
    pub tag: [u8; 4],
    /// The shaft box: engine-frame centre, full extents, yaw.
    pub centre: [f32; 3],
    pub extent: [f32; 3],
    pub yaw: f32,
    /// Engine-frame floor heights of the stop the platform rests at in the
    /// zone file, and of the other stop.
    pub rest: f32,
    pub other: f32,
    /// Ticks (60 a second) one ride takes.
    pub ride: u16,
    pub gates: Vec<Gate>,
    /// The platform's placements: triangle corners at the resting stop.
    pub parts: Vec<Vec<[f32; 3]>>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ZoneLifts {
    pub zone: u16,
    pub lifts: Vec<Lift>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Lifts {
    pub zones: Vec<ZoneLifts>,
}

/// A ride's emitter: its client-frame start and velocity per tick.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Emitter {
    start: [f32; 3],
    velocity: [f32; 3],
}

fn emitter(payload: &[u8]) -> Result<Emitter, String> {
    let program = formats::effect::parse_type5_program(payload).map_err(|e| e.to_string())?;
    let f = |d: &[u8], i: usize| -> Option<f32> {
        d.get(4 * i..4 * i + 4)
            .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
    };
    let (mut start, mut velocity) = (None, None);
    for c in &program.sections[1].commands {
        match c.opcode() {
            0x01 if start.is_none() => {
                start = Some([f(c.data, 4), f(c.data, 5), f(c.data, 6)]);
            }
            0x02 if velocity.is_none() => {
                velocity = Some([f(c.data, 0), f(c.data, 1), f(c.data, 2)]);
            }
            _ => {}
        }
    }
    let read = |v: Option<[Option<f32>; 3]>| -> Option<[f32; 3]> {
        let v = v?;
        let out = [v[0]?, v[1]?, v[2]?];
        out.iter().all(|x| x.is_finite()).then_some(out)
    };
    Ok(Emitter {
        start: read(start).ok_or("lift emitter has no position")?,
        velocity: read(velocity).ok_or("lift emitter has no velocity")?,
    })
}

/// A ride scheduler: the effect it starts and its length in ticks.
fn ride(payload: &[u8]) -> Result<([u8; 4], u16), String> {
    let parsed = formats::effect::parse_type7_program(payload).map_err(|e| e.to_string())?;
    let length = payload
        .get(0x1C..0x1E)
        .map(|b| u16::from_le_bytes([b[0], b[1]]))
        .ok_or("lift scheduler header truncated")?;
    let name = parsed.sections[1]
        .commands
        .iter()
        .find(|c| c.opcode() == 0x02)
        .and_then(|c| c.data.get(4..8))
        .map(|b| <[u8; 4]>::try_from(b).unwrap())
        .ok_or("lift ride starts no effect")?;
    Ok((name, length))
}

/// Whether engine-frame `p` (x, z) lies within `reach` of the box's
/// footprint.
fn near_footprint(centre: [f32; 3], extent: [f32; 3], yaw: f32, p: [f32; 3], reach: f32) -> bool {
    let (s, c) = yaw.sin_cos();
    let (dx, dz) = (p[0] - centre[0], p[2] - centre[2]);
    // Into the box's own frame (the inverse of its turn).
    let (lx, lz) = (dx * c - dz * s, dx * s + dz * c);
    lx.abs() <= extent[0] / 2. + reach && lz.abs() <= extent[2] / 2. + reach
}

/// Bake one zone's lifts from its owned file. A lift whose parts do not all
/// agree is logged and left out.
pub fn bake_zone(
    zone: u16,
    bytes: &[u8],
    tables: (&[u8], &[u8]),
    log: &mut Vec<String>,
) -> Result<Vec<Lift>, String> {
    use formats::rom;
    let records = rom::walk_chunks(bytes).map_err(|e| e.to_string())?;
    // even/<@tag>/: its type-7 rides and type-5 effects.
    type Folder = (Vec<([u8; 4], Vec<u8>)>, Vec<([u8; 4], Vec<u8>)>);
    let mut folders = std::collections::BTreeMap::<[u8; 4], Folder>::new();
    let mut stack: Vec<[u8; 4]> = Vec::new();
    for r in &records {
        match r.declared & 0x7f {
            1 => {
                stack.push(r.tag);
                continue;
            }
            0 => {
                stack.pop();
                continue;
            }
            _ => {}
        }
        let [.., parent, tag] = stack[..] else {
            continue;
        };
        if parent != *b"even" || tag[0] != b'@' {
            continue;
        }
        let payload = bytes
            .get(r.offset + rom::RECORD_HEADER_SIZE..r.offset + r.region())
            .ok_or("lift record outside the zone file")?
            .to_vec();
        let folder = folders.entry(tag).or_default();
        match r.declared & 0x7f {
            7 => folder.0.push((r.tag, payload)),
            5 => folder.1.push((r.tag, payload)),
            _ => {}
        }
    }
    let rides: Vec<_> = folders
        .into_iter()
        .filter(|(_, (s, _))| {
            [b"mv01", b"mv10"]
                .iter()
                .all(|n| s.iter().any(|(t, _)| t == *n))
        })
        .collect();
    if rides.is_empty() {
        return Ok(Vec::new());
    }
    let world = crate::event_doors::zone_world(bytes, &records, tables)?;
    let shafts = formats::sub_area::zone_tagged_boxes(bytes, b'@')?;
    let gates = formats::sub_area::zone_door_boxes(bytes)?;
    let mut out = Vec::new();
    for (tag, (schedulers, effects)) in rides {
        let name = String::from_utf8_lossy(&tag).to_string();
        let lift = (|| -> Result<Lift, String> {
            let placed: Vec<_> = world
                .placements
                .iter()
                .filter(|p| crate::event_doors::placement_tag(&p.object) == Some(tag))
                .take(MAX_PARTS)
                .collect();
            let first = placed.first().ok_or("no placed platform")?;
            let rest_native = first.object.translation[1];
            let shaft = shafts.iter().find(|b| b.tag == tag).ok_or("no shaft box")?;
            // Each ride: the stop its emitter leaves and its travel.
            let mut legs = Vec::new();
            for n in [b"mv01", b"mv10"] {
                let (_, payload) = schedulers.iter().find(|(t, _)| t == n).unwrap();
                let (effect, length) = ride(payload)?;
                let (_, e) = effects
                    .iter()
                    .find(|(t, _)| *t == effect)
                    .ok_or("ride names no effect of its folder")?;
                let e = emitter(e)?;
                legs.push((e, length));
            }
            // The ride leaving the resting stop starts nearest it.
            legs.sort_by(|a, b| {
                (a.0.start[1] - rest_native)
                    .abs()
                    .total_cmp(&(b.0.start[1] - rest_native).abs())
            });
            let (leave, back) = (legs[0], legs[1]);
            let offset = leave.0.start[1] - rest_native;
            let travel = leave.0.velocity[1] * f32::from(leave.1);
            let returning = back.0.velocity[1] * f32::from(back.1);
            let other_native = rest_native + travel;
            if offset.abs() > MATCH
                || travel.abs() < 1.
                || (travel + returning).abs() > MATCH
                || (back.0.start[1] - other_native - offset).abs() > MATCH
                || leave.0.velocity[0] != 0.
                || leave.0.velocity[2] != 0.
                || leave.1 != back.1
                || leave.1 == 0
            {
                return Err("its two rides do not join two stops".into());
            }
            let (rest, other) = (-rest_native, -other_native);
            let centre = shaft.centre_engine();
            let mut lift_gates = Vec::new();
            for g in &gates {
                let c = g.centre_engine();
                if !near_footprint(centre, shaft.scale, shaft.yaw, c, GATE_REACH) {
                    continue;
                }
                let (lo, hi) = (c[1] - g.scale[1] / 2., c[1] + g.scale[1] / 2.);
                let holds = |h: f32| lo <= h + 0.5 && h + 0.5 <= hi;
                let stop = match (holds(rest), holds(other)) {
                    (true, false) => 0,
                    (false, true) => 1,
                    _ => continue,
                };
                if lift_gates.len() < MAX_GATES && !lift_gates.iter().any(|o: &Gate| o.tag == g.tag)
                {
                    lift_gates.push(Gate {
                        tag: g.tag,
                        centre: c,
                        extent: g.scale,
                        yaw: g.yaw,
                        stop,
                    });
                }
            }
            let parts: Vec<Vec<[f32; 3]>> = placed
                .iter()
                .map(|p| crate::event_doors::placed_corners(&world, p))
                .collect();
            if parts.iter().any(Vec::is_empty)
                || parts.iter().map(Vec::len).sum::<usize>() > MAX_CORNERS
            {
                return Err("platform has no or too many triangles".into());
            }
            Ok(Lift {
                tag,
                centre,
                extent: shaft.scale,
                yaw: shaft.yaw,
                rest,
                other,
                ride: leave.1,
                gates: lift_gates,
                parts,
            })
        })();
        match lift {
            Ok(l) if out.len() < MAX_LIFTS => out.push(l),
            Ok(_) => log.push(format!("zone {zone} lift {name}: lift limit, left out")),
            Err(e) => log.push(format!("zone {zone} lift {name}: {e}; left out")),
        }
    }
    Ok(out)
}

/// Bake the lifts of `zones` from the install at `root`.
pub fn bake(root: &Path, zones: &[u16], log: &mut Vec<String>) -> Result<Lifts, String> {
    let tables = formats::ftable::FileTables::open(root).map_err(|e| e.to_string())?;
    let literal = std::fs::read(root.join("ROM/0/75.DAT")).map_err(|e| e.to_string())?;
    let calibration = std::fs::read(root.join("ROM/0/126.DAT")).map_err(|e| e.to_string())?;
    let mut out = Lifts::default();
    for &zone in zones {
        if out.zones.len() >= MAX_ZONES {
            return Err("lift zone limit exceeded".into());
        }
        let Some(r) = tables.resolve(formats::ftable::zone_slot(u32::from(zone))) else {
            log.push(format!("zone {zone}: no zone file; left out"));
            continue;
        };
        let bytes = std::fs::read(formats::ftable::FileTables::path_for(root, &r))
            .map_err(|e| e.to_string())?;
        let lifts = bake_zone(zone, &bytes, (&literal, &calibration), log)?;
        if !lifts.is_empty() {
            out.zones.push(ZoneLifts { zone, lifts });
        }
    }
    Ok(out)
}

fn put_f32s(out: &mut Vec<u8>, v: &[f32]) {
    for x in v {
        out.extend_from_slice(&x.to_le_bytes());
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}
impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], String> {
        let end = self.at.checked_add(n).ok_or("lift cache truncated")?;
        let b = self.bytes.get(self.at..end).ok_or("lift cache truncated")?;
        self.at = end;
        Ok(b)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, String> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn tag(&mut self) -> Result<[u8; 4], String> {
        Ok(self.take(4)?.try_into().unwrap())
    }
    fn f32(&mut self) -> Result<f32, String> {
        let v = f32::from_le_bytes(self.take(4)?.try_into().unwrap());
        if v.is_finite() {
            Ok(v)
        } else {
            Err("lift cache holds a non-finite number".into())
        }
    }
    fn f32s<const N: usize>(&mut self) -> Result<[f32; N], String> {
        let mut out = [0.; N];
        for v in &mut out {
            *v = self.f32()?;
        }
        Ok(out)
    }
}

impl Lifts {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = MAGIC.to_vec();
        out.extend_from_slice(&VERSION.to_le_bytes());
        out.extend_from_slice(&(self.zones.len() as u32).to_le_bytes());
        for z in &self.zones {
            out.extend_from_slice(&z.zone.to_le_bytes());
            out.push(z.lifts.len() as u8);
            for l in &z.lifts {
                out.extend_from_slice(&l.tag);
                put_f32s(&mut out, &l.centre);
                put_f32s(&mut out, &l.extent);
                put_f32s(&mut out, &[l.yaw, l.rest, l.other]);
                out.extend_from_slice(&l.ride.to_le_bytes());
                out.push(l.gates.len() as u8);
                for g in &l.gates {
                    out.extend_from_slice(&g.tag);
                    put_f32s(&mut out, &g.centre);
                    put_f32s(&mut out, &g.extent);
                    put_f32s(&mut out, &[g.yaw]);
                    out.push(g.stop);
                }
                out.push(l.parts.len() as u8);
                for p in &l.parts {
                    out.extend_from_slice(&(p.len() as u32).to_le_bytes());
                    for c in p {
                        put_f32s(&mut out, c);
                    }
                }
            }
        }
        out
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader { bytes, at: 0 };
        if r.take(8)? != MAGIC || r.u32()? != VERSION {
            return Err("not a version 1 lift cache".into());
        }
        let zones = r.u32()? as usize;
        if zones > MAX_ZONES {
            return Err("lift cache zone count out of range".into());
        }
        let mut out = Lifts::default();
        for _ in 0..zones {
            let zone = r.u16()?;
            let count = r.u8()? as usize;
            if count > MAX_LIFTS || out.zones.iter().any(|z| z.zone == zone) {
                return Err(format!("lift cache zone {zone} is malformed"));
            }
            let mut lifts = Vec::new();
            for _ in 0..count {
                let tag = r.tag()?;
                let centre = r.f32s::<3>()?;
                let extent = r.f32s::<3>()?;
                let [yaw, rest, other] = r.f32s::<3>()?;
                let ride = r.u16()?;
                let n = r.u8()? as usize;
                if n > MAX_GATES {
                    return Err("lift cache gate count out of range".into());
                }
                let mut gates = Vec::new();
                for _ in 0..n {
                    let gate = Gate {
                        tag: r.tag()?,
                        centre: r.f32s::<3>()?,
                        extent: r.f32s::<3>()?,
                        yaw: r.f32()?,
                        stop: r.u8()?,
                    };
                    if gate.stop > 1 || gate.extent.iter().any(|v| *v <= 0.) {
                        return Err("lift cache gate is malformed".into());
                    }
                    gates.push(gate);
                }
                let n = r.u8()? as usize;
                if n == 0 || n > MAX_PARTS {
                    return Err("lift cache part count out of range".into());
                }
                let mut parts = Vec::new();
                let mut total = 0;
                for _ in 0..n {
                    let corners = r.u32()? as usize;
                    total += corners;
                    if corners == 0 || !corners.is_multiple_of(3) || total > MAX_CORNERS {
                        return Err("lift cache part is malformed".into());
                    }
                    parts.push(
                        (0..corners)
                            .map(|_| r.f32s::<3>())
                            .collect::<Result<Vec<_>, _>>()?,
                    );
                }
                if tag[0] != b'@'
                    || ride == 0
                    || (rest - other).abs() < 1.
                    || extent.iter().any(|v| *v <= 0.)
                {
                    return Err("lift cache lift is malformed".into());
                }
                lifts.push(Lift {
                    tag,
                    centre,
                    extent,
                    yaw,
                    rest,
                    other,
                    ride,
                    gates,
                    parts,
                });
            }
            out.zones.push(ZoneLifts { zone, lifts });
        }
        if r.at != bytes.len() {
            return Err("lift cache has trailing bytes".into());
        }
        Ok(out)
    }

    pub fn read(path: &Path) -> Result<Self, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::decode(&bytes)
    }

    /// The zone's lifts.
    pub fn zone(&self, zone: u16) -> &[Lift] {
        self.zones
            .iter()
            .find(|z| z.zone == zone)
            .map_or(&[], |z| &z.lifts[..])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) fn sample() -> Lifts {
        Lifts {
            zones: vec![ZoneLifts {
                zone: 237,
                lifts: vec![Lift {
                    tag: *b"@6l0",
                    centre: [-56., 13., -12.],
                    extent: [5., 31., 5.],
                    yaw: 0.,
                    rest: 10.,
                    other: -2.,
                    ride: 480,
                    gates: vec![Gate {
                        tag: *b"_6ls",
                        centre: [-53., 11., -12.],
                        extent: [0.5, 2.8, 6.],
                        yaw: 0.,
                        stop: 0,
                    }],
                    parts: vec![vec![[0.; 3], [1., 0., 0.], [0., 0., 1.]]],
                }],
            }],
        }
    }

    #[test]
    fn a_cache_round_trips_and_refuses_damage() {
        let lifts = sample();
        let bytes = lifts.encode();
        assert_eq!(Lifts::decode(&bytes).unwrap(), lifts);
        assert_eq!(lifts.zone(237).len(), 1);
        assert!(lifts.zone(236).is_empty());
        assert!(Lifts::decode(&bytes[..bytes.len() - 1]).is_err());
        let mut longer = bytes.clone();
        longer.push(0);
        assert!(Lifts::decode(&longer).is_err());
        let mut flat = lifts.clone();
        flat.zones[0].lifts[0].other = 10.5;
        assert!(Lifts::decode(&flat.encode()).is_err());
    }

    #[test]
    fn a_gate_is_near_the_footprint_only() {
        let (c, e) = ([-56., 13., -12.], [5., 31., 5.]);
        assert!(near_footprint(c, e, 0., [-53.1, 11., -12.2], GATE_REACH));
        assert!(near_footprint(c, e, 0., [-58.9, 0., -11.9], GATE_REACH));
        assert!(!near_footprint(c, e, 0., [-50., 0., -12.], GATE_REACH));
        assert!(!near_footprint(c, e, 0., [-56., 0., -20.], GATE_REACH));
    }

    /// Owned data (contract): Metalworks' two elevators bake with a gate at
    /// each stop, a ride, and stops apart.
    #[test]
    fn metalworks_bakes_two_lifts_with_their_gates() {
        let Some(root) = owned_tests::install() else {
            return;
        };
        let mut log = Vec::new();
        let lifts = bake(std::path::Path::new(&root), &[237], &mut log).unwrap();
        let zone = lifts.zone(237);
        assert_eq!(zone.len(), 2, "{log:?}");
        for l in zone {
            assert!(l.ride > 0);
            assert!((l.rest - l.other).abs() > 5.);
            assert_eq!(l.gates.len(), 2, "{:?}", l.tag);
            assert!(l.gates.iter().any(|g| g.stop == 0));
            assert!(l.gates.iter().any(|g| g.stop == 1));
            assert!(!l.parts.is_empty());
        }
        // The pair hangs as a counterweight: one rests at each stop.
        assert!((zone[0].rest - zone[1].other).abs() < 0.5);
        assert_eq!(Lifts::decode(&lifts.encode()).unwrap(), lifts);
        // Each platform's triangles are in the zone's visual mesh, bit for
        // bit and in order, where the viewer finds them to move them.
        let root = std::path::Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let r = tables.resolve(formats::ftable::zone_slot(237)).unwrap();
        let bytes = std::fs::read(formats::ftable::FileTables::path_for(root, &r)).unwrap();
        let literal = std::fs::read(root.join("ROM/0/75.DAT")).unwrap();
        let calibration = std::fs::read(root.join("ROM/0/126.DAT")).unwrap();
        let (mesh, _) =
            crate::zone::visual_mesh_with_calibration(&bytes, &literal, &calibration).unwrap();
        let key = |p: [f32; 3]| p.map(f32::to_bits);
        let triangles: std::collections::HashSet<[[u32; 3]; 3]> = mesh
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| key(mesh.vertices[i as usize].position)))
            .collect();
        for l in zone {
            for part in &l.parts {
                let missing = part
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .filter(|t| !triangles.contains(&t.map(key)))
                    .count();
                assert_eq!(missing, 0, "{:?}: of {}", l.tag, part.len() / 3);
            }
        }
    }
}
