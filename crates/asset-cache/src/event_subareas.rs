//! Sub-area models that a zone's sub-area slot shows (private
//! SPEC-event-host-state §6). A zone has a main model slot and a sub-area
//! slot. The client draws both slots each frame, each with the placements
//! the area file's own MZB gives it, in world coordinates, so a sub-area
//! model needs no placement of its own. Event op 0x75 sub 0 loads area W's
//! file (W + 100, `formats::event::sub_area_file`) into the slot, and in
//! ordinary play the slot follows the player: each frame the zone's
//! sub-area boxes (`formats::sub_area`) are tested at the player's
//! position and a box naming another area loads that area (§6.3). When an
//! area is loaded, the main model's placements tagged with it (the MZB
//! record's word at +0x50) stop being drawn: they are the zone's stand-ins
//! for that sub-area. The area file's `ev10` environment becomes current
//! while it is loaded (§6.4).
//!
//! The cache holds, per baked area, the textured visual model of its file
//! (converted exactly as the catalog bakes a zone's visual mesh) and its
//! `ev10` weather records, if any; per (zone, area), the world-space
//! corners of that zone's stand-in placements, which the viewer finds in
//! the drawn zone mesh by position (as the door cache does); and (version
//! 2) per baked zone, its sub-area boxes. Models are stored as separate
//! blobs behind an index, so a viewer reads only the model it loads.
use engine::{mesh::MeshData, surface::MeshSurface};
use formats::sub_area::SubAreaBox;
use formats::weather::{Area as Environment, Record, RECORD_BYTES};
use std::{
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::Arc,
};

const MAGIC: &[u8; 8] = b"FFXISUBA";
/// Version 1 (re680): models and stand-ins. Version 2 (re682): adds each
/// model's `ev10` environment and each zone's sub-area boxes.
const VERSION: u32 = 2;
const MAX_MODELS: usize = 512;
const MAX_STAND_INS: usize = 1024;
const MAX_LOOKUPS: usize = 1024;
const MAX_FOLDERS: usize = 40;
const MAX_RECORDS: usize = 256;
const MAX_CORNERS: usize = 3 * 1024 * 1024;
const MAX_MODEL_BYTES: u64 = 256 * 1024 * 1024;
const MAX_INDEX_BYTES: u64 = 64 * 1024 * 1024;
/// The environment folder an area file's sub-area load makes current.
pub const ENVIRONMENT_TAG: &[u8; 4] = b"ev10";

/// The MZB placement word at record +0x50: the sub-area the placement
/// stands in for (0: none). It is the fourth trailing word of a 100-byte
/// record (`MzbObject::refs[3]`).
pub fn stand_in_area(object: &formats::mzb::MzbObject) -> Option<u16> {
    object
        .refs
        .get(3)
        .copied()
        .filter(|a| *a != 0)
        .and_then(|a| u16::try_from(a).ok())
}

/// One baked sub-area model.
#[derive(Debug, Clone, PartialEq)]
pub struct SubAreaModel {
    pub area: u16,
    /// Its FTABLE slot (area + 100 below 600).
    pub file: u32,
    /// SHA-256 of the owned area file it was converted from.
    pub source: [u8; 32],
    pub mesh: MeshData,
    pub surface: MeshSurface,
    /// The area file's `ev10` environment, when it has one.
    pub environment: Option<Environment>,
}

/// A zone's stand-in placements for one sub-area.
#[derive(Debug, Clone, PartialEq)]
pub struct StandIns {
    pub zone: u16,
    pub area: u16,
    /// SHA-256 of the owned zone file.
    pub source: [u8; 32],
    /// Their placement ids (the MZB record's 16-byte label).
    pub objects: Vec<String>,
    /// World-space corners (engine frame), three per triangle, in the
    /// zone visual mesh's emission order.
    pub corners: Vec<[f32; 3]>,
}

/// A zone's sub-area boxes, in the client's lookup order.
#[derive(Debug, Clone, PartialEq)]
pub struct ZoneLookup {
    pub zone: u16,
    /// SHA-256 of the owned zone file.
    pub source: [u8; 32],
    pub boxes: Vec<SubAreaBox>,
}

