//! Front end S2l: the owned character-creation preview ("dancer") cache and
//! its runtime model.
//!
//! The original creation screen does not use the normal character motion
//! packs. Each race plays a pre-baked, looping performance: a low-poly body
//! model, eight interchangeable head models, a body track, one face track per
//! head, two baked camera paths with constant vertical FOVs, short idle loops
//! for the user orbit view, and a foley timeline over the race's sound bank.
//!
//! ## Cache
//! One file per race (`race0.preview` … `race7.preview`, race index order
//! Hume M, Hume F, Elvaan M, Elvaan F, Taru M, Taru F, Mithra, Galka). It holds
//! the race's owned files' bytes unchanged in the fixed [`Slot`] order, each
//! parsed and cross-checked at bake ([`RaceCache::validate_contents`]), so the
//! viewer never reads the install. Layout: magic, version, rules fingerprint,
//! race, entry count, then `(file id, length, bytes)` per slot, then an FNV
//! checksum of everything before it. Decoding is canonical: the file IDs must
//! be exactly the race's table IDs in slot order.
//!
//! ## Runtime
//! [`Preview`] is built from one race cache for one face (0–7) and hair
//! choice (0–1). It poses body + head on the CPU for a time in seconds and
//! returns engine-unit meshes (preview units × 0.1, Y up, right-handed; the
//! track's absolute world positions are kept, so the performance travels and
//! the camera follows). Topology is fixed per (race, face): the hair choice
//! only swaps head materials (`…CHG<d>MT`, d = hair + 1) and so only
//! textures and vertex colours.
//!
//! Material and per-face rules applied:
//! * Each part's vertex colour is its material's `color` (shader words
//!   0x0A–0x0C, which multiply the texture). The `diffuse`/`ambient`/
//!   `specular` scalars are lighting terms and are not applied.
//! * 8-bit textures expand through their trailing RGBA palette (the mouth).
//! * Hair (`0xF0005`) materials with the twoSide bit and generic
//!   (`0xF0001`) materials with `twoSide` set are drawn double-sided: their
//!   triangles are emitted a second time with reversed winding. The
//!   original switches twoSide off on hair for Mithra (all faces), Galka
//!   faces 5 and 7 and Elvaan M face 6 (0-based), so those stay one-sided.
//! * The second part-variant number ([`body_variant`]: Hume M faces 5 → 1,
//!   7 → 2; Hume F faces 5 → 2, 6 → 1; otherwise 0) is applied as the same
//!   `CHG<d>` swap with d = value + 1 to the **body** materials. Only the
//!   Hume F body carries a `CHG2`/`CHG3` family (same pixels, different
//!   skin tint colour), so for Hume M it has no visible effect; applying
//!   it to the body rather than the head is inferred from that data.
//! * The shaved-head (`bouzCHG…`) flag of Hume M face 7 has no known draw
//!   effect and is not applied.
//!
//! * The per-race/per-face scale ([`FACE_SCALE`]) scales the **body only**.
//!   The original writes it into the body skeleton's root bone and never
//!   into the head. The owned data agrees: a scaled face's head model and
//!   face tracks are already authored at that scale (rest and track heights
//!   exactly `scale ×` the unscaled faces', horizontal track positions
//!   unchanged), so scaling the head again would sink and shrink it into
//!   the neck.
//!
//! Choices that the source data does not settle:
//! * The body scale is applied about the hips' ground point
//!   `(root.x, 0, root.z)` of the current frame, so feet stay on the ground
//!   and the character stays where its track puts it. The pre-scaled heads
//!   (height × scale, horizontal position kept) meet the neck under exactly
//!   this pivot.
//! * Texture alpha is not opacity on most materials (skin regions of the face
//!   atlas are alpha 0), so every material is opaque except hair-type
//!   materials and the eyelash/ear-hair cards, which use an alpha cutout.
//! * Triangles are oriented so their geometric normal agrees with the stored
//!   vertex normals (strip winding alternates in the source).
use crate::area::write_payload;
use engine::{
    mesh::{MeshData, MeshVertex},
    surface::{AlphaMode, MeshSurface, RgbaImage, SurfaceVertex},
};
use formats::{
    dancer::{self, Mat4, PreviewIds, FACES},
    dmb::Dmb,
    dmp::Pack,
    oc,
    sqle::{self, CameraPose, PlaybackTrack},
};
use std::{fs::File, io::Read, path::Path};
use world_core::area::fingerprint;

/// Races in preview index order.
pub const RACES: usize = 8;
/// Every owned source file stays below this.
pub const MAX_SOURCE: usize = 16 * 1024 * 1024;
/// One race cache stays below this.
pub const MAX_BYTES: usize = 96 * 1024 * 1024;
const VERSION: u32 = 1;
const MAGIC: &[u8; 8] = b"FFXICRPV";
/// Preview units per engine unit.
pub const PREVIEW_TO_ENGINE: f32 = 0.1;
/// Cutout threshold used by hair and eyelash cards.
pub const CARD_ALPHA_CUTOFF: f32 = 0.5;

fn rules() -> u64 {
    fingerprint(
        b"owned-creation-preview-v1:per-race:body-dmb-dmp:8-heads-dmb-dmp:cam0-cam1-fov-path:\
          body-perf-idle:8-face-perf-idle:oc-timeline:sound-bank:raw-bytes:parse-checked",
    )
}

/// Cache file name of one race.
pub fn file_name(race: usize) -> String {
    format!("race{race}.preview")
}

/// The fixed per-race file order of the cache.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    BodyDmb,
    BodyDmp,
    HeadDmb(u32),
    HeadDmp(u32),
    CameraFov(u32),
    CameraPath(u32),
    BodyPerformance,
    BodyIdle,
    FacePerformance(u32),
    FaceIdle(u32),
    SoundTimeline,
    SoundBank,
}

impl Slot {
    /// Every slot in cache order.
    pub fn all() -> Vec<Slot> {
        let mut v = vec![Slot::BodyDmb, Slot::BodyDmp];
        for f in 0..FACES {
            v.extend([Slot::HeadDmb(f), Slot::HeadDmp(f)]);
        }
        for c in 0..2 {
            v.extend([Slot::CameraFov(c), Slot::CameraPath(c)]);
        }
        v.extend([Slot::BodyPerformance, Slot::BodyIdle]);
        for f in 0..FACES {
            v.extend([Slot::FacePerformance(f), Slot::FaceIdle(f)]);
        }
        v.extend([Slot::SoundTimeline, Slot::SoundBank]);
        v
    }

    /// Owned file ID of this slot for a race.
    pub fn file_id(self, ids: &PreviewIds) -> u32 {
        match self {
            Slot::BodyDmb => ids.body(),
            Slot::BodyDmp => ids.body() + 1,
            Slot::HeadDmb(f) => ids.head(f),
            Slot::HeadDmp(f) => ids.head(f) + 1,
            Slot::CameraFov(c) => ids.camera_fov(c),
            Slot::CameraPath(c) => ids.camera_path(c),
            Slot::BodyPerformance => ids.body_performance(),
            Slot::BodyIdle => ids.body_idle(),
            Slot::FacePerformance(f) => ids.face_performance(f),
            Slot::FaceIdle(f) => ids.face_idle(f),
            Slot::SoundTimeline => ids.sound_timeline(),
            Slot::SoundBank => ids.sound_bank(),
        }
    }

