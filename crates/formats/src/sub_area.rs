//! A zone's sub-area lookup boxes (private SPEC-event-host-state §6.3).
//!
//! A zone file carries one or more region chunks (chunk type 0x36, payload
//! magic `RID\0`). Each holds 64-byte records after a 64-byte header whose
//! word at +0x30 is the record count. A record is an oriented box:
//! translation (+0x00), three angles (+0x0C; only the second, +0x10, a turn
//! about the vertical axis, is used), scale (+0x18, absolute values), a
//! four-byte tag (+0x24) whose first letter names the record's kind, and
//! words at +0x28 and +0x2C. Tags starting `M` or `m` are sub-area boxes
//! and their +0x2C word is the sub-area id; `z` boxes are zone lines and
//! `_` boxes doors (not used here).
//!
//! The client builds each record's world-to-box matrix: translate by minus
//! the translation, turn by minus the angle, divide by the scale. A point
//! is inside when every box coordinate lies in [-0.5, 0.5]. A sub-area
//! record whose first angle (+0x0C) is non-zero is not built. The per-frame
//! lookup tests the player's position against the built boxes in file
//! order (chunks in load order, records in chunk order) and the first
//! containing box names the sub-area; none means "no request".
//!
//! Coordinates here are the client's (Y down); `contains_engine` takes the
//! engine frame (Y up, the zone mesh's `(x, -y, z)`).

/// One built sub-area box.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SubAreaBox {
    /// The record's four-byte tag (first byte `M` or `m`).
    pub tag: [u8; 4],
    /// The sub-area id (+0x2C); 0 asks the slot to be emptied.
    pub area: u16,
    /// Client-frame translation.
    pub position: [f32; 3],
    /// The turn about the vertical axis (radians, +0x10).
    pub yaw: f32,
    /// Absolute scale (box extents).
    pub scale: [f32; 3],
}

const MAGIC: &[u8; 4] = b"RID\0";
const HEADER: usize = 0x40;
const RECORD: usize = 0x40;
/// More records than any owned zone holds (the census peak is 74).
pub const MAX_RECORDS: usize = 4096;

fn f32_at(b: &[u8], at: usize) -> f32 {
    f32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}

impl SubAreaBox {
    /// Whether the client-frame point `p` lies inside the box.
    pub fn contains(&self, p: [f32; 3]) -> bool {
        let d = [
            p[0] - self.position[0],
            p[1] - self.position[1],
            p[2] - self.position[2],
        ];
        // Turn by minus the angle about the vertical axis (row vectors:
        // x' = dx cos - dz sin, z' = dx sin + dz cos).
        let (s, c) = self.yaw.sin_cos();
        let local = [
            (d[0] * c - d[2] * s) / self.scale[0],
            d[1] / self.scale[1],
            (d[0] * s + d[2] * c) / self.scale[2],
        ];
        local.iter().all(|v| (-0.5..=0.5).contains(v))
    }

    /// Whether the engine-frame point `p` (Y up) lies inside the box.
    pub fn contains_engine(&self, p: [f32; 3]) -> bool {
        self.contains([p[0], -p[1], p[2]])
    }
}

/// The built sub-area boxes of one region chunk payload (the bytes after
/// the 16-byte chunk header).
pub fn parse_region(payload: &[u8]) -> Result<Vec<SubAreaBox>, String> {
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
        if !matches!(r[0x24], b'M' | b'm') {
            continue;
        }
        // The client skips a sub-area record whose first angle is set.
        if f32_at(r, 0x0c) != 0. {
            continue;
        }
        let position = [f32_at(r, 0), f32_at(r, 4), f32_at(r, 8)];
        let yaw = f32_at(r, 0x10);
        let scale = [f32_at(r, 0x18), f32_at(r, 0x1c), f32_at(r, 0x20)].map(f32::abs);
        let area = i32::from_le_bytes(r[0x2c..0x30].try_into().unwrap());
        if position.iter().chain(&scale).any(|v| !v.is_finite())
            || !yaw.is_finite()
            || scale.contains(&0.)
        {
            return Err(format!("region record {i} is not a finite box"));
        }
        let area =
            u16::try_from(area).map_err(|_| format!("region record {i} names area {area}"))?;
        out.push(SubAreaBox {
            tag: r[0x24..0x28].try_into().unwrap(),
            area,
            position,
            yaw,
            scale,
        });
    }
    Ok(out)
}