impl ZoneLookup {
    /// The sub-area the first box containing engine-frame `p` names.
    pub fn at(&self, p: [f32; 3]) -> Option<u16> {
        formats::sub_area::lookup(&self.boxes, p)
    }
}

/// An index entry: where a model's blob is.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelEntry {
    pub area: u16,
    pub file: u32,
    pub source: [u8; 32],
    pub triangles: u32,
    pub images: u32,
    pub environment: Option<Environment>,
    offset: u64,
    len: u64,
    checksum: u64,
}

#[derive(Debug, Clone)]
enum Blobs {
    File(PathBuf),
    Memory(Arc<Vec<u8>>),
}

/// An opened cache: its index, stand-ins and lookups, and where to read
/// models.
#[derive(Debug, Clone)]
pub struct SubAreaCache {
    /// The cache's format version (1 has no environments or lookups).
    pub version: u32,
    pub models: Vec<ModelEntry>,
    pub stand_ins: Vec<StandIns>,
    pub lookups: Vec<ZoneLookup>,
    blobs: Blobs,
}

fn checksum(bytes: &[u8]) -> u64 {
    world_core::area::fingerprint(bytes)
}

fn f3(out: &mut Vec<u8>, v: [f32; 3]) {
    for x in v {
        out.extend(x.to_le_bytes());
    }
}

fn encode_environment(out: &mut Vec<u8>, env: Option<&Environment>) -> Result<(), String> {
    let Some(env) = env else {
        out.extend(0u16.to_le_bytes());
        return Ok(());
    };
    if env.folders.is_empty() || env.folders.len() > MAX_FOLDERS {
        return Err("sub-area environment folder count out of range".into());
    }
    out.extend((env.folders.len() as u16).to_le_bytes());
    for (tag, records) in &env.folders {
        if records.is_empty() || records.len() > MAX_RECORDS {
            return Err("sub-area environment record count out of range".into());
        }
        out.extend(tag);
        out.extend((records.len() as u16).to_le_bytes());
        for r in records {
            r.sample()?;
            out.extend(r.minute.to_le_bytes());
            out.extend(r.raw);
        }
    }
    Ok(())
}

/// Encode a version-1-shaped cache with no lookups (see [`encode_with`]).
pub fn encode(models: &[SubAreaModel], stand_ins: &[StandIns]) -> Result<Vec<u8>, String> {
    encode_with(models, stand_ins, &[])
}