    fn index(self) -> usize {
        Slot::all()
            .iter()
            .position(|s| *s == self)
            .expect("every slot is listed")
    }

    /// Cheap magic check used by decode (full parsing happens at bake and on
    /// [`RaceCache::validate_contents`]).
    fn magic_ok(self, b: &[u8]) -> bool {
        match self {
            Slot::BodyDmb | Slot::HeadDmb(_) => b.starts_with(b"DMB\0"),
            Slot::BodyDmp | Slot::HeadDmp(_) => b.len() > 0x44 && &b[0x40..0x44] == sqle::MAGIC,
            Slot::SoundTimeline => b.starts_with(oc::MAGIC),
            Slot::SoundBank => b.len() >= 0x20 && b[4] & 0x7f == 1,
            _ => b.starts_with(sqle::MAGIC),
        }
    }
}

/// One race's owned preview files, unchanged, in [`Slot::all`] order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RaceCache {
    pub race: usize,
    pub files: Vec<Vec<u8>>,
}

fn race_ids(race: usize) -> Result<PreviewIds, String> {
    PreviewIds::new(race).ok_or_else(|| "Creation preview race must be 0-7.".to_string())
}

fn err(context: &str) -> impl Fn(formats::FormatError) -> String + '_ {
    move |e| format!("{context}: {e}")
}

impl RaceCache {
    pub fn file(&self, slot: Slot) -> &[u8] {
        &self.files[slot.index()]
    }

    /// Structural checks: race, slot count, sizes and per-slot magic.
    pub fn validate(&self) -> Result<(), String> {
        race_ids(self.race)?;
        let slots = Slot::all();
        if self.files.len() != slots.len()
            || slots
                .iter()
                .zip(&self.files)
                .any(|(s, b)| b.len() > MAX_SOURCE || !s.magic_ok(b))
        {
            return Err("Invalid creation preview files.".into());
        }
        Ok(())
    }

    /// Parse every file and cross-check models against tracks: channel sums,
    /// frame counts, camera widths, sound names against the bank.
    pub fn validate_contents(&self) -> Result<(), String> {
        self.validate()?;
        let body = Model::parse(self, Slot::BodyDmb, Slot::BodyDmp)?;
        let channels = body.pack.skeleton.channel_count();
        let perf = track(self, Slot::BodyPerformance)?;
        let idle = track(self, Slot::BodyIdle)?;
        if perf.channel_count != channels || idle.channel_count != channels {
            return Err("Creation preview body tracks do not fit the body skeleton.".into());
        }
        for c in 0..2 {
            let fov = track(self, Slot::CameraFov(c))?;
            let path = track(self, Slot::CameraPath(c))?;
            let deg = fov.value(0, 0).unwrap_or(f32::NAN);
            if fov.channel_count != 1
                || !(5.0..120.0).contains(&deg)
                || path.channel_count != 16
                || path.frame_count != perf.frame_count
            {
                return Err("Invalid creation preview camera track.".into());
            }
        }
        for f in 0..FACES {
            let head = Model::parse(self, Slot::HeadDmb(f), Slot::HeadDmp(f))?;
            let channels = head.pack.skeleton.channel_count();
            let fp = track(self, Slot::FacePerformance(f))?;
            let fi = track(self, Slot::FaceIdle(f))?;
            if fp.channel_count != channels
                || fi.channel_count != channels
                || fp.frame_count != perf.frame_count
            {
                return Err(format!(
                    "Creation preview face {f} tracks do not fit head {f}."
                ));
            }
        }
        let timeline = oc::parse(self.file(Slot::SoundTimeline)).map_err(err("sound timeline"))?;
        let names = bank_names(self.file(Slot::SoundBank))?;
        let foley = timeline
            .tracks
            .first()
            .ok_or("Creation preview timeline has no tracks.")?;
        for e in &foley.events {
            if e.opcode == oc::Opcode::PlaySound {
                let n = e
                    .sound_name()
                    .ok_or("Creation preview sound event without a name.")?;
                if !names.contains(&n) {
                    return Err(format!("Creation preview sound {n} is not in the bank."));
                }
            }
        }
        Ok(())
    }

    pub fn encode(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        let ids = race_ids(self.race)?;
        let mut b = Vec::new();
        b.extend(MAGIC);
        b.extend(VERSION.to_le_bytes());
        b.extend(rules().to_le_bytes());
        b.extend((self.race as u32).to_le_bytes());
        b.extend((self.files.len() as u32).to_le_bytes());
        for (slot, f) in Slot::all().iter().zip(&self.files) {
            b.extend(slot.file_id(&ids).to_le_bytes());
            b.extend((f.len() as u32).to_le_bytes());
            b.extend(f);
        }
        b.extend(fingerprint(&b).to_le_bytes());
        if b.len() > MAX_BYTES {
            return Err("Creation preview cache exceeds its size bound.".into());
        }
        Ok(b)
    }

    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let bad = || "Invalid creation preview cache extent/header/rules/checksum.".to_string();
        if b.len() > MAX_BYTES || b.len() < 8 {
            return Err(bad());
        }
        let (body, sum) = b.split_at(b.len() - 8);
        if fingerprint(body).to_le_bytes() != sum {
            return Err(bad());
        }
        let mut at = 0usize;
        let mut take = |n: usize| -> Result<&[u8], String> {
            let end = usize::checked_add(at, n).ok_or_else(bad)?;
            let v = body.get(at..end).ok_or_else(bad)?;
            at = end;
            Ok(v)
        };
        let word = |s: &[u8]| u32::from_le_bytes(s.try_into().unwrap());
        if take(8)? != MAGIC
            || take(4)? != VERSION.to_le_bytes()
            || take(8)? != rules().to_le_bytes()
        {
            return Err(bad());
        }
        let race = word(take(4)?) as usize;
        let ids = PreviewIds::new(race).ok_or_else(bad)?;
        let slots = Slot::all();
        if word(take(4)?) as usize != slots.len() {
            return Err(bad());
        }
        let mut files = Vec::with_capacity(slots.len());
        for slot in &slots {
            if word(take(4)?) != slot.file_id(&ids) {
                return Err(bad());
            }
            let n = word(take(4)?) as usize;
            if n > MAX_SOURCE {
                return Err(bad());
            }
            files.push(take(n)?.to_vec());
        }
        if at != body.len() {
            return Err(bad());
        }
        let cache = Self { race, files };
        cache.validate()?;
        Ok(cache)
    }
}