/// Every built sub-area box of a zone file, in the client's lookup order.
pub fn zone_boxes(bytes: &[u8]) -> Result<Vec<SubAreaBox>, String> {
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

/// One door collision box (a region record whose tag starts `_`; private
/// SPEC-field-doors §3). The client builds, for each such record, a solid
/// box from the record's own transform (translation, the turn about the
/// vertical axis, absolute scale) and enters it in the zone's collision
/// grid. The box is solid from zone load; the door actor carrying the same
/// tag turns it off when it opens and back on when it closes. Records of
/// any other kind (`@` objects included) build no collision.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DoorBox {
    /// The record's tag: a door's (`_6e0`) or, from [`parse_tagged_boxes`],
    /// another lead's (`@6l0`).
    pub tag: [u8; 4],
    /// Client-frame translation.
    pub position: [f32; 3],
    /// The turn about the vertical axis (radians, +0x10).
    pub yaw: f32,
    /// Absolute scale (box extents).
    pub scale: [f32; 3],
}

impl DoorBox {
    /// The box as a sub-area-style box (same containment rule).
    fn as_box(&self) -> SubAreaBox {
        SubAreaBox {
            tag: self.tag,
            area: 0,
            position: self.position,
            yaw: self.yaw,
            scale: self.scale,
        }
    }

    /// Whether the engine-frame point `p` (Y up) lies inside the box.
    pub fn contains_engine(&self, p: [f32; 3]) -> bool {
        self.as_box().contains_engine(p)
    }

    /// Engine-frame centre (Y up).
    pub fn centre_engine(&self) -> [f32; 3] {
        [self.position[0], -self.position[1], self.position[2]]
    }

    /// The box's eight engine-frame corners (Y up): the unit cube
    /// `[-0.5, 0.5]^3` scaled, turned by the record's angle, translated.
    pub fn corners_engine(&self) -> [[f32; 3]; 8] {
        let (s, c) = self.yaw.sin_cos();
        let mut out = [[0.; 3]; 8];
        for (i, o) in out.iter_mut().enumerate() {
            let l = [
                if i & 1 == 0 { -0.5 } else { 0.5 },
                if i & 2 == 0 { -0.5 } else { 0.5 },
                if i & 4 == 0 { -0.5 } else { 0.5 },
            ];
            let v = [
                l[0] * self.scale[0],
                l[1] * self.scale[1],
                l[2] * self.scale[2],
            ];
            // The inverse of `contains`' turn: x = x' cos + z' sin,
            // z = -x' sin + z' cos.
            let w = [v[0] * c + v[2] * s, v[1], -v[0] * s + v[2] * c];
            *o = [
                self.position[0] + w[0],
                -(self.position[1] + w[1]),
                self.position[2] + w[2],
            ];
        }
        out
    }
}

/// The door boxes of one region chunk payload, in record order.
pub fn parse_door_boxes(payload: &[u8]) -> Result<Vec<DoorBox>, String> {
    parse_tagged_boxes(payload, b'_')
}

/// The boxes of one region chunk payload whose tag starts with `lead`
/// (`_` door boxes, `@` zone-object boxes such as a lift's shaft), in
/// record order.
pub fn parse_tagged_boxes(payload: &[u8], lead: u8) -> Result<Vec<DoorBox>, String> {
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
        if r[0x24] != lead {
            continue;
        }
        let position = [f32_at(r, 0), f32_at(r, 4), f32_at(r, 8)];
        let yaw = f32_at(r, 0x10);
        let scale = [f32_at(r, 0x18), f32_at(r, 0x1c), f32_at(r, 0x20)].map(f32::abs);
        if position.iter().chain(&scale).any(|v| !v.is_finite()) || !yaw.is_finite() {
            return Err(format!("region record {i} is not a finite box"));
        }
        out.push(DoorBox {
            tag: r[0x24..0x28].try_into().unwrap(),
            position,
            yaw,
            scale,
        });
    }
    Ok(out)
}

/// Every door box of a zone file (chunks in load order).
pub fn zone_door_boxes(bytes: &[u8]) -> Result<Vec<DoorBox>, String> {
    zone_tagged_boxes(bytes, b'_')
}

/// Every box of a zone file whose tag starts with `lead` (chunks in load
/// order).
pub fn zone_tagged_boxes(bytes: &[u8], lead: u8) -> Result<Vec<DoorBox>, String> {
    let records = crate::rom::walk_chunks(bytes).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for chunk in records.iter().filter(|c| c.declared & 0x7f == 0x36) {
        let start = chunk.payload_at();
        let end = chunk.offset + chunk.region();
        let payload = bytes
            .get(start..end)
            .ok_or("region chunk outside its file")?;
        out.extend(parse_tagged_boxes(payload, lead)?);
    }
    Ok(out)
}