/// Encode a cache from baked models, stand-ins and zone lookups (ascending
/// area order is enforced; stand-ins ascend by (zone, area), lookups by
/// zone).
pub fn encode_with(
    models: &[SubAreaModel],
    stand_ins: &[StandIns],
    lookups: &[ZoneLookup],
) -> Result<Vec<u8>, String> {
    if models.len() > MAX_MODELS || stand_ins.len() > MAX_STAND_INS || lookups.len() > MAX_LOOKUPS {
        return Err("sub-area cache count exceeds its bound".into());
    }
    if models.windows(2).any(|w| w[0].area >= w[1].area) {
        return Err("sub-area models are not ascending by area".into());
    }
    if stand_ins
        .windows(2)
        .any(|w| (w[0].zone, w[0].area) >= (w[1].zone, w[1].area))
    {
        return Err("stand-ins are not ascending by (zone, area)".into());
    }
    if lookups.windows(2).any(|w| w[0].zone >= w[1].zone) {
        return Err("sub-area lookups are not ascending by zone".into());
    }
    let blobs = models
        .iter()
        .map(|m| crate::bundle::encode_visual(&m.mesh, &m.surface))
        .collect::<Result<Vec<_>, _>>()?;
    let mut index = MAGIC.to_vec();
    index.extend(VERSION.to_le_bytes());
    index.extend((models.len() as u32).to_le_bytes());
    // Offsets are filled once the index length is known.
    let mut offset_at = Vec::new();
    for (m, blob) in models.iter().zip(&blobs) {
        index.extend(m.area.to_le_bytes());
        index.extend(m.file.to_le_bytes());
        index.extend(m.source);
        index.extend(((m.mesh.indices.len() / 3) as u32).to_le_bytes());
        index.extend((m.surface.images.len() as u32).to_le_bytes());
        offset_at.push(index.len());
        index.extend(0u64.to_le_bytes());
        index.extend((blob.len() as u64).to_le_bytes());
        index.extend(checksum(blob).to_le_bytes());
        encode_environment(&mut index, m.environment.as_ref())?;
    }
    index.extend((stand_ins.len() as u32).to_le_bytes());
    for s in stand_ins {
        if s.corners.len() > MAX_CORNERS || !s.corners.len().is_multiple_of(3) {
            return Err("stand-in corners are not whole triangles within the bound".into());
        }
        if s.objects.len() > 255 || s.objects.iter().any(|o| o.len() > 16) {
            return Err("stand-in object list exceeds its bound".into());
        }
        index.extend(s.zone.to_le_bytes());
        index.extend(s.area.to_le_bytes());
        index.extend(s.source);
        index.push(s.objects.len() as u8);
        for o in &s.objects {
            index.push(o.len() as u8);
            index.extend(o.as_bytes());
        }
        index.extend((s.corners.len() as u32).to_le_bytes());
        for c in &s.corners {
            f3(&mut index, *c);
        }
    }
    index.extend((lookups.len() as u32).to_le_bytes());
    for l in lookups {
        if l.boxes.len() > formats::sub_area::MAX_RECORDS {
            return Err("sub-area lookup exceeds its bound".into());
        }
        index.extend(l.zone.to_le_bytes());
        index.extend(l.source);
        index.extend((l.boxes.len() as u32).to_le_bytes());
        for b in &l.boxes {
            index.extend(b.tag);
            index.extend(b.area.to_le_bytes());
            f3(&mut index, b.position);
            index.extend(b.yaw.to_le_bytes());
            f3(&mut index, b.scale);
        }
    }
    let mut at = index.len() as u64;
    for (slot, blob) in offset_at.iter().zip(&blobs) {
        index[*slot..*slot + 8].copy_from_slice(&at.to_le_bytes());
        at += blob.len() as u64;
    }
    for blob in blobs {
        index.extend(blob);
    }
    Ok(index)
}

struct Reader<'a> {
    b: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self
            .at
            .checked_add(n)
            .ok_or("sub-area cache offset overflow")?;
        let v = self.b.get(self.at..end).ok_or("truncated sub-area cache")?;
        self.at = end;
        Ok(v)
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
    fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn count(&mut self, max: usize) -> Result<usize, String> {
        let n = self.u32()? as usize;
        if n > max {
            return Err("sub-area cache count out of range".into());
        }
        Ok(n)
    }
    fn f32(&mut self) -> Result<f32, String> {
        let x = f32::from_le_bytes(self.take(4)?.try_into().unwrap());
        if !x.is_finite() {
            return Err("nonfinite sub-area value".into());
        }
        Ok(x)
    }
    fn f3(&mut self) -> Result<[f32; 3], String> {
        Ok([self.f32()?, self.f32()?, self.f32()?])
    }
    fn environment(&mut self) -> Result<Option<Environment>, String> {
        let folders = usize::from(self.u16()?);
        if folders == 0 {
            return Ok(None);
        }
        if folders > MAX_FOLDERS {
            return Err("sub-area environment folder count out of range".into());
        }
        let mut env = Environment::default();
        for _ in 0..folders {
            let tag: [u8; 4] = self.take(4)?.try_into().unwrap();
            let n = usize::from(self.u16()?);
            if n == 0 || n > MAX_RECORDS {
                return Err("sub-area environment record count out of range".into());
            }
            let mut records = Vec::with_capacity(n);
            for _ in 0..n {
                let minute = self.u16()?;
                let record = Record {
                    minute,
                    raw: self.take(RECORD_BYTES)?.try_into().unwrap(),
                };
                record.sample()?;
                records.push(record);
            }
            if records.windows(2).any(|w| w[0].minute > w[1].minute) {
                return Err("sub-area environment records are not in time order".into());
            }
            if env.folders.insert(tag, records).is_some() {
                return Err("sub-area environment repeats a folder".into());
            }
        }
        Ok(Some(env))
    }
}

struct Index {
    version: u32,
    models: Vec<ModelEntry>,
    stand_ins: Vec<StandIns>,
    lookups: Vec<ZoneLookup>,
    end: usize,
}