/// Type-0x3D chunk names of a sound bank (after its type-1 race tag).
fn bank_names(b: &[u8]) -> Result<Vec<String>, String> {
    let chunks = formats::rom::walk_chunks(b).map_err(err("sound bank"))?;
    let names: Vec<String> = chunks
        .iter()
        .filter(|c| c.declared & 0x7f == 0x3d)
        .map(|c| c.tag_str())
        .collect();
    if b.len() < 0x20 || b[4] & 0x7f != 1 || names.is_empty() {
        return Err("Invalid creation preview sound bank.".into());
    }
    Ok(names)
}

fn track(cache: &RaceCache, slot: Slot) -> Result<PlaybackTrack, String> {
    let t = sqle::parse_playback(cache.file(slot)).map_err(err("creation preview track"))?;
    if t.frame_count == 0
        || t.channel_count == 0
        || t.time_span.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater)
    {
        return Err("Empty creation preview track.".into());
    }
    Ok(t)
}

/// Read every owned file of `race` through FTABLE (bounded), parse and
/// cross-check it.
pub fn bake(source: &dancer::Source, race: usize) -> Result<RaceCache, String> {
    let ids = race_ids(race)?;
    let mut files = Vec::new();
    for slot in Slot::all() {
        let id = slot.file_id(&ids);
        let path = source.path(id).map_err(err("creation preview file id"))?;
        let mut b = Vec::new();
        File::open(&path)
            .map_err(|e| format!("{}: {e}", path.display()))?
            .take(MAX_SOURCE as u64 + 1)
            .read_to_end(&mut b)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        if b.len() > MAX_SOURCE {
            return Err(format!("{} exceeds the source bound.", path.display()));
        }
        files.push(b);
    }
    let cache = RaceCache { race, files };
    cache.validate_contents()?;
    Ok(cache)
}

pub fn read(path: &Path) -> Result<RaceCache, String> {
    let mut b = Vec::new();
    File::open(path)
        .map_err(|e| format!("Open creation preview cache: {e}"))?
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut b)
        .map_err(|e| format!("Read bounded creation preview cache: {e}"))?;
    RaceCache::decode(&b)
}

pub fn write(path: &Path, cache: &RaceCache) -> Result<(), String> {
    write_payload(path, &cache.encode()?)
}

/// Per-race (row), per-face (column, 0-based) body scale: the original's
/// 64-entry table (index race·8 + face). Hume F face 7 and Elvaan M face 6
/// are 0.96; Elvaan M faces 3 and 7 and Elvaan F face 6 are 1.0. Every
/// face whose scale is not 1 has a head authored at that scale, and no
/// other face does (see the module notes).
pub const FACE_SCALE: [[f32; 8]; RACES] = [
    [1.0, 1.0, 1.0, 0.96, 1.04, 1.04, 1.04, 1.0],
    [0.96, 1.0, 1.0, 0.96, 1.0, 1.0, 1.0, 0.96],
    [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.96, 1.0],
    [0.96, 0.96, 1.0, 0.96, 0.96, 1.0, 1.0, 1.0],
    [1.0; 8],
    [1.0; 8],
    [1.0; 8],
    [1.0; 8],
];

/// Which motion set drives the preview.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// The race's long performance (camera views 0 and 1).
    Performance,
    /// The short body and face idle loops (user orbit view).
    Idle,
}

/// One shape of the posed mesh: which model it belongs to, its current
/// material name (after the hair swap) and its vertex range in
/// [`Preview::pose`] / [`Preview::surface`] order.
#[derive(Debug, Clone, PartialEq)]
pub struct PreviewPart {
    pub head: bool,
    pub material: String,
    pub vertices: std::ops::Range<usize>,
    /// Emitted with both windings (see the module notes).
    pub double_sided: bool,
    /// Material colour, also written as the part's vertex colour.
    pub color: [f32; 3],
}

/// The second part-variant number of the original per-face rules (0-based
/// face): Hume M faces 5 and 7, Hume F faces 5 and 6.
pub fn body_variant(race: usize, face: u32) -> u32 {
    match (race, face) {
        (0, 5) | (1, 6) => 1,
        (0, 7) | (1, 5) => 2,
        _ => 0,
    }
}

/// Whether the original switches twoSide off on hair (`0xF0005`) materials
/// for this race and face (0-based): Mithra all, Galka 5 and 7, Elvaan M 6.
pub fn hair_single_sided(race: usize, face: u32) -> bool {
    matches!((race, face), (6, _) | (7, 5) | (7, 7) | (2, 6))
}

/// Shader type words.
const GENERIC: u32 = 0x000F_0001;
const ANISO: u32 = 0x000F_0005;

/// Whether `shader` draws both sides under the per-face rules.
fn shader_double_sided(shader: &formats::dmb::Shader, race: usize, face: u32) -> bool {
    match shader.type_word {
        ANISO => shader.words[0x1A] & 1 != 0 && !hair_single_sided(race, face),
        GENERIC => shader.words[0x27] != 0,
        _ => false,
    }
}

/// Material `color` (words 0x0A–0x0C), clamped to `[0, 1]`; white when not
/// finite.
fn shader_color(shader: &formats::dmb::Shader) -> [f32; 3] {
    std::array::from_fn(|k| {
        let v = f32::from_bits(shader.words[0x0A + k]);
        if v.is_finite() {
            v.clamp(0.0, 1.0)
        } else {
            1.0
        }
    })
}

/// A baked camera at one time, engine units, Y up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreviewCamera {
    pub eye: [f32; 3],
    /// Unit view direction.
    pub forward: [f32; 3],
    /// Unit up, orthogonal to `forward`.
    pub up: [f32; 3],
    /// Vertical field of view, radians.
    pub fov_y: f32,
}

/// One parsed DMB + DMP model with its rest inverses and oriented triangles.
struct Model {
    pack: Pack,
    dmb: Dmb,
    rest_inverse: Vec<Mat4>,
    /// Per shape, triangles oriented to agree with the vertex normals.
    triangles: Vec<Vec<[u32; 3]>>,
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn normalize(a: [f32; 3]) -> Option<[f32; 3]> {
    let n = dot(a, a).sqrt();
    (n > 1e-12 && n.is_finite()).then(|| a.map(|v| v / n))
}

impl Model {
    fn parse(cache: &RaceCache, dmb: Slot, dmp: Slot) -> Result<Self, String> {
        let dmb = formats::dmb::parse(cache.file(dmb)).map_err(err("creation preview DMB"))?;
        let pack =
            formats::dmp::parse_pack(cache.file(dmp)).map_err(err("creation preview DMP"))?;
        let bones = pack.skeleton.bones.len();
        if pack.shapes.is_empty()
            || dmb.shader_indices.len() != pack.shapes.len()
            || pack.influences.len() != pack.shapes.len()
            || dmb.shader_indices.iter().any(|&m| m >= dmb.shaders.len())
        {
            return Err("Creation preview model materials do not fit its shapes.".into());
        }
        for (shape, inf) in pack.shapes.iter().zip(&pack.influences) {
            if inf.len() != shape.vertex_count()
                || inf.iter().flatten().any(|i| i.bone as usize >= bones)
                || shape
                    .uvs
                    .as_ref()
                    .is_some_and(|u| u.len() != shape.vertex_count())
                || shape
                    .normals
                    .as_ref()
                    .is_some_and(|n| n.len() != shape.vertex_count())
            {
                return Err("Creation preview shape does not fit its skin.".into());
            }
        }
        let rest = dancer::world_matrices(&pack.skeleton, None).map_err(err("rest pose"))?;
        let rest_inverse = rest
            .iter()
            .map(|m| dancer::affine_inverse(m).ok_or("Singular creation preview rest bone."))
            .collect::<Result<Vec<_>, _>>()?;
        let triangles = pack
            .shapes
            .iter()
            .map(|s| {
                s.triangles()
                    .into_iter()
                    .map(|t| {
                        let Some(ns) = &s.normals else { return t };
                        let p = t.map(|i| s.positions[i as usize]);
                        let geometric = cross(sub(p[1], p[0]), sub(p[2], p[0]));
                        let n = t
                            .iter()
                            .map(|&i| ns[i as usize])
                            .fold([0.; 3], |a, n| [a[0] + n[0], a[1] + n[1], a[2] + n[2]]);
                        if dot(geometric, n) < 0.0 {
                            [t[1], t[0], t[2]]
                        } else {
                            t
                        }
                    })
                    .collect()
            })
            .collect();
        Ok(Self {
            pack,
            dmb,
            rest_inverse,
            triangles,
        })
    }

