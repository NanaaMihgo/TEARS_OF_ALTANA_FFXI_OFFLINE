//! Zone doors for event door status (SPEC-event-door-status, private).
//!
//! A door is a zone object: the MZB placements whose name word (the first
//! word after the transform) carries the same `_`/`@` tag, at most four in
//! file order (its parts). The zone file's `door/<tag>/` folder holds two
//! type-7 schedulers, `open` and `clos`. Their commands 0x0D (rotate) and
//! 0x0C (translate) move one part, in the door's model space, from its
//! current value to the command's target over the command's duration,
//! linearly; the part's placement is applied after that offset.
//!
//! The bake keeps, per part, the placement and the world-space corner
//! positions of its triangles in the order the zone's visual mesh emits
//! them, so a host can find the door's own triangles in a baked visual
//! mesh by exact position. The actor that owns a door (an event actor id
//! -> tag) is engine-authored server data: the client takes the tag from
//! the server's spawn data, which owned client files do not carry.
//!
//! A scheduler's 0x0B starts a sound on the door (the scheduler target,
//! as 0x0B does in every scheduler): its first argument names a type-0x3D
//! SeSep chunk, looked up from the scheduler's own folder outward. The bake
//! resolves each name to its wave and keeps the zone's door waves as PCM.
use std::path::Path;
use std::sync::Arc;

const MAGIC: &[u8; 8] = b"FFXIDOOR";
const VERSION: u32 = 2;
const MAX_ZONES: usize = 300;
const MAX_ACTORS: usize = 256;
const MAX_DOORS: usize = 128;
/// The client groups at most four placements per tag.
pub const MAX_PARTS: usize = 4;
const MAX_CORNERS: usize = 3 * 65536;
const MAX_TRACKS: usize = 32;
const MAX_SOUNDS: usize = 8;
const MAX_WAVES: usize = 64;
const MAX_SAMPLES: usize = 8 * 1024 * 1024;

/// One part offset command (0x0D rotate, 0x0C translate).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TrackKind {
    Rotate,
    Translate,
}

/// One part motion of a door scheduler: from the part's current value at
/// `start` to `target` over `duration` ticks (immediately when 0).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Track {
    pub part: u8,
    pub kind: TrackKind,
    pub start: u16,
    pub duration: u16,
    pub target: [f32; 3],
}

/// One 0x0B sound start of a door scheduler, at scheduler tick `at`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DoorSound {
    pub at: u16,
    /// The type-0x3D chunk name (for example `9021`).
    pub name: [u8; 4],
    /// The SeSep wave the name resolves to from the scheduler's folder;
    /// `None` when no such chunk (or no wave) exists: the client plays nothing.
    pub wave: Option<u32>,
}

/// A door wave's converted PCM (one-shot, no loop).
#[derive(Debug, Clone, PartialEq)]
pub struct Wave {
    pub wave: u32,
    pub pcm: Arc<formats::bgw::Music>,
}

/// A door's `open` or `clos` scheduler.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Program {
    /// Scheduler length from its header (ticks).
    pub length: u16,
    pub tracks: Vec<Track>,
    /// Sound effects it starts (type 0x3D names in the door folder).
    pub sounds: Vec<DoorSound>,
}

/// One door part: its MZB placement and the world-space corners (engine
/// frame, three per triangle, the visual mesh's emission order).
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub translation: [f32; 3],
    pub rotation: [f32; 3],
    pub scale: [f32; 3],
    pub corners: Vec<[f32; 3]>,
}