/// Decode the index part (version 1 or 2).
fn decode_index(bytes: &[u8]) -> Result<Index, String> {
    let mut r = Reader { b: bytes, at: 0 };
    if r.take(8)? != MAGIC {
        return Err("not a sub-area cache".into());
    }
    let version = r.u32()?;
    if version != 1 && version != VERSION {
        return Err(format!(
            "not a version-1 or version-{VERSION} sub-area cache (rebake with bake_event_subareas)"
        ));
    }
    let mut models = Vec::new();
    for _ in 0..r.count(MAX_MODELS)? {
        let area = r.u16()?;
        let file = r.u32()?;
        let source = r.take(32)?.try_into().unwrap();
        let triangles = r.u32()?;
        let images = r.u32()?;
        let (offset, len, checksum) = (r.u64()?, r.u64()?, r.u64()?);
        let environment = if version >= 2 { r.environment()? } else { None };
        if len > MAX_MODEL_BYTES {
            return Err("sub-area model exceeds its bound".into());
        }
        if models.last().is_some_and(|m: &ModelEntry| m.area >= area) {
            return Err("sub-area models are not ascending by area".into());
        }
        if file != formats::event::sub_area_file(area) {
            return Err(format!(
                "sub-area {area} names file {file}, not its area file"
            ));
        }
        models.push(ModelEntry {
            area,
            file,
            source,
            triangles,
            images,
            environment,
            offset,
            len,
            checksum,
        });
    }
    let mut stand_ins: Vec<StandIns> = Vec::new();
    for _ in 0..r.count(MAX_STAND_INS)? {
        let zone = r.u16()?;
        let area = r.u16()?;
        let source = r.take(32)?.try_into().unwrap();
        let mut objects = Vec::new();
        for _ in 0..r.u8()? {
            let n = usize::from(r.u8()?);
            if n > 16 {
                return Err("stand-in object id too long".into());
            }
            objects.push(String::from_utf8(r.take(n)?.to_vec()).map_err(|_| "stand-in object id")?);
        }
        let n = r.count(MAX_CORNERS)?;
        if n % 3 != 0 {
            return Err("stand-in corners are not whole triangles".into());
        }
        let mut corners = Vec::with_capacity(n);
        for _ in 0..n {
            corners.push(r.f3()?);
        }
        if stand_ins
            .last()
            .is_some_and(|s| (s.zone, s.area) >= (zone, area))
        {
            return Err("stand-ins are not ascending by (zone, area)".into());
        }
        stand_ins.push(StandIns {
            zone,
            area,
            source,
            objects,
            corners,
        });
    }
    let mut lookups: Vec<ZoneLookup> = Vec::new();
    if version >= 2 {
        for _ in 0..r.count(MAX_LOOKUPS)? {
            let zone = r.u16()?;
            let source = r.take(32)?.try_into().unwrap();
            let n = r.count(formats::sub_area::MAX_RECORDS)?;
            let mut boxes = Vec::with_capacity(n);
            for _ in 0..n {
                let tag: [u8; 4] = r.take(4)?.try_into().unwrap();
                let area = r.u16()?;
                let position = r.f3()?;
                let yaw = r.f32()?;
                let scale = r.f3()?;
                if !matches!(tag[0], b'M' | b'm') || scale.iter().any(|s| *s <= 0.) {
                    return Err("sub-area box is not a sub-area record".into());
                }
                boxes.push(SubAreaBox {
                    tag,
                    area,
                    position,
                    yaw,
                    scale,
                });
            }
            if lookups.last().is_some_and(|l| l.zone >= zone) {
                return Err("sub-area lookups are not ascending by zone".into());
            }
            lookups.push(ZoneLookup {
                zone,
                source,
                boxes,
            });
        }
    }
    let end = r.at;
    let mut expected = end as u64;
    for m in &models {
        if m.offset != expected {
            return Err("sub-area model blobs are not contiguous after the index".into());
        }
        expected = expected
            .checked_add(m.len)
            .ok_or("sub-area model offset overflow")?;
    }
    Ok(Index {
        version,
        models,
        stand_ins,
        lookups,
        end,
    })
}