/// The sub-area the first box containing engine-frame `p` names.
pub fn lookup(boxes: &[SubAreaBox], p: [f32; 3]) -> Option<u16> {
    boxes.iter().find(|b| b.contains_engine(p)).map(|b| b.area)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(
        tag: &[u8; 4],
        pos: [f32; 3],
        angles: [f32; 3],
        scale: [f32; 3],
        area: i32,
    ) -> Vec<u8> {
        let mut r = vec![0u8; RECORD];
        for (i, v) in pos.iter().chain(&angles).chain(&scale).enumerate() {
            r[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
        }
        r[0x24..0x28].copy_from_slice(tag);
        r[0x28..0x2c].copy_from_slice(&32u32.to_le_bytes());
        r[0x2c..0x30].copy_from_slice(&area.to_le_bytes());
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
    fn sub_area_boxes_are_built_from_m_records_only() {
        let p = payload(&[
            record(b"z6e0", [0.; 3], [0.; 3], [1.; 3], 230),
            record(b"m6e4", [10., -2., 5.], [0., 0., 0.], [-4., 2., 6.], 328),
            record(b"M6e5", [0.; 3], [0.5, 0., 0.], [1.; 3], 329),
            record(b"_6e1", [0.; 3], [0.; 3], [1.; 3], 230),
        ]);
        let boxes = parse_region(&p).unwrap();
        assert_eq!(boxes.len(), 1);
        assert_eq!(boxes[0].area, 328);
        assert_eq!(boxes[0].scale, [4., 2., 6.]);
        // Engine (10, 2, 5) is client (10, -2, 5), the box centre.
        assert_eq!(lookup(&boxes, [10., 2., 5.]), Some(328));
        // Half extents are inclusive: x within ±2, y ±1, z ±3.
        assert_eq!(lookup(&boxes, [12., 2., 8.]), Some(328));
        assert_eq!(lookup(&boxes, [12.01, 2., 5.]), None);
        assert_eq!(lookup(&boxes, [10., 3.01, 5.]), None);
    }

    #[test]
    fn the_box_turns_about_the_vertical_axis() {
        // A long thin box (x 10, z 2) turned a quarter: it now runs along z.
        let b = SubAreaBox {
            tag: *b"m000",
            area: 1,
            position: [0.; 3],
            yaw: std::f32::consts::FRAC_PI_2,
            scale: [10., 2., 2.],
        };
        assert!(b.contains([0., 0., 4.5]));
        assert!(!b.contains([4.5, 0., 0.]));
    }

    #[test]
    fn door_boxes_are_built_from_underscore_records_only() {
        let p = payload(&[
            record(b"z6e0", [0.; 3], [0.; 3], [1.; 3], 230),
            record(b"_6e1", [10., -2., 5.], [0., 0., 0.], [-2., 3., 0.4], 0),
            record(b"@6e2", [0.; 3], [0.; 3], [1.; 3], 0),
            record(b"m6e4", [0.; 3], [0., 0., 0.], [1.; 3], 328),
        ]);
        let doors = parse_door_boxes(&p).unwrap();
        assert_eq!(doors.len(), 1);
        assert_eq!(&doors[0].tag, b"_6e1");
        assert_eq!(doors[0].scale, [2., 3., 0.4]);
        assert!(doors[0].contains_engine([10., 2., 5.]));
        assert!(doors[0].contains_engine([11., 3.4, 5.2]));
        assert!(!doors[0].contains_engine([10., 2., 5.3]));
        assert_eq!(doors[0].centre_engine(), [10., 2., 5.]);
        // Every corner lies on the box.
        for c in doors[0].corners_engine() {
            let inset = [
                10. + (c[0] - 10.) * 0.99,
                2. + (c[1] - 2.) * 0.99,
                5. + (c[2] - 5.) * 0.99,
            ];
            assert!(doors[0].contains_engine(inset), "{c:?}");
        }
        // Sub-area lookup is unchanged by door records.
        assert_eq!(parse_region(&p).unwrap().len(), 1);
    }

    #[test]
    fn a_turned_door_box_has_turned_corners() {
        let d = DoorBox {
            tag: *b"_000",
            position: [0.; 3],
            yaw: std::f32::consts::FRAC_PI_2,
            scale: [4., 2., 0.5],
        };
        for c in d.corners_engine() {
            let inset = c.map(|v| v * 0.99);
            assert!(d.contains_engine(inset), "{c:?}");
            // Turned a quarter, the 4 m width runs along z.
            assert!(c[2].abs() > 1.9 && c[0].abs() < 0.3, "{c:?}");
        }
    }

    #[test]
    fn damaged_region_chunks_are_refused() {
        let mut p = payload(&[record(b"m6e4", [0.; 3], [0.; 3], [1.; 3], 328)]);
        assert!(parse_region(&p[..p.len() - 1]).is_err());
        p[0] = b'X';
        assert!(parse_region(&p).is_err());
        let p = payload(&[record(b"m6e4", [0.; 3], [0.; 3], [0., 1., 1.], 328)]);
        assert!(parse_region(&p).is_err());
        let p = payload(&[record(b"m6e4", [0.; 3], [0.; 3], [1.; 3], -2)]);
        assert!(parse_region(&p).is_err());
    }
}