    fn vertex_count(&self) -> usize {
        self.pack.shapes.iter().map(|s| s.vertex_count()).sum()
    }

    /// Skin every shape for `frame`, append engine-unit vertices.
    fn skin_into(
        &self,
        frame: &[f32],
        place: &dyn Fn([f32; 3]) -> [f32; 3],
        colors: &[[f32; 3]],
        out: &mut Vec<MeshVertex>,
    ) -> Result<(), String> {
        let posed = dancer::world_matrices(&self.pack.skeleton, Some(frame))
            .map_err(err("creation preview pose"))?;
        let skin: Vec<Mat4> = posed
            .iter()
            .zip(&self.rest_inverse)
            .map(|(p, r)| dancer::mat_mul(p, r))
            .collect();
        for ((shape, influences), color) in self
            .pack
            .shapes
            .iter()
            .zip(&self.pack.influences)
            .zip(colors)
        {
            for (v, inf) in influences.iter().enumerate() {
                let bind = shape.positions[v];
                let normal = shape.normals.as_ref().map(|n| n[v]);
                let (mut p, mut n) = ([0f32; 3], [0f32; 3]);
                for i in inf {
                    let m = &skin[i.bone as usize];
                    let q = dancer::transform_point(m, bind);
                    let r = normal.map_or([0.; 3], |nv| dancer::transform_vector(m, nv));
                    for k in 0..3 {
                        p[k] += i.weight * q[k];
                        n[k] += i.weight * r[k];
                    }
                }
                let n = normalize(n).unwrap_or([0., 1., 0.]);
                out.push(MeshVertex::new(place(p), n, *color));
            }
        }
        Ok(())
    }
}

/// Wrap `t` into `[0, len)`; non-finite times and lengths give 0.
fn wrap(t: f32, len: f32) -> f32 {
    if !t.is_finite() || !len.is_finite() || len <= 0.0 {
        return 0.0;
    }
    let w = t.rem_euclid(len);
    if w >= len {
        0.0
    } else {
        w
    }
}

/// Preview → engine placement for one frame whose body root (hips) is at
/// `root`, under body scale `scale`. The body scales about the hips' ground
/// point `(root.x, 0, root.z)`; the head, authored at the scale already, is
/// only converted to engine units.
#[derive(Debug, Clone, Copy)]
struct Placement {
    pivot: [f32; 3],
    scale: f32,
}

impl Placement {
    fn new(root: [f32; 3], scale: f32) -> Self {
        Self {
            pivot: [root[0], 0.0, root[2]],
            scale,
        }
    }
    fn body(&self, p: [f32; 3]) -> [f32; 3] {
        std::array::from_fn(|k| {
            (self.pivot[k] + self.scale * (p[k] - self.pivot[k])) * PREVIEW_TO_ENGINE
        })
    }
    fn head(&self, p: [f32; 3]) -> [f32; 3] {
        p.map(|v| v * PREVIEW_TO_ENGINE)
    }
}

/// The runtime creation preview of one race, face and hair choice.
pub struct Preview {
    cache: RaceCache,
    face: u32,
    hair: u32,
    body: Model,
    head: Model,
    body_performance: PlaybackTrack,
    body_idle: PlaybackTrack,
    face_performance: PlaybackTrack,
    face_idle: PlaybackTrack,
    camera_paths: [PlaybackTrack; 2],
    camera_fov: [f32; 2],
    timeline: oc::Timeline,
    indices: Vec<u32>,
}

impl Preview {
    /// Build from a race cache. `face` is 0–7, `hair` is 0–1.
    pub fn new(cache: RaceCache, face: u32, hair: u32) -> Result<Self, String> {
        cache.validate()?;
        if face >= FACES || hair > 1 {
            return Err("Creation preview face must be 0-7 and hair 0-1.".into());
        }
        let body = Model::parse(&cache, Slot::BodyDmb, Slot::BodyDmp)?;
        let head = Model::parse(&cache, Slot::HeadDmb(face), Slot::HeadDmp(face))?;
        let body_performance = track(&cache, Slot::BodyPerformance)?;
        let body_idle = track(&cache, Slot::BodyIdle)?;
        let face_performance = track(&cache, Slot::FacePerformance(face))?;
        let face_idle = track(&cache, Slot::FaceIdle(face))?;
        let camera_paths = [
            track(&cache, Slot::CameraPath(0))?,
            track(&cache, Slot::CameraPath(1))?,
        ];
        let mut camera_fov = [0f32; 2];
        for (c, fov) in camera_fov.iter_mut().enumerate() {
            let t = track(&cache, Slot::CameraFov(c as u32))?;
            *fov = t.value(0, 0).unwrap_or(f32::NAN);
            if t.channel_count != 1 || !(5.0..120.0).contains(fov) {
                return Err("Invalid creation preview camera FOV.".into());
            }
        }
        let bc = body.pack.skeleton.channel_count();
        let hc = head.pack.skeleton.channel_count();
        if body_performance.channel_count != bc
            || body_idle.channel_count != bc
            || face_performance.channel_count != hc
            || face_idle.channel_count != hc
            || camera_paths.iter().any(|c| c.channel_count != 16)
        {
            return Err("Creation preview tracks do not fit the models.".into());
        }
        let timeline = oc::parse(cache.file(Slot::SoundTimeline)).map_err(err("sound timeline"))?;
        let mut preview = Self {
            cache,
            face,
            hair,
            body,
            head,
            body_performance,
            body_idle,
            face_performance,
            face_idle,
            camera_paths,
            camera_fov,
            timeline,
            indices: Vec::new(),
        };
        preview.indices = preview.build_indices();
        Ok(preview)
    }