impl SubAreaCache {
    /// A cache held in memory (the whole encoded file).
    pub fn decode(bytes: Vec<u8>) -> Result<Self, String> {
        let index = decode_index(&bytes)?;
        let total = index
            .models
            .last()
            .map_or(index.end as u64, |m| m.offset + m.len);
        if total != bytes.len() as u64 {
            return Err("sub-area cache length differs from its index".into());
        }
        Ok(Self {
            version: index.version,
            models: index.models,
            stand_ins: index.stand_ins,
            lookups: index.lookups,
            blobs: Blobs::Memory(Arc::new(bytes)),
        })
    }

    /// Open a cache file: reads its index now, each model when asked.
    pub fn open(path: &Path) -> Result<Self, String> {
        let mut file = std::fs::File::open(path)
            .map_err(|e| format!("open sub-area cache {}: {e}", path.display()))?;
        let total = file.metadata().map_err(|e| e.to_string())?.len();
        // The index precedes every blob; read up to its bound.
        let mut head = Vec::new();
        (&mut file)
            .take(MAX_INDEX_BYTES.min(total))
            .read_to_end(&mut head)
            .map_err(|e| e.to_string())?;
        let index = decode_index(&head)?;
        let expected = index
            .models
            .last()
            .map_or(index.end as u64, |m| m.offset + m.len);
        if expected != total {
            return Err("sub-area cache length differs from its index".into());
        }
        Ok(Self {
            version: index.version,
            models: index.models,
            stand_ins: index.stand_ins,
            lookups: index.lookups,
            blobs: Blobs::File(path.to_path_buf()),
        })
    }

    pub fn entry(&self, area: u16) -> Option<&ModelEntry> {
        self.models.iter().find(|m| m.area == area)
    }

    /// The baked model of `area`: `Ok(None)` when the cache has none.
    pub fn model(&self, area: u16) -> Result<Option<SubAreaModel>, String> {
        let Some(e) = self.entry(area) else {
            return Ok(None);
        };
        let blob = match &self.blobs {
            Blobs::Memory(bytes) => bytes
                .get(e.offset as usize..(e.offset + e.len) as usize)
                .ok_or("sub-area model outside the cache")?
                .to_vec(),
            Blobs::File(path) => {
                let mut f = std::fs::File::open(path).map_err(|e| e.to_string())?;
                f.seek(SeekFrom::Start(e.offset))
                    .map_err(|e| e.to_string())?;
                let mut blob = vec![0; e.len as usize];
                f.read_exact(&mut blob).map_err(|e| e.to_string())?;
                blob
            }
        };
        if checksum(&blob) != e.checksum {
            return Err(format!("sub-area {area} model checksum mismatch"));
        }
        let (mesh, surface) = crate::bundle::decode_visual(&blob)?;
        if (mesh.indices.len() / 3) as u32 != e.triangles || surface.images.len() as u32 != e.images
        {
            return Err(format!("sub-area {area} model differs from its index"));
        }
        Ok(Some(SubAreaModel {
            area,
            file: e.file,
            source: e.source,
            mesh,
            surface,
            environment: e.environment.clone(),
        }))
    }

    /// `zone`'s stand-ins for `area`, if baked.
    pub fn stand_ins(&self, zone: u16, area: u16) -> Option<&StandIns> {
        self.stand_ins
            .iter()
            .find(|s| s.zone == zone && s.area == area)
    }

    /// `zone`'s sub-area boxes, if baked.
    pub fn lookup(&self, zone: u16) -> Option<&ZoneLookup> {
        self.lookups.iter().find(|l| l.zone == zone)
    }
}

/// A zone file's sub-area boxes (`formats::sub_area::zone_boxes`), or
/// `None` when it has none.
pub fn bake_lookup(zone: u16, bytes: &[u8]) -> Result<Option<ZoneLookup>, String> {
    let boxes = formats::sub_area::zone_boxes(bytes)?;
    Ok((!boxes.is_empty()).then(|| ZoneLookup {
        zone,
        source: crate::external_decode::sha256(bytes),
        boxes,
    }))
}

/// An area file's `ev10` environment, or `None` when it has none.
pub fn bake_environment(bytes: &[u8]) -> Result<Option<Environment>, String> {
    match Environment::parse_environment(bytes, ENVIRONMENT_TAG) {
        Ok(env) => Ok(Some(env)),
        Err(e) if e == "area has no ordinary weather records" => Ok(None),
        Err(e) => Err(e),
    }
}

