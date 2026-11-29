//! A zone's zone lines: the `z`/`Z` records of its region chunks (private
//! SPEC-zone-lines, written for re701 from a reading of the owned client;
//! the region chunk layout is SPEC-event-host-state §6.3).
//!
//! A region chunk (type 0x36, payload `RID\0`) holds 64-byte records after a
//! 64-byte header whose word at +0x30 is the record count. A record is an
//! oriented box: translation (+0x00, client frame, Y down), three angles
//! (+0x0C; only the turn about the vertical axis at +0x10 is used), scale
//! (+0x18, absolute values) and a four-byte tag (+0x24) whose first letter
//! is the kind. Zone-line records start `z` or `Z` and come in two roles:
//!
//! - **Trigger** (word +0x28 non-zero). The client tests the player's
//!   movement segment (last and current position) against every trigger box
//!   each frame: either end inside the box (every box coordinate in
//!   [-0.5, 0.5]) or the segment crossing one of its faces is a hit, and the
//!   hit returns the trigger's tag. Word +0x28 is the four-byte tag of the
//!   arrival marker the line leads to.
//! - **Arrival marker** (word +0x28 zero, flag word +0x30 bit 0 set). A small
//!   box just inside the zone beside the line that leads back. Its local +X
//!   axis points away from that return line (into the zone).
//!
//! Every owned trigger names a marker tag that occurs exactly once across the
//! installed zone files, so the pair (trigger, marker) fixes the source area,
//! the trigger volume, the destination area and the arrival point. The server
//! side of a zone change (the actual destination pose) is not in the client;
//! the engine arrives at the marker.
//!
//! Coordinates here are the client's (Y down); the `_engine` helpers take or
//! return the engine frame (Y up, the zone mesh's `(x, -y, z)`).

/// One zone-line record of a region chunk.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZoneLineRecord {
    /// The record's four-byte tag (first byte `z` or `Z`).
    pub tag: [u8; 4],
    /// For a trigger, the tag of the arrival marker it leads to; `None` for
    /// an arrival marker.
    pub target: Option<[u8; 4]>,
    /// Client-frame translation (box centre).
    pub position: [f32; 3],
    /// The turn about the vertical axis (radians, +0x10).
    pub yaw: f32,
    /// Absolute scale (full box extents).
    pub scale: [f32; 3],
    /// Word +0x2C (the zone the record belongs to in every owned file).
    pub zone: i32,
    /// Flag word +0x30.
    pub flags: u32,
}

const MAGIC: &[u8; 4] = b"RID\0";
const HEADER: usize = 0x40;
const RECORD: usize = 0x40;
/// More records than any owned zone holds.
pub const MAX_RECORDS: usize = 4096;

fn f32_at(b: &[u8], at: usize) -> f32 {
    f32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}

impl ZoneLineRecord {
    /// A trigger (leads somewhere) rather than an arrival marker.
    pub fn is_trigger(&self) -> bool {
        self.target.is_some()
    }

    /// The client-frame point `p` in box coordinates (each axis in
    /// [-0.5, 0.5] inside the box).
    pub fn local(&self, p: [f32; 3]) -> [f32; 3] {
        let d = [
            p[0] - self.position[0],
            p[1] - self.position[1],
            p[2] - self.position[2],
        ];
        let (s, c) = self.yaw.sin_cos();
        [
            (d[0] * c - d[2] * s) / self.scale[0],
            d[1] / self.scale[1],
            (d[0] * s + d[2] * c) / self.scale[2],
        ]
    }

    /// Whether the client-frame point lies inside the box (inclusive).
    pub fn contains(&self, p: [f32; 3]) -> bool {
        self.local(p).iter().all(|v| (-0.5..=0.5).contains(v))
    }

    /// Whether the client-frame segment `a`→`b` touches the box: either end
    /// inside, or the segment crossing one of its faces (the client's hit).
    pub fn segment_hits(&self, a: [f32; 3], b: [f32; 3]) -> bool {
        segment_box_entry(self.local(a), self.local(b)).is_some()
    }

    /// The box centre in the engine frame.
    pub fn centre_engine(&self) -> [f32; 3] {
        [self.position[0], -self.position[1], self.position[2]]
    }

    /// Whether the engine-frame point lies inside the box.
    pub fn contains_engine(&self, p: [f32; 3]) -> bool {
        self.contains([p[0], -p[1], p[2]])
    }

    /// The box's local +X axis on the ground plane, as an engine-frame
    /// (x, z) direction. For an arrival marker this points into the zone.
    pub fn facing_xz(&self) -> [f32; 2] {
        let (s, c) = self.yaw.sin_cos();
        [c, -s]
    }
}