    /// Index list: every shape's oriented triangles, plus a reversed copy
    /// for double-sided shapes. Sidedness is taken from each shape's stored
    /// (default-variant) material so the topology never depends on hair.
    fn build_indices(&self) -> Vec<u32> {
        let mut out = Vec::new();
        let mut base = 0u32;
        for model in [&self.body, &self.head] {
            for ((shape, tris), &m) in model
                .pack
                .shapes
                .iter()
                .zip(&model.triangles)
                .zip(&model.dmb.shader_indices)
            {
                out.extend(tris.iter().flatten().map(|i| i + base));
                if shader_double_sided(&model.dmb.shaders[m], self.cache.race, self.face) {
                    out.extend(
                        tris.iter()
                            .flat_map(|t| [t[1], t[0], t[2]])
                            .map(|i| i + base),
                    );
                }
                base += shape.vertex_count() as u32;
            }
        }
        out
    }

    /// Current material of each shape: hair variant on the head, the
    /// second part-variant on the body.
    fn materials(&self) -> [Vec<usize>; 2] {
        [
            self.body
                .dmb
                .shader_indices_for_variant(body_variant(self.cache.race, self.face) + 1),
            self.head.dmb.shader_indices_for_variant(self.hair + 1),
        ]
    }

    /// The shapes of the posed mesh in vertex order.
    pub fn parts(&self) -> Vec<PreviewPart> {
        let mut out = Vec::new();
        let mut at = 0;
        let materials = self.materials();
        for ((head, model), materials) in [(false, &self.body), (true, &self.head)]
            .into_iter()
            .zip(materials)
        {
            for ((shape, m), &stored) in model
                .pack
                .shapes
                .iter()
                .zip(materials)
                .zip(&model.dmb.shader_indices)
            {
                let n = shape.vertex_count();
                out.push(PreviewPart {
                    head,
                    material: model.dmb.shader_name(m).unwrap_or("").to_owned(),
                    vertices: at..at + n,
                    double_sided: shader_double_sided(
                        &model.dmb.shaders[stored],
                        self.cache.race,
                        self.face,
                    ),
                    color: shader_color(&model.dmb.shaders[m]),
                });
                at += n;
            }
        }
        out
    }

    /// Body-variant number in effect (see [`body_variant`]).
    pub fn body_variant(&self) -> u32 {
        body_variant(self.cache.race, self.face)
    }

    pub fn race(&self) -> usize {
        self.cache.race
    }
    pub fn face(&self) -> u32 {
        self.face
    }
    pub fn hair(&self) -> u32 {
        self.hair
    }

    /// Swap the head model and face tracks (topology changes). The caller
    /// keeps its time, as the original keeps the body and camera running.
    pub fn set_face(&mut self, face: u32) -> Result<(), String> {
        if face >= FACES {
            return Err("Creation preview face must be 0-7.".into());
        }
        if face == self.face {
            return Ok(());
        }
        let head = Model::parse(&self.cache, Slot::HeadDmb(face), Slot::HeadDmp(face))?;
        let fp = track(&self.cache, Slot::FacePerformance(face))?;
        let fi = track(&self.cache, Slot::FaceIdle(face))?;
        let hc = head.pack.skeleton.channel_count();
        if fp.channel_count != hc || fi.channel_count != hc {
            return Err("Creation preview face tracks do not fit the head.".into());
        }
        self.head = head;
        self.face_performance = fp;
        self.face_idle = fi;
        self.face = face;
        self.indices = self.build_indices();
        Ok(())
    }

    /// Change the hair choice (0–1): textures only, topology unchanged.
    pub fn set_hair(&mut self, hair: u32) -> Result<(), String> {
        if hair > 1 {
            return Err("Creation preview hair must be 0-1.".into());
        }
        self.hair = hair;
        Ok(())
    }

    /// Body scale for this race and face (the head is authored at it).
    pub fn scale(&self) -> f32 {
        FACE_SCALE[self.cache.race][self.face as usize]
    }

    /// Length of the looping performance, seconds.
    pub fn performance_length(&self) -> f32 {
        self.body_performance.time_span
    }

    /// Lengths of the body and face idle loops, seconds.
    pub fn idle_lengths(&self) -> (f32, f32) {
        (self.body_idle.time_span, self.face_idle.time_span)
    }

    /// Body-track frame (30 fps) at `t`, for the sound timeline.
    pub fn performance_frame(&self, t: f32) -> i32 {
        let t = wrap(t, self.performance_length());
        self.body_performance.frame_position(t).floor() as i32
    }

    /// The race's foley timeline (track 0 sounds during creation).
    pub fn sound_timeline(&self) -> &oc::Timeline {
        &self.timeline
    }

    /// The race's raw sound bank (type-0x3D chunks named `%04d`).
    pub fn sound_bank(&self) -> &[u8] {
        self.cache.file(Slot::SoundBank)
    }

    /// Foley events due when the performance moves from body frame
    /// `prev_frame` (`None` at start) to `frame`; see
    /// [`crate::creation_sounds::events_between`].
    pub fn sound_events(
        &self,
        prev_frame: Option<i32>,
        frame: i32,
    ) -> Vec<crate::creation_sounds::SoundEvent> {
        crate::creation_sounds::events_between(&self.timeline, prev_frame, frame)
    }

    /// Body and face samples for `t` in `mode` (times wrap per track).
    fn frames(&self, t: f32, mode: Mode) -> (Vec<f32>, Vec<f32>) {
        let (b, f) = match mode {
            Mode::Performance => (&self.body_performance, &self.face_performance),
            Mode::Idle => (&self.body_idle, &self.face_idle),
        };
        let tb = match mode {
            Mode::Performance => wrap(t, self.performance_length()),
            Mode::Idle => wrap(t, b.time_span),
        };
        let tf = match mode {
            Mode::Performance => tb,
            Mode::Idle => wrap(t, f.time_span),
        };
        (b.sample(tb), f.sample(tf))
    }

    /// Hip (body root) position in engine units at `t`.
    pub fn root(&self, t: f32, mode: Mode) -> [f32; 3] {
        let (b, _) = self.frames(t, mode);
        let root = self.body_root(&b);
        root.map(|v| v * PREVIEW_TO_ENGINE)
    }

    fn body_root(&self, frame: &[f32]) -> [f32; 3] {
        // Only the root carries translation; its world position is the hips.
        dancer::world_matrices(&self.body.pack.skeleton, Some(frame))
            .map(|w| dancer::translation(&w[0]))
            .unwrap_or([0.; 3])
    }