impl Part {
    pub fn placement(&self) -> formats::mzb::MzbObject {
        formats::mzb::MzbObject {
            id: [0; 16],
            translation: self.translation,
            rotation: self.rotation,
            scale: self.scale,
            extra: [0.; 4],
            refs: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Door {
    pub tag: [u8; 4],
    pub parts: Vec<Part>,
    pub open: Program,
    pub close: Program,
}

impl Door {
    /// The scheduler a status starts: 8/0x2D `open`, 9/0x2E `clos`.
    pub fn program(&self, status: u8) -> Option<&Program> {
        match status {
            8 | 0x2D => Some(&self.open),
            9 | 0x2E => Some(&self.close),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ZoneDoors {
    pub zone: u16,
    /// SHA-256 of the owned zone file the doors were baked from.
    pub source: [u8; 32],
    /// Engine-authored event actor id -> door tag.
    pub actors: Vec<(u32, [u8; 4])>,
    pub doors: Vec<Door>,
    /// The PCM of every wave the doors' sounds resolve to (ascending).
    pub waves: Vec<Wave>,
}

impl ZoneDoors {
    pub fn pcm(&self, wave: u32) -> Option<&Arc<formats::bgw::Music>> {
        self.waves.iter().find(|w| w.wave == wave).map(|w| &w.pcm)
    }

    pub fn door_of(&self, actor: u32) -> Option<&Door> {
        let tag = self.actors.iter().find(|(a, _)| *a == actor)?.1;
        self.doors.iter().find(|d| d.tag == tag)
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct DoorCache {
    pub zones: Vec<ZoneDoors>,
}

impl DoorCache {
    pub fn zone(&self, zone: u16) -> Option<&ZoneDoors> {
        self.zones.iter().find(|z| z.zone == zone)
    }
}

/// The tag word of an MZB placement, when it names a door/zone object.
pub fn placement_tag(object: &formats::mzb::MzbObject) -> Option<[u8; 4]> {
    let tag = object.extra[0].to_bits().to_le_bytes();
    matches!(tag[0], b'_' | b'@').then_some(tag)
}

/// Decode a door scheduler's commands (its middle section): 0x0C/0x0D part
/// offsets, 0x0B sound starts, and the timing-only 0x00/0x01. Any other
/// command is refused so a door never plays half its program silently.
pub fn program(payload: &[u8]) -> Result<Program, String> {
    program_with(payload, false)
}

/// [`program`], or with `lenient` (the field-door bake, re735) the
/// scheduler's other commands (0x02/0x03 effect starts, 0x5F) are skipped:
/// the part tracks and sounds still decode, so the door moves and sounds
/// while those effects are not presented.
pub fn program_with(payload: &[u8], lenient: bool) -> Result<Program, String> {
    let parsed = formats::effect::parse_type7_program(payload).map_err(|e| e.to_string())?;
    // Header: three section offsets at +0x10, then the length word.
    let length = payload
        .get(0x1C..0x1E)
        .map(|b| u16::from_le_bytes([b[0], b[1]]))
        .ok_or("door scheduler header truncated")?;
    let mut out = Program {
        length,
        ..Default::default()
    };
    let mut at = 0u32;
    for command in &parsed.sections[1].commands {
        let data = command.data;
        if command.opcode() == 0 {
            break;
        }
        let timing = data.get(..4).ok_or("door command timing truncated")?;
        let delay = i16::from_le_bytes([timing[0], timing[1]]);
        let duration = i16::from_le_bytes([timing[2], timing[3]]);
        if delay < 0 || duration < 0 {
            return Err("negative door command timing".into());
        }
        let word = |i: usize| -> Result<u32, String> {
            data.get(4 + 4 * i..8 + 4 * i)
                .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
                .ok_or_else(|| "door command arguments truncated".to_string())
        };
        match command.opcode() {
            0x00 | 0x01 => {}
            0x0B => {
                if out.sounds.len() < MAX_SOUNDS {
                    out.sounds.push(DoorSound {
                        at: u16::try_from(at).map_err(|_| "door sound start overflow")?,
                        name: word(0)?.to_le_bytes(),
                        wave: None,
                    });
                }
            }
            op @ (0x0C | 0x0D) => {
                let target = [
                    f32::from_bits(word(0)?),
                    f32::from_bits(word(1)?),
                    f32::from_bits(word(2)?),
                ];
                let part = word(3)?;
                if part as usize >= MAX_PARTS || !target.iter().all(|v| v.is_finite()) {
                    return Err("door part command out of range".into());
                }
                if out.tracks.len() >= MAX_TRACKS {
                    return Err("door track limit exceeded".into());
                }
                out.tracks.push(Track {
                    part: part as u8,
                    kind: if op == 0x0D {
                        TrackKind::Rotate
                    } else {
                        TrackKind::Translate
                    },
                    start: u16::try_from(at).map_err(|_| "door track start overflow")?,
                    duration: duration as u16,
                    target,
                });
            }
            _ if lenient => {}
            op => return Err(format!("door scheduler command {op:#04x} not admitted")),
        }
        at += delay as u32;
    }
    Ok(out)
}

/// A zone file's placed models (plain or encoded MMB; `literal` and
/// `calibration` are the encoded models' tables).
pub(crate) fn zone_world(
    bytes: &[u8],
    records: &[formats::rom::ChunkHead],
    (literal, calibration): (&[u8], &[u8]),
) -> Result<formats::landscape::ZoneWorld, String> {
    use formats::{landscape, mmb};
    let models = if mmb::encoded_records(bytes, records)
        .map_err(|e| e.to_string())?
        .is_empty()
    {
        mmb::collect_from_container(bytes, records)
            .map_err(|e| e.to_string())?
            .into_iter()
            .map(|(_, _, m)| m)
            .collect::<Vec<_>>()
    } else {
        formats::mmb_encoded::Decoder::from_containers(literal, calibration)
            .map_err(|e| e.to_string())?
            .collect(bytes, records)
            .map_err(|e| e.to_string())?
            .into_iter()
            .map(|(_, _, m)| m)
            .collect::<Vec<_>>()
    };
    landscape::assemble_with_models(bytes, records, models).map_err(|e| e.to_string())
}

/// A placement's triangle corners in the order the zone's visual mesh emits
/// them, in the zone mesh's engine frame (`asset_cache::zone`: Y up).
pub(crate) fn placed_corners(
    world: &formats::landscape::ZoneWorld,
    placed: &formats::landscape::PlacedModel,
) -> Vec<[f32; 3]> {
    let mirrored = placed.object.scale.into_iter().product::<f32>() < 0.;
    let mut corners = Vec::new();
    for model in world.models[placed.model]
        .pieces
        .iter()
        .flat_map(|p| &p.models)
    {
        for mut tri in model.triangles() {
            if mirrored {
                tri.swap(1, 2);
            }
            for i in tri {
                let [x, y, z] = placed
                    .object
                    .transform_point(model.vertices[i as usize].position);
                corners.push([x, -y, z]);
            }
        }
    }
    corners
}

/// Bake one zone's doors from its owned file. `actors` is the authored
/// actor -> tag binding; every bound tag must name a door with an `open`
/// and a `clos` scheduler and at least one placed part.
pub fn bake_zone(
    zone: u16,
    bytes: &[u8],
    literal: &[u8],
    calibration: &[u8],
    actors: &[(u32, [u8; 4])],
    log: &mut Vec<String>,
) -> Result<ZoneDoors, String> {
    bake_zone_with(zone, bytes, (literal, calibration), actors, false, log)
}

/// [`bake_zone`]; `lenient` decodes the schedulers with [`program_with`].
pub fn bake_zone_with(
    zone: u16,
    bytes: &[u8],
    (literal, calibration): (&[u8], &[u8]),
    actors: &[(u32, [u8; 4])],
    lenient: bool,
    log: &mut Vec<String>,
) -> Result<ZoneDoors, String> {
    use formats::rom;
    let records = rom::walk_chunks(bytes).map_err(|e| e.to_string())?;
    let world = zone_world(bytes, &records, (literal, calibration))?;
    // door/<tag>/{open,clos}: a type-1 folder `door` holding type-1 folders.
    let mut programs =
        std::collections::BTreeMap::<[u8; 4], (Option<Program>, Option<Program>)>::new();
    let mut stack: Vec<[u8; 4]> = Vec::new();
    // Each record's enclosing folders (record indices), for the client's
    // scoped name lookup.
    let mut folders = Vec::with_capacity(records.len());
    let mut open_folders = Vec::new();
    for (i, r) in records.iter().enumerate() {
        folders.push(open_folders.clone());
        match r.declared & 0x7f {
            1 => open_folders.push(i),
            0 => {
                open_folders.pop();
            }
            _ => {}
        }
    }
    // The first 0x3D chunk `name` inside `scope` (sub-folders included),
    // else in each parent up to the file's root.
    let wave_of = |name: [u8; 4], scope: &[usize]| -> Result<Option<u32>, String> {
        let mut scope = scope.to_vec();
        loop {
            if let Some(j) = records.iter().enumerate().position(|(j, c)| {
                c.declared & 0x7f == 0x3d && c.tag == name && folders[j].starts_with(&scope)
            }) {
                let c = &records[j];
                let payload = bytes
                    .get(c.offset + rom::RECORD_HEADER_SIZE..c.offset + c.region())
                    .ok_or("door sound chunk outside the zone file")?;
                return formats::sewave::sesep_wave_id(payload).map_err(|e| e.to_string());
            }
            if scope.pop().is_none() {
                return Ok(None);
            }
        }
    };
    for (i, r) in records.iter().enumerate() {
        match r.declared & 0x7f {
            1 => stack.push(r.tag),
            0 => {
                stack.pop();
            }
            7 if stack.len() >= 2 && stack[stack.len() - 2] == *b"door" => {
                let tag = stack[stack.len() - 1];
                let start = r.offset + rom::RECORD_HEADER_SIZE;
                let payload = bytes
                    .get(start..r.offset + r.region())
                    .ok_or("door scheduler outside the zone file")?;
                let slot = programs.entry(tag).or_default();
                let decode = || -> Result<Program, String> {
                    let mut p = program_with(payload, lenient)?;
                    for s in &mut p.sounds {
                        s.wave = wave_of(s.name, &folders[i])?;
                    }
                    Ok(p)
                };
                match &r.tag {
                    b"open" if slot.0.is_none() => slot.0 = Some(decode()?),
                    b"clos" if slot.1.is_none() => slot.1 = Some(decode()?),
                    _ => {}
                }
            }
            _ => {}
        }
    }
    let mut doors = Vec::new();
    for (tag, (open, close)) in programs {
        let (Some(open), Some(close)) = (open, close) else {
            log.push(format!(
                "zone {zone} door {}: no open/clos pair, skipped",
                String::from_utf8_lossy(&tag)
            ));
            continue;
        };
        let mut parts = Vec::new();
        for placed in world
            .placements
            .iter()
            .filter(|p| placement_tag(&p.object) == Some(tag))
            .take(MAX_PARTS)
        {
            let corners = placed_corners(&world, placed);
            if corners.len() > MAX_CORNERS {
                return Err("door part corner limit exceeded".into());
            }
            parts.push(Part {
                translation: placed.object.translation,
                rotation: placed.object.rotation,
                scale: placed.object.scale,
                corners,
            });
        }
        if parts.is_empty() {
            log.push(format!(
                "zone {zone} door {}: no placed part, skipped",
                String::from_utf8_lossy(&tag)
            ));
            continue;
        }
        for (name, p) in [("open", &open), ("clos", &close)] {
            for s in p.sounds.iter().filter(|s| s.wave.is_none()) {
                log.push(format!(
                    "zone {zone} door {} {name}: sound {} has no SeSep wave (plays nothing)",
                    String::from_utf8_lossy(&tag),
                    String::from_utf8_lossy(&s.name)
                ));
            }
            for t in &p.tracks {
                if t.part as usize >= parts.len() {
                    return Err(format!(
                        "zone {zone} door {} {name}: track for absent part {}",
                        String::from_utf8_lossy(&tag),
                        t.part
                    ));
                }
                if t.kind == TrackKind::Rotate && (t.target[0] != 0. || t.target[2] != 0.) {
                    log.push(format!(
                        "zone {zone} door {} {name}: rotation off the vertical axis {:?}",
                        String::from_utf8_lossy(&tag),
                        t.target
                    ));
                }
            }
        }
        if doors.len() >= MAX_DOORS {
            return Err("door limit exceeded".into());
        }
        doors.push(Door {
            tag,
            parts,
            open,
            close,
        });
    }
    for (actor, tag) in actors {
        if !doors.iter().any(|d| d.tag == *tag) {
            return Err(format!(
                "zone {zone}: actor {actor:#010x} bound to {} which is no baked door",
                String::from_utf8_lossy(tag)
            ));
        }
    }
    if actors.len() > MAX_ACTORS {
        return Err("door actor limit exceeded".into());
    }
    Ok(ZoneDoors {
        zone,
        source: crate::external_decode::sha256(bytes),
        actors: actors.to_vec(),
        doors,
        waves: Vec::new(),
    })
}

/// Convert the PCM of every wave the sounds of `zone`'s bound doors resolve
/// to, from the owned install `root` (canonical). A wave that cannot be
/// converted is logged and left out; its sound is then reported as not
/// played.
pub fn bake_waves(zone: &mut ZoneDoors, root: &Path, log: &mut Vec<String>) {
    let waves: std::collections::BTreeSet<u32> = zone
        .doors
        .iter()
        .filter(|d| zone.actors.iter().any(|(_, t)| *t == d.tag))
        .flat_map(|d| d.open.sounds.iter().chain(&d.close.sounds))
        .filter_map(|s| s.wave)
        .collect();
    zone.waves.clear();
    for wave in waves.into_iter().take(MAX_WAVES) {
        match crate::action_effects::bake_sound(root, wave) {
            Ok(sound) if sound.pcm.samples.len() <= MAX_SAMPLES => zone.waves.push(Wave {
                wave,
                pcm: sound.pcm.shared().clone(),
            }),
            Ok(_) => log.push(format!(
                "zone {} wave {wave}: too long, left out",
                zone.zone
            )),
            Err(e) => log.push(format!("zone {} wave {wave}: {e}, left out", zone.zone)),
        }
    }
}

fn f3(out: &mut Vec<u8>, v: [f32; 3]) {
    for x in v {
        out.extend(x.to_le_bytes());
    }
}

fn write_program(out: &mut Vec<u8>, p: &Program) {
    out.extend(p.length.to_le_bytes());
    out.push(p.tracks.len() as u8);
    for t in &p.tracks {
        out.push(t.part);
        out.push(match t.kind {
            TrackKind::Rotate => 0,
            TrackKind::Translate => 1,
        });
        out.extend(t.start.to_le_bytes());
        out.extend(t.duration.to_le_bytes());
        f3(out, t.target);
    }
    out.push(p.sounds.len() as u8);
    for s in &p.sounds {
        out.extend(s.at.to_le_bytes());
        out.extend(s.name);
        out.extend(s.wave.unwrap_or(u32::MAX).to_le_bytes());
    }
}

impl DoorCache {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = MAGIC.to_vec();
        out.extend(VERSION.to_le_bytes());
        out.extend((self.zones.len() as u32).to_le_bytes());
        for z in &self.zones {
            out.extend(z.zone.to_le_bytes());
            out.extend(z.source);
            out.extend((z.actors.len() as u32).to_le_bytes());
            for (a, t) in &z.actors {
                out.extend(a.to_le_bytes());
                out.extend(t);
            }
            out.extend((z.doors.len() as u32).to_le_bytes());
            for d in &z.doors {
                out.extend(d.tag);
                out.push(d.parts.len() as u8);
                for p in &d.parts {
                    f3(&mut out, p.translation);
                    f3(&mut out, p.rotation);
                    f3(&mut out, p.scale);
                    out.extend((p.corners.len() as u32).to_le_bytes());
                    for c in &p.corners {
                        f3(&mut out, *c);
                    }
                }
                write_program(&mut out, &d.open);
                write_program(&mut out, &d.close);
            }
            out.extend((z.waves.len() as u32).to_le_bytes());
            for w in &z.waves {
                out.extend(w.wave.to_le_bytes());
                out.extend(w.pcm.rate.to_le_bytes());
                out.extend(w.pcm.channels.to_le_bytes());
                out.extend((w.pcm.samples.len() as u32).to_le_bytes());
                for x in &w.pcm.samples {
                    out.extend(x.to_le_bytes());
                }
            }
        }
        out
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut r = Reader { b: bytes, at: 0 };
        if r.take(8)? != MAGIC || r.u32()? != VERSION {
            return Err(format!(
                "not a version-{VERSION} door cache (rebake with bake_event_doors)"
            ));
        }
        let zones = r.count(MAX_ZONES)?;
        let mut cache = DoorCache::default();
        for _ in 0..zones {
            let zone = r.u16()?;
            let source = r.take(32)?.try_into().unwrap();
            let mut actors = Vec::new();
            for _ in 0..r.count(MAX_ACTORS)? {
                actors.push((r.u32()?, r.tag()?));
            }
            let mut doors = Vec::new();
            for _ in 0..r.count(MAX_DOORS)? {
                let tag = r.tag()?;
                let n = usize::from(r.u8()?);
                if n == 0 || n > MAX_PARTS {
                    return Err("door part count out of range".into());
                }
                let mut parts = Vec::new();
                for _ in 0..n {
                    let (translation, rotation, scale) = (r.f3()?, r.f3()?, r.f3()?);
                    let c = r.count(MAX_CORNERS)?;
                    if c % 3 != 0 {
                        return Err("door corners are not whole triangles".into());
                    }
                    let mut corners = Vec::with_capacity(c);
                    for _ in 0..c {
                        corners.push(r.f3()?);
                    }
                    parts.push(Part {
                        translation,
                        rotation,
                        scale,
                        corners,
                    });
                }
                let open = r.program(n)?;
                let close = r.program(n)?;
                doors.push(Door {
                    tag,
                    parts,
                    open,
                    close,
                });
            }
            let mut waves: Vec<Wave> = Vec::new();
            for _ in 0..r.count(MAX_WAVES)? {
                let wave = r.u32()?;
                let rate = r.u32()?;
                let channels = r.u16()?;
                let n = r.count(MAX_SAMPLES)?;
                let bytes = r.take(2 * n)?;
                let pcm = formats::bgw::Music {
                    rate,
                    channels,
                    loop_start: None,
                    samples: bytes
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .map(|b| i16::from_le_bytes(*b))
                        .collect(),
                };
                pcm.validate().map_err(|e| e.to_string())?;
                if waves.last().is_some_and(|w| w.wave >= wave) {
                    return Err("door waves are not ascending".into());
                }
                waves.push(Wave {
                    wave,
                    pcm: Arc::new(pcm),
                });
            }
            cache.zones.push(ZoneDoors {
                zone,
                source,
                actors,
                doors,
                waves,
            });
        }
        if r.at != bytes.len() {
            return Err("trailing door cache bytes".into());
        }
        Ok(cache)
    }

    pub fn read(path: &Path) -> Result<Self, String> {
        let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
        if meta.len() > 256 * 1024 * 1024 {
            return Err("door cache exceeds its bound".into());
        }
        Self::decode(&std::fs::read(path).map_err(|e| e.to_string())?)
    }
}

struct Reader<'a> {
    b: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self.at.checked_add(n).ok_or("door cache overflow")?;
        let s = self.b.get(self.at..end).ok_or("door cache truncated")?;
        self.at = end;
        Ok(s)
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
    fn count(&mut self, limit: usize) -> Result<usize, String> {
        let n = self.u32()? as usize;
        if n > limit {
            return Err("door cache count exceeds its bound".into());
        }
        Ok(n)
    }
    fn tag(&mut self) -> Result<[u8; 4], String> {
        Ok(self.take(4)?.try_into().unwrap())
    }
    fn f3(&mut self) -> Result<[f32; 3], String> {
        let v = [
            f32::from_bits(self.u32()?),
            f32::from_bits(self.u32()?),
            f32::from_bits(self.u32()?),
        ];
        if !v.iter().all(|x| x.is_finite()) {
            return Err("nonfinite door cache value".into());
        }
        Ok(v)
    }
    fn program(&mut self, parts: usize) -> Result<Program, String> {
        let length = self.u16()?;
        let n = usize::from(self.u8()?);
        if n > MAX_TRACKS {
            return Err("door track count exceeds its bound".into());
        }
        let mut tracks = Vec::new();
        for _ in 0..n {
            let part = self.u8()?;
            let kind = match self.u8()? {
                0 => TrackKind::Rotate,
                1 => TrackKind::Translate,
                _ => return Err("unknown door track kind".into()),
            };
            let (start, duration) = (self.u16()?, self.u16()?);
            let target = self.f3()?;
            if usize::from(part) >= parts {
                return Err("door track names an absent part".into());
            }
            tracks.push(Track {
                part,
                kind,
                start,
                duration,
                target,
            });
        }
        let n = usize::from(self.u8()?);
        if n > MAX_SOUNDS {
            return Err("door sound count exceeds its bound".into());
        }
        let mut sounds = Vec::new();
        for _ in 0..n {
            let at = self.u16()?;
            let name = self.tag()?;
            let wave = Some(self.u32()?).filter(|w| *w != u32::MAX);
            sounds.push(DoorSound { at, name, wave });
        }
        Ok(Program {
            length,
            tracks,
            sounds,
        })
    }
}

/// A door's live pose on the event clock: each part's model-space rotation
/// and translation, moved by the `open`/`clos` tracks the door's status
/// transitions start. A transition to the status it already has starts
/// nothing (the client only acts on a change).
#[derive(Debug, Clone, PartialEq)]
pub struct DoorPose {
    pub status: u8,
    pub rotation: Vec<[f32; 3]>,
    pub translation: Vec<[f32; 3]>,
    /// (track, program start tick, value at the track's start once begun).
    running: Vec<(Track, f32, Option<[f32; 3]>)>,
}

impl DoorPose {
    /// A door at rest, closed (status 0, every offset zero).
    pub fn new(parts: usize) -> Self {
        Self {
            status: 0,
            rotation: vec![[0.; 3]; parts],
            translation: vec![[0.; 3]; parts],
            running: Vec::new(),
        }
    }

    /// Apply a status write at event tick `tick`. 8/0x2D start `open`,
    /// 9/0x2E start `clos`; returns whether a program started.
    pub fn set_status(&mut self, door: &Door, status: u8, tick: f32) -> bool {
        if status == self.status {
            return false;
        }
        self.status = status;
        let Some(program) = door.program(status) else {
            return false;
        };
        // A new program's track on a part replaces the one moving it.
        for t in &program.tracks {
            self.running
                .retain(|(r, _, _)| !(r.part == t.part && r.kind == t.kind));
            self.running.push((*t, tick, None));
        }
        true
    }

    /// Advance to event tick `tick`. Returns whether any offset changed.
    pub fn advance(&mut self, tick: f32) -> bool {
        let mut changed = false;
        let mut keep = Vec::with_capacity(self.running.len());
        for (t, base, from) in std::mem::take(&mut self.running) {
            let begin = base + f32::from(t.start);
            if tick < begin {
                keep.push((t, base, from));
                continue;
            }
            let slot = match t.kind {
                TrackKind::Rotate => &mut self.rotation[usize::from(t.part)],
                TrackKind::Translate => &mut self.translation[usize::from(t.part)],
            };
            let from = from.unwrap_or(*slot);
            let f = if t.duration == 0 {
                1.
            } else {
                ((tick - begin) / f32::from(t.duration)).clamp(0., 1.)
            };
            let value = [0, 1, 2].map(|i| from[i] + (t.target[i] - from[i]) * f);
            if value != *slot {
                *slot = value;
                changed = true;
            }
            if f < 1. {
                keep.push((t, base, Some(from)));
            }
        }
        self.running = keep;
        changed
    }

    pub fn moving(&self) -> bool {
        !self.running.is_empty()
    }

    /// World-space position of a closed-pose world corner of `part` under
    /// the part's current offset: undo the placement, apply the offset in
    /// model space, place again (engine frame in and out).
    pub fn place(&self, part: &Part, index: usize) -> glam::Mat4 {
        let flip = glam::Mat4::from_scale(glam::Vec3::new(1., -1., 1.));
        let base = placement_matrix(part.translation, part.rotation, part.scale);
        let offset = placement_matrix(self.translation[index], self.rotation[index], [1.; 3]);
        flip * base * offset * base.inverse() * flip
    }
}

/// The MZB placement convention (`MzbObject::transform_point`) as a matrix:
/// scale, then the x→y→z rotation (Rz·Ry·Rx), then translation.
pub fn placement_matrix(translation: [f32; 3], rotation: [f32; 3], scale: [f32; 3]) -> glam::Mat4 {
    glam::Mat4::from_translation(translation.into())
        * glam::Mat4::from_rotation_z(rotation[2])
        * glam::Mat4::from_rotation_y(rotation[1])
        * glam::Mat4::from_rotation_x(rotation[0])
        * glam::Mat4::from_scale(scale.into())
}

#[cfg(test)]
mod tests;