/// The entry fraction along `a`→`b` (both in unit-box coordinates) at which
/// the segment first touches the box [-0.5, 0.5]³, or `None` when it misses.
/// A start inside gives 0.
pub fn segment_box_entry(a: [f32; 3], b: [f32; 3]) -> Option<f32> {
    let (mut t0, mut t1) = (0f32, 1f32);
    for axis in 0..3 {
        let d = b[axis] - a[axis];
        if d.abs() < 1e-12 {
            if !(-0.5..=0.5).contains(&a[axis]) {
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

/// The zone-line records of one region chunk payload (the bytes after the
/// 16-byte chunk header).
pub fn parse_region(payload: &[u8]) -> Result<Vec<ZoneLineRecord>, String> {
    if payload.len() < HEADER || &payload[..4] != MAGIC {
        return Err("region chunk lacks its RID header".into());
    }
    let count = u32::from_le_bytes(payload[0x30..0x34].try_into().unwrap()) as usize;
    if count > MAX_RECORDS {
        return Err("region chunk record count out of range".into());
    }
    let end = HEADER + count * RECORD;
    if end > payload.len() {
        return Err("truncated region chunk".into());
    }
    let mut out = Vec::new();
    for i in 0..count {
        let r = &payload[HEADER + i * RECORD..HEADER + (i + 1) * RECORD];
        if !matches!(r[0x24], b'z' | b'Z') {
            continue;
        }
        let position = [f32_at(r, 0), f32_at(r, 4), f32_at(r, 8)];
        let yaw = f32_at(r, 0x10);
        let scale = [f32_at(r, 0x18), f32_at(r, 0x1c), f32_at(r, 0x20)].map(f32::abs);
        if position.iter().chain(&scale).any(|v| !v.is_finite())
            || !yaw.is_finite()
            || scale.contains(&0.)
        {
            return Err(format!("zone-line record {i} is not a finite box"));
        }
        let target: [u8; 4] = r[0x28..0x2c].try_into().unwrap();
        out.push(ZoneLineRecord {
            tag: r[0x24..0x28].try_into().unwrap(),
            target: (target != [0; 4]).then_some(target),
            position,
            yaw,
            scale,
            zone: i32::from_le_bytes(r[0x2c..0x30].try_into().unwrap()),
            flags: u32::from_le_bytes(r[0x30..0x34].try_into().unwrap()),
        });
    }
    Ok(out)
}

/// Every zone-line record of a zone file, in file order.
pub fn zone_lines(bytes: &[u8]) -> Result<Vec<ZoneLineRecord>, String> {
    let records = crate::rom::walk_chunks(bytes).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for chunk in records.iter().filter(|c| c.declared & 0x7f == 0x36) {
        let start = chunk.payload_at();
        let end = chunk.offset + chunk.region();
        let payload = bytes
            .get(start..end)
            .ok_or("region chunk outside its file")?;
        out.extend(parse_region(payload)?);
    }
    Ok(out)
}

/// A printable form of a four-byte tag.
pub fn tag_text(tag: &[u8; 4]) -> String {
    tag.iter()
        .map(|&b| if b.is_ascii_graphic() { b as char } else { '?' })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(
        tag: &[u8; 4],
        pos: [f32; 3],
        yaw: f32,
        scale: [f32; 3],
        target: &[u8; 4],
        flags: u32,
    ) -> Vec<u8> {
        let mut r = vec![0u8; RECORD];
        for (i, v) in pos.iter().chain(&[0., yaw, 0.]).chain(&scale).enumerate() {
            r[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
        }
        r[0x24..0x28].copy_from_slice(tag);
        r[0x28..0x2c].copy_from_slice(target);
        r[0x2c..0x30].copy_from_slice(&230i32.to_le_bytes());
        r[0x30..0x34].copy_from_slice(&flags.to_le_bytes());
        r
    }

    fn payload(records: &[Vec<u8>]) -> Vec<u8> {
        let mut p = vec![0u8; HEADER];
        p[..4].copy_from_slice(MAGIC);
        p[4] = 6;
        p[0x30..0x34].copy_from_slice(&(records.len() as u32).to_le_bytes());
        for r in records {
            p.extend(r);
        }
        p
    }

    #[test]
    fn triggers_name_their_marker_and_other_kinds_are_skipped() {
        let p = payload(&[
            record(
                b"z6e2",
                [-113., -4., -57.],
                0.785,
                [15., 10., 2.],
                b"z2s1",
                0,
            ),
            record(
                b"z6e3",
                [-110., -2., -54.],
                -0.785,
                [1., 4., 5.],
                &[0; 4],
                1,
            ),
            record(b"m6e4", [0.; 3], 0., [1.; 3], &[0; 4], 0),
            record(b"_6e1", [0.; 3], 0., [1.; 3], b" \0\0\0", 0),
        ]);
        let lines = parse_region(&p).unwrap();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].target, Some(*b"z2s1"));
        assert!(lines[0].is_trigger());
        assert_eq!(lines[1].target, None);
        assert_eq!(lines[1].flags, 1);
        assert_eq!(tag_text(&lines[0].tag), "z6e2");
    }

    #[test]
    fn the_segment_test_is_the_client_box_hit() {
        // A 10 x 4 x 2 box turned a quarter about the vertical axis: its
        // long side now runs along z and its thin side along x.
        let b = ZoneLineRecord {
            tag: *b"z000",
            target: Some(*b"z001"),
            position: [0., 0., 0.],
            yaw: std::f32::consts::FRAC_PI_2,
            scale: [10., 4., 2.],
            zone: 0,
            flags: 0,
        };
        assert!(b.contains([0.9, 0., 4.9]));
        assert!(!b.contains([1.1, 0., 0.]));
        // Crossing the thin box in one step is a hit although neither end is
        // inside it.
        assert!(b.segment_hits([-3., 0., 0.], [3., 0., 0.]));
        // Passing beside it is not.
        assert!(!b.segment_hits([-3., 0., 6.], [3., 0., 6.]));
        // Ending inside is a hit; a start inside is one too (fraction 0).
        assert!(b.segment_hits([-3., 0., 0.], [0., 0., 0.]));
        assert_eq!(
            segment_box_entry(b.local([0.; 3]), b.local([3., 0., 0.])),
            Some(0.)
        );
        // Above the box (client Y down: more negative is higher) misses.
        assert!(!b.segment_hits([-3., -3., 0.], [3., -3., 0.]));
        // Engine frame flips Y.
        assert!(b.contains_engine([0., 1.9, 0.]));
        assert!(!b.contains_engine([0., 2.1, 0.]));
    }

    #[test]
    fn a_marker_faces_along_its_local_x_axis() {
        let m = ZoneLineRecord {
            tag: *b"z6e3",
            target: None,
            position: [0.; 3],
            yaw: -std::f32::consts::FRAC_PI_4,
            scale: [1., 4., 5.],
            zone: 230,
            flags: 1,
        };
        let [x, z] = m.facing_xz();
        assert!((x - 0.70710677).abs() < 1e-6 && (z - 0.70710677).abs() < 1e-6);
    }

    #[test]
    fn damaged_region_chunks_are_refused() {
        let mut p = payload(&[record(b"z6e2", [0.; 3], 0., [1.; 3], b"z2s1", 0)]);
        assert!(parse_region(&p[..p.len() - 1]).is_err());
        p[0] = b'X';
        assert!(parse_region(&p).is_err());
        let p = payload(&[record(b"z6e2", [0.; 3], 0., [0., 1., 1.], b"z2s1", 0)]);
        assert!(parse_region(&p).is_err());
    }

    /// Owned data: every San d'Oria city trigger names a marker in an
    /// installed zone file, and every marker lies outside every trigger of
    /// its own zone.
    #[test]
    fn owned_sandoria_lines_pair_with_markers_outside_every_trigger() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        let read = |p: &str| zone_lines(&std::fs::read(root.join(p)).unwrap()).unwrap();
        // Southern San d'Oria, Northern San d'Oria, West Ronfaure, East
        // Ronfaure, Port San d'Oria.
        let files = [
            "ROM/1/31.DAT",
            "ROM/1/32.DAT",
            "ROM/0/120.DAT",
            "ROM/0/121.DAT",
            "ROM/0/113.DAT",
        ];
        let zones: Vec<_> = files.iter().map(|f| read(f)).collect();
        let marker = |tag: [u8; 4]| {
            zones
                .iter()
                .enumerate()
                .flat_map(|(i, z)| z.iter().map(move |r| (i, r)))
                .filter(|(_, r)| !r.is_trigger() && r.tag == tag)
                .collect::<Vec<_>>()
        };
        let south = &zones[0];
        let triggers: Vec<_> = south.iter().filter(|r| r.is_trigger()).collect();
        assert_eq!(triggers.len(), 4, "three gates and the residential line");
        for t in &triggers {
            let m = marker(t.target.unwrap());
            assert_eq!(m.len(), 1, "{} names one marker", tag_text(&t.tag));
        }
        // West gate -> West Ronfaure's z2s1, east gate -> East Ronfaure,
        // north gate -> Northern San d'Oria.
        let to = |tag: &[u8; 4]| {
            marker(
                south
                    .iter()
                    .find(|r| &r.tag == tag)
                    .unwrap()
                    .target
                    .unwrap(),
            )[0]
            .0
        };
        assert_eq!(to(b"z6e2"), 2);
        assert_eq!(to(b"z6e0"), 3);
        assert_eq!(to(b"z6e4"), 1);
        for zone in &zones {
            for m in zone.iter().filter(|r| !r.is_trigger()) {
                assert!(zone
                    .iter()
                    .filter(|r| r.is_trigger())
                    .all(|t| !t.contains(m.position)));
            }
        }
    }
}