    /// Skinned body + head at `t` (seconds, wrapped) in engine units. The
    /// vertex count and indices are fixed for this (race, face).
    pub fn pose(&self, t: f32, mode: Mode) -> Result<MeshData, String> {
        let (bf, ff) = self.frames(t, mode);
        let place = Placement::new(self.body_root(&bf), self.scale());
        let mut vertices = Vec::with_capacity(self.body.vertex_count() + self.head.vertex_count());
        let [bm, hm] = self.materials();
        let colors = |model: &Model, m: &[usize]| -> Vec<[f32; 3]> {
            m.iter()
                .map(|&i| shader_color(&model.dmb.shaders[i]))
                .collect()
        };
        self.body.skin_into(
            &bf,
            &|p| place.body(p),
            &colors(&self.body, &bm),
            &mut vertices,
        )?;
        self.head.skin_into(
            &ff,
            &|p| place.head(p),
            &colors(&self.head, &hm),
            &mut vertices,
        )?;
        if vertices
            .iter()
            .any(|v| v.position.iter().chain(&v.normal).any(|x| !x.is_finite()))
        {
            return Err("Creation preview pose is not finite.".into());
        }
        Ok(MeshData {
            vertices,
            indices: self.indices.clone(),
        })
    }

    /// Materials' base textures as layers (layer 0 = 1×1 white), one
    /// surface vertex per [`Preview::pose`] vertex. Rows are converted to
    /// top-down image order and V flipped to match.
    pub fn surface(&self) -> Result<MeshSurface, String> {
        let mut images = vec![RgbaImage {
            width: 1,
            height: 1,
            pixels: vec![255; 4],
        }];
        let mut layers: Vec<((usize, usize), u32)> = Vec::new();
        let mut vertices = Vec::with_capacity(self.body.vertex_count() + self.head.vertex_count());
        let mut repeat = false;
        let all_materials = self.materials();
        for (mi, (model, materials)) in [&self.body, &self.head]
            .into_iter()
            .zip(&all_materials)
            .enumerate()
        {
            for (shape, &material) in model.pack.shapes.iter().zip(materials) {
                let shader = &model.dmb.shaders[material];
                let name = model.dmb.shader_name(material).unwrap_or("");
                let layer = match shader.base_texture {
                    None => 0,
                    Some(t) => match layers.iter().find(|(k, _)| *k == (mi, t)) {
                        Some((_, l)) => *l,
                        None => {
                            let tex = &model.dmb.textures[t];
                            let mut pixels = model
                                .dmb
                                .texture_rgba8(t, true)
                                .ok_or("Creation preview texture has no pixels.")?;
                            fill_key_padding(&mut pixels, tex.width, tex.height);
                            images.push(RgbaImage {
                                width: tex.width as u32,
                                height: tex.height as u32,
                                pixels,
                            });
                            let l = images.len() as u32 - 1;
                            layers.push(((mi, t), l));
                            l
                        }
                    },
                };
                let cutoff = if is_card_material(shader.type_word, name) && layer != 0 {
                    CARD_ALPHA_CUTOFF
                } else {
                    0.0
                };
                for v in 0..shape.vertex_count() {
                    let uv = shape.uvs.as_ref().map_or([0.; 2], |u| u[v]);
                    let uv = [uv[0], 1.0 - uv[1]];
                    repeat |= uv.iter().any(|x| !(0.0..=1.0).contains(x));
                    vertices.push(SurfaceVertex {
                        uv,
                        layer,
                        alpha_cutoff: cutoff,
                        alpha_mode: AlphaMode::OPAQUE,
                        opacity: 1.,
                    });
                }
            }
        }
        if vertices.iter().any(|v| v.uv.iter().any(|x| !x.is_finite())) {
            return Err("Creation preview UV is not finite.".into());
        }
        Ok(MeshSurface {
            repeat,
            vertices,
            images,
        })
    }