fn models_of(
    bytes: &[u8],
    records: &[formats::rom::ChunkHead],
    literal: &[u8],
    calibration: &[u8],
) -> Result<Vec<formats::mmb::MmbGeometry>, String> {
    use formats::mmb;
    Ok(
        if mmb::encoded_records(bytes, records)
            .map_err(|e| e.to_string())?
            .is_empty()
        {
            mmb::collect_from_container(bytes, records)
                .map_err(|e| e.to_string())?
                .into_iter()
                .map(|(_, _, m)| m)
                .collect()
        } else {
            formats::mmb_encoded::Decoder::from_containers(literal, calibration)
                .map_err(|e| e.to_string())?
                .collect(bytes, records)
                .map_err(|e| e.to_string())?
                .into_iter()
                .map(|(_, _, m)| m)
                .collect()
        },
    )
}

/// Convert area `area`'s owned file (`bytes`, FTABLE slot
/// `sub_area_file(area)`) into its textured visual model, exactly as the
/// catalog's zone bake converts a zone file (`ROM/0/75.DAT` literal and
/// `ROM/0/126.DAT` calibration containers), merging bit-identical vertices
/// only when the bundle's vertex bound requires it.
pub fn bake_model(
    area: u16,
    bytes: &[u8],
    literal: &[u8],
    calibration: &[u8],
) -> Result<SubAreaModel, String> {
    let (mut mesh, mut surface) =
        crate::zone::visual_mesh_with_calibration(bytes, literal, calibration)?;
    if mesh.vertices.len() > crate::bundle::MAX_VISUAL_VERTICES {
        let (m, s, _) = crate::vertex_merge::merge_identical_vertices(&mesh, &surface)?;
        mesh = m;
        surface = s;
    }
    crate::bundle::encode_visual(&mesh, &surface).map_err(|e| {
        format!(
            "sub-area {area}: {e} ({} triangles, {} images, repeat {}, {} out-of-range UVs)",
            mesh.indices.len() / 3,
            surface.images.len(),
            surface.repeat,
            surface
                .vertices
                .iter()
                .filter(|v| v.uv.iter().any(|x| !(0.0..=1.0).contains(x)))
                .count()
        )
    })?;
    Ok(SubAreaModel {
        area,
        file: formats::event::sub_area_file(area),
        source: crate::external_decode::sha256(bytes),
        mesh,
        surface,
        environment: bake_environment(bytes).map_err(|e| format!("sub-area {area}: {e}"))?,
    })
}

/// The stand-ins zone `zone`'s owned file (`bytes`) holds for each of
/// `areas`: the corners of every placement whose +0x50 word names the
/// area. An area with no stand-in placement yields no entry.
pub fn bake_stand_ins(
    zone: u16,
    bytes: &[u8],
    literal: &[u8],
    calibration: &[u8],
    areas: &[u16],
) -> Result<Vec<StandIns>, String> {
    use formats::{landscape, rom};
    let records = rom::walk_chunks(bytes).map_err(|e| e.to_string())?;
    let models = models_of(bytes, &records, literal, calibration)?;
    let world =
        landscape::assemble_with_models(bytes, &records, models).map_err(|e| e.to_string())?;
    let source = crate::external_decode::sha256(bytes);
    let mut out = Vec::new();
    let mut areas = areas.to_vec();
    areas.sort_unstable();
    areas.dedup();
    for area in areas {
        let mut objects = Vec::new();
        let mut corners = Vec::new();
        for placed in world
            .placements
            .iter()
            .filter(|p| stand_in_area(&p.object) == Some(area))
        {
            objects.push(placed.object.id_str());
            let mirrored = placed.object.scale.into_iter().product::<f32>() < 0.;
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
                        // The zone mesh's engine frame (asset_cache::zone).
                        corners.push([x, -y, z]);
                    }
                }
            }
        }
        if objects.is_empty() {
            continue;
        }
        if corners.len() > MAX_CORNERS {
            return Err("stand-in corner limit exceeded".into());
        }
        out.push(StandIns {
            zone,
            area,
            source,
            objects,
            corners,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