    /// Baked camera `cam` (0 or 1) at `t` (wrapped over the performance).
    pub fn camera(&self, cam: usize, t: f32) -> Result<PreviewCamera, String> {
        let path = self
            .camera_paths
            .get(cam)
            .ok_or("Creation preview camera must be 0 or 1.")?;
        let s = path.sample(wrap(t, self.performance_length()));
        let pose = CameraPose::from_sample(&s)
            .ok_or("Creation preview camera sample is not 4×4.")?
            .orthonormalized();
        let forward = pose.forward();
        let camera = PreviewCamera {
            eye: pose.eye.map(|v| v * PREVIEW_TO_ENGINE),
            forward,
            up: pose.up,
            fov_y: self.camera_fov[cam].to_radians(),
        };
        if camera
            .eye
            .iter()
            .chain(&camera.forward)
            .chain(&camera.up)
            .any(|v| !v.is_finite())
            || (dot(forward, forward) - 1.0).abs() > 1e-3
        {
            return Err("Creation preview camera is degenerate.".into());
        }
        Ok(camera)
    }
}

/// The atlases fill unused space with pure green `(0, 255, 0)`; filtering
/// and mipmaps would bleed it into island edges. Replace every key pixel
/// with the colour (and alpha) of its nearest non-key pixel (breadth-first
/// from all islands, so linear in the image size).
pub fn fill_key_padding(pixels: &mut [u8], width: usize, height: usize) {
    if pixels.len() != width * height * 4 {
        return;
    }
    let key = |p: &[u8]| p[0] == 0 && p[1] == 255 && p[2] == 0;
    let mut done: Vec<bool> = pixels.as_chunks::<4>().0.iter().map(|p| !key(p)).collect();
    if done.iter().all(|d| *d) || !done.iter().any(|d| *d) {
        return;
    }
    let mut queue: std::collections::VecDeque<usize> =
        (0..done.len()).filter(|&i| done[i]).collect();
    while let Some(i) = queue.pop_front() {
        let (x, y) = (i % width, i / width);
        let neighbours = [
            (x > 0).then(|| i - 1),
            (x + 1 < width).then(|| i + 1),
            (y > 0).then(|| i - width),
            (y + 1 < height).then(|| i + width),
        ];
        for n in neighbours.into_iter().flatten() {
            if !done[n] {
                done[n] = true;
                pixels.copy_within(i * 4..i * 4 + 4, n * 4);
                queue.push_back(n);
            }
        }
    }
}

/// Hair-type materials and the eyelash/ear-hair cards carry real coverage
/// in their texture alpha; everything else is opaque.
fn is_card_material(type_word: u32, name: &str) -> bool {
    type_word == 0x000F_0005 || name.starts_with("eyelashes") || name.starts_with("earHair")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(race: usize) -> RaceCache {
        let files = Slot::all()
            .into_iter()
            .map(|s| {
                let mut b = match s {
                    Slot::BodyDmb | Slot::HeadDmb(_) => b"DMB\0".to_vec(),
                    Slot::BodyDmp | Slot::HeadDmp(_) => {
                        let mut b = vec![0u8; 0x40];
                        b.extend(sqle::MAGIC);
                        b
                    }
                    Slot::SoundTimeline => oc::MAGIC.to_vec(),
                    Slot::SoundBank => {
                        let mut b = b"rthu".to_vec();
                        b.extend(0x101u32.to_le_bytes());
                        b.resize(0x20, 0);
                        b
                    }
                    _ => sqle::MAGIC.to_vec(),
                };
                b.extend(s.index().to_le_bytes());
                b
            })
            .collect();
        RaceCache { race, files }
    }

    #[test]
    fn creation_preview_cache_round_trips_and_rejects_tampering() {
        let cache = fixture(3);
        let bytes = cache.encode().unwrap();
        assert_eq!(RaceCache::decode(&bytes).unwrap(), cache);
        assert_eq!(Slot::all().len(), 42);
        for at in [0, 9, 14, 22, 26, 31, bytes.len() / 2, bytes.len() - 1] {
            let mut bad = bytes.clone();
            bad[at] ^= 1;
            assert!(RaceCache::decode(&bad).is_err(), "byte {at}");
        }
        assert!(RaceCache::decode(&bytes[..bytes.len() - 1]).is_err());
        // A re-checksummed file with another race's IDs is not canonical.
        let mut other = bytes.clone();
        other[20..24].copy_from_slice(&4u32.to_le_bytes());
        let n = other.len() - 8;
        let sum = fingerprint(&other[..n]).to_le_bytes();
        other[n..].copy_from_slice(&sum);
        assert!(RaceCache::decode(&other).is_err());
        let mut short = cache.clone();
        short.files.pop();
        assert!(short.encode().is_err());
        let mut wrong = cache.clone();
        wrong.files[0][0] = b'X';
        assert!(wrong.encode().is_err());
        let mut race = cache;
        race.race = 8;
        assert!(race.encode().is_err());
        assert!(Preview::new(fixture(0), 0, 0).is_err());
    }

    #[test]
    fn creation_preview_tables_and_wrapping() {
        let ids = PreviewIds::new(0).unwrap();
        assert_eq!(Slot::BodyDmp.file_id(&ids), 31187);
        assert_eq!(Slot::HeadDmb(7).file_id(&ids), 31202);
        assert_eq!(Slot::CameraPath(1).file_id(&ids), 31499);
        assert_eq!(Slot::FaceIdle(7).file_id(&ids), 31553);
        assert_eq!(Slot::SoundBank.file_id(&ids), 31736);
        assert_eq!(file_name(7), "race7.preview");
        assert_eq!(FACE_SCALE[0][3], 0.96);
        assert_eq!(FACE_SCALE[0][4..7], [1.04; 3]);
        assert_eq!(FACE_SCALE[3].iter().filter(|s| **s < 1.0).count(), 4);
        assert_eq!(wrap(10.5, 10.0), 0.5);
        assert!((wrap(-0.5, 10.0) - 9.5).abs() < 1e-6);
        assert_eq!(wrap(f32::NAN, 10.0), 0.0);
        assert!(is_card_material(0x000F_0005, "hairCHG1MT"));
        assert!(is_card_material(0x000F_0001, "eyelashesCHG2MT"));
        assert!(!is_card_material(0x000F_0002, "faceCHG1MT"));
        // 3×1: key pixels take their nearest island's colour and alpha.
        let mut px = vec![0, 255, 0, 9, 10, 20, 30, 40, 0, 255, 0, 9];
        fill_key_padding(&mut px, 3, 1);
        assert_eq!(px, [10, 20, 30, 40].repeat(3));
        let mut all_key = [0, 255, 0, 1].repeat(2);
        fill_key_padding(&mut all_key, 2, 1);
        assert_eq!(all_key, [0, 255, 0, 1].repeat(2));
    }

    /// re696: the face scale is the original's table and scales the body
    /// only, about the hips' ground point; the head is never rescaled.
    #[test]
    fn face_scale_is_the_original_table_and_scales_the_body_only() {
        assert_eq!(
            FACE_SCALE,
            [
                [1.0, 1.0, 1.0, 0.96, 1.04, 1.04, 1.04, 1.0],
                [0.96, 1.0, 1.0, 0.96, 1.0, 1.0, 1.0, 0.96],
                [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.96, 1.0],
                [0.96, 0.96, 1.0, 0.96, 0.96, 1.0, 1.0, 1.0],
                [1.0; 8],
                [1.0; 8],
                [1.0; 8],
                [1.0; 8],
            ]
        );
        // Both default (face 0) female performers are scaled; no male one is.
        assert_eq!(
            FACE_SCALE.map(|r| r[0]),
            [1.0, 0.96, 1.0, 0.96, 1.0, 1.0, 1.0, 1.0]
        );
        let root = [3.0, 9.0, -2.0];
        let place = Placement::new(root, 0.96);
        let close = |a: [f32; 3], b: [f32; 3]| a.iter().zip(&b).all(|(x, y)| (x - y).abs() < 1e-6);
        // Ground under the hips stays put; heights shrink; x/z offsets scale.
        assert!(close(place.body([3.0, 0.0, -2.0]), [0.3, 0.0, -0.2]));
        assert!(close(place.body([3.0, 10.0, -2.0]), [0.3, 0.96, -0.2]));
        assert!(close(
            place.body([4.0, 0.0, -2.0]),
            [0.3 + 0.096, 0.0, -0.2]
        ));
        // The head only changes units, whatever the scale.
        assert!(close(place.head([3.0, 13.0, -2.0]), [0.3, 1.3, -0.2]));
        let unit = Placement::new(root, 1.0);
        for p in [[3.0, 13.0, -2.0], [-1.0, 4.0, 7.0]] {
            assert!(close(unit.body(p), unit.head(p)));
        }
    }

    /// World position of body bone `body_bone` and head bone 0 in engine
    /// units, placed exactly as [`Preview::pose`] places their vertices.
    fn neck_and_head_root(p: &Preview, t: f32, mode: Mode, body_bone: usize) -> [[f32; 3]; 2] {
        let (bf, ff) = p.frames(t, mode);
        let place = Placement::new(p.body_root(&bf), p.scale());
        let bw = dancer::world_matrices(&p.body.pack.skeleton, Some(&bf)).unwrap();
        let hw = dancer::world_matrices(&p.head.pack.skeleton, Some(&ff)).unwrap();
        [
            place.body(dancer::translation(&bw[body_bone])),
            place.head(dancer::translation(&hw[0])),
        ]
    }

    /// Owned-data proof of re696 (Hume F and Elvaan F heads sank into the
    /// neck): for every race and face, the head's root joint meets the body
    /// joint it continues (spine bone 3) through both performances, and
    /// every scaled face's head is authored at its table scale.
    #[test]
    fn owned_every_face_head_meets_its_scaled_body() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let source = dancer::Source::open(Path::new(&root)).unwrap();
        for (race, scales) in FACE_SCALE.iter().enumerate() {
            let cache = bake(&source, race).unwrap();
            let mut preview = Preview::new(cache.clone(), 0, 0).unwrap();
            // The unscaled reference head of this race (its first face at 1.0).
            let unscaled = scales.iter().position(|&s| s == 1.0).unwrap() as u32;
            let rest_root = |face: u32| {
                let pack = formats::dmp::parse_pack(cache.file(Slot::HeadDmp(face))).unwrap();
                pack.skeleton.bones[0].translation[1]
            };
            for face in 0..FACES {
                preview.set_face(face).unwrap();
                let s = preview.scale();
                let ratio = rest_root(face) / rest_root(unscaled);
                assert!(
                    (ratio - s).abs() < 2e-3,
                    "race {race} face {face}: head authored at {ratio}, table {s}"
                );
                let mut worst = 0f32;
                for (mode, span) in [
                    (Mode::Performance, preview.performance_length()),
                    (Mode::Idle, preview.idle_lengths().0),
                ] {
                    for i in 0..24 {
                        let [neck, head] =
                            neck_and_head_root(&preview, span * i as f32 / 24.0, mode, 3);
                        worst = worst.max(dot(sub(neck, head), sub(neck, head)).sqrt());
                    }
                }
                // Before re696 Hume F and Elvaan F face 0 were 4.8 and 5.7 cm off.
                assert!(worst < 0.02, "race {race} face {face}: head {worst} m off");
            }
        }
    }

    /// Owned-data proof; runs only with FFXI_DATA_DIR set.
    #[test]
    fn owned_hume_m_preview_poses_on_its_track_and_camera() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let source = dancer::Source::open(Path::new(&root)).unwrap();
        let cache = bake(&source, 0).unwrap();
        assert_eq!(RaceCache::decode(&cache.encode().unwrap()).unwrap(), cache);
        let mut preview = Preview::new(cache, 0, 0).unwrap();
        assert!((preview.performance_length() - 79.533).abs() < 1e-2);
        let root = preview.root(0.0, Mode::Performance);
        assert!((root[0] - 0.91).abs() < 0.02 && (root[2] + 2.54).abs() < 0.02);
        let mesh = preview.pose(0.0, Mode::Performance).unwrap();
        let b = mesh.bounds().unwrap();
        assert!(b.min[1].abs() < 0.04, "feet {:?}", b.min);
        assert!((b.max[1] - 1.75).abs() < 0.25, "top {:?}", b.max);
        let c = b.center();
        assert!((c[0] - root[0]).abs() < 0.3 && (c[2] - root[2]).abs() < 0.3);
        let cam = preview.camera(0, 0.0).unwrap();
        let d = sub(root, cam.eye);
        assert!((dot(d, d).sqrt() - 6.25).abs() < 0.05, "{:?}", cam.eye);
        assert!(dot(normalize(d).unwrap(), cam.forward) > 0.99);
        assert!(dot(cam.forward, cam.up).abs() < 1e-5);
        assert!((cam.fov_y.to_degrees() - 37.85).abs() < 0.01);
        // Fixed topology across time and modes; a looped time is the same pose.
        let later = preview.pose(30.0, Mode::Performance).unwrap();
        assert_eq!(later.indices, mesh.indices);
        let looped = preview
            .pose(preview.performance_length(), Mode::Performance)
            .unwrap();
        assert_eq!(looped, mesh);
        let idle = preview.pose(1.0, Mode::Idle).unwrap();
        assert_eq!(idle.vertices.len(), mesh.vertices.len());
        // Surface: one vertex per mesh vertex; hair swaps textures only.
        let s1 = preview.surface().unwrap();
        assert_eq!(s1.vertices.len(), mesh.vertices.len());
        preview.set_hair(1).unwrap();
        let s2 = preview.surface().unwrap();
        assert_eq!(s2.vertices.len(), s1.vertices.len());
        assert_ne!(s1.images, s2.images);
        preview.set_face(3).unwrap();
        assert_eq!(preview.scale(), 0.96);
        assert_eq!(preview.performance_frame(1.0), 30);
        // Foley: the first event fires at its frame, positionally.
        let first = preview.sound_timeline().tracks[0].events[0];
        let due = preview.sound_events(Some(first.frame - 1), first.frame);
        assert_eq!(first.frame, 345);
        assert_eq!(due[0].name, first.sound_name().unwrap());
        assert!(due[0].positional);
    }

    /// Owned-data proof of the material and per-face rules.
    #[test]
    fn owned_material_colours_palette_and_sidedness() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let source = dancer::Source::open(Path::new(&root)).unwrap();
        let mut hume = Preview::new(bake(&source, 0).unwrap(), 0, 1).unwrap();
        let parts = hume.parts();
        let hair = parts.iter().find(|p| p.material == "hairCHG2MT").unwrap();
        assert!(hair.double_sided);
        assert_eq!(hair.color, [0.625, 0.525, 0.45]);
        assert_eq!(parts.iter().filter(|p| p.double_sided).count(), 1);
        let mesh = hume.pose(0.0, Mode::Performance).unwrap();
        assert_eq!(mesh.vertices[hair.vertices.start].color, hair.color);
        let single: usize = hume
            .body
            .triangles
            .iter()
            .chain(&hume.head.triangles)
            .map(Vec::len)
            .sum();
        let hair_shape = parts
            .iter()
            .position(|p| p.material == "hairCHG2MT")
            .unwrap()
            - hume.body.pack.shapes.len();
        assert_eq!(
            mesh.indices.len(),
            3 * (single + hume.head.triangles[hair_shape].len())
        );
        // Mouth: palette-expanded, warm red-brown rather than grey.
        let mouth = parts.iter().find(|p| p.material == "mouthMT").unwrap();
        let surface = hume.surface().unwrap();
        let layer = surface.vertices[mouth.vertices.start].layer as usize;
        let img = &surface.images[layer];
        let (mut r, mut b) = (0u64, 0u64);
        for px in img.pixels.as_chunks::<4>().0 {
            r += px[0] as u64;
            b += px[2] as u64;
        }
        assert!(r > b + b / 4, "mouth r={r} b={b}");
        assert!(img.pixels.as_chunks::<4>().0.iter().any(|p| p[0] != p[1]));
        // Second variant is a no-op on the Hume M body (only CHG1 there).
        hume.set_face(5).unwrap();
        assert_eq!(hume.body_variant(), 1);
        assert!(hume
            .parts()
            .iter()
            .filter(|p| !p.head)
            .all(|p| p.material.contains("CHG1")));
        // Hume F face 5 → body CHG3, face 6 → CHG2; hair leaves the body alone.
        let mut hume_f = Preview::new(bake(&source, 1).unwrap(), 5, 1).unwrap();
        let body: Vec<_> = hume_f.parts().into_iter().filter(|p| !p.head).collect();
        assert!(body.iter().all(|p| p.material.contains("CHG3")), "{body:?}");
        hume_f.set_face(6).unwrap();
        assert!(hume_f
            .parts()
            .iter()
            .filter(|p| !p.head)
            .all(|p| p.material.contains("CHG2")));
        hume_f.set_face(0).unwrap();
        assert!(hume_f
            .parts()
            .iter()
            .filter(|p| !p.head)
            .all(|p| p.material.contains("CHG1")));
        // Mithra hair is single-sided on every face.
        let mut mithra = Preview::new(bake(&source, 6).unwrap(), 0, 0).unwrap();
        for face in 0..FACES {
            mithra.set_face(face).unwrap();
            assert!(
                mithra.parts().iter().all(|p| !p.double_sided),
                "face {face}"
            );
        }
    }
}
