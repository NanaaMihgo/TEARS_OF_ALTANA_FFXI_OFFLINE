//! Stage S3v: the particle simulation of the job and gathering emote
//! generators (SPEC-effects §1-§9; SPEC-emotes-3 §1-§3).
//!
//! A type-5 generator is an emitter: while it runs (its launch's D ticks,
//! 1 when 0) it emits batches of `(flags & 0x1FF) + 1` particles every
//! `1 + F + random(0…R−1)` ticks (the first on its first tick); with flag
//! bit 10, or a particle life of 0, it keeps one particle alive instead.
//! Each particle runs the generator's create/init list once (section 1),
//! its update list every tick (section 2) and its death list when its life
//! runs out (section 3), over a 64-word register file addressed by the
//! command header's bits 13-18. The emitter list (section 0) follows the
//! anchor (op 0x11), rewrites the spawn position from curves (0x0B-0x0D)
//! and spins the generator frame (0x0E-0x10).
//!
//! Names inside the commands (curves, child generators, models, quad sets)
//! are resolved at bake with the client's folder-scoped lookup and stored
//! as indices: a curve or generator argument word holds `index + 1` (0 =
//! none). Random numbers come from one deterministic generator seeded per
//! emote start, so every run of the same emote is identical.
//!
//! Coordinates are the source's (Y down). The simulation works in a world
//! frame given per tick as the actor's world matrix in source coordinates
//! times its bone frames; particles of world-space emission (flag bit 26)
//! or with the bone copy (flag bit 23) keep the generator frame of their
//! birth, every other particle follows its generator's frame.
//!
//! Stage S3w (SPEC-effects-2): kind-0x1D particles draw their type-0x25
//! morph mesh, its targets blended with the particle's weights normalised
//! to sum 1; routine op 0x3F hands every live particle of one generator
//! over to one batch of another born at its place; the anchor word's bits
//! 20-27 scale positions and sizes by the actor's size (payload
//! +0x10/+0x14 factors); a particle dies when less than one tick of life
//! remains; ops 0x69/0x8F/0x90 tint by the zone light and init 0x42 casts
//! its ground ray against the zone collision, both doing nothing without a
//! zone.
//!
//! A single-file generator (flag bit 29) emits one particle a batch; a
//! sprite one with init 0x56 draws its closed-form quad cluster
//! (`cluster`). Not simulated (kept as data, drawn without them): the
//! point-list term of such a cluster, occlusion tests (update 0x53 treats
//! every particle as visible off the weather). Init op 0x55's
//! environment map is drawn (`ops_i`). Sounds (kind 0x3D) are played by
//! the routine's cue path (`Routine::cues`).
use crate::original_emote_effect::{evaluate, placement, rigid};
use engine::world_effect::{EffectBlend, WorldEffectLayer};
use glam::{Mat3, Mat4, Quat, Vec3};
use std::f32::consts::{PI, TAU};

/// Bounds on the cached particle data.
pub const MAX_VISUALS: usize = 192;
pub mod cast_checkpoint;
pub mod cluster;
pub mod event_mmb;
mod ops_a;
mod ops_b;
pub(crate) mod ops_c;
pub(crate) mod ops_d;
pub(crate) mod ops_e;
pub(crate) mod ops_g;
pub(crate) mod ops_h;
mod ops_k;
pub mod parity;
pub use ops_g::{SoundDistance, SoundLevel, SoundRange};
mod ops_f;
pub(crate) mod ops_i;
pub mod ops_j;
mod scene;
pub mod screen;
pub use ops_b::ParticleLight;
pub use ops_i::Environment;
pub use scene::{SceneDistanceHistory, SceneModelExtent};
#[cfg(test)]
mod scene_emission_tests;
#[cfg(test)]
mod transfer_tests;
pub mod weather;
pub const MAX_CURVES: usize = 768;
pub const MAX_GENERATORS: usize = 384;
/// ENGINE-AUTHORED sanity bound on a generator's actor-size scale factors
/// (payload +0x10 / +0x14). Was 4; the owned job-ability effect file
/// 4412 + 238 (Enmity Douse) carries a particle factor of 5, so the bound
/// is 16: still a bound, not a value the files define.
pub const MAX_SCALE_FACTOR: f32 = 16.;
pub const MAX_OPS: usize = 48;
pub const MAX_ARGS: usize = 16;
pub const MAX_FRAMES: usize = 64;
pub const MAX_LAUNCHES: usize = 96;
pub const MAX_VISUAL_TRIANGLES: usize = 8192;
/// Stage S3w: morph-mesh targets (four weight curves, ops 0x1E-0x21).
pub const MAX_MORPH_TARGETS: usize = 4;
/// Stage S3w: routine op 0x3F hand-offs per routine.
pub const MAX_HANDOFFS: usize = 8;
/// Words in a particle's register file (header bits 13-18).
pub const REGISTERS: usize = 64;
/// Simulation caps (never reached by the owned data).
pub const MAX_PARTICLES: usize = 4096;
pub const MAX_INSTANCES: usize = 1024;

/// Particle kinds (create op byte +0x21).
pub const KIND_MESH: [u8; 3] = [0x0b, 0x0c, 0x1f];
pub const KIND_SPRITE: [u8; 2] = [0x0e, 0x21];
pub const KIND_MORPH: u8 = 0x1d;
pub const KIND_RING: u8 = 0x24;
pub const KIND_SOUND: u8 = 0x3d;
/// Native null subtype: lifetime/update work without geometry.
pub const KIND_NULL: u8 = 0x57;
/// re738: the lens-flare particle class (class 0x0C).
pub const KIND_FLARE: u8 = 0x39;
/// The point-light particle (class 0x0B): no visual, a light (`ops_b`).
pub const KIND_LIGHT: u8 = 0x47;
pub const FLAG_DISTORTION: u32 = 1 << 20;

/// Create-flag bits (SPEC-effects §3.1).
pub const FLAG_BILLBOARD: u32 = 1;
/// Stage S3x: the scale is applied after the rotation (S·R, along the
/// frame's axes) instead of before it (R·S, mesh-local axes).
pub const FLAG_SCALE_AFTER: u32 = 1 << 1;
/// Stage S3x: the Euler rotation turns about x first (Rz·Ry·Rx) instead of
/// z first (Rx·Ry·Rz).
pub const FLAG_X_FIRST: u32 = 1 << 9;
pub const FLAG_DEPTH_WRITE: u32 = 1 << 12;
pub const FLAG_BONE_COPY: u32 = 1 << 23;
pub const FLAG_WORLD: u32 = 1 << 26;
/// Generator-flag bits.
pub const GEN_KEEP_ONE: u32 = 1 << 10;
pub const GEN_SINGLE_FILE: u32 = 1 << 29;

/// What a cached visual draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VisualKind {
    /// A type-0x1F model (every textured group).
    Mesh = 0,
    /// A type-0x21 quad set; each group is one flip-book frame.
    Sprite = 1,
    /// The disc of a kind-0x24 particle from its op 0x3A parameters.
    Ring = 2,
    /// Stage S3w: a type-0x25 morph mesh of a kind-0x1D particle; its
    /// targets blend on the CPU with the particle's weights.
    Morph = 3,
    /// Native particle-to-MMB stages, raw source RGBA normalized by255.
    MmbTextured = 4,
    MmbUntextured = 5,
    /// An event-presented MMB model resolved without the owned MMB
    /// calibration (packaged runtime re-resolution of a baked program). It
    /// only reserves the visual's index so the runtime program set equals
    /// the baked one; it has no geometry, is never drawn and can never be
    /// encoded into a cache (it has no wire value).
    MmbUnbaked = 6,
    /// re738: a kind-0x39 lens flare or glare (lf01-lf31, the moon halo
    /// kas1): its flare-form type-0x21 quad set, one frame; each vertex's
    /// position is (x, y, t) with the group's line parameter t in z, its
    /// colour and alpha are the stored bytes / 255. Drawn in screen space
    /// along the sun or moon line (SPEC-weather-census-re734 §1).
    Flare = 7,
}
impl VisualKind {
    pub(crate) fn decode(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Mesh),
            1 => Some(Self::Sprite),
            2 => Some(Self::Ring),
            3 => Some(Self::Morph),
            4 => Some(Self::MmbTextured),
            5 => Some(Self::MmbUntextured),
            7 => Some(Self::Flare),
            _ => None,
        }
    }
    pub fn is_mmb(self) -> bool {
        matches!(self, Self::MmbTextured | Self::MmbUntextured)
    }
    pub fn is_mesh(self) -> bool {
        self == Self::Mesh || self.is_mmb()
    }
}

/// Original ordered MMB section identity; material0000/8000 is preserved but
/// not interpreted as landscape opacity by the particle adapter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MmbSection {
    pub piece: u16,
    pub model: u16,
    pub start: u32,
    pub end: u32,
    pub material: u16,
    pub texture: [u8; 16],
}

/// re804: one layer per distinct content in the process. The effect caches
/// hold one visual per action and race, so the same particle mesh and
/// images were decoded many times over (about 1.1 GB of the 1.3 GB of
/// visuals in `actions.effects` and its extra cache repeat an earlier
/// one). A layer whose encoded bytes and decoded value equal one still held
/// shares it; the table keeps only weak handles, so a layer no cache holds
/// any more is freed.
pub(crate) fn intern_layer(
    encoded: &[u8],
    layer: WorldEffectLayer,
) -> std::sync::Arc<WorldEffectLayer> {
    use std::hash::{Hash, Hasher};
    use std::sync::{Arc, Mutex, Weak};
    type Table = std::collections::HashMap<(u64, usize), Vec<Weak<WorldEffectLayer>>>;
    static TABLE: Mutex<Option<Table>> = Mutex::new(None);
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    encoded.hash(&mut hasher);
    let key = (hasher.finish(), encoded.len());
    let mut table = TABLE.lock().unwrap_or_else(|e| e.into_inner());
    let table = table.get_or_insert_with(Default::default);
    let held = table.entry(key).or_default();
    held.retain(|w| w.strong_count() > 0);
    if let Some(shared) = held
        .iter()
        .filter_map(Weak::upgrade)
        .find(|shared| **shared == layer)
    {
        return shared;
    }
    let layer = Arc::new(layer);
    held.push(Arc::downgrade(&layer));
    // Keep the table from growing with freed entries.
    if table.len() > 65_536 {
        table.retain(|_, held| {
            held.retain(|w| w.strong_count() > 0);
            !held.is_empty()
        });
    }
    layer
}

/// One cached drawable: its source name, kind, the first vertex of each
/// frame (and the end) and the geometry with its images in source
/// coordinates (Y down), unlit, blended per vertex.
#[derive(Clone, Debug, PartialEq)]
pub struct Visual {
    pub(crate) name: [u8; 4],
    pub(crate) kind: VisualKind,
    pub(crate) frames: Vec<u32>,
    /// re804: shared by every visual of the process with the same layer
    /// ([`intern_layer`]), and read from its cache file when first used.
    pub(crate) layer: crate::held::Held<WorldEffectLayer>,
    /// Stage S3w: a morph mesh's targets, each the position of every layer
    /// vertex (empty for every other kind).
    pub(crate) targets: Vec<Vec<[f32; 3]>>,
    pub(crate) mmb_sections: Vec<MmbSection>,
}
impl Visual {
    pub fn name(&self) -> [u8; 4] {
        self.name
    }
    pub fn kind(&self) -> VisualKind {
        self.kind
    }
    pub fn layer(&self) -> &WorldEffectLayer {
        &self.layer
    }
    pub fn mmb_sections(&self) -> &[MmbSection] {
        &self.mmb_sections
    }
    /// Number of flip-book frames.
    pub fn frame_count(&self) -> usize {
        self.frames.len() - 1
    }
    /// Stage S3w: the morph targets (vertex positions per target).
    pub fn targets(&self) -> &[Vec<[f32; 3]>] {
        &self.targets
    }
    /// Stage S3w: the layer's vertex positions blended with `weights`
    /// (one per target, already normalised).
    pub fn blend(&self, weights: &[f32; MAX_MORPH_TARGETS]) -> Vec<[f32; 3]> {
        let n = self.layer.mesh.vertices.len();
        (0..n)
            .map(|i| {
                let mut v = Vec3::ZERO;
                for (target, w) in self.targets.iter().zip(weights) {
                    v += Vec3::from(target[i]) * *w;
                }
                v.to_array()
            })
            .collect()
    }
    /// Vertex range of a frame (the last one past the end).
    pub fn frame(&self, frame: usize) -> std::ops::Range<usize> {
        let f = frame.min(self.frame_count() - 1);
        self.frames[f] as usize..self.frames[f + 1] as usize
    }
    /// The never-drawn index reservation of [`VisualKind::MmbUnbaked`].
    pub(crate) fn unbaked_mmb(name: [u8; 4]) -> Self {
        Self {
            name,
            kind: VisualKind::MmbUnbaked,
            frames: vec![0],
            layer: crate::held::Held::new(WorldEffectLayer {
                mesh: engine::mesh::MeshData::new(),
                surface: engine::surface::MeshSurface {
                    repeat: true,
                    vertices: Vec::new(),
                    images: Vec::new(),
                },
                opacity: Vec::new(),
                tint: [1.; 4],
                blend: EffectBlend::Alpha,
                unlit: true,
                fog: true,
                billboard: None,
                animation: Default::default(),
            }),
            targets: Vec::new(),
            mmb_sections: Vec::new(),
        }
    }
    pub(crate) fn validate(&self) -> Result<(), String> {
        if self.kind == VisualKind::MmbUnbaked {
            return if *self == Self::unbaked_mmb(self.name) {
                Ok(())
            } else {
                Err("Invalid unbaked MMB index reservation".into())
            };
        }
        // Checked as its file was read, with everything below.
        if self.layer.in_file() {
            return Ok(());
        }
        let l = &self.layer;
        l.validate()?;
        let n = l.mesh.vertices.len() as u32;
        if l.blend != EffectBlend::Alpha
            || !l.unlit
            || !l.fog && !self.kind.is_mmb()
            || l.billboard.is_some()
            || !l.animation.is_static()
            || l.tint != [1.; 4]
            || l.surface.images.is_empty()
            || l.surface.images.len() > 8
            || l.mesh.indices.len() > MAX_VISUAL_TRIANGLES * 3
            || l.mesh.indices.len() != l.mesh.vertices.len()
            || !(2..=MAX_FRAMES + 1).contains(&self.frames.len())
            || self.frames[0] != 0
            || *self.frames.last().unwrap() != n
            || self
                .frames
                .windows(2)
                .any(|w| w[0] >= w[1] || w[1] % 3 != 0)
            || (self.kind != VisualKind::Sprite && self.frames.len() != 2)
            || (self.kind == VisualKind::Morph)
                != (1..=MAX_MORPH_TARGETS).contains(&self.targets.len())
            || self.targets.iter().any(|t| {
                t.len() != n as usize || t.iter().flatten().any(|v| !v.is_finite() || v.abs() > 1e3)
            })
        {
            return Err("Invalid original emote particle visual".into());
        }
        if self.kind.is_mmb() {
            let mut end = 0;
            let mut previous = None;
            if self.mmb_sections.is_empty() || self.mmb_sections.len() > 64 * 50 {
                return Err("Invalid MMB section census".into());
            }
            for s in &self.mmb_sections {
                if s.start != end
                    || s.end < s.start
                    || s.end > n
                    || s.end % 3 != 0
                    || s.piece >= 64
                    || s.model >= 50
                    || !matches!(s.material, 0 | 0x8000)
                    || (s.texture == [b' '; 16]) != (self.kind == VisualKind::MmbUntextured)
                    || previous.is_some_and(|(p, m)| {
                        s.piece < p
                            || s.piece == p && s.model != m + 1
                            || s.piece > p && s.model != 0
                    })
                    || previous.is_none() && s.model != 0
                {
                    return Err("Invalid ordered MMB material sections".into());
                }
                end = s.end;
                previous = Some((s.piece, s.model));
            }
            if end != n
                || l.mesh
                    .vertices
                    .iter()
                    .any(|v| v.color.iter().any(|c| !(0. ..=1.).contains(c)))
                || l.surface.vertices.iter().any(|v| {
                    v.alpha_mode != engine::surface::AlphaMode::BLEND || v.alpha_cutoff != 0.
                })
                || !l.surface.repeat
            {
                return Err("Invalid normalized MMB particle material".into());
            }
        } else if !self.mmb_sections.is_empty() {
            return Err("Non-MMB visual has MMB section metadata".into());
        }
        Ok(())
    }
}

/// A semantic point of the body: index, bone, offset and rotation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub(crate) index: u8,
    pub(crate) bone: u16,
    pub(crate) offset: [f32; 3],
    pub(crate) rotation: [f32; 3],
}
impl Point {
    /// Explicit fallback for bodies whose semantic table is not cached. This
    /// preserves the actor endpoint without borrowing another body's bone IDs.
    pub fn root_table() -> Vec<Self> {
        (0..128)
            .map(|index| Self {
                index,
                bone: 0,
                offset: [0.; 3],
                rotation: [0.; 3],
            })
            .collect()
    }
    /// Transport 48 captured positions through an actor-local translation
    /// palette. The synthetic bones do not represent full point frames.
    pub fn position_only_table() -> Vec<Self> {
        (0..128)
            .map(|index| Self {
                index,
                bone: if index < 48 { u16::from(index) } else { 0 },
                offset: [0.; 3],
                rotation: [0.; 3],
            })
            .collect()
    }
    pub fn index(&self) -> u8 {
        self.index
    }
    pub fn bone(&self) -> u16 {
        self.bone
    }
    /// Points 0x30-0x35 are special positions; read as the actor's own
    /// ground origin (0x30 is the ground below the actor; 0x31-0x35 are
    /// UNKNOWN in SPEC-effects §8 and drawn there too).
    pub fn special(&self) -> bool {
        (0x30..=0x35).contains(&self.index)
    }
    /// The point's frame from its bone's source frame: rigid bone frame,
    /// offset scaled with the bone, the point's rotation.
    pub fn frame(&self, bone: Mat4) -> Mat4 {
        if self.special() {
            return Mat4::IDENTITY;
        }
        rigid(bone * Mat4::from_translation(Vec3::from(self.offset)))
            * placement([0.; 3], self.rotation, [1.; 3])
    }
    /// The point's position from its bone's source frame.
    pub fn position(&self, bone: Mat4) -> Vec3 {
        if self.special() {
            return Vec3::ZERO;
        }
        (bone * Mat4::from_translation(Vec3::from(self.offset))).transform_point3(Vec3::ZERO)
    }
    fn valid(&self, bones: usize) -> bool {
        self.index < 0x80
            && !(0x36..=0x3c).contains(&self.index)
            && (!self.special()
                || (self.bone == 0 && self.offset == [0.; 3] && self.rotation == [0.; 3]))
            && usize::from(self.bone) < bones
            && self
                .offset
                .iter()
                .chain(&self.rotation)
                .all(|v| v.is_finite() && v.abs() < 16.)
    }
}

/// re708 (SPEC-battle-fx §5): the world position of the special point
/// `index` 0x31/0x32 of an actor drawn at `world` with `bones`: of its
/// chest-ring points 13..=20 (the hit-effect ring, SPEC-pc-bodies §3.2), the
/// one nearest `other` (the other actor's position). `None` for any other
/// index or a table without the ring.
pub fn hit_point(
    index: u8,
    points: &[Point],
    bones: &[Mat4],
    world: Mat4,
    other: Vec3,
) -> Option<Vec3> {
    if !(0x31..=0x32).contains(&index) {
        return None;
    }
    points
        .get(13..=20)?
        .iter()
        .map(|p| {
            let bone = bones
                .get(usize::from(p.bone))
                .copied()
                .unwrap_or(Mat4::IDENTITY);
            world.transform_point3(p.position(bone))
        })
        .min_by(|a, b| {
            a.distance_squared(other)
                .total_cmp(&b.distance_squared(other))
        })
}

/// One command: opcode, register word index and argument words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Op {
    pub(crate) code: u8,
    pub(crate) reg: u8,
    pub(crate) args: Vec<u32>,
}
impl Op {
    pub fn code(&self) -> u8 {
        self.code
    }
    pub fn reg(&self) -> u8 {
        self.reg
    }
    pub fn args(&self) -> &[u32] {
        &self.args
    }
    fn word(&self, i: usize) -> u32 {
        self.args.get(i).copied().unwrap_or(0)
    }
    fn f(&self, i: usize) -> f32 {
        let v = f32::from_bits(self.word(i));
        if v.is_finite() {
            v
        } else {
            0.
        }
    }
    fn v3(&self, i: usize) -> Vec3 {
        Vec3::new(self.f(i), self.f(i + 1), self.f(i + 2))
    }
    /// The `index + 1` reference in argument word 1 (curves, generators).
    fn reference(&self) -> Option<usize> {
        (self.word(1) as usize).checked_sub(1)
    }
}

/// The section of a command list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Emitter = 0,
    Init = 1,
    Update = 2,
    Death = 3,
}

/// What an argument word of an op refers to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reference {
    None,
    Curve,
    Generator,
}

/// The reference an op of `section` carries in argument word 1.
pub(crate) fn reference(section: Section, code: u8) -> Reference {
    match (section, code) {
        (Section::Emitter, 0x0b..=0x10 | 0x04 | 0x05 | 0x06 | 0x07 | 0x12..=0x14 | 0x17) => {
            Reference::Curve
        }
        (Section::Emitter, 0x08 | 0x09) => Reference::Curve,
        (
            Section::Init,
            0x21..=0x2f
            | 0x33..=0x37
            | 0x60..=0x66
            | 0x68
            | 0x69
            | 0x6c..=0x70
            | 0x7c
            | 0x7d
            | 0x75
            | 0x76
            | 0x78
            | 0x81
            | 0x82
            | 0x84
            | 0x8b
            | 0x8c
            | 0x8d
            | 0x96
            | 0x39
            | 0x50
            | 0x51
            | 0x95
            | 0x97
            // Group D: environment-layer and rate bindings, path curve.
            | 0x54
            | 0x59..=0x5f
            | 0x74
            | 0x77
            | 0x80
            | 0x83
            | 0x85
            // Group H (ops_h).
            | 0x93,
        ) => Reference::Curve,
        (Section::Init, 0x44 | 0x53 | 0x6a | 0x3c) => Reference::Generator,
        (Section::Update, 0x51) | (Section::Death, 0x01 | 0x06) => Reference::Generator,
        _ => Reference::None,
    }
}

/// The ops each section runs; any other op is refused at bake.
pub(crate) fn known(section: Section, code: u8) -> bool {
    match section {
        // 0x16 and 0x5d: the client skips both (no-ops); see ops_a.
        Section::Emitter => matches!(
            code,
            0x0a | 0x11 | 0x0b..=0x10 | 0x17 | 0x5d | 0x04..=0x09 | 0x12..=0x16
        ),
        Section::Init => matches!(
            code,
            0x02 | 0x03
                | 0x06..=0x13
                | 0x16..=0x19
                | 0x1d..=0x2f
                | 0x30
                | 0x31
                | 0x32
                | 0x82
                | 0x33..=0x37
                | 0x3a..=0x48
                | 0x4b
                | 0x4c
                | 0x53
                | 0x55
                | 0x56
                | 0x58
                | 0x60..=0x68
                | 0x69
                | 0x6a
                | 0x6c..=0x70
                | 0x72
                | 0x75
                | 0x76
                | 0x78
                | 0x7c
                | 0x7d
                | 0x81
                | 0x84
                | 0x8b
                | 0x8c
                | 0x8d
                | 0x8f..=0x91
                | 0x96
                // Run by `ops_c` (see that module).
                | 0x1a
                | 0x39
                | 0x49
                | 0x4a
                | 0x4e
                | 0x4f
                | 0x50
                | 0x51
                | 0x57
                | 0x79
                | 0x7a
                | 0x7b
                | 0x87
                | 0x88
                | 0x8a
                | 0x92
                | 0x95
                | 0x97
                | 0x98
                | 0x9b
                | 0x9c
                | 0x9d
                | 0x9e
                // Group D (ops_d).
                | 0x54
                | 0x59..=0x5f
                | 0x74
                | 0x77
                | 0x80
                | 0x83
                | 0x85
                // Group H (ops_h; 0x86 shares 0x45's arm).
                | 0x86
                | 0x89
                | 0x93
                | 0x94
                // Sound particles (ops_g).
                | 0x6b
                // Group F (ops_f).
                | 0x7e
                | 0x7f
        ),
        Section::Update => matches!(
            code,
            0x01..=0x03
                | 0x05
                | 0x06
                | 0x08
                | 0x09
                | 0x0b
                | 0x0c
                | 0x0d..=0x21
                // 0x22 and 0x24 act only on particle classes the engine
                // does not draw differently (see `ops_e`).
                | 0x22
                | 0x24
                | 0x25..=0x29
                | 0x2a
                | 0x2b
                | 0x2c
                | 0x2e
                | 0x2f
                | 0x30
                | 0x31
                | 0x33
                | 0x3c..=0x42
                | 0x44
                | 0x45
                | 0x46
                // The client's interpreter skips 0x47 and 0x65 (other code
                // reads their operands); no-ops here.
                | 0x47
                | 0x48
                | 0x49..=0x4d
                | 0x4e
                | 0x4f
                | 0x50
                | 0x51
                | 0x53
                | 0x55
                | 0x56
                | 0x58
                | 0x59..=0x5c
                | 0x5f
                // 0x60: the screen flash; it needs a camera (the weather's
                // or a path view, ops_j).
                | 0x60
                | 0x61
                | 0x65
                | 0x66
                | 0x67
                | 0x68
                | 0x69
                | 0x6b
                | 0x6c
                | 0x64
                | 0x6d
                | 0x6e
                // Group D (ops_d).
                | 0x34..=0x3b
                | 0x54
                | 0x57
                | 0x5d
                // Group H (ops_h): writes only into update 0x65's data.
                | 0x6a
                // Sound particles (ops_g).
                | 0x43
        ),
        // Death 0x07 is past the client's death table: a no-op.
        Section::Death => matches!(code, 0x01 | 0x02 | 0x04 | 0x05 | 0x06 | 0x07),
    }
}

/// Research only (the `audit_particle_ops` example): whether the bake knows
/// op `code` of `section`, without the per-path admissions `build` adds
/// (weather's update 0x33/0x60 and emitter 0x15, the candidate lightning).
/// Not used by any bake.
pub fn research_known(section: Section, code: u8) -> bool {
    known(section, code)
}

/// Research only (the `audit_particle_ops` example): for the type-5
/// generator `payload` (record tag `tag`) whose ops are all known, the
/// first refusal on each bake path in [`ops_j::BAKE_PATHS`] order (`None`:
/// admitted). Resource checks (MMB models, missing names) are not applied.
/// Not used by any bake.
pub fn research_path_refusals(payload: &[u8], tag: [u8; 4]) -> Result<[Option<String>; 4], String> {
    ops_j::research(payload, tag)
}

/// Research only (the `audit_particle_ops` example): the op codes of the
/// four sections of type-5 generator `payload` in [`Section`] order, read
/// as the generator bake reads them ([`commands`], the leading create op
/// 0x01 of the init section split off). Errors are the bake's structural
/// refusals. Not used by any bake.
pub fn research_program_ops(payload: &[u8]) -> Result<[Vec<u8>; 4], String> {
    let program = formats::effect::parse_type5_program(payload).map_err(|e| e.to_string())?;
    let mut out: [Vec<u8>; 4] = Default::default();
    for (s, section) in program.sections.iter().enumerate() {
        let section = if s == Section::Update as usize {
            ops_e::update_section(section)
        } else {
            section.clone()
        };
        out[s] = commands(&section)?
            .into_iter()
            .map(|(header, _)| header as u8)
            .collect();
    }
    if program.sections[1].commands.first().map(|c| c.opcode()) != Some(1) {
        return Err("no particle".into());
    }
    out[1].remove(0);
    Ok(out)
}

/// Research only (the `audit_particle_ops` example): the create op's kind
/// byte and flags of type-5 generator `payload`. Not used by any bake.
pub fn research_create(payload: &[u8]) -> Result<(u8, u32), String> {
    let program = formats::effect::parse_type5_program(payload).map_err(|e| e.to_string())?;
    let first = program.sections[1]
        .commands
        .first()
        .filter(|c| c.opcode() == 1)
        .ok_or("no particle")?;
    let (c, _) = create(first.data)?;
    Ok((c.kind, c.flags))
}

/// The create op 0x01: particle flags, initial position, kind, life and
/// random extra life.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Create {
    pub(crate) flags: u32,
    pub(crate) position: [f32; 3],
    pub(crate) kind: u8,
    pub(crate) life: i16,
    pub(crate) life_random: i16,
}
impl Create {
    pub fn flags(&self) -> u32 {
        self.flags
    }
    pub fn kind(&self) -> u8 {
        self.kind
    }
    pub fn position(&self) -> [f32; 3] {
        self.position
    }
    pub fn life(&self) -> i16 {
        self.life
    }
    pub fn life_random(&self) -> i16 {
        self.life_random
    }
}

/// One cached generator.
#[derive(Clone, Debug, PartialEq)]
pub struct Generator {
    pub(crate) name: [u8; 4],
    /// Payload +0x00: anchor type, caster point, target point.
    pub(crate) anchor: u32,
    pub(crate) caster: Point,
    pub(crate) target: Point,
    /// Payload +0x66 (fixed) and +0x64 (random) emission interval.
    pub(crate) interval: [i16; 2],
    /// Payload +0x68 generator flags.
    pub(crate) flags: u32,
    /// Stage S3w: payload +0x10 / +0x14, the frame- and particle-scale
    /// factors of the anchor word's actor-size modes (bits 20-23, 24-27).
    pub(crate) scale_factors: [f32; 2],
    pub(crate) create: Create,
    /// The drawn visual; `None` for sounds and morph meshes.
    pub(crate) visual: Option<u16>,
    /// Kind 0x3D: the wave of the referenced SeSep (`None` when it has
    /// none, or its wave is not cached).
    pub(crate) wave: Option<u32>,
    /// Sections 0-3; section 1 without its create op.
    pub(crate) ops: [Vec<Op>; 4],
}
impl Generator {
    /// This local check admits a target-position/heading anchor only when no
    /// initializer reads the synthetic point-bone rotation. Child generators
    /// inherit that rotation, so references to descendants are conservatively
    /// refused here until the complete reachable graph has been checked.
    pub fn supports_position_only_proxy(&self) -> bool {
        self.anchor_type() == 2
            && self.target.index < 48
            && !self.ops[Section::Init as usize]
                .iter()
                .any(|op| op.code == 0x1f && op.word(9) & 1 != 0)
            && [
                Section::Emitter,
                Section::Init,
                Section::Update,
                Section::Death,
            ]
            .into_iter()
            .all(|section| {
                !self.ops[section as usize]
                    .iter()
                    .any(|op| reference(section, op.code) == Reference::Generator)
            })
    }
    pub fn name(&self) -> [u8; 4] {
        self.name
    }
    /// The ring scalar is retained as metadata. Fire's distinct mesh scalar
    /// participates in projected scene-image UVs (not an alpha multiplier).
    pub fn distortion_scalar32(&self) -> Option<f32> {
        ((self.create.kind == KIND_RING && self.create.flags & FLAG_DISTORTION != 0)
            || self.is_fire_mesh32())
        .then(|| {
            self.ops[Section::Init as usize]
                .iter()
                .rev()
                .find(|o| o.code == 0x32)
                .map(|o| o.f(1))
        })
        .flatten()
    }
    pub(crate) fn is_fire_mesh32(&self) -> bool {
        self.name == *b"g005"
            && self.create.kind == 0x0b
            && self.create.flags == 0x0010_0003
            && self.ops[Section::Init as usize]
                .iter()
                .any(|op| op.code == 0x32 && op.args.len() >= 2 && op.word(1) == 0x3dcc_cccd)
    }
    pub fn create(&self) -> &Create {
        &self.create
    }
    pub fn visual(&self) -> Option<usize> {
        self.visual.map(usize::from)
    }
    pub fn wave(&self) -> Option<u32> {
        self.wave
    }
    pub fn anchor_type(&self) -> u8 {
        anchor_type(self.anchor)
    }
    pub fn caster(&self) -> Point {
        self.caster
    }
    pub fn target(&self) -> Point {
        self.target
    }
    pub fn interval(&self) -> [i16; 2] {
        self.interval
    }
    pub fn flags(&self) -> u32 {
        self.flags
    }
    pub fn scale_factors(&self) -> [f32; 2] {
        self.scale_factors
    }
    /// Stage S3w: the frame-scale and particle-scale vectors for an actor
    /// of `size` (SPEC-effects-2 §5.2): mode 0 is off; modes 1-4 (caster)
    /// and 5-8 (target, the caster itself for an emote) scale x and z
    /// (bit 0 of the mode within its group), y (bit 1), or all three
    /// (mode 4/8); each scaled axis is 1 + (size − 1) × k, k = 0 read as 1.
    pub fn size_scales(&self, size: f32) -> (Vec3, Vec3) {
        self.size_scales_between(size, size)
    }
    pub fn size_scales_between(&self, source_size: f32, target_size: f32) -> (Vec3, Vec3) {
        let vector = |mode: u32, k: f32| {
            let k = if k == 0. { 1. } else { k };
            let size = if mode > 4 { target_size } else { source_size };
            let s = 1. + (size - 1.) * k;
            let m = if mode > 4 { mode - 4 } else { mode };
            match m {
                0 => Vec3::ONE,
                4 => Vec3::splat(s),
                m => {
                    let xz = if m & 1 != 0 { s } else { 1. };
                    let y = if m & 2 != 0 { s } else { 1. };
                    Vec3::new(xz, y, xz)
                }
            }
        };
        let frame = (self.anchor >> 20) & 0xf;
        let particle = (self.anchor >> 24) & 0xf;
        let (frame, particle) = if frame > 8 || particle > 8 {
            (0, 0)
        } else {
            (frame, particle)
        };
        (
            vector(frame, self.scale_factors[0]),
            vector(particle, self.scale_factors[1]),
        )
    }
    pub fn ops(&self, section: Section) -> &[Op] {
        &self.ops[section as usize]
    }
    /// Particles per batch.
    pub fn batch(&self) -> u32 {
        if self.flags & GEN_SINGLE_FILE != 0 {
            1
        } else {
            (self.flags & 0x1ff) + 1
        }
    }
    /// The 3F branch this generator selects as FROM: shared when its anchor
    /// is not actor-attached (mode 0, 14, 15 or 20) and it is in single
    /// persistent particle mode (SPEC-action-3f-active-transfer §1).
    pub fn transfer_branch(&self) -> TransferBranch {
        if matches!(self.anchor_type(), 0 | 14 | 15 | 20) && self.keep_one() {
            TransferBranch::Shared
        } else {
            TransferBranch::Clone
        }
    }
    /// re757: whether a launch of this generator keeps one particle alive
    /// (flag bit 10, or a particle life of 0) instead of emitting batches.
    pub fn keeps_one(&self) -> bool {
        self.keep_one()
    }
    fn keep_one(&self) -> bool {
        self.flags & GEN_KEEP_ONE != 0 || self.create.life == 0
    }
    fn single_file(&self) -> bool {
        self.flags & GEN_SINGLE_FILE != 0
    }
    fn valid_with_lightning(
        &self,
        visuals: &[Visual],
        curves: usize,
        generators: usize,
        bones: usize,
        lightning: bool,
    ) -> bool {
        let refs_ok = self.ops.iter().enumerate().all(|(s, ops)| {
            let section = [
                Section::Emitter,
                Section::Init,
                Section::Update,
                Section::Death,
            ][s];
            ops.len() <= MAX_OPS
                && ops.iter().all(|op| {
                    usize::from(op.reg) < REGISTERS
                        && ops_g::valid(section, op).unwrap_or_else(|| ops_h::valid(section, op))
                        && (known(section, op.code)
                            || lightning && section == Section::Update && op.code == 0x60
                            || lightning && section == Section::Emitter && op.code == 0x15
                            || lightning && section == Section::Update && op.code == 0x33)
                        && (section != Section::Init
                            || op.code != 0x32
                            || (self.create.kind == KIND_RING || self.is_fire_mesh32())
                                && op.args.len() >= 2
                                && f32::from_bits(op.word(1)).is_finite())
                        && (section != Section::Init
                            || !matches!(op.code, 0x69 | 0x82)
                            || usize::from(op.reg) + 2 < REGISTERS
                                && if op.code == 0x69 {
                                    op.args.len() >= 3
                                } else {
                                    op.args.len() >= 5 && f32::from_bits(op.word(3)).is_finite()
                                })
                        && match reference(section, op.code) {
                            Reference::None => true,
                            Reference::Curve => op.reference().is_none_or(|i| i < curves),
                            Reference::Generator => op.reference().is_some_and(|i| i < generators),
                        }
                })
        });
        let drawn = KIND_MESH.contains(&self.create.kind)
            || KIND_SPRITE.contains(&self.create.kind)
            || self.create.kind == KIND_RING
            || self.create.kind == KIND_MORPH
            || self.create.kind == KIND_FLARE;
        let visual_ok = match self.visual {
            Some(v) => {
                drawn
                    && visuals.get(usize::from(v)).is_some_and(|visual| {
                        if KIND_MESH.contains(&self.create.kind) {
                            visual.kind == VisualKind::Mesh
                                || visual.kind.is_mmb()
                                || visual.kind == VisualKind::MmbUnbaked
                        } else {
                            visual.kind
                                == if KIND_SPRITE.contains(&self.create.kind) {
                                    VisualKind::Sprite
                                } else if self.create.kind == KIND_RING {
                                    VisualKind::Ring
                                } else if self.create.kind == KIND_MORPH {
                                    VisualKind::Morph
                                } else if self.create.kind == KIND_FLARE {
                                    VisualKind::Flare
                                } else {
                                    VisualKind::Mesh
                                }
                        }
                    })
            }
            None => matches!(
                self.create.kind,
                KIND_SOUND | KIND_MORPH | KIND_NULL | KIND_LIGHT
            ),
        };
        refs_ok
            && visual_ok
            && ops_i::valid(self, visuals)
            && (self.wave.is_none() || self.create.kind == KIND_SOUND)
            && self.caster.valid(bones)
            && self.target.valid(bones)
            && self.create.life >= 0
            && self.create.life_random >= 0
            && self.interval.iter().all(|v| *v >= 0)
            && self
                .scale_factors
                .iter()
                .all(|k| k.is_finite() && (0. ..=MAX_SCALE_FACTOR).contains(k))
            && self
                .create
                .position
                .iter()
                .all(|v| v.is_finite() && v.abs() < 1e4)
    }
}

/// The anchor type of an anchor word (bits 0-3 + 16 × bit 16).
pub fn anchor_type(word: u32) -> u8 {
    ((word & 0xf) | ((word >> 16) & 1) << 4) as u8
}
/// The caster point of an anchor word (bits 4-9 + 64 × bit 18).
pub fn caster_point(word: u32) -> u8 {
    (((word >> 4) & 0x3f) | ((word >> 18) & 1) << 6) as u8
}
/// The target point of an anchor word (bits 10-15).
pub fn target_point(word: u32) -> u8 {
    ((word >> 10) & 0x3f) as u8
}

/// One cached type-0x19 curve: (t, value) points from t = 0 to t = 1.
#[derive(Clone, Debug, PartialEq)]
pub struct CurvePoints {
    pub(crate) points: Vec<[f32; 2]>,
}
impl CurvePoints {
    fn valid(&self) -> bool {
        (2..=crate::original_emote_effect::MAX_CURVE_POINTS).contains(&self.points.len())
            && self.points[0][0] == 0.
            && self.points.last().unwrap()[0] == 1.
            && self.points.windows(2).all(|w| w[0][0] <= w[1][0])
            && self
                .points
                .iter()
                .all(|p| p.iter().all(|v| v.is_finite()) && (0. ..=1.).contains(&p[0]))
    }
    /// The value at `u`, the first point taking `initial` (its own value
    /// when `None`).
    fn at(&self, mode: u32, initial: Option<f32>, u: f32) -> f32 {
        evaluate(
            &self.points,
            mode & 0xf != 0,
            initial.unwrap_or(self.points[0][1]),
            u,
        )
    }
}

/// A body's particle data (Stage S3v, twelfth armory format): visuals,
/// curves and generators shared by every routine.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Particles {
    pub(crate) visuals: Vec<Visual>,
    pub(crate) curves: Vec<CurvePoints>,
    pub(crate) generators: Vec<Generator>,
}
impl Particles {
    /// Check the complete reachable generator graph for the actual proxy sides.
    /// Position/heading anchors only; fabricated point-frame rotations are not
    /// admitted. A child can re-query its own anchor through emitter11.
    pub fn supports_position_only_endpoints(
        &self,
        root: usize,
        source_proxy: bool,
        target_proxy: bool,
    ) -> bool {
        let Some(_) = self.generators.get(root) else {
            return false;
        };
        let supported_anchor = |g: &Generator| {
            let (source_point, target_point) = match g.anchor_type() {
                1 | 5 => (true, false),
                2 | 4 | 8 => (false, true),
                3 | 6 => (true, true),
                _ => return false,
            };
            (!source_proxy || !source_point || g.caster.index < 48)
                && (!target_proxy || !target_point || g.target.index < 48)
        };
        let mut states = vec![0u8; self.generators.len()];
        let mut pending = vec![(root, false)];
        while let Some((index, exit)) = pending.pop() {
            if exit {
                states[index] = 2;
                continue;
            }
            if states[index] == 1 {
                return false;
            }
            if states[index] == 2 {
                continue;
            }
            states[index] = 1;
            let g = &self.generators[index];
            if (index == root
                || g.ops[Section::Emitter as usize]
                    .iter()
                    .any(|op| op.code == 0x11))
                && !supported_anchor(g)
            {
                return false;
            }
            if g.ops[Section::Init as usize]
                .iter()
                .any(|op| op.code == 0x1f && op.word(9) & 1 != 0)
            {
                return false;
            }
            pending.push((index, true));
            for section in [
                Section::Emitter,
                Section::Init,
                Section::Update,
                Section::Death,
            ] {
                for op in &g.ops[section as usize] {
                    if reference(section, op.code) == Reference::Generator {
                        if let Some(child) = op.reference() {
                            if child >= self.generators.len() || states[child] == 1 {
                                return false;
                            }
                            if states[child] == 0 {
                                pending.push((child, false));
                            }
                        }
                    }
                }
            }
        }
        true
    }
    /// Validate every reachable generator that may inherit a captured
    /// position-only proxy. Child instances can inherit a parent's rotation;
    /// burst instances can also query their own anchor through emitter11.
    /// Cycles, invalid references and any full-point dependency fail closed.
    pub fn supports_position_only_proxy(&self, root: usize) -> bool {
        let Some(generator) = self.generators.get(root) else {
            return false;
        };
        if generator.anchor_type() != 2 || generator.target.index >= 48 {
            return false;
        }
        let mut states = vec![0u8; self.generators.len()];
        let mut pending = vec![(root, false)];
        while let Some((index, exit)) = pending.pop() {
            if exit {
                states[index] = 2;
                continue;
            }
            if states[index] == 1 {
                return false;
            }
            if states[index] == 2 {
                continue;
            }
            states[index] = 1;
            let g = &self.generators[index];
            if g.ops[Section::Init as usize]
                .iter()
                .any(|op| op.code == 0x1f && op.word(9) & 1 != 0)
            {
                return false;
            }
            if index != root
                && g.ops[Section::Emitter as usize]
                    .iter()
                    .any(|op| op.code == 0x11)
                && (g.anchor_type() != 2 || g.target.index >= 48)
            {
                return false;
            }
            pending.push((index, true));
            for section in [
                Section::Emitter,
                Section::Init,
                Section::Update,
                Section::Death,
            ] {
                for op in &g.ops[section as usize] {
                    if reference(section, op.code) == Reference::Generator {
                        if let Some(child) = op.reference() {
                            if child >= self.generators.len() || states[child] == 1 {
                                return false;
                            }
                            if states[child] == 0 {
                                pending.push((child, false));
                            }
                        }
                    }
                }
            }
        }
        true
    }
    pub fn visuals(&self) -> &[Visual] {
        &self.visuals
    }
    pub fn generators(&self) -> &[Generator] {
        &self.generators
    }
    pub fn curve_count(&self) -> usize {
        self.curves.len()
    }
    pub(crate) fn validate(&self, bones: usize) -> Result<(), String> {
        self.validate_with(bones, false)
    }
    /// re738: a weather set: update 0x60 (the screen flash) is admitted
    /// (its operand shape is checked by the weather validation).
    pub(crate) fn validate_weather(&self, bones: usize) -> Result<(), String> {
        self.validate_with(bones, true)
    }
    fn validate_with(&self, bones: usize, weather: bool) -> Result<(), String> {
        if self.visuals.len() > MAX_VISUALS
            || self.curves.len() > MAX_CURVES
            || self.generators.len() > MAX_GENERATORS
            || self.visuals.iter().any(|v| v.validate().is_err())
            || self.curves.iter().any(|c| !c.valid())
            || self.generators.iter().any(|g| {
                !g.valid_with_lightning(
                    &self.visuals,
                    self.curves.len(),
                    self.generators.len(),
                    bones,
                    weather,
                )
            })
        {
            return Err("Invalid original emote particles".into());
        }
        Ok(())
    }

    /// Candidate-only validation; ordinary effects and weather remain under
    /// `validate` and do not admit update60 merely by loading a resource.
    fn validate_lightning_candidate(&self, bones: usize) -> Result<(), String> {
        if self.visuals.len() > MAX_VISUALS
            || self.curves.len() > MAX_CURVES
            || self.generators.len() > MAX_GENERATORS
            || self.visuals.iter().any(|v| v.validate().is_err())
            || self.curves.iter().any(|c| !c.valid())
            || self.generators.iter().any(|g| {
                !g.valid_with_lightning(
                    &self.visuals,
                    self.curves.len(),
                    self.generators.len(),
                    bones,
                    true,
                )
            })
        {
            return Err("Invalid candidate lightning particles".into());
        }
        Ok(())
    }
}

/// One op 0x02 launch of a routine: tick, D (emit ticks) and generator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Launch {
    pub(crate) at: u16,
    pub(crate) duration: u16,
    pub(crate) generator: u16,
}
impl Launch {
    pub fn at(&self) -> u16 {
        self.at
    }
    pub fn duration(&self) -> u16 {
        self.duration
    }
    pub fn generator(&self) -> usize {
        usize::from(self.generator)
    }
}

/// Stage S3w: a routine op 0x3F hand-off: at its tick every live particle
/// of generator `from` is replaced by one batch of generator `to` born
/// where it was (SPEC-effects-2 §3.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Handoff {
    pub(crate) at: u16,
    pub(crate) from: u16,
    pub(crate) to: u16,
}
impl Handoff {
    pub fn at(&self) -> u16 {
        self.at
    }
    pub fn from(&self) -> usize {
        usize::from(self.from)
    }
    pub fn to(&self) -> usize {
        usize::from(self.to)
    }
}

/// A routine's particle schedule: launches and op 0x1E stops (tick,
/// generator), both in time order; Stage S3w: and op 0x3F hand-offs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Schedule {
    pub(crate) launches: Vec<Launch>,
    pub(crate) stops: Vec<(u16, u16)>,
    pub(crate) handoffs: Vec<Handoff>,
}
/// Ordered ordinary-action commands; legacy emote schedules keep their ABI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionOp {
    Launch { generator: u16, duration: u16 },
    SoftStop(u16),
    HardStop(u16),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActionCommand {
    pub at: u16,
    pub op: ActionOp,
}
/// One resolved scheduler 3F on an ordinary action track
/// (SPEC-action-3f-active-transfer): at tick `at`, after the first `after`
/// track commands due that tick, transfer this simulation's `from` work into
/// `to`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ActionTransfer {
    pub at: u16,
    pub after: u16,
    pub from: u16,
    pub to: u16,
}
/// Which 3F branch FROM selected (SPEC-action-3f-active-transfer §1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransferBranch {
    /// Non-attached single-persistent FROM: TO's shared work receives FROM's
    /// particles; FROM's own emitters keep running.
    Shared,
    /// A TO clone receives the matched FROM clones' particles; the matched
    /// clones are released.
    Clone,
}
/// What one 3F transfer did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TransferOutcome {
    pub branch: TransferBranch,
    /// Old FROM instances matched.
    pub matched: usize,
    /// Old particle elements transferred (each one replacement emission).
    pub transferred: usize,
    /// The replacement instance kept, if any.
    pub replacement: Option<usize>,
}
/// Creation ops that read the parent element during a transfer emission
/// (SPEC-action-3f-active-transfer §2). Rotation copy 47 is implemented; the
/// rest are refused by [`transfer_inheritance_refusal`].
const TRANSFER_INHERITANCE: [u8; 18] = [
    0x45, 0x46, 0x47, 0x48, 0x49, 0x4a, 0x79, 0x7a, 0x7e, 0x7f, 0x86, 0x94, 0x98, 0x99, 0x9a, 0x9b,
    0x9c, 0x9d,
];
/// A typed refusal when `to`'s creation chain holds a parent-inheritance op
/// this runtime does not implement for a 3F transfer (`None` when every such
/// op present is supported). Supported: 47 (parent rotation copied).
pub fn transfer_inheritance_refusal(to: &Generator) -> Option<String> {
    to.ops[Section::Init as usize]
        .iter()
        .map(Op::code)
        .find(|&code| code != 0x47 && TRANSFER_INHERITANCE.contains(&code))
        .map(|code| {
            format!(
                "3F active transfer into {} needs parent inheritance creation op{code:02x}, which is not implemented",
                String::from_utf8_lossy(&to.name)
            )
        })
}
/// The old element a transfer emission takes as its parent: what the
/// replacement particle may inherit.
#[derive(Clone, Copy, Debug)]
struct TransferParent {
    rotation: Vec3,
    sort: f32,
    view: Option<[f32; 3]>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ActorScope {
    pub source: Option<u32>,
    pub target: Option<u32>,
    pub local: Option<u32>,
}
impl ActorScope {
    fn scalar(self, flags: u8, fallback: f32) -> f32 {
        let local = self.local.is_some_and(|id| {
            (flags & 2 == 0 && self.source == Some(id))
                || (flags & 4 == 0 && self.target == Some(id))
        });
        match (flags & 1 != 0, local) {
            (false, true) | (true, false) => 1.,
            (false, false) => {
                if fallback != 0. {
                    fallback
                } else {
                    0.5
                }
            }
            (true, true) => {
                if fallback != 0. {
                    fallback
                } else {
                    1.
                }
            }
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FeedbackContext {
    pub eye: [f32; 3],
    pub eligible: bool,
}
/// Current active camera in source/native world coordinates, for the bounded
/// world-fixed scene emitter0A path. Not a player position or weather owner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneEmissionCamera {
    pub eye: [f32; 3],
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FeedbackDescriptor {
    pub curve: Option<u16>,
    pub mode: u32,
    pub scale: f32,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FeedbackValue {
    pub intensity: i32,
    pub camera_impulse: Option<f32>,
}
impl FeedbackDescriptor {
    pub fn evaluate(
        self,
        set: &Particles,
        phase: f32,
        distance: f32,
        range: [f32; 2],
        extra: f32,
    ) -> Result<Option<FeedbackValue>, String> {
        let [near, far] = range;
        if ![phase, distance, near, far, extra, self.scale]
            .into_iter()
            .all(f32::is_finite)
            || near >= far
            || distance < 0.
        {
            return Err("Invalid native feedback context/range".into());
        }
        if distance >= far {
            return Ok(None);
        }
        let attenuation = if distance < near {
            1.
        } else {
            1. - (distance - near) / (far - near)
        };
        if attenuation <= 0. {
            return Ok(None);
        }
        let value = match self.curve {
            Some(index) => set
                .curves
                .get(index as usize)
                .ok_or("Feedback curve outside resource scope")?
                .at(self.mode, None, phase),
            None => 0.,
        };
        let scaled = value * self.scale * attenuation * 255.;
        if !scaled.is_finite() || scaled >= 2147483648. || scaled < -2147483648. {
            return Err("Native feedback conversion outside signed32".into());
        }
        let intensity = (scaled as i32).max(0);
        Ok(Some(FeedbackValue {
            intensity,
            camera_impulse: (extra != 0.).then_some(intensity as f32 * extra),
        }))
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HapticRequest {
    pub at: u32,
    pub particle: u32,
    pub descriptor: FeedbackDescriptor,
    pub position: [f32; 3],
    pub actors: Option<ActorScope>,
    pub value: FeedbackValue,
}
/// Sum native per-update contributions; no motor-range clamp is invented.
pub fn feedback_total(requests: &[HapticRequest]) -> (bool, i64) {
    (
        !requests.is_empty(),
        requests.iter().map(|r| i64::from(r.value.intensity)).sum(),
    )
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SoundEvent {
    Start {
        particle: u32,
        wave: u32,
        total: f32,
        position: [f32; 3],
    },
    Stop {
        particle: u32,
        total: f32,
        hard: bool,
    },
}
#[derive(Clone, Debug)]
struct SoundParticle {
    id: u32,
    instance: usize,
    remaining: f32,
    total: f32,
    /// Level and placement from its program (ops_g).
    state: ops_g::SoundState,
}
/// Bounded ownership facts for an independently restored audio voice. The
/// particle ID belongs to this simulation and is not a backend voice ID.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RetainedSound {
    pub particle: u32,
    pub generator: usize,
    pub wave: u32,
    pub total: f32,
    pub remaining: f32,
}
impl Schedule {
    pub fn is_empty(&self) -> bool {
        self.launches.is_empty() && self.stops.is_empty() && self.handoffs.is_empty()
    }
    pub fn handoffs(&self) -> &[Handoff] {
        &self.handoffs
    }
    pub fn launches(&self) -> &[Launch] {
        &self.launches
    }
    pub fn stops(&self) -> &[(u16, u16)] {
        &self.stops
    }
    pub(crate) fn validate(&self, generators: usize, ticks: u16) -> Result<(), String> {
        if self.launches.len() > MAX_LAUNCHES
            || self.stops.len() > MAX_LAUNCHES
            || self.launches.windows(2).any(|w| w[0].at > w[1].at)
            || self.stops.windows(2).any(|w| w[0].0 > w[1].0)
            || self
                .launches
                .iter()
                .any(|l| l.at >= ticks || usize::from(l.generator) >= generators)
            || self
                .stops
                .iter()
                .any(|s| s.0 >= ticks || usize::from(s.1) >= generators)
            || self.handoffs.len() > MAX_HANDOFFS
            || self.handoffs.windows(2).any(|w| w[0].at > w[1].at)
            || self.handoffs.iter().any(|h| {
                h.at >= ticks
                    || usize::from(h.from) >= generators
                    || usize::from(h.to) >= generators
                    || h.from == h.to
            })
        {
            return Err("Invalid original emote particle schedule".into());
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Simulation.

/// Deterministic random numbers (SplitMix64).
#[derive(Clone, Debug)]
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (z ^ (z >> 31)) as u32
    }
    /// Uniform 0…a in steps of a·1e-5.
    fn r0(&mut self, a: f32) -> f32 {
        a * (self.next() % 100_001) as f32 * 1e-5
    }
    /// Uniform −a…+a.
    fn rpm(&mut self, a: f32) -> f32 {
        self.r0(2. * a) - a
    }
    /// Integer 0…n−1 (0 when n ≤ 0).
    fn rn(&mut self, n: i32) -> i32 {
        if n <= 0 {
            0
        } else {
            (self.next() % n as u32) as i32
        }
    }
}

/// Stage S3w: a segment query against the zone collision in source
/// coordinates (Y down): the first hit point from `start` toward `end`.
pub type GroundRay<'a> = &'a dyn Fn(Vec3, Vec3) -> Option<Vec3>;

/// The body pose a tick runs against: the actor's world frame in source
/// coordinates, its bone frames (source, actor space) and the actor size
/// (op 0x72's sort scale; Stage S3w: and the anchor word's size modes).
#[derive(Clone, Copy)]
pub struct Pose<'a> {
    pub world: Mat4,
    pub bones: &'a [Mat4],
    pub size: f32,
    /// Stage S3w: the zone light (light colour + ambient, the brighter
    /// light set; see [`zone_light`]) for ops 0x8F/0x90/0x69 at the
    /// caster; `None` without a zone (the ops do nothing).
    pub light: Option<[f32; 3]>,
    /// Stage S3w: the zone collision for init op 0x42's ground ray;
    /// `None` without a zone (no hit).
    pub ground: Option<GroundRay<'a>>,
}
impl std::fmt::Debug for Pose<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Pose")
            .field("world", &self.world)
            .field("bones", &self.bones.len())
            .field("size", &self.size)
            .field("light", &self.light)
            .field("ground", &self.ground.is_some())
            .finish()
    }
}

/// Stage S3w: the zone light a particle is tinted by (SPEC-effects-2 §6):
/// each light set is its light colour plus the zone ambient, and the
/// brighter set (by vector length) is used.
pub fn zone_light(ambient: [f32; 3], lights: &[[f32; 3]]) -> Option<[f32; 3]> {
    lights
        .iter()
        .map(|l| Vec3::from(*l) + Vec3::from(ambient))
        .filter(|v| v.is_finite())
        .max_by(|a, b| a.length().total_cmp(&b.length()))
        .map(|v| v.max(Vec3::ZERO).to_array())
}

/// Stage S3w: a colour byte tinted by a light component (floored at 0,
/// no doubling; the byte holds at most 255).
fn tinted(byte: i32, light: f32) -> i32 {
    (byte as f32 * light).floor().clamp(0., 255.) as i32
}

/// How a particle is blended (SPEC-effects §7.2 letters).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blend {
    /// 'D', 'd', 3, opaque: normal alpha blend.
    Alpha,
    /// 'H', 'I', 'h' (the default): additive by alpha.
    Additive,
    /// 'F', 'G': the destination darkened by the source alpha.
    Darken,
    /// 'A', 'B', 'C', 'b': subtractive.
    Subtractive,
}
impl Blend {
    pub fn of_letter(letter: u8) -> Self {
        match letter {
            b'H' | b'I' | b'h' => Self::Additive,
            b'F' | b'G' => Self::Darken,
            b'A' | b'B' | b'C' | b'b' => Self::Subtractive,
            _ => Self::Alpha,
        }
    }
}

/// How a drawn particle faces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Facing {
    /// Its full matrix.
    Fixed,
    /// Camera-facing at its world position, keeping its roll and scale;
    /// Stage S3x: `scale_after` scales after the roll (create flag bit 1).
    Screen {
        roll: f32,
        scale: [f32; 3],
        scale_after: bool,
    },
    /// Turned about the vertical toward the camera.
    Upright {
        roll: f32,
        scale: [f32; 3],
        scale_after: bool,
    },
}

/// One particle to draw.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Draw {
    /// Source generator identity for bounded presentation certification.
    pub generator: usize,
    pub visual: usize,
    pub frame: usize,
    /// World placement in source coordinates (Y down).
    pub matrix: Mat4,
    pub facing: Facing,
    /// Generic RGB/alpha use0x80=1. MMB uses source bytes/255; weather
    /// preparation quantizes its combined alpha before the staged combiner.
    pub tint: [f32; 4],
    pub blend: Blend,
    pub uv: [f32; 2],
    pub depth_write: bool,
    /// Source create bit28; consumed only by certified MMB render paths.
    pub mmb_bit28: bool,
    /// Explicit Fire mesh11 distortion scalar; ordinary particles have None.
    pub fire_distortion: Option<f32>,
    /// Prepared opacity after actor/visibility processing; unknown by default.
    pub fire_prepared_alpha: Option<u8>,
    /// Stored simulation alpha before independent visibility/opacity inputs.
    pub fire_stored_alpha: Option<u8>,
    /// Draw-order bias (ops 0x30/0x72).
    pub sort: f32,
    /// Stage S3w: a morph visual's normalised target weights.
    pub morph: [f32; MAX_MORPH_TARGETS],
    /// A screen-overlay item (create bits 2+3 with bit 0, orientation 0;
    /// SPEC-effects-4): its raw placement T(raw position) · L with no
    /// generator frame, for [`screen::view_matrix`]. `matrix` and `facing`
    /// keep the ordinary 3D placement for paths without a 2D draw.
    pub overlay: Option<Mat4>,
    /// The environment (reflection-map) layer of a mesh particle (ops_i).
    pub environment: Option<Environment>,
}

/// Prepare the Fire alpha byte for an explicitly supplied supported visibility
/// and opacity state. This does not mutate the particle's stored color.
pub fn prepare_fire_alpha(
    stored: u8,
    visibility: f32,
    opacity: f32,
    hidden: bool,
    display: bool,
) -> Option<u8> {
    if hidden
        || !display
        || !visibility.is_finite()
        || !opacity.is_finite()
        || !(0. ..=1.).contains(&visibility)
        || !(0. ..=1.).contains(&opacity)
        || visibility < 0.01
    {
        return None;
    }
    let factor = visibility * opacity;
    Some(if factor >= 1. {
        stored
    } else {
        (f32::from(stored) * factor).trunc() as u8
    })
}

#[derive(Clone, Debug)]
struct Instance {
    generator: usize,
    /// Emit ticks (`None` = while its parent particle lives).
    duration: Option<f32>,
    elapsed: f32,
    countdown: f32,
    frame: Mat4,
    /// The caster point's bone rotation (init 0x1F a10 bit 0).
    bone_rotation: Quat,
    anchor_scale: f32,
    spawn: Vec3,
    emitted: u32,
    stopped: bool,
    /// The particle it rides on (child generators).
    parent: Option<u32>,
    /// A top-level launch (op 0x1E stops these).
    launched: bool,
    /// Bursts: fixed frame, one batch.
    burst: bool,
    live: u32,
    /// Stage S3w: a hand-off batch's source particle (world position,
    /// rotation, scale), copied by init op 0x45.
    handoff: Option<(Vec3, Vec3, Vec3)>,
    /// A death burst's dying particle's native local position (its own
    /// plus what it inherited), added by init op 0x45 to a 2D item's raw
    /// position (SPEC-effects-4 §1.1).
    parent_raw: Option<Vec3>,
}

#[derive(Clone, Debug)]
struct Particle {
    id: u32,
    instance: usize,
    generator: usize,
    life: f32,
    total: f32,
    t: f32,
    position: Vec3,
    rotation: Vec3,
    scale: Vec3,
    colour: [i32; 4],
    uv: [f32; 2],
    frame: usize,
    frames: usize,
    frame_time: f32,
    frame_timer: f32,
    blend: u8,
    sort: f32,
    morph: [f32; MAX_MORPH_TARGETS],
    /// Stage S3w: the normalised weights last drawn (morph meshes).
    weights: [f32; MAX_MORPH_TARGETS],
    /// Stage S3w: the generator's frame- and particle-scale vectors for
    /// the actor size at birth.
    frame_scale: Vec3,
    particle_scale: Vec3,
    regs: [u32; REGISTERS],
    /// The birth frame of a particle that no longer follows its generator.
    fixed: Option<Mat4>,
    flags: u32,
    previous: Option<Vec3>,
    heading: Option<Vec3>,
    /// The child generator riding on it.
    child: Option<usize>,
    /// Hand the particle's rotation and scale to the child (0x53/0x6A).
    child_full: bool,
    /// What init op 0x45 inherited of the parent's native local position.
    /// The 3D placement already carries it in the parent's frame; only a 2D
    /// item's raw position adds it (SPEC-effects-4 §1.1).
    raw_origin: Vec3,
    /// The light of a kind-0x47 particle (`ops_b`).
    light: Option<ops_b::Light>,
    /// The environment layer of a mesh (ops_d; drawn by ops_i).
    layer: ops_d::Layer,
}

/// The state of one emote's particles, advanced tick by tick.
#[derive(Clone, Debug)]
pub struct Simulation {
    // Installed only during one explicit scene service, cleared before return.
    // No caller can checkpoint an in-flight service through a shared borrow.
    scene_emission_camera: Option<SceneEmissionCamera>,
    scene_view_context: Option<scene::ViewContext>,
    scene_history: std::collections::BTreeMap<u32, SceneDistanceHistory>,
    actor_scope: Option<ActorScope>,
    feedback_context: Option<FeedbackContext>,
    haptic_requests: Vec<HapticRequest>,
    weather_context: Option<weather::UpdateContext>,
    /// re731: the client's sun and moon positions (source space) for
    /// generator anchors 14 and 15; `None` outside weather.
    pub(crate) weather_celestial: Option<[Vec3; 2]>,
    /// Installed only into an isolated replay clone; never persisted or used
    /// by ordinary weather admission.
    weather_lightning: Option<weather::lightning_candidate::Replay>,
    // IDs existing at the start of a weather service and new IDs allocated
    // during it cannot be reused until the service is complete.
    weather_reserved_ids: Option<std::collections::BTreeSet<u32>>,
    weather_factors: std::collections::BTreeMap<u32, f32>,
    weather_views: std::collections::BTreeMap<u32, [f32; 3]>,
    /// re738: the current update's live 0x60 screen flashes (weather).
    pub(crate) weather_flashes: Vec<weather::ScreenFlash>,
    /// The host's camera and day phase for this frame (ops_j).
    path_view: Option<ops_j::PathView>,
    /// Whether this tick's update context came from `path_view`.
    path_installed: bool,
    /// Separate target actor context for ordinary action effects. Existing
    /// emotes leave this absent and preserve their original attachment path.
    target_pose: Option<(Mat4, Vec<Mat4>, f32)>,
    source_points: Vec<Point>,
    target_points: Vec<Point>,
    /// re708: resolve the special hit points 0x31/0x32 of a two-actor
    /// anchor (SPEC-battle-fx §5). Off keeps the earlier ground origin.
    hit_points: bool,
    rng: Rng,
    tick: u32,
    instances: Vec<Option<Instance>>,
    particles: Vec<Particle>,
    next_id: u32,
    /// Waves of sound particles born since the last drain.
    sounds: Vec<u32>,
    sound_events: Vec<SoundEvent>,
    sound_particles: Vec<SoundParticle>,
    /// Init argument words written by emitter ops (ops_a).
    init_patches: ops_a::Patches,
    /// The particle a running burst batch comes from (ops_c's parent reads).
    burst_parent: Option<u32>,
}

const DT: f32 = 1.;

fn wrap(a: f32) -> f32 {
    let w = (a + PI).rem_euclid(TAU) - PI;
    if w.is_finite() {
        w
    } else {
        0.
    }
}

/// Stage S3x: the rotation-curve wrap of updates 0x12-0x14: one step of
/// 6.283 when the angle is past ±3.1415 (the routine's own constants).
#[allow(clippy::approx_constant)]
fn wrap_once(a: f32) -> f32 {
    let w = if a > 3.1415 {
        a - 6.283
    } else if a < -3.1415 {
        a + 6.283
    } else {
        a
    };
    if w.is_finite() {
        w
    } else {
        0.
    }
}

fn bytes(word: u32) -> [i32; 4] {
    word.to_le_bytes().map(i32::from)
}

impl Simulation {
    /// A fresh simulation; `seed` picks the random sequence (one per emote
    /// start).
    pub fn new(seed: u64) -> Self {
        Self {
            scene_emission_camera: None,
            scene_view_context: None,
            scene_history: Default::default(),
            actor_scope: None,
            feedback_context: None,
            haptic_requests: Vec::new(),
            weather_context: None,
            weather_celestial: None,
            weather_lightning: None,
            weather_reserved_ids: None,
            weather_factors: std::collections::BTreeMap::new(),
            weather_views: std::collections::BTreeMap::new(),
            weather_flashes: Vec::new(),
            path_view: None,
            path_installed: false,
            target_pose: None,
            source_points: Vec::new(),
            target_points: Vec::new(),
            hit_points: false,
            init_patches: Default::default(),
            rng: Rng(seed ^ 0x5333_7600_0000_0000),
            tick: 0,
            instances: Vec::new(),
            particles: Vec::new(),
            next_id: 0,
            sounds: Vec::new(),
            sound_events: Vec::new(),
            sound_particles: Vec::new(),
            burst_parent: None,
        }
    }
    pub fn set_actor_scope(&mut self, scope: Option<ActorScope>) {
        self.actor_scope = scope;
    }
    /// re708 (SPEC-battle-fx §5): place the special points 0x31/0x32 of a
    /// two-actor anchor on the actor's chest-ring point (13..=20) nearest
    /// the other actor, as the client places a hit. Off (the default), they
    /// stay at the actor's ground origin.
    pub fn set_hit_points(&mut self, on: bool) {
        self.hit_points = on;
    }
    /// Current endpoint identities; presentation restore must validate these
    /// against its accepted owner before reusing decoded state.
    pub fn actor_scope(&self) -> Option<ActorScope> {
        self.actor_scope
    }
    pub fn set_feedback_context(&mut self, context: Option<FeedbackContext>) {
        self.feedback_context = context;
    }
    /// Feedback is one simulation update's transient accumulator. A paused
    /// redraw consumes no new updates and cannot replay these contributions.
    pub fn drain_haptic_requests(&mut self) -> Vec<HapticRequest> {
        std::mem::take(&mut self.haptic_requests)
    }
    /// The waves of the sound particles (kind 0x3D) born since the last
    /// call, in birth order.
    pub fn drain_sounds(&mut self) -> Vec<u32> {
        self.sound_events.clear();
        std::mem::take(&mut self.sounds)
    }
    pub fn drain_sound_events(&mut self) -> Vec<SoundEvent> {
        self.sounds.clear();
        std::mem::take(&mut self.sound_events)
    }
    /// Current retained generator anchors, addressed by sound-instance identity.
    pub fn sound_positions(&self) -> Vec<(u32, [f32; 3])> {
        self.sound_particles
            .iter()
            .filter_map(|s| {
                let i = self.instances.get(s.instance)?.as_ref()?;
                Some((
                    s.id,
                    i.frame
                        .transform_point3(s.state.placed.unwrap_or(i.spawn))
                        .to_array(),
                ))
            })
            .collect()
    }
    /// The live sound particles' levels (volume and range, ops_g).
    pub fn sound_levels(&self) -> Vec<(u32, SoundLevel)> {
        self.sound_particles
            .iter()
            .map(|s| (s.id, s.state.level))
            .collect()
    }
    pub fn live_sound_particles(&self) -> usize {
        self.sound_particles.len()
    }
    pub fn retained_sounds(&self, set: &Particles) -> Result<Vec<RetainedSound>, String> {
        self.sound_particles
            .iter()
            .map(|sound| {
                let instance = self
                    .instances
                    .get(sound.instance)
                    .and_then(Option::as_ref)
                    .ok_or("missing sound instance")?;
                let generator = set
                    .generators
                    .get(instance.generator)
                    .ok_or("missing sound generator")?;
                let wave = generator.wave.ok_or("missing sound wave")?;
                Ok(RetainedSound {
                    particle: sound.id,
                    generator: instance.generator,
                    wave,
                    total: sound.total,
                    remaining: sound.remaining,
                })
            })
            .collect()
    }
    /// Ordinary nonresident voice-finished callback. Keep/resident sequence
    /// resources require their own metadata and are not inferred here.
    pub fn finish_sound_particle(&mut self, id: u32) -> bool {
        let Some(i) = self.sound_particles.iter().position(|p| p.id == id) else {
            return false;
        };
        let p = self.sound_particles.remove(i);
        if let Some(Some(instance)) = self.instances.get_mut(p.instance) {
            instance.live = instance.live.saturating_sub(1);
        }
        true
    }
    /// Source/target-scoped ordinary action stream. Commands at one tick retain
    /// authored order, including a launch followed by immediate hard cleanup.
    #[allow(clippy::too_many_arguments)]
    pub fn advance_actions_between_points(
        &mut self,
        set: &Particles,
        commands: &[ActionCommand],
        tick: u32,
        source: &Pose<'_>,
        target: &Pose<'_>,
        source_points: &[Point],
        target_points: &[Point],
    ) -> Result<(), String> {
        self.advance_actions_with_transfers_between_points(
            set,
            commands,
            &[],
            tick,
            source,
            target,
            source_points,
            target_points,
        )
    }
    /// [`Self::advance_actions_between_points`] plus this track's linked 3F
    /// transfers (SPEC-action-3f-active-transfer), each applied at its tick
    /// after the first `after` commands due that tick, for a
    /// gameplay-presented program.
    #[allow(clippy::too_many_arguments)] // The ordinary advance plus its 3Fs.
    pub fn advance_actions_with_transfers_between_points(
        &mut self,
        set: &Particles,
        commands: &[ActionCommand],
        transfers: &[ActionTransfer],
        tick: u32,
        source: &Pose<'_>,
        target: &Pose<'_>,
        source_points: &[Point],
        target_points: &[Point],
    ) -> Result<(), String> {
        self.advance_actions_inner(
            set,
            commands,
            transfers,
            tick,
            source,
            target,
            source_points,
            target_points,
        )
    }
    #[allow(clippy::too_many_arguments)]
    fn advance_actions_inner(
        &mut self,
        set: &Particles,
        commands: &[ActionCommand],
        transfers: &[ActionTransfer],
        tick: u32,
        source: &Pose<'_>,
        target: &Pose<'_>,
        source_points: &[Point],
        target_points: &[Point],
    ) -> Result<(), String> {
        // Emitter 0x0A and update 0x2E read the path view's camera (ops_j).
        if !self.scene_history.is_empty()
            || commands.len() > 4096
            || commands.windows(2).any(|w| w[0].at > w[1].at)
            || commands.iter().any(|c| {
                let generator = match c.op {
                    ActionOp::Launch { generator, .. }
                    | ActionOp::SoftStop(generator)
                    | ActionOp::HardStop(generator) => generator,
                };
                usize::from(generator) >= set.generators.len()
            })
            || transfers.len() > 1024
            || transfers.windows(2).any(|w| w[0].at > w[1].at)
            || transfers
                .iter()
                .any(|t| usize::from(t.from.max(t.to)) >= set.generators.len())
        {
            return Err("Invalid ordinary action particle command stream".into());
        }
        self.source_points = source_points.to_vec();
        self.target_points = target_points.to_vec();
        self.target_pose = Some((target.world, target.bones.to_vec(), target.size));
        while self.tick < tick {
            let commands: Vec<_> = commands
                .iter()
                .filter(|c| u32::from(c.at) == self.tick)
                .map(|c| c.op)
                .collect();
            let due: Vec<_> = transfers
                .iter()
                .filter(|t| u32::from(t.at) == self.tick)
                .copied()
                .collect();
            self.service_action_tick(set, &commands, &due, source)?;
        }
        Ok(())
    }
    /// [`Self::advance_actions_between_points`] for an event-presented
    /// program: update 2E reads each parent's cached native VIEW point,
    /// refreshed after its update program against `camera`
    /// (SPEC-weather-distance-spatial-timing). Without a camera the cache stays
    /// at its constructor zero, so 2E parents stay invisible.
    #[allow(clippy::too_many_arguments)] // The ordinary advance plus its camera.
    pub fn advance_event_actions_between_points(
        &mut self,
        set: &Particles,
        commands: &[ActionCommand],
        transfers: &[ActionTransfer],
        tick: u32,
        source: &Pose<'_>,
        target: &Pose<'_>,
        source_points: &[Point],
        target_points: &[Point],
        camera: Option<weather::Camera>,
    ) -> Result<(), String> {
        let distance = weather::visibility::distance(set);
        if distance {
            if camera.is_some_and(|c| !c.valid()) {
                return Err("invalid event effect camera".into());
            }
            let view = self.path_view;
            let camera = camera.or(view.map(|v| v.camera));
            self.weather_context = Some(weather::visibility::UpdateContext {
                camera: camera.unwrap_or(weather::Camera {
                    view: Mat4::IDENTITY,
                    distance: 1.,
                }),
                day_phase: view.map_or(0., |v| v.day_phase),
                calendar: view.map_or([0; 3], |v| v.calendar),
                distance: camera.is_some(),
            });
        }
        let result = self.advance_actions_inner(
            set,
            commands,
            transfers,
            tick,
            source,
            target,
            source_points,
            target_points,
        );
        self.weather_context = None;
        let live: std::collections::BTreeSet<_> = self.particles.iter().map(|p| p.id).collect();
        self.weather_views.retain(|id, _| live.contains(id));
        self.weather_factors.retain(|id, _| live.contains(id));
        result
    }
    /// [`Self::draws`] with each particle's update-local 2E factor applied,
    /// quantized once for MMB visuals as the weather draws are.
    pub fn event_draws(&self, set: &Particles) -> Vec<Draw> {
        let mut budget = cluster::MAX_CLUSTER_QUADS;
        let mut out = Vec::new();
        for p in &self.particles {
            let Some(draw) = self.faded_draw(set, p) else {
                continue;
            };
            // A single-file sprite draws its init 0x56 cluster (cluster.rs).
            let quads = cluster::expand(set, p, self.instance_frame(p), &draw, &mut budget);
            if quads.is_empty() {
                out.push(draw);
            } else {
                out.extend(quads);
            }
        }
        out
    }

    /// [`Self::draw_particle`] with the update factor of the fade ops.
    fn faded_draw(&self, set: &Particles, p: &Particle) -> Option<Draw> {
        let mut draw = self.draw_particle(set, p)?;
        let Some(&factor) = self.weather_factors.get(&p.id) else {
            return Some(draw);
        };
        if set.visuals[draw.visual].kind.is_mmb() {
            draw.tint[3] = if factor < 1. {
                (p.colour[3] as f32 * factor).max(0.).trunc() / 255.
            } else {
                p.colour[3] as f32 / 255.
            };
        } else {
            draw.tint[3] *= factor;
        }
        (draw.tint[3] > 1e-3).then_some(draw)
    }
    /// Service fresh scene-owned commands once, in arrival order. The caller
    /// owns this simulation's resource namespace and dispatch clock. D0 emits
    /// on this service only, following the same rule as ordinary actions.
    /// Validate the entire batch before changing endpoints or particle state.
    #[allow(clippy::too_many_arguments)]
    pub fn advance_scene_tick_between_points(
        &mut self,
        set: &Particles,
        commands: &[ActionOp],
        source: &Pose<'_>,
        target: &Pose<'_>,
        source_points: &[Point],
        target_points: &[Point],
    ) -> Result<(), String> {
        if Self::needs_scene_emission_camera(set)
            || Self::needs_scene_view(set)
            || !self.scene_history.is_empty()
        {
            return Err("Scene emitter0A requires an explicit current camera".into());
        }
        self.advance_scene_tick_in_context(
            set,
            commands,
            source,
            target,
            source_points,
            target_points,
            None,
            None,
        )
    }
    /// Fresh scene service with a finite, explicit native-world camera. Only
    /// anchor0 ordinary positive-life roots, flags0 and positive far thresholds
    /// are admitted; option-distance/keep-one/attached modes remain gated.
    #[allow(clippy::too_many_arguments)]
    pub fn advance_scene_tick_with_camera_between_points(
        &mut self,
        set: &Particles,
        commands: &[ActionOp],
        source: &Pose<'_>,
        target: &Pose<'_>,
        source_points: &[Point],
        target_points: &[Point],
        camera: SceneEmissionCamera,
    ) -> Result<(), String> {
        if Self::needs_scene_view(set) || !self.scene_history.is_empty() {
            return Err(
                "Scene mesh2E requires retained history and an explicit native VIEW".into(),
            );
        }
        self.advance_scene_tick_with_camera_context(
            set,
            commands,
            source,
            target,
            source_points,
            target_points,
            camera,
            None,
        )
    }
    /// Full bounded world-fixed scene service. Source-derived model extents
    /// and previous Q/L survive this call; current VIEW never reconstructs past
    /// history. A bad context/history rejects atomically, including RNG/audio.
    #[allow(clippy::too_many_arguments)]
    pub fn advance_scene_tick_with_view_between_points(
        &mut self,
        set: &Particles,
        commands: &[ActionOp],
        source: &Pose<'_>,
        target: &Pose<'_>,
        source_points: &[Point],
        target_points: &[Point],
        camera: SceneEmissionCamera,
        native_view: Mat4,
        models: &[SceneModelExtent],
    ) -> Result<(), String> {
        scene::validate(set, native_view, camera, models)?;
        if self.scene_view_context.is_some() || self.scene_emission_camera.is_some() {
            return Err("Scene service is already in flight".into());
        }
        self.validate_scene_history(set)?;
        let mut staged = self.clone();
        staged.advance_scene_tick_with_camera_context(
            set,
            commands,
            source,
            target,
            source_points,
            target_points,
            camera,
            Some(scene::ViewContext {
                view: native_view,
                models: models.to_vec(),
            }),
        )?;
        staged.validate_scene_history(set)?;
        *self = staged;
        Ok(())
    }
    pub fn scene_distance_history(&self) -> impl Iterator<Item = (u32, &SceneDistanceHistory)> {
        self.scene_history
            .iter()
            .map(|(id, history)| (*id, history))
    }
    fn validate_scene_history(&self, set: &Particles) -> Result<(), String> {
        if self.scene_history.len() != self.particles.len() {
            return Err(format!(
                "Scene history census differs: histories{} particles{}",
                self.scene_history.len(),
                self.particles.len()
            ));
        }
        for (id, h) in &self.scene_history {
            let p = self
                .particles
                .iter()
                .find(|p| p.id == *id)
                .ok_or_else(|| format!("Scene history particle{id} absent"))?;
            let g = set.generators.get(p.generator).ok_or_else(|| {
                format!("Scene history particle{id} generator{} absent", p.generator)
            })?;
            let name = String::from_utf8_lossy(&g.name);
            if p.generator != h.generator {
                return Err(format!(
                    "Scene history particle{id} {name} generator binding differs"
                ));
            }
            if !h.q.is_finite() {
                let frame = self
                    .instances
                    .get(p.instance)
                    .and_then(Option::as_ref)
                    .map(|i| i.frame.to_cols_array());
                return Err(format!("Scene history particle{id} {name} nonfinite Q {:?}; stored position{:?}, instance frame{frame:?}",h.q,p.position));
            }
            if !scene::affine(h.local) || h.local.w_axis != glam::Vec4::W {
                return Err(format!(
                    "Scene history particle{id} {name} invalid local matrix {:?}",
                    h.local.to_cols_array()
                ));
            }
            if !h.visibility.is_finite() || h.visibility < 0. {
                return Err(format!(
                    "Scene history particle{id} {name} invalid visibility {}",
                    h.visibility
                ));
            }
        }
        Ok(())
    }
    fn needs_scene_view(set: &Particles) -> bool {
        set.generators
            .iter()
            .any(|g| g.ops[2].iter().any(|op| op.code == 0x2e))
    }
    #[allow(clippy::too_many_arguments)]
    fn advance_scene_tick_with_camera_context(
        &mut self,
        set: &Particles,
        commands: &[ActionOp],
        source: &Pose<'_>,
        target: &Pose<'_>,
        source_points: &[Point],
        target_points: &[Point],
        camera: SceneEmissionCamera,
        view: Option<scene::ViewContext>,
    ) -> Result<(), String> {
        if camera.eye.iter().any(|v| !v.is_finite())
            || source.world != Mat4::IDENTITY
            || target.world != Mat4::IDENTITY
            || source.size != 1.
            || target.size != 1.
            || !source_points.is_empty()
            || !target_points.is_empty()
            || source
                .bones
                .iter()
                .chain(target.bones)
                .any(|m| *m != Mat4::IDENTITY)
            || set.generators.iter().any(|g| {
                ops_j::scene_attached(&ops_j::Facts {
                    anchor: g.anchor,
                    create: g.create,
                    ops: &g.ops,
                })
            })
        {
            return Err("Unsupported/nonfinite scene emitter camera or0A mode".into());
        }
        self.advance_scene_tick_in_context(
            set,
            commands,
            source,
            target,
            source_points,
            target_points,
            Some(camera),
            view,
        )
    }
    fn needs_scene_emission_camera(set: &Particles) -> bool {
        set.generators
            .iter()
            .any(|g| g.ops[0].iter().any(|op| op.code == 0x0a))
    }
    #[allow(clippy::too_many_arguments)]
    fn advance_scene_tick_in_context(
        &mut self,
        set: &Particles,
        commands: &[ActionOp],
        source: &Pose<'_>,
        target: &Pose<'_>,
        source_points: &[Point],
        target_points: &[Point],
        camera: Option<SceneEmissionCamera>,
        view: Option<scene::ViewContext>,
    ) -> Result<(), String> {
        if self.tick == u32::MAX
            || commands.len() > 4096
            || commands.iter().any(|op| {
                let generator = match *op {
                    ActionOp::Launch { generator, .. }
                    | ActionOp::SoftStop(generator)
                    | ActionOp::HardStop(generator) => generator,
                };
                usize::from(generator) >= set.generators.len()
            })
        {
            return Err("Invalid scene particle command batch".into());
        }
        self.source_points = source_points.to_vec();
        self.target_points = target_points.to_vec();
        self.target_pose = Some((target.world, target.bones.to_vec(), target.size));
        self.scene_emission_camera = camera;
        self.scene_view_context = view;
        let result = self.service_action_tick(set, commands, &[], source);
        self.scene_emission_camera = None;
        self.scene_view_context = None;
        result?;
        self.scene_history
            .retain(|id, _| self.particles.iter().any(|p| p.id == *id));
        Ok(())
    }

    fn service_action_tick(
        &mut self,
        set: &Particles,
        commands: &[ActionOp],
        transfers: &[ActionTransfer],
        source: &Pose<'_>,
    ) -> Result<(), String> {
        let installed = ops_j::install(self);
        let result = self.service_action_tick_inner(set, commands, transfers, source);
        ops_j::uninstall(self, installed);
        result
    }
    fn service_action_tick_inner(
        &mut self,
        set: &Particles,
        commands: &[ActionOp],
        transfers: &[ActionTransfer],
        source: &Pose<'_>,
    ) -> Result<(), String> {
        let mut updated = Vec::new();
        for (n, command) in commands.iter().enumerate() {
            for t in transfers.iter().filter(|t| usize::from(t.after) == n) {
                let outcome =
                    self.transfer_generator(set, usize::from(t.from), usize::from(t.to), source)?;
                updated.extend(outcome.replacement.filter(|_| outcome.transferred > 0));
            }
            match *command {
                ActionOp::Launch {
                    generator,
                    duration,
                } => {
                    if let Some(slot) = self.launch(
                        set,
                        usize::from(generator),
                        Some(f32::from(duration.max(1))),
                        source,
                    ) {
                        self.emitter(set, slot, source, None);
                        updated.push(slot);
                    }
                }
                ActionOp::SoftStop(g) => {
                    self.cleanup_generator(usize::from(g), false);
                }
                ActionOp::HardStop(g) => {
                    self.cleanup_generator(usize::from(g), true);
                }
            }
        }
        for t in transfers
            .iter()
            .filter(|t| usize::from(t.after) >= commands.len())
        {
            let outcome =
                self.transfer_generator(set, usize::from(t.from), usize::from(t.to), source)?;
            // A replacement that emitted for its elements has had this
            // tick's emission step; a zero-element active clone has not.
            updated.extend(outcome.replacement.filter(|_| outcome.transferred > 0));
        }
        self.step_particles(set, source, &updated);
        Ok(())
    }

    /// Scheduler 3F (SPEC-action-3f-active-transfer): transfer this
    /// simulation's `from` work into `to`, synchronously in the current tick.
    ///
    /// One simulation holds one source/target pair's work, so every top-level
    /// `from` instance here matches the clone-path selector (base equal,
    /// target equal). Each old particle element, newest first, drives one
    /// replacement emission with the interval overridden to trunc(delta + 1)
    /// and a cleared accumulator, then the replacement is soft-stopped and the
    /// old element is destroyed without its death program. The replacement
    /// is born from TO's own creation chain in its own frame and inherits only
    /// the parent's transient sort state (sort key, cached view point; this
    /// runtime models no separate first-update grace step), plus the
    /// inheritance ops it implements (47). Any other inheritance op in TO
    /// refuses the transfer before anything changes.
    pub fn transfer_generator(
        &mut self,
        set: &Particles,
        from: usize,
        to: usize,
        pose: &Pose<'_>,
    ) -> Result<TransferOutcome, String> {
        if from.max(to) >= set.generators.len() {
            return Err("3F transfer generator outside the particle set".into());
        }
        let g = &set.generators[from];
        let branch = g.transfer_branch();
        let old: Vec<usize> = self
            .instances
            .iter()
            .enumerate()
            .filter_map(|(i, v)| {
                v.as_ref()
                    .filter(|v| v.generator == from && v.launched && v.parent.is_none())
                    .map(|_| i)
            })
            .collect();
        let elements = self
            .particles
            .iter()
            .filter(|p| old.contains(&p.instance))
            .count();
        if self
            .sound_particles
            .iter()
            .any(|p| old.contains(&p.instance))
        {
            return Err(format!(
                "3F active transfer of {} sound-particle elements is not implemented",
                String::from_utf8_lossy(&g.name)
            ));
        }
        if elements > 0 {
            if let Some(refusal) = transfer_inheritance_refusal(&set.generators[to]) {
                return Err(refusal);
            }
        }
        let mut outcome = TransferOutcome {
            branch,
            matched: old.len(),
            transferred: 0,
            replacement: None,
        };
        if old.is_empty() || (branch == TransferBranch::Shared && elements == 0) {
            if branch == TransferBranch::Clone && set.generators[to].keep_one() {
                // An unused single-persistent candidate takes one parentless
                // step, then is destroyed with whatever it bore.
                if let Some(slot) = self.launch(set, to, None, pose) {
                    self.emitter(set, slot, pose, None);
                    self.hard_destroy(vec![slot]);
                }
            }
            return Ok(outcome);
        }
        let slot = self
            .launch(set, to, None, pose)
            .ok_or("3F transfer replacement exceeds the instance bound")?;
        outcome.replacement = Some(slot);
        // In this runtime delta is the fixed one-tick step.
        let interval = (DT + 1.).trunc();
        for &o in &old {
            let ids: Vec<u32> = self
                .particles
                .iter()
                .filter(|p| p.instance == o)
                .map(|p| p.id)
                .rev()
                .collect();
            for id in ids {
                let Some(i) = self.particles.iter().position(|p| p.id == id) else {
                    continue;
                };
                let p = &self.particles[i];
                let parent = TransferParent {
                    rotation: p.rotation,
                    sort: p.sort,
                    view: self.weather_views.get(&id).copied(),
                };
                if let Some(r) = self.instances[slot].as_mut() {
                    // Start emission: elapsed, accumulator and pending stop
                    // cleared.
                    r.elapsed = 0.;
                    r.countdown = 0.;
                    r.stopped = false;
                }
                self.emitter_inner(set, slot, pose, None, Some((&parent, interval)));
                if let Some(r) = self.instances[slot].as_mut() {
                    r.stopped = true;
                }
                // Destroyed without its death program. A riding child clone
                // loses its backlink and lives on, orphaned, while it owns
                // particles.
                if let Some(i) = self.particles.iter().position(|p| p.id == id) {
                    let p = self.particles.remove(i);
                    if let Some(Some(inst)) = self.instances.get_mut(p.instance) {
                        inst.live = inst.live.saturating_sub(1);
                    }
                }
                outcome.transferred += 1;
            }
            if branch == TransferBranch::Clone {
                self.instances[o] = None;
            }
        }
        Ok(outcome)
    }

    /// Select all clones of the resolved resource in this simulation's captured
    /// source/target pair. Stable action scoping is an explicit adaptation;
    /// this does not emulate the native unscoped/special-resource path.
    pub fn cleanup_generator(&mut self, generator: usize, hard: bool) -> usize {
        let doomed = self
            .instances
            .iter()
            .enumerate()
            .filter_map(|(i, v)| v.as_ref().filter(|v| v.generator == generator).map(|_| i))
            .collect::<Vec<_>>();
        let matched = doomed.len();
        if !hard {
            for i in doomed {
                if let Some(v) = self.instances[i].as_mut() {
                    v.stopped = true;
                    if let Some(d) = v.duration {
                        v.elapsed = v.elapsed.max(d);
                    }
                }
            }
            return matched;
        }
        self.hard_destroy(doomed);
        matched
    }

    /// Hard-destroy instances `doomed` with their particles, riding child
    /// generators and sound objects, bypassing death programs.
    fn hard_destroy(&mut self, mut doomed: Vec<usize>) {
        loop {
            let particles = self
                .particles
                .iter()
                .filter(|p| doomed.contains(&p.instance))
                .map(|p| p.id)
                .chain(
                    self.sound_particles
                        .iter()
                        .filter(|p| doomed.contains(&p.instance))
                        .map(|p| p.id),
                )
                .collect::<Vec<_>>();
            let added = self
                .instances
                .iter()
                .enumerate()
                .filter_map(|(i, v)| {
                    v.as_ref()
                        .filter(|v| v.parent.is_some_and(|p| particles.contains(&p)))
                        .map(|_| i)
                })
                .filter(|i| !doomed.contains(i))
                .collect::<Vec<_>>();
            if added.is_empty() {
                break;
            }
            doomed.extend(added);
        }
        // Force retirement bypasses ordinary death programs and their bursts.
        self.particles.retain(|p| !doomed.contains(&p.instance));
        for p in &mut self.particles {
            if p.child.is_some_and(|i| doomed.contains(&i)) {
                p.child = None;
            }
        }
        let mut i = 0;
        while i < self.sound_particles.len() {
            if doomed.contains(&self.sound_particles[i].instance) {
                let p = self.sound_particles.remove(i);
                self.sound_events.push(SoundEvent::Stop {
                    particle: p.id,
                    total: p.total,
                    hard: true,
                });
            } else {
                i += 1;
            }
        }
        for i in doomed {
            self.instances[i] = None;
        }
    }
    /// Routine ticks simulated so far.
    pub fn tick(&self) -> u32 {
        self.tick
    }
    pub fn live_particles(&self) -> usize {
        self.particles.len()
    }
    /// No future births/tails or undelivered sound lifecycle events remain.
    /// A zero current particle count alone does not establish emitter idleness.
    pub fn is_idle(&self) -> bool {
        self.instances.iter().all(Option::is_none)
            && self.particles.is_empty()
            && self.sound_particles.is_empty()
            && self.sound_events.is_empty()
    }
    /// Advance until `tick` ticks have run.
    #[allow(clippy::too_many_arguments)]
    pub fn advance_to_between_points(
        &mut self,
        set: &Particles,
        schedule: &Schedule,
        tick: u32,
        source: &Pose<'_>,
        target: &Pose<'_>,
        source_points: &[Point],
        target_points: &[Point],
    ) {
        self.source_points = source_points.to_vec();
        self.target_points = target_points.to_vec();
        self.target_pose = Some((target.world, target.bones.to_vec(), target.size));
        while self.tick < tick {
            self.step(set, schedule, source);
        }
    }
    pub fn advance_to_between(
        &mut self,
        set: &Particles,
        schedule: &Schedule,
        tick: u32,
        source: &Pose<'_>,
        target: &Pose<'_>,
    ) {
        self.source_points.clear();
        self.target_points.clear();
        self.target_pose = Some((target.world, target.bones.to_vec(), target.size));
        while self.tick < tick {
            self.step(set, schedule, source);
        }
    }
    pub fn advance_to(&mut self, set: &Particles, schedule: &Schedule, tick: u32, pose: &Pose<'_>) {
        self.target_pose = None;
        self.source_points.clear();
        self.target_points.clear();
        while self.tick < tick {
            self.step(set, schedule, pose);
        }
    }

    fn anchor(&self, g: &Generator, pose: &Pose<'_>) -> (Mat4, Quat, f32) {
        // re731: anchors 14/15 place the generator at the client's sun or
        // moon position (no rotation); emitter 11 re-queries it as it moves.
        if let (t @ (14 | 15), Some(celestial)) = (anchor_type(g.anchor), self.weather_celestial) {
            return (
                Mat4::from_translation(celestial[usize::from(t - 14)]),
                Quat::IDENTITY,
                1.,
            );
        }
        if let Some((world, bones, _)) = &self.target_pose {
            let source_point = self
                .source_points
                .get(usize::from(g.caster.index))
                .filter(|_| !g.caster.special())
                .unwrap_or(&g.caster);
            let target_point = self
                .target_points
                .get(usize::from(g.target.index))
                .filter(|_| !g.target.special())
                .unwrap_or(&g.target);
            let source_bone = pose
                .bones
                .get(usize::from(source_point.bone))
                .copied()
                .unwrap_or(Mat4::IDENTITY);
            let target_bone = bones
                .get(usize::from(target_point.bone))
                .copied()
                .unwrap_or(Mat4::IDENTITY);
            let mut source_position = pose
                .world
                .transform_point3(source_point.position(source_bone));
            let mut target_position = world.transform_point3(target_point.position(target_bone));
            if self.hit_points {
                let (from, to) = (pose.world.w_axis.truncate(), world.w_axis.truncate());
                if let Some(hit) = hit_point(
                    g.caster.index,
                    &self.source_points,
                    pose.bones,
                    pose.world,
                    to,
                ) {
                    source_position = hit;
                }
                if let Some(hit) =
                    hit_point(g.target.index, &self.target_points, bones, *world, from)
                {
                    target_position = hit;
                }
            }
            let source_heading = pose.world.to_scale_rotation_translation().1;
            let target_heading = world.to_scale_rotation_translation().1;
            let (source_offset, target_offset) = ops_c::anchor_offsets(g);
            source_position += source_heading * source_offset;
            target_position += target_heading * target_offset;
            let source_rotation = if source_point.special() {
                Quat::IDENTITY
            } else {
                source_bone.to_scale_rotation_translation().1
            };
            let target_rotation = if target_point.special() {
                Quat::IDENTITY
            } else {
                target_bone.to_scale_rotation_translation().1
            };
            let (frame, rotation) = match anchor_type(g.anchor) {
                2 | 8 => (
                    Mat4::from_rotation_translation(target_heading, target_position),
                    target_rotation,
                ),
                4 => (
                    Mat4::from_rotation_translation(source_heading, target_position),
                    target_rotation,
                ),
                5 => (
                    Mat4::from_rotation_translation(target_heading, source_position),
                    source_rotation,
                ),
                9 => (
                    pose.world * source_point.frame(source_bone),
                    source_rotation,
                ),
                10 => (*world * target_point.frame(target_bone), target_rotation),
                11 | 12 => {
                    let target = anchor_type(g.anchor) == 12;
                    let rotation = if target {
                        target_rotation
                    } else {
                        source_rotation
                    };
                    let forward = rotation * Vec3::Z;
                    let yaw = -forward.z.atan2(forward.x);
                    let actor = if target { *world } else { pose.world };
                    let local = if target {
                        target_point.position(target_bone)
                    } else {
                        source_point.position(source_bone)
                    };
                    (
                        actor * Mat4::from_translation(local) * Mat4::from_rotation_y(yaw),
                        rotation,
                    )
                }
                3 | 6 => {
                    let direction = target_position - source_position;
                    let length = direction.length();
                    let rotation = if length > 1e-6 {
                        Quat::from_rotation_arc(Vec3::Z, direction / length)
                    } else {
                        Quat::IDENTITY
                    };
                    return (
                        Mat4::from_rotation_translation(rotation, source_position),
                        source_rotation,
                        length.max(1e-3),
                    );
                }
                _ => (
                    Mat4::from_rotation_translation(source_heading, source_position),
                    source_rotation,
                ),
            };
            return (frame, rotation.normalize(), 1.);
        }
        let bone = |p: &Point| {
            pose.bones
                .get(usize::from(p.bone))
                .copied()
                .unwrap_or(Mat4::IDENTITY)
        };
        let source_point = self
            .source_points
            .get(usize::from(g.caster.index))
            .filter(|_| !g.caster.special())
            .unwrap_or(&g.caster);
        let target_point = self
            .target_points
            .get(usize::from(g.target.index))
            .filter(|_| !g.target.special())
            .unwrap_or(&g.target);
        let caster = bone(source_point);
        // Init 0x7B: point offsets turned by the actor's heading (world),
        // in the actor's own space here.
        let (source_offset, target_offset) = ops_c::anchor_offsets(g);
        let heading = pose.world.to_scale_rotation_translation().1;
        let actor_offset = |o: Vec3| pose.world.inverse().transform_vector3(heading * o);
        let position = source_point.position(caster) + actor_offset(source_offset);
        let bone_rotation = if source_point.special() {
            Quat::IDENTITY
        } else {
            caster.to_scale_rotation_translation().1.normalize()
        };
        let local = match anchor_type(g.anchor) {
            9 | 10 => source_point.frame(caster),
            11 | 12 => {
                // Stage S3x: the frame's local +x turns onto the
                // horizontal direction of the point's z axis.
                let forward = bone_rotation * Vec3::Z;
                let yaw = -forward.z.atan2(forward.x);
                Mat4::from_translation(position) * Mat4::from_rotation_y(yaw)
            }
            3 | 6 => {
                let target = self.target_pose.as_ref().map_or_else(
                    || target_point.position(bone(target_point)) + actor_offset(target_offset),
                    |(world, bones, _)| {
                        let frame = bones
                            .get(usize::from(target_point.bone))
                            .copied()
                            .unwrap_or(Mat4::IDENTITY);
                        pose.world
                            .inverse()
                            .transform_point3(world.transform_point3(target_point.position(frame)))
                    },
                );
                let d = target - position;
                let length = d.length();
                let rotation = if length > 1e-6 {
                    Quat::from_rotation_arc(Vec3::Z, d / length)
                } else {
                    Quat::IDENTITY
                };
                return (
                    pose.world * Mat4::from_rotation_translation(rotation, position),
                    bone_rotation,
                    length.max(1e-3),
                );
            }
            _ => Mat4::from_translation(position),
        };
        (pose.world * local, bone_rotation, 1.)
    }

    fn launch(
        &mut self,
        set: &Particles,
        generator: usize,
        duration: Option<f32>,
        pose: &Pose<'_>,
    ) -> Option<usize> {
        let g = &set.generators[generator];
        let (frame, bone_rotation, anchor_scale) = self.anchor(g, pose);
        self.add_instance(Instance {
            generator,
            duration,
            elapsed: 0.,
            countdown: 0.,
            frame,
            bone_rotation,
            anchor_scale,
            spawn: Vec3::from(g.create.position),
            emitted: 0,
            stopped: false,
            parent: None,
            launched: true,
            burst: false,
            live: 0,
            handoff: None,
            parent_raw: None,
        })
    }

    fn add_instance(&mut self, instance: Instance) -> Option<usize> {
        if let Some(i) = self.instances.iter().position(Option::is_none) {
            self.instances[i] = Some(instance);
            return Some(i);
        }
        if self.instances.len() >= MAX_INSTANCES {
            return None;
        }
        self.instances.push(Some(instance));
        Some(self.instances.len() - 1)
    }

    fn step(&mut self, set: &Particles, schedule: &Schedule, pose: &Pose<'_>) {
        let installed = ops_j::install(self);
        self.step_inner(set, schedule, pose);
        ops_j::uninstall(self, installed);
    }
    fn step_inner(&mut self, set: &Particles, schedule: &Schedule, pose: &Pose<'_>) {
        let now = self.tick;
        // Stops first: a routine's `kil*` stops its generators before it
        // launches them again on the same tick.
        for &(_, generator) in schedule.stops.iter().filter(|s| u32::from(s.0) == now) {
            for i in self.instances.iter_mut().flatten() {
                if i.launched && i.generator == usize::from(generator) {
                    i.stopped = true;
                }
            }
        }
        for launch in schedule.launches.iter().filter(|l| u32::from(l.at) == now) {
            let duration = f32::from(launch.duration.max(1));
            self.launch(set, usize::from(launch.generator), Some(duration), pose);
        }
        // Stage S3w: op 0x3F hand-offs after the tick's launches.
        for h in schedule.handoffs.iter().filter(|h| u32::from(h.at) == now) {
            self.handoff(set, usize::from(h.from), usize::from(h.to), pose);
        }
        self.step_particles(set, pose, &[]);
    }
    fn step_particles(&mut self, set: &Particles, pose: &Pose<'_>, updated: &[usize]) {
        self.haptic_requests.clear();
        // Generators: follow, emitter ops, emission.
        for index in 0..self.instances.len() {
            let Some(instance) = &self.instances[index] else {
                continue;
            };
            if instance.parent.is_some() || instance.burst || updated.contains(&index) {
                continue;
            }
            self.emitter(set, index, pose, None);
        }
        // Specialized sound objects stay above their next expiry step.
        // Ordinary voice completion is supplied by the audio backend, not
        // invented from the authored total used by a hard-stop fade command.
        for sound in &mut self.sound_particles {
            if sound.remaining - DT < 1. {
                sound.remaining = DT + 1.;
            }
            sound.remaining -= DT;
        }
        ops_g::update_sounds(self, set);
        // Particles: age, die, update.
        let mut i = 0;
        while i < self.particles.len() {
            self.particles[i].life -= DT;
            let p = &self.particles[i];
            let instance_done = self.instances[p.instance]
                .as_ref()
                .is_none_or(|inst| !self.can_emit(inst));
            // Stage S3w: a particle dies when less than one tick of its
            // life remains.
            let expired = if p.total > 0. {
                p.life < 1.
            } else {
                instance_done
            };
            if expired && !self.death(set, i, pose) {
                let p = self.particles.remove(i);
                if let Some(Some(inst)) = self.instances.get_mut(p.instance) {
                    inst.live = inst.live.saturating_sub(1);
                }
                continue;
            }
            self.update(set, i, pose);
            i += 1;
        }
        // Instances with nothing left to do.
        let alive: Vec<u32> = self.particles.iter().map(|p| p.id).collect();
        for slot in 0..self.instances.len() {
            let Some(instance) = &self.instances[slot] else {
                continue;
            };
            let orphan = instance.parent.is_some_and(|id| !alive.contains(&id));
            let finished = orphan || (instance.parent.is_none() && !self.can_emit(instance));
            if finished && instance.live == 0 {
                self.instances[slot] = None;
            } else if orphan {
                if let Some(inst) = &mut self.instances[slot] {
                    inst.stopped = true;
                }
            }
        }
        self.tick += 1;
    }

    /// Stage S3w: routine op 0x3F (SPEC-effects-2 §3.3): every live
    /// particle of `from` is removed (its riding child generator and that
    /// generator's particles first) and emits one batch of `to` in `to`'s
    /// own anchor frame, its init op 0x45 taking the particle's position,
    /// rotation and scale. Without a live particle `to` emits once at its
    /// anchor.
    fn handoff(&mut self, set: &Particles, from: usize, to: usize, pose: &Pose<'_>) {
        let sources: Vec<u32> = self
            .particles
            .iter()
            .filter(|p| p.generator == from)
            .map(|p| p.id)
            .collect();
        let (frame, _, _) = self.anchor(&set.generators[to], pose);
        if sources.is_empty() {
            self.batch(set, to, frame, None, pose, None);
            return;
        }
        for id in sources {
            let Some(i) = self.particles.iter().position(|p| p.id == id) else {
                continue;
            };
            let p = &self.particles[i];
            let world = particle_frame(p, self.instance_frame(p));
            let source = (world.transform_point3(Vec3::ZERO), p.rotation, p.scale);
            let inherited = self.scene_parent(id);
            self.remove(i);
            self.batch(set, to, frame, Some(source), pose, inherited);
        }
    }

    /// Stage S3w: remove particle `i` after its riding child generator and
    /// that generator's particles.
    fn remove(&mut self, i: usize) {
        let id = self.particles[i].id;
        if let Some(child) = self.particles[i].child {
            self.particles.retain(|c| c.instance != child);
            if let Some(slot) = self.instances.get_mut(child) {
                *slot = None;
            }
        }
        let Some(i) = self.particles.iter().position(|p| p.id == id) else {
            return;
        };
        let p = self.particles.remove(i);
        if let Some(Some(inst)) = self.instances.get_mut(p.instance) {
            inst.live = inst.live.saturating_sub(1);
        }
    }

    fn can_emit(&self, instance: &Instance) -> bool {
        !instance.stopped
            && !instance.burst
            && instance.duration.is_none_or(|d| instance.elapsed < d)
    }

    /// One emitter tick of instance `index`: section 0, then emission.
    fn emitter(
        &mut self,
        set: &Particles,
        index: usize,
        pose: &Pose<'_>,
        inherited: Option<&scene::Birth>,
    ) {
        self.emitter_inner(set, index, pose, inherited, None);
    }

    /// [`Self::emitter`]; `transfer` is a 3F step's parent element and its
    /// overriding interval: a single persistent generator then bears one
    /// particle per event regardless of its live count.
    fn emitter_inner(
        &mut self,
        set: &Particles,
        index: usize,
        pose: &Pose<'_>,
        inherited: Option<&scene::Birth>,
        transfer: Option<(&TransferParent, f32)>,
    ) {
        let Some(mut instance) = self.instances[index].take() else {
            return;
        };
        let g = &set.generators[instance.generator];
        let gen_t = instance
            .duration
            .map_or(0., |d| (instance.elapsed / d).clamp(0., 1.));
        let mut suppressed = false;
        // Emitter 0x04's rate (fixed interval, batch field), see ops_a;
        // emitter 0x17 sets the same from the day curve (ops_h).
        let mut rate04: Option<(f32, u32)> = None;
        for op in &g.ops[Section::Emitter as usize] {
            match op.code {
                0x17 => {
                    if let Some(context) = self.weather_context {
                        if let Some(r) =
                            ops_h::rate17(op, set, context.day_phase, &mut instance.countdown)
                        {
                            rate04 = Some(r);
                        }
                    }
                }
                // re738: emitter 0x15 skips this tick's emission when its
                // box is hidden; only "wholly behind the camera" is applied,
                // with the weather or area-effect view (ops_a).
                0x15 => {
                    let view = self
                        .weather_context
                        .map(|c| c.camera.view)
                        .or_else(|| self.scene_view_context.as_ref().map(|c| c.view));
                    if view.is_some_and(|v| {
                        ops_a::box_hidden(op, g, instance.frame, instance.spawn, v)
                    }) {
                        suppressed = true;
                        break;
                    }
                }
                0x04 => {
                    if let Some(r) = ops_a::rate04(op, set, g, gen_t, &mut instance.countdown) {
                        rate04 = Some(r);
                    }
                }
                0x05..=0x09 | 0x12..=0x14 => {
                    ops_a::patch(&mut self.init_patches, set, instance.generator, op, gen_t)
                }
                // The camera-distance gate, on any path with a camera (ops_j).
                0x0a => {
                    let point = instance.frame.transform_point3(instance.spawn);
                    if ops_j::camera_hidden(op, point, ops_j::emission_eye(self)) {
                        suppressed = true;
                        break;
                    }
                }
                0x11 if instance.parent.is_none() => {
                    let arg = op.word(0);
                    let weight = ((arg >> 2) & 0xff) as f32 / 255.;
                    let (anchor, bone_rotation, scale) = self.anchor(g, pose);
                    instance.bone_rotation = bone_rotation;
                    instance.anchor_scale = scale;
                    let (_, r0, t0) = instance.frame.to_scale_rotation_translation();
                    let (_, r1, t1) = anchor.to_scale_rotation_translation();
                    let t = if arg & 1 != 0 {
                        t0.lerp(t1, weight)
                    } else {
                        t0
                    };
                    let r = if arg & 2 != 0 {
                        r0.slerp(r1, weight)
                    } else {
                        r0
                    };
                    instance.frame = Mat4::from_rotation_translation(r.normalize(), t);
                }
                0x0b..=0x0d => {
                    if let Some(curve) = op.reference().and_then(|c| set.curves.get(c)) {
                        instance.spawn[usize::from(op.code - 0x0b)] =
                            curve.at(op.word(2), None, gen_t);
                    }
                }
                0x0e..=0x10 => {
                    if let Some(curve) = op.reference().and_then(|c| set.curves.get(c)) {
                        let angle = curve.at(op.word(2), None, gen_t) * PI;
                        let spin = match op.code {
                            0x0e => Mat4::from_rotation_x(angle),
                            0x0f => Mat4::from_rotation_y(angle),
                            _ => Mat4::from_rotation_z(angle),
                        };
                        instance.frame *= spin;
                    }
                }
                _ => (),
            }
        }
        let mut births = 0;
        // Emission starts each service with a nonnegative countdown: the
        // previous service adds an interval of at least one to the fixed
        // one-tick decrement. Retire corrupt state instead of looping forever
        // when adding a small interval cannot change a huge negative float.
        if !instance.countdown.is_finite() || instance.countdown < 0. {
            instance.countdown = 0.;
            instance.stopped = true;
            instance.burst = false;
        }
        if self.can_emit(&instance) || instance.burst {
            if g.keep_one() && !instance.burst {
                if instance.live == 0 || transfer.is_some() {
                    births = 1;
                }
            } else {
                instance.countdown -= DT;
                let own = rate04.map_or(f32::from(g.interval[0]), |r| r.0);
                let base = transfer.map_or(own, |(_, interval)| interval);
                let interval = |rng: &mut Rng| 1. + base + rng.rn(i32::from(g.interval[1])) as f32;
                let batch = rate04.map_or(g.batch(), |r| ops_a::batch(g, r.1));
                while instance.countdown < 0. {
                    births += batch;
                    instance.countdown += interval(&mut self.rng);
                    if instance.burst {
                        break;
                    }
                }
            }
        }
        instance.elapsed += DT;
        // Cull consumes the same interval/countdown/age work above. It skips
        // particle construction (and its random choices/children), not time.
        if suppressed {
            births = 0;
        }
        if g.create.kind == KIND_SOUND {
            // One sound (SPEC-effects §9: op 0x4C stops the emission).
            if births > 0 {
                if let Some(wave) = g
                    .wave
                    .filter(|_| self.sound_particles.len() < MAX_PARTICLES)
                {
                    if let Some(id) = self.allocate_particle_id() {
                        let total = f32::from(g.create.life)
                            + self.rng.rn(i32::from(g.create.life_random)) as f32;
                        let state = ops_g::born(self, set, g);
                        self.sounds.push(wave);
                        self.sound_events.push(SoundEvent::Start {
                            particle: id,
                            wave,
                            total,
                            position: instance
                                .frame
                                .transform_point3(state.placed.unwrap_or(instance.spawn))
                                .to_array(),
                        });
                        self.sound_particles.push(SoundParticle {
                            id,
                            instance: index,
                            remaining: total,
                            total,
                            state,
                        });
                        instance.live += 1;
                    }
                }
            }
            instance.stopped = true;
            births = 0;
        }
        self.instances[index] = Some(instance);
        for _ in 0..births {
            self.birth(set, index, pose, inherited, transfer.map(|(p, _)| p));
        }
    }

    fn allocate_particle_id(&mut self) -> Option<u32> {
        if let Some(reserved) = &mut self.weather_reserved_ids {
            // At most reserved.len() candidates can be occupied, so this
            // terminates even when the cursor crosses u32::MAX.
            for _ in 0..=reserved.len() {
                let id = self.next_id;
                self.next_id = self.next_id.wrapping_add(1);
                if reserved.insert(id) {
                    return Some(id);
                }
            }
            None
        } else {
            let id = self.next_id;
            self.next_id = self.next_id.checked_add(1)?;
            Some(id)
        }
    }

    fn birth(
        &mut self,
        set: &Particles,
        index: usize,
        pose: &Pose<'_>,
        inherited: Option<&scene::Birth>,
        transfer: Option<&TransferParent>,
    ) {
        if self.particles.len() >= MAX_PARTICLES {
            return;
        }
        let Some(instance) = self.instances[index].as_ref() else {
            return;
        };
        let Some(next_emitted) = instance.emitted.checked_add(1) else {
            self.instances[index].as_mut().unwrap().stopped = true;
            return;
        };
        let Some(id) = self.allocate_particle_id() else {
            self.instances[index].as_mut().unwrap().stopped = true;
            return;
        };
        let instance = self.instances[index].as_mut().unwrap();
        let generator = instance.generator;
        let g = &set.generators[generator];
        let counter = instance.emitted;
        instance.emitted = next_emitted;
        instance.live += 1;
        let spawn = instance.spawn;
        let frame = instance.frame;
        let bone_rotation = instance.bone_rotation;
        let anchor_scale = instance.anchor_scale;
        let handoff = instance.handoff;
        let parent_raw = instance.parent_raw;
        let parent_id = instance.parent;
        let burst = instance.burst;
        let scene_parent = inherited
            .cloned()
            .or_else(|| parent_id.and_then(|id| self.scene_parent(id)));
        let (frame_scale, particle_scale) = g.size_scales_between(
            pose.size,
            self.target_pose
                .as_ref()
                .map_or(pose.size, |(_, _, size)| *size),
        );
        // A beam's length stands in for its frame scale (SPEC-effects §8).
        let frame_scale = if matches!(anchor_type(g.anchor), 3 | 6) {
            Vec3::ONE
        } else {
            frame_scale
        };
        let life = f32::from(g.create.life) + self.rng.rn(i32::from(g.create.life_random)) as f32;
        let frames = g
            .visual
            .and_then(|v| set.visuals.get(usize::from(v)))
            .map_or(1, Visual::frame_count);
        let mut p = Particle {
            id,
            instance: index,
            generator,
            life,
            total: life,
            t: 0.,
            position: spawn,
            rotation: Vec3::ZERO,
            scale: Vec3::ONE,
            colour: [0x80; 4],
            uv: [0.; 2],
            frame: 0,
            frames,
            frame_time: 0.,
            frame_timer: 0.,
            blend: b'H',
            sort: 0.,
            morph: [0.; MAX_MORPH_TARGETS],
            weights: [1., 0., 0., 0.],
            frame_scale,
            particle_scale,
            regs: [0; REGISTERS],
            fixed: None,
            flags: g.create.flags,
            previous: None,
            heading: None,
            child: None,
            child_full: false,
            raw_origin: Vec3::ZERO,
            light: ops_b::born(g.create.kind),
            layer: Default::default(),
        };
        let single = g.single_file();
        let mut children = Vec::new();
        let mut bursts = Vec::new();
        let parent = ops_c::parent(self, g, parent_id, burst, handoff, transfer);
        let cx = ops_c::InitContext {
            set,
            generator: g,
            parent: parent.as_ref(),
            counter,
            handoff: handoff.map(|h| h.0),
            frame,
            frame_scale,
        };
        // Init 0x94 (ops_h): the point list copy, before the list when the
        // copy precedes the first 0x4E, else after this particle's list.
        let copy94 = ops_h::copies_first(g);
        let parent_generator = parent.as_ref().and_then(|q| q.generator());
        if copy94 == Some(true) {
            ops_h::copy_point_list(&mut self.init_patches, set, generator, parent_generator);
        }
        let init = ops_a::patched_init(
            &self.init_patches,
            generator,
            &g.ops[Section::Init as usize],
        );
        for op in init.iter() {
            let r = usize::from(op.reg);
            let rng = &mut self.rng;
            match op.code {
                0x02 | 0x0b | 0x12 => {
                    let v = if op.code == 0x02 && single {
                        Vec3::ZERO
                    } else {
                        op.v3(0)
                    };
                    set_vec(&mut p.regs, r, v);
                }
                0x03 | 0x0c | 0x13 => {
                    let d = Vec3::new(rng.rpm(op.f(0)), rng.rpm(op.f(1)), rng.rpm(op.f(2)));
                    add_vec(&mut p.regs, r, d);
                }
                // The client skips 0x06 (not 0x07) for a single-file
                // generator: its cluster reads the radius (cluster.rs).
                0x06 if single => (),
                0x06 | 0x07 => {
                    let radius = (op.f(1) + rng.r0(op.f(0))) / anchor_scale;
                    let z = rng.rpm(1.);
                    let az = rng.rpm(PI);
                    let ring = (1. - z * z).max(0.).sqrt();
                    let mut v = Vec3::new(ring * az.cos(), ring * az.sin(), z) * radius;
                    if op.code == 0x07 {
                        v *= op.v3(2);
                        v = Mat3::from_rotation_y(op.f(6)) * Mat3::from_rotation_x(op.f(5)) * v;
                    }
                    p.position += v;
                }
                // The direction from the particle's birth place (the
                // create op's position) to where the init list has moved it.
                0x08 | 0x41 => {
                    if !single {
                        let speed = if op.code == 0x08 {
                            op.f(0)
                        } else {
                            rng.rpm(op.f(0))
                        };
                        let away = (p.position - spawn).normalize_or_zero();
                        add_vec(&mut p.regs, r, away * speed);
                    }
                }
                0x09 => p.rotation = op.v3(0),
                0x0a => {
                    let d = Vec3::new(rng.rpm(op.f(0)), rng.rpm(op.f(1)), rng.rpm(op.f(2)));
                    p.rotation = (p.rotation + d).to_array().map(wrap).into();
                }
                // The client counts the particle being made (n + 1) and
                // keeps fmod(angle, 2 pi) - pi, not a wrap: a half turn.
                0x3b => {
                    let d = op.v3(0) * (counter + 1) as f32;
                    p.rotation = (p.rotation + d).to_array().map(ops_k::fmod_turn).into();
                }
                0x0f => p.scale = op.v3(0),
                0x10 => p.scale += Vec3::new(rng.r0(op.f(0)), rng.r0(op.f(1)), rng.r0(op.f(2))),
                0x11 => p.scale += Vec3::splat(rng.r0(op.f(0))),
                0x16 => p.colour = bytes(op.word(0)),
                // The client adds into the colour bytes: they wrap (ops_k).
                0x17 => {
                    let b = bytes(op.word(0));
                    for (c, n) in p.colour.iter_mut().zip(b).take(3) {
                        *c = (*c + rng.rn(n)) & 0xff;
                    }
                }
                0x18 => {
                    let g = rng.rn(bytes(op.word(0))[0]);
                    for c in p.colour.iter_mut().take(3) {
                        *c = (*c + g) & 0xff;
                    }
                }
                0x19 => {
                    if r + 1 < REGISTERS {
                        p.regs[r] = op.word(0);
                        p.regs[r + 1] = op.word(1);
                    }
                }
                0x1d => {
                    p.frame = 0;
                    p.frame_time = life / frames as f32;
                    p.frame_timer = p.frame_time;
                }
                0x1e => p.blend = op.word(0) as u8,
                0x1f => {
                    let elevation = op.f(7) + rng.rpm(op.f(8));
                    let steps = (op.word(10) & 0xffff) as i32;
                    let azimuth = if steps != 0 {
                        rng.rn(steps + 1) as f32 * TAU / (steps + 1) as f32
                    } else {
                        rng.rpm(PI)
                    };
                    let radius = op.f(1) + rng.r0(op.f(0));
                    let mut v = Vec3::new(
                        elevation.cos() * azimuth.cos(),
                        elevation.cos() * azimuth.sin(),
                        elevation.sin(),
                    ) * radius
                        * op.v3(2);
                    v = Mat3::from_rotation_y(op.f(6)) * Mat3::from_rotation_x(op.f(5)) * v;
                    if op.word(9) & 1 != 0 {
                        let (_, frame_rotation, _) = frame.to_scale_rotation_translation();
                        // The frame holds the actor heading; add the bone's own turn.
                        let relative = frame_rotation.inverse()
                            * (pose.world.to_scale_rotation_translation().1 * bone_rotation);
                        v = relative.normalize() * v;
                    }
                    p.position += v;
                }
                code @ (0x21..=0x2f | 0x33..=0x37 | 0x96) => {
                    let base = match code {
                        // re734: 0x96 is 0x22's handler (position Y base).
                        0x96 => p.position[1],
                        0x21..=0x23 => p.position[usize::from(code - 0x21)],
                        0x24..=0x26 => p.rotation[usize::from(code - 0x24)] / PI,
                        0x27..=0x29 => p.scale[usize::from(code - 0x27)],
                        0x2a..=0x2d => p.colour[usize::from(code - 0x2a)] as f32 / 255.,
                        0x2e | 0x2f => p.uv[usize::from(code - 0x2e)],
                        _ => 0.,
                    };
                    if r + 2 < REGISTERS {
                        p.regs[r] = op.word(1);
                        p.regs[r + 1] = op.word(2);
                        p.regs[r + 2] = base.to_bits();
                    }
                }
                0x31 => {
                    // re734: one uniform value in ±word 0 stored in
                    // registers N, N+1 and N+2 (SPEC-weather-census-re734 §1).
                    let v = rng.rpm(op.f(0));
                    if r + 2 < REGISTERS {
                        set_vec(&mut p.regs, r, Vec3::splat(v));
                    }
                }
                0x32 => { /* Scalar retained by Generator::distortion_scalar32; renderer does not read it. */
                }
                0x69 => {
                    if r + 2 < REGISTERS {
                        p.regs[r] = op.word(1);
                        p.regs[r + 1] = op.word(2);
                        p.regs[r + 2] = g.ops[Section::Update as usize]
                            .iter()
                            .take_while(|o| o.code != 0)
                            .position(|o| o.code == 0x2c)
                            .map_or(0, |n| n as u32 + 1);
                    }
                }
                0x82 => {
                    if r + 2 < REGISTERS {
                        p.regs[r] = op.word(1);
                        p.regs[r + 1] = op.word(2);
                        p.regs[r + 2] = self
                            .actor_scope
                            .unwrap_or_default()
                            .scalar(op.word(4) as u8, op.f(3))
                            .to_bits();
                    }
                }
                // re734: 0x64/0x65/0x66/0x68/0x8C are the same (curve, mode)
                // day bindings as 0x60-0x63 (SPEC-weather-census-re734 §2).
                // re738: 0x78/0x81/0x84/0x8B/0x8D share 0x75's handler
                // (curve at N, mode at N+1; SPEC-weather-flare-flash-re738
                // §4).
                0x60..=0x66
                | 0x68
                | 0x6c..=0x70
                | 0x8c
                | 0x75
                | 0x76
                | 0x78
                | 0x81
                | 0x84
                | 0x8b
                | 0x8d => {
                    if r + 1 < REGISTERS {
                        p.regs[r] = op.word(1);
                        p.regs[r + 1] = op.word(2);
                    }
                }
                0x58 => ops_b::init_light(&mut p, op),
                0x7c | 0x7d => ops_b::init_light_curve(&mut p, op),
                0x3d => {
                    if r + 3 < REGISTERS {
                        let d = p.position - spawn;
                        p.regs[r + 3] = (-d.z.atan2(d.x)).to_bits();
                    }
                }
                0x3e..=0x40 => {
                    let w = r + usize::from(op.code - 0x3e);
                    if w < REGISTERS {
                        p.regs[w] = (op.f(0) + rng.rpm(op.f(1))).to_bits();
                    }
                }
                0x42 => {
                    // Stage S3w: the zone-collision ray from one unit above
                    // to six below the spawn point (Y down); no hit, no
                    // change (SPEC-effects-2 §7).
                    let world = frame.transform_point3(p.position * frame_scale);
                    let hit = pose
                        .ground
                        .and_then(|ray| ray(world - Vec3::Y, world + Vec3::Y * 6.));
                    if let Some(hit) = hit.filter(|h| h.is_finite()) {
                        let local = frame.inverse().transform_point3(hit);
                        p.position = local / frame_scale.max(Vec3::splat(1e-3));
                    }
                }
                // 0x86 (ops_h) is 0x45 without the parent's rotation.
                0x45 | 0x86 => {
                    // SPEC-action-3f-active-transfer (op 45): the parent's
                    // local position adds to the new one. Kept apart for
                    // the 2D raw position only, so a set with no 2D
                    // generator keeps it zero: nothing could read it, and
                    // the cast and weather checkpoints do not encode it.
                    p.raw_origin = parent_raw
                        .or_else(|| {
                            parent_id.and_then(|id| {
                                self.particles
                                    .iter()
                                    .find(|q| q.id == id)
                                    .map(|q| q.position + q.raw_origin)
                            })
                        })
                        .filter(|_| {
                            set.generators
                                .iter()
                                .any(|g| screen::projected(g.create.flags))
                        })
                        .unwrap_or(Vec3::ZERO);
                    // Stage S3w: a hand-off batch takes its source
                    // particle's place, rotation and scale.
                    if self.scene_view_context.is_some() {
                        if let Some(parent) = &scene_parent {
                            p.position += parent.position;
                        }
                    } else if let Some((world, rotation, scale)) = handoff {
                        p.position = frame.inverse().transform_point3(world)
                            / frame_scale.max(Vec3::splat(1e-3));
                        if op.code == 0x45 {
                            p.rotation = rotation;
                            p.scale = scale;
                        }
                    }
                }
                0x30 => p.sort = op.f(0),
                0x72 => {
                    let k = if op.f(1) == 0. { 1. } else { op.f(1) };
                    p.sort = op.f(0) * (1. + (pose.size - 1.) * k);
                }
                0x67 => {
                    let v = get_vec(&p.regs, r);
                    p.position += v * life;
                    set_vec(&mut p.regs, r, -v);
                }
                0x91 => {
                    if r < REGISTERS {
                        p.regs[r] = u32::from_le_bytes(p.colour.map(|c| c.clamp(0, 255) as u8));
                    }
                }
                0x8f | 0x90 => {
                    // Stage S3w: the zone light once at birth (0x8F the
                    // caster's light area: the viewer has one); nothing
                    // without a zone.
                    if let Some(light) = pose.light {
                        for (c, l) in p.colour.iter_mut().zip(light) {
                            *c = tinted(*c, l);
                        }
                    }
                }
                0x44 | 0x53 | 0x6a => {
                    if let Some(child) = op.reference() {
                        children.push((child, op.code != 0x44));
                    }
                }
                0x54 | 0x55 | 0x59..=0x5f | 0x74 | 0x77 | 0x80 | 0x83 | 0x85 => {
                    ops_d::init(op, g, &mut p)
                }
                0x3c => {
                    if let Some(burst) = op.reference() {
                        let prepared = self.scene_view_context.as_ref().map(|_| scene::Birth {
                            position: p.position,
                            q: Vec3::ZERO,
                            visibility: 1.,
                            sort: p.sort,
                        });
                        bursts.push((burst, prepared));
                    }
                }
                code if ops_f::init_op(code) => {
                    ops_f::init(op, &mut p, cx.parent.and_then(|q| q.light()))
                }
                code if ops_c::init_op(code) => ops_c::init(op, &mut p, rng, &cx),
                0x89 | 0x93 => ops_h::init(op, g, &mut p),
                _ => (),
            }
        }
        drop(init);
        if copy94 == Some(false) {
            ops_h::copy_point_list(&mut self.init_patches, set, generator, parent_generator);
        }
        if p.flags & (FLAG_WORLD | FLAG_BONE_COPY) != 0 {
            p.fixed = Some(frame);
        }
        if let Some(parent) = transfer {
            // Transient sort state only; nothing positional.
            p.sort = parent.sort;
            if let Some(view) = parent.view {
                self.weather_views.insert(id, view);
            }
        }
        let world = particle_frame(&p, frame);
        let raw = p.position + p.raw_origin;
        if self.scene_view_context.is_some() {
            let parent = scene_parent;
            if let Some(parent) = &parent {
                p.sort = parent.sort;
            }
            self.scene_history.insert(
                id,
                SceneDistanceHistory {
                    generator,
                    q: parent.as_ref().map_or(Vec3::ZERO, |h| h.q),
                    local: scene::local(&p),
                    visibility: parent.map_or(1., |h| h.visibility),
                },
            );
        }
        self.particles.push(p);
        for (child, full) in children {
            let g = &set.generators[child];
            let spawned = self.add_instance(Instance {
                generator: child,
                duration: None,
                elapsed: 0.,
                countdown: 0.,
                frame: world,
                bone_rotation,
                anchor_scale: 1.,
                spawn: Vec3::from(g.create.position),
                emitted: 0,
                stopped: false,
                parent: Some(id),
                launched: false,
                burst: false,
                live: 0,
                handoff: None,
                parent_raw: None,
            });
            if let (Some(slot), Some(last)) = (spawned, self.particles.last_mut()) {
                last.child = Some(slot);
                last.child_full = full;
            }
        }
        let outer = self.burst_parent.replace(id);
        for (burst, prepared) in bursts {
            // re738: in weather, init 0x3C runs the named generator's own
            // emitter; its particles take that generator's anchor frame
            // unless their create flags carry bit 23 (copy the parent's
            // frame). Lufaise's strike chains author every link at its own
            // camera-relative position, so riding the parent's world frame
            // pushed the bolts 1,000-2,700 units out (SPEC-weather-flare-
            // flash-re738 §1).
            let frame = if self.weather_celestial.is_some()
                && set.generators[burst].create.flags & FLAG_BONE_COPY == 0
            {
                self.anchor(&set.generators[burst], pose).0
            } else {
                world
            };
            self.burst(set, burst, frame, pose, prepared, raw);
        }
        self.burst_parent = outer;
    }

    fn burst(
        &mut self,
        set: &Particles,
        generator: usize,
        frame: Mat4,
        pose: &Pose<'_>,
        inherited: Option<scene::Birth>,
        parent_raw: Vec3,
    ) {
        self.batch_from(
            set,
            generator,
            frame,
            None,
            pose,
            inherited,
            Some(parent_raw),
        );
    }

    /// One batch of `generator` in the fixed `frame` (bursts; Stage S3w:
    /// hand-offs with their source particle).
    fn batch(
        &mut self,
        set: &Particles,
        generator: usize,
        frame: Mat4,
        handoff: Option<(Vec3, Vec3, Vec3)>,
        pose: &Pose<'_>,
        inherited: Option<scene::Birth>,
    ) {
        self.batch_from(set, generator, frame, handoff, pose, inherited, None);
    }

    /// [`Self::batch`] with a death burst's dying particle's native local
    /// position (`parent_raw`).
    #[allow(clippy::too_many_arguments)]
    fn batch_from(
        &mut self,
        set: &Particles,
        generator: usize,
        frame: Mat4,
        handoff: Option<(Vec3, Vec3, Vec3)>,
        pose: &Pose<'_>,
        inherited: Option<scene::Birth>,
        parent_raw: Option<Vec3>,
    ) {
        let g = &set.generators[generator];
        let frame = if self.scene_view_context.is_some() {
            // The closed scene capability proves no attachment frame G. This
            // is typed absence, not a fallback for failed decomposition:45
            // adds parent stored position, never parent mesh L/scale/Euler.
            Mat4::IDENTITY
        } else {
            let (_, rotation, translation) = frame.to_scale_rotation_translation();
            Mat4::from_rotation_translation(rotation.normalize(), translation)
        };
        let Some(slot) = self.add_instance(Instance {
            generator,
            duration: Some(1.),
            elapsed: 0.,
            countdown: 0.,
            frame,
            bone_rotation: Quat::IDENTITY,
            anchor_scale: 1.,
            spawn: Vec3::from(g.create.position),
            emitted: 0,
            stopped: false,
            parent: None,
            launched: false,
            burst: true,
            live: 0,
            handoff,
            parent_raw,
        }) else {
            return;
        };
        self.emitter(set, slot, pose, inherited.as_ref());
        // The burst's one batch has read the dying particle's raw position;
        // bursts never emit again, so the instance drops it. The cast and
        // weather checkpoints rely on this: they do not encode it.
        if let Some(instance) = self.instances[slot].as_mut() {
            instance.parent_raw = None;
        }
    }

    /// Run the death list of particle `i`; `true` when it restarts its life.
    fn death(&mut self, set: &Particles, i: usize, pose: &Pose<'_>) -> bool {
        let mut generator = self.particles[i].generator;
        let mut restart = false;
        let mut bursts = Vec::new();
        for _ in 0..4 {
            let mut next = None;
            for op in &set.generators[generator].ops[Section::Death as usize] {
                match op.code {
                    0x01 => bursts.extend(op.reference()),
                    0x05 => restart = true,
                    0x06 => next = op.reference(),
                    _ => (),
                }
            }
            match next {
                Some(n) => generator = n,
                None => break,
            }
        }
        let p = &self.particles[i];
        let frame = self.instance_frame(p);
        let world = particle_frame(p, frame);
        let inherited = self.scene_parent(p.id);
        let raw = p.position + p.raw_origin;
        let outer = self.burst_parent.replace(p.id);
        for burst in bursts {
            self.burst(set, burst, world, pose, inherited.clone(), raw);
        }
        self.burst_parent = outer;
        if restart {
            let p = &mut self.particles[i];
            p.life = p.total;
        }
        restart
    }

    fn instance_frame(&self, p: &Particle) -> Mat4 {
        p.fixed.unwrap_or_else(|| {
            self.instances[p.instance]
                .as_ref()
                .map_or(Mat4::IDENTITY, |i| i.frame)
        })
    }

    fn scene_parent(&self, id: u32) -> Option<scene::Birth> {
        let p = self.particles.iter().find(|p| p.id == id)?;
        let h = self.scene_history.get(&id)?;
        Some(scene::Birth {
            position: p.position,
            q: h.q,
            visibility: h.visibility,
            sort: p.sort,
        })
    }
    fn update(&mut self, set: &Particles, i: usize, pose: &Pose<'_>) {
        if self.weather_lightning.as_ref().is_some_and(|p| p.stopped()) {
            return;
        }
        let mut generator = self.particles[i].generator;
        let single = set.generators[generator].single_file();
        let mut runs = 0;
        let mut child_emit = false;
        // Update 0x46: the child's camera-space orientation this update.
        let mut child_camera: Option<Mat3> = None;
        let mut weather_factor: f32 = 1.;
        let mut scene_factor: f32 = 1.;
        let mut lightning_point = None;
        // re738: the live 53 point and query for a following 60.
        let mut live_point: Option<(
            weather::lightning::PreparedPoint,
            weather::lightning::Query53,
        )> = None;
        // Update 0x60 reads the previous placement's view point and sort
        // key: the particle as the last update left it (ops_j).
        let placed = self.weather_context.and_then(|context| {
            let p = &self.particles[i];
            set.generators[generator].ops[2]
                .iter()
                .any(|o| o.code == 0x60)
                .then(|| ops_j::placement(p, self.instance_frame(p), context.camera))
        });
        loop {
            let mut next = None;
            let ops = &set.generators[generator].ops[Section::Update as usize];
            let p = &mut self.particles[i];
            // Confirmed69/44 fixtures overwrite a later2C in this same update.
            // Keep mutable operands local to this particle, not the shared cache.
            let mut damping_overrides = [None; MAX_OPS];
            for (op_index, op) in ops.iter().enumerate() {
                let r = usize::from(op.reg);
                let curve = |p: &Particle| -> Option<(&CurvePoints, u32, f32)> {
                    let c = (*p.regs.get(r)? as usize).checked_sub(1)?;
                    Some((
                        set.curves.get(c)?,
                        *p.regs.get(r + 1)?,
                        f32::from_bits(*p.regs.get(r + 2).unwrap_or(&0)),
                    ))
                };
                match op.code {
                    0x53 if self.weather_lightning.is_some() => {
                        let Some(context) = self.weather_context else {
                            self.weather_lightning.as_mut().unwrap().error =
                                Some("candidate lightning camera unavailable".into());
                            return;
                        };
                        let frame = p.fixed.unwrap_or_else(|| {
                            self.instances[p.instance]
                                .as_ref()
                                .map_or(Mat4::IDENTITY, |i| i.frame)
                        });
                        let world = particle_frame(p, frame).transform_point3(Vec3::ZERO);
                        let view = weather::visibility::view_point(p, frame, context.camera);
                        let point = weather::lightning::PreparedPoint {
                            view: view.to_array(),
                            world: world.to_array(),
                            sort: 0.,
                        };
                        let result =
                            weather::lightning::Query53::from_words(&op.args).and_then(|q| {
                                self.weather_lightning
                                    .as_mut()
                                    .unwrap()
                                    .query(p.id, generator, op_index, point, q)
                            });
                        match result {
                            Ok(Some((point, factor))) => {
                                lightning_point = Some(point);
                                weather_factor *= factor;
                            }
                            Ok(None) => return,
                            Err(error) => {
                                self.weather_lightning.as_mut().unwrap().error = Some(error);
                                return;
                            }
                        }
                    }
                    0x60 if self.weather_lightning.is_some() => {
                        let Some(prepared) = lightning_point else {
                            self.weather_lightning.as_mut().unwrap().error =
                                Some("candidate 60 lacks current 53 point".into());
                            return;
                        };
                        let state = weather::lightning::ParticleState {
                            prepared,
                            colour: p.colour.map(|c| c.clamp(0, 255) as u8),
                            factor: weather_factor,
                        };
                        let result = weather::lightning::Flash60::from_words(&op.args)
                            .and_then(|f| self.weather_lightning.as_mut().unwrap().flash(f, state));
                        if let Err(error) = result {
                            self.weather_lightning.as_mut().unwrap().error = Some(error);
                            return;
                        }
                    }
                    // re738: the live 53/60 pair (no candidate replay):
                    // 53 refreshes the prepared view point Q and its sort
                    // key K; 60 queues the contribution with its gates and
                    // distance ramp applied. Visibility (53's coverage or
                    // Boolean result) and the screen-radius ramp are the
                    // host's, from the scene depth and the projection, so
                    // only a zero factor before 53 suppresses here.
                    0x53 => {
                        if let (Some(context), Ok(query)) = (
                            self.weather_context,
                            weather::lightning::Query53::from_words(&op.args),
                        ) {
                            let frame = p.fixed.unwrap_or_else(|| {
                                self.instances[p.instance]
                                    .as_ref()
                                    .map_or(Mat4::IDENTITY, |i| i.frame)
                            });
                            let world = particle_frame(p, frame).transform_point3(Vec3::ZERO);
                            let view = weather::visibility::view_point(p, frame, context.camera);
                            let sort = if p.flags & (1 << 22) != 0 {
                                p.sort
                            } else {
                                p.sort - view.z
                            };
                            self.weather_views.insert(p.id, view.to_array());
                            live_point = Some((
                                weather::lightning::PreparedPoint {
                                    view: view.to_array(),
                                    sort,
                                    world: world.to_array(),
                                },
                                query,
                            ));
                        }
                    }
                    0x60 => {
                        if let (Some(context), Some((point, query)), Ok(flash)) = (
                            self.weather_context,
                            live_point,
                            weather::lightning::Flash60::from_words(&op.args),
                        ) {
                            let colour = [0, 1, 2].map(|c| p.colour[c].clamp(0, 255) as u8);
                            if let Some(flash) = flash.live(
                                point,
                                colour,
                                weather_factor,
                                context.camera.eye(),
                                query,
                            ) {
                                if self.weather_flashes.len() < weather::MAX_SCREEN_FLASHES {
                                    self.weather_flashes.push(flash);
                                }
                            }
                        } else if let (Some(context), Some(placed)) = (self.weather_context, placed)
                        {
                            // Any other 60: the general flash (ops_j).
                            let point =
                                live_point.map_or(placed, |(point, _)| ops_j::PlacedPoint {
                                    view: Vec3::from(point.view),
                                    world: Vec3::from(point.world),
                                    sort: point.sort,
                                });
                            let probe = live_point.map(|(_, q)| (q.radius(), q.is_boolean()));
                            if let Some(flash) = ops_j::flash(
                                op,
                                point,
                                p.colour,
                                weather_factor * scene_factor,
                                context.camera.eye(),
                                self.actor_scope.unwrap_or_default(),
                                probe,
                            ) {
                                if self.weather_flashes.len() < weather::MAX_SCREEN_FLASHES {
                                    self.weather_flashes.push(flash);
                                }
                            }
                        }
                    }
                    0x3c..=0x3e => {
                        if let Some(context) = self.weather_context {
                            p.colour[usize::from(op.code - 0x3c)] = i32::from(
                                weather::visibility::day_rgb(set, &p.regs, r, context.day_phase),
                            );
                        }
                    }
                    0x3f => {
                        if let Some(context) = self.weather_context {
                            weather_factor *=
                                weather::visibility::day_factor(set, &p.regs, r, context.day_phase);
                        }
                    }
                    // Day-curve writes (ops_h): 40/41/42 scale x/y/z; 67/68
                    // rotation y/z (the curve read as an angle); 6C position
                    // y = base + curve. None repeats the day.
                    0x40..=0x42 | 0x67 | 0x68 | 0x6c => {
                        if let Some(context) = self.weather_context {
                            let day = context.day_phase;
                            match op.code {
                                0x40..=0x42 => {
                                    ops_h::day_scale(set, p, r, day, usize::from(op.code - 0x40))
                                }
                                0x67 | 0x68 => {
                                    ops_h::day_angle(set, p, r, day, usize::from(op.code - 0x66))
                                }
                                _ => ops_e::day_position(set, p, r, day, 1),
                            }
                        }
                    }
                    0x48 => {
                        if self.weather_context.is_some() {
                            // re734: the band fade on 2E's cached distance.
                            let point = Vec3::from(
                                self.weather_views.get(&p.id).copied().unwrap_or([0.; 3]),
                            );
                            let (factor, retire) = weather::visibility::band_factor(op, point);
                            weather_factor *= factor;
                            if retire {
                                p.life = 1.;
                            }
                        }
                    }
                    // re731: 45 shows the flip-book frame of the moon phase;
                    // 4F (12 entries, moon phase) and 4E (8 entries, weekday)
                    // set the stored colour from their table, easing from the
                    // previous entry during the day's first game minute.
                    0x45 => {
                        if let Some(context) = self.weather_context {
                            let frame = context.calendar[0] as usize;
                            if frame < p.frames.max(1) {
                                p.frame = frame;
                            }
                        }
                    }
                    0x4e | 0x4f => {
                        if let Some(context) = self.weather_context {
                            let (count, index) = if op.code == 0x4f {
                                (12, context.calendar[0] as usize)
                            } else {
                                (8, context.calendar[1] as usize)
                            };
                            if op.args.len() > count {
                                let entry = |i: usize| bytes(op.word(1 + i));
                                let current = entry(index);
                                let value = if context.calendar[2] < 3600 {
                                    let previous = entry((index + count - 1) % count);
                                    let t = context.calendar[2] as f32 / 3600.;
                                    std::array::from_fn(|c| {
                                        (previous[c] as f32 + (current[c] - previous[c]) as f32 * t)
                                            as i32
                                    })
                                } else {
                                    current
                                };
                                // re734: 4E stores the weekday entry; 4F
                                // multiplies each stored channel by the
                                // phase entry / 128, truncated to a byte
                                // with wraparound (SPEC-weather-sky-raster-
                                // re734 §4.4; corrects re731's replace).
                                p.colour = if op.code == 0x4f {
                                    std::array::from_fn(|c| (p.colour[c] * value[c] / 128) & 0xff)
                                } else {
                                    value
                                };
                            }
                        }
                    }
                    0x2e => {
                        // A scene mesh with a model extent takes the scene's
                        // own distance; anything else the view point's.
                        let mut scene_mesh = false;
                        if let Some(context) = &self.scene_view_context {
                            let history = self.scene_history.get(&p.id);
                            let model = set.generators[p.generator].visual.and_then(|visual| {
                                context.models.iter().find(|m| m.visual == visual)
                            });
                            scene_mesh = model.is_some();
                            if scene_mesh {
                                scene_factor *=
                                    history.zip(model).map_or(0., |(history, model)| {
                                        scene::factor(op, scene::distance(history, model.radius()))
                                    });
                            }
                        }
                        if self.weather_context.is_some() && !scene_mesh {
                            // Native constructor cache is zero;2E precedes this
                            // update's placement refresh, even for invisible parents.
                            let point = Vec3::from(
                                self.weather_views.get(&p.id).copied().unwrap_or([0.; 3]),
                            );
                            let (factor, retire) = weather::visibility::distance_factor(op, point);
                            weather_factor *= factor;
                            if retire {
                                p.life = 1.;
                            }
                        }
                    }
                    0x44 => {
                        if generator != p.generator {
                            log::debug!(
                                "unimplemented cross-program69/44 instruction sharing; fallback retained"
                            );
                            continue;
                        }
                        if let Some((curve, mode, _)) = curve(p) {
                            if let Some(target) = p
                                .regs
                                .get(r + 2)
                                .and_then(|v| v.checked_sub(1))
                                .map(|v| v as usize)
                                .filter(|n| ops.get(*n).is_some_and(|o| o.code == 0x2c))
                            {
                                if target > op_index {
                                    if let Some(value) = damping_overrides.get_mut(target) {
                                        *value = Some(curve.at(mode, None, p.t));
                                    }
                                } else {
                                    log::debug!(
                                        "unimplemented cross-ordered69/44/2C mutable instruction sharing; authored fallback retained"
                                    );
                                }
                            }
                        }
                    }
                    0x5f => {
                        if let Some(context) = self.feedback_context.filter(|c| c.eligible) {
                            if r + 2 < REGISTERS && op.args.len() == 3 {
                                // p.sort is a separate authored bias, not native
                                // projected depth. Nonzero depth pipeline stays
                                // unimplemented rather than guessing that value.
                                if p.sort != 0. {
                                    log::debug!("feedback nonzero depth-bias pipeline unavailable");
                                    continue;
                                }
                                let frame = p.fixed.unwrap_or_else(|| {
                                    self.instances[p.instance]
                                        .as_ref()
                                        .map_or(Mat4::IDENTITY, |i| i.frame)
                                });
                                let mut position =
                                    particle_frame(p, frame).transform_point3(Vec3::ZERO);
                                let eye = Vec3::from(context.eye);
                                if p.flags & 4 != 0 {
                                    position += eye;
                                }
                                let curve =
                                    p.regs[r].checked_sub(1).and_then(|i| u16::try_from(i).ok());
                                let descriptor = FeedbackDescriptor {
                                    curve,
                                    mode: p.regs[r + 1],
                                    scale: f32::from_bits(p.regs[r + 2]),
                                };
                                match descriptor.evaluate(
                                    set,
                                    p.t,
                                    position.distance(eye),
                                    [op.f(0), op.f(1)],
                                    op.f(2),
                                ) {
                                    Ok(Some(value))
                                        if self.haptic_requests.len() < MAX_PARTICLES =>
                                    {
                                        self.haptic_requests.push(HapticRequest {
                                            at: self.tick,
                                            particle: p.id,
                                            descriptor,
                                            position: position.to_array(),
                                            actors: self.actor_scope,
                                            value,
                                        })
                                    }
                                    Ok(_) => (),
                                    Err(error) => {
                                        log::debug!("unrendered native feedback: {error}")
                                    }
                                }
                            }
                        }
                    }
                    0x0e => {
                        p.t = if p.total > 0. {
                            1. - p.life / p.total
                        } else {
                            0.
                        }
                    }
                    0x02 => p.position += get_vec(&p.regs, r) * DT,
                    0x03 => {
                        if !single {
                            add_vec(&mut p.regs, r, op.v3(0) * DT);
                        }
                    }
                    0x2c => {
                        let base = damping_overrides
                            .get(op_index)
                            .copied()
                            .flatten()
                            .unwrap_or_else(|| op.f(0));
                        let v = get_vec(&p.regs, r) * base.max(0.).powf(DT);
                        set_vec(&mut p.regs, r, v);
                    }
                    0x26 => ops_h::turn_velocity(p, op, r),
                    0x29 => {
                        let amplitude = reg_f(&p.regs, r);
                        let heading = reg_f(&p.regs, r + 3);
                        let age = p.total - p.life;
                        let offset = (age * op.f(0) / 60. + op.f(1)).sin() * amplitude * DT;
                        p.position.x += heading.cos() * offset;
                        p.position.z += heading.sin() * offset;
                    }
                    0x2b => {
                        let base = reg_f(&p.regs, r + 2);
                        let heading = reg_f(&p.regs, r + 3);
                        let age = p.total - p.life;
                        let offset = (age * op.f(0) / 60. + op.f(1)).sin() * base * DT;
                        p.position.z += heading.cos() * offset;
                        p.position.x += heading.sin() * offset;
                    }
                    0x05 => {
                        let v = p.rotation + get_vec(&p.regs, r) * DT;
                        p.rotation = v.to_array().map(wrap).into();
                    }
                    0x06 | 0x09 => add_vec(&mut p.regs, r, op.v3(0) * DT),
                    0x08 => p.scale += get_vec(&p.regs, r) * DT,
                    0x56 => ops_h::spin_x(set, p, r),
                    0x0f..=0x11 => {
                        if let Some((c, mode, base)) = curve(p) {
                            p.position[usize::from(op.code - 0x0f)] =
                                base + c.at(mode, Some(0.), p.t);
                        }
                    }
                    0x12..=0x14 => {
                        if let Some((c, mode, base)) = curve(p) {
                            p.rotation[usize::from(op.code - 0x12)] =
                                wrap_once(c.at(mode, Some(base), p.t) * PI);
                        }
                    }
                    0x15..=0x17 => {
                        if let Some((c, mode, base)) = curve(p) {
                            p.scale[usize::from(op.code - 0x15)] = c.at(mode, Some(base), p.t);
                        }
                    }
                    // No curve gives 0; the byte is the truncated value,
                    // 0 below zero, wrapping past 255 (ops_k).
                    0x18..=0x1b => {
                        let v = if p.regs.get(r) == Some(&0) {
                            Some(0.)
                        } else {
                            curve(p).map(|(c, mode, base)| c.at(mode, Some(base), p.t) * 255.)
                        };
                        if let Some(v) = v {
                            p.colour[usize::from(op.code - 0x18)] = ops_k::colour_byte(v);
                        }
                    }
                    0x0b => {
                        if r + 1 < REGISTERS {
                            let words = [p.regs[r], p.regs[r + 1]];
                            let rates = [
                                words[0] as u16,
                                (words[0] >> 16) as u16,
                                words[1] as u16,
                                (words[1] >> 16) as u16,
                            ];
                            for (c, rate) in p.colour.iter_mut().zip(rates) {
                                let step = (f32::from(rate as i16) * DT / 256.).floor() as i32;
                                *c = (*c + step).clamp(0, 255);
                            }
                        }
                    }
                    // The four colour rates op 0x0b steps by (signed 16-bit
                    // halves of two registers) each change by a signed
                    // constant a second, the step truncated toward zero.
                    0x0c => {
                        if r + 1 < REGISTERS {
                            for k in 0..4 {
                                let shift = 16 * (k % 2);
                                let change = (op.word(k / 2) >> shift) as u16 as i16;
                                let step = (f32::from(change) * DT / 60.) as i32;
                                let word = &mut p.regs[r + k / 2];
                                let rate = ((*word >> shift) as u16).wrapping_add(step as u16);
                                *word = (*word & !(0xffff << shift)) | (u32::from(rate) << shift);
                            }
                        }
                    }
                    0x69 => {
                        // Stage S3w: the saved colour under the zone light
                        // every tick; nothing without a zone.
                        if let (true, Some(light)) = (r < REGISTERS, pose.light) {
                            let saved = bytes(p.regs[r]);
                            for ((c, s), l) in p.colour.iter_mut().zip(saved).zip(light) {
                                *c = tinted(s, l);
                            }
                        }
                    }
                    0x1c | 0x1d => {
                        if let Some((c, mode, base)) = curve(p) {
                            p.uv[usize::from(op.code - 0x1c)] = c.at(mode, Some(base), p.t);
                        }
                    }
                    0x27 | 0x28 => {
                        let k = usize::from(op.code - 0x27);
                        p.uv[k] = (p.uv[k] + op.f(0) * DT).rem_euclid(1.);
                    }
                    // The sprite draw starts the flip-book again once the
                    // frame passes the last (a restarted life loops it).
                    0x0d => {
                        if p.frame_time > 0. {
                            p.frame_timer -= DT;
                            while p.frame_timer <= 0. {
                                p.frame += 1;
                                p.frame_timer += p.frame_time;
                            }
                            if p.frame >= p.frames {
                                p.frame = 0;
                            }
                        }
                    }
                    0x1e..=0x21 => {
                        let day = self.weather_context.map(|c| c.day_phase);
                        ops_h::morph_weight(set, p, r, usize::from(op.code - 0x1e), day);
                    }
                    0x49 => ops_b::update_light_day(
                        set,
                        p,
                        op,
                        self.weather_context.map(|c| c.day_phase),
                    ),
                    // The environment layer's colour by day (ops_i).
                    0x4a..=0x4d => {
                        ops_i::day_colour(set, p, op, self.weather_context.map(|c| c.day_phase))
                    }
                    0x5b | 0x5c => ops_b::update_light_curve(set, p, op),
                    0x59 | 0x5a => {
                        let view = self
                            .weather_context
                            .filter(|c| c.distance)
                            .map(|c| c.camera.view)
                            .or_else(|| self.scene_view_context.as_ref().map(|c| c.view));
                        let frame = p.fixed.unwrap_or_else(|| {
                            self.instances[p.instance]
                                .as_ref()
                                .map_or(Mat4::IDENTITY, |i| i.frame)
                        });
                        let key = ops_b::sort_key(p, frame, view);
                        if op.code == 0x5a {
                            ops_b::depth_scale(p, op, key);
                        } else {
                            ops_b::depth_roll(p, op, key);
                        }
                    }
                    0x25 => child_emit = true,
                    // re738 (weather only): 0x33 re-poses the attached child
                    // generator on the particle each update and runs its
                    // emitter while the particle lives, like 0x25, with the
                    // particle's full frame (SPEC-weather-census-re734 §2).
                    0x33 => {
                        child_emit = true;
                        p.child_full = true;
                    }
                    code if ops_c::update_op(code) => ops_c::update(op, p),
                    // 0x46 is 0x33 with the child turned into camera space.
                    // ENGINE: off a camera path (no weather, scene or path view)
                    // the camera rotation is taken as the identity.
                    0x46 => {
                        child_emit = true;
                        p.child_full = true;
                        let view = self
                            .weather_context
                            .map(|c| c.camera.view)
                            .or_else(|| self.scene_view_context.as_ref().map(|c| c.view));
                        child_camera = Some(view.map_or(Mat3::IDENTITY, ops_e::camera_rotation));
                    }
                    0x01 => ops_e::constant_motion(p, op),
                    // The client continues in the referenced generator's
                    // update list; the rest of this list does not run.
                    0x51 => {
                        next = op.reference();
                        break;
                    }
                    0x2a => ops_e::sway_y(p, op, r),
                    0x2f => ops_e::aim_velocity(p, r),
                    0x30 | 0x31 => {
                        let g = p.generator;
                        ops_e::velocity_curve(set, g, p, r, usize::from(op.code - 0x30));
                    }
                    0x55 => ops_e::scroll_v(set, p, r),
                    0x58 => ops_e::spin_z(set, p, r),
                    0x61 | 0x66 => {
                        if let Some(context) = self.weather_context {
                            ops_e::day_angle_x(set, p, r, context.day_phase, op.code == 0x61);
                        }
                    }
                    0x6b | 0x6d => {
                        if let Some(context) = self.weather_context {
                            let axis = usize::from(op.code - 0x6b);
                            ops_e::day_position(set, p, r, context.day_phase, axis);
                        }
                    }
                    0x6e => {
                        let camera = self.weather_context.map(|c| c.camera).or_else(|| {
                            self.scene_view_context.as_ref().map(|c| weather::Camera {
                                view: c.view,
                                distance: 100.,
                            })
                        });
                        let view = camera.map(|camera| {
                            let frame = p.fixed.unwrap_or_else(|| {
                                self.instances[p.instance]
                                    .as_ref()
                                    .map_or(Mat4::IDENTITY, |i| i.frame)
                            });
                            weather::visibility::view_point(p, frame, camera)
                        });
                        ops_e::distance_crossfade(&set.generators[p.generator], p, op, view);
                    }
                    // 0x22 (a fifth morph weight; engine morphs have at most
                    // four targets), 0x24 (see `ops_e::update24_supported`),
                    // 0x47 and 0x65 change nothing the engine draws.
                    // 0x6a writes only into update 0x65's data (ops_h).
                    0x22 | 0x24 | 0x47 | 0x65 | 0x6a => (),
                    0x34..=0x3b | 0x54 | 0x57 | 0x5d => ops_d::update(op, set, p),
                    _ => (),
                }
            }
            runs += 1;
            match next {
                Some(n) if runs < 4 => generator = n,
                _ => break,
            }
        }
        if let Some(context) = &self.scene_view_context {
            let p = &self.particles[i];
            let frame = self.instance_frame(p);
            // Actual jk06 bits2/3/17 are clear: ordinary world-point refresh.
            // The inherited generic point adapter remains distinct from the
            // mesh distance accessor; never substitute billboard translation.
            let q = weather::visibility::view_point(
                p,
                frame,
                weather::Camera {
                    view: context.view,
                    distance: 100.,
                },
            );
            let local = scene::local(p);
            let id = p.id;
            if let Some(history) = self.scene_history.get_mut(&id) {
                history.q = q;
                history.visibility = scene_factor;
                if scene_factor > 0. {
                    history.local = local;
                }
            }
        }
        if let Some(context) = self.weather_context {
            if context.distance
                && set.generators[self.particles[i].generator].ops[2]
                    .iter()
                    .any(|o| o.code == 0x2e)
            {
                let p = &self.particles[i];
                let frame = self.instance_frame(p);
                self.weather_views.insert(
                    p.id,
                    weather::visibility::view_point(p, frame, context.camera).to_array(),
                );
            }
            let factor = if weather_factor.is_finite() {
                weather_factor.max(0.)
            } else {
                0.
            };
            // A path view keeps only factors that change the draw, so an
            // effect without fades stays checkpointable (ops_j).
            if !self.path_installed || factor != 1. {
                self.weather_factors.insert(self.particles[i].id, factor);
            } else {
                self.weather_factors.remove(&self.particles[i].id);
            }
        }
        // Stage S3w: a morph mesh's weights, normalised to sum 1 over its
        // targets; all zero picks the target weighted most last time.
        let targets = set.generators[self.particles[i].generator]
            .visual()
            .and_then(|v| set.visuals.get(v))
            .map_or(0, |v| v.targets.len());
        if targets > 0 {
            let p = &mut self.particles[i];
            p.weights = normalised(&p.morph, &p.weights, targets);
        }
        // Orientation modes 1 and 2 follow the travel direction.
        let frame = self.instance_frame(&self.particles[i]);
        let p = &mut self.particles[i];
        let world = frame.transform_point3(p.position);
        if let Some(previous) = p.previous {
            let d = world - previous;
            if d.length_squared() > 1e-12 {
                p.heading = Some(d.normalize());
            }
        }
        p.previous = Some(world);
        // The child generator rides on the particle.
        if let Some(child) = p.child {
            let world = particle_frame(p, frame);
            let full = p.child_full;
            if let Some(Some(inst)) = self.instances.get_mut(child) {
                inst.frame = if let Some(camera) = child_camera {
                    ops_e::camera_child_frame(p, world, camera)
                } else if full {
                    world
                } else {
                    Mat4::from_translation(world.transform_point3(Vec3::ZERO))
                };
            }
            if child_emit {
                self.emitter(set, child, pose, None);
            }
        }
    }

    /// Every live particle with a visual, in birth order, with the update
    /// factor of the fade ops applied where a camera path left one.
    pub fn draws(&self, set: &Particles) -> Vec<Draw> {
        self.event_draws(set)
    }

    fn draw_particle(&self, set: &Particles, p: &Particle) -> Option<Draw> {
        let g = &set.generators[p.generator];
        // An unverified blend must never fall through to an ordinary mesh.
        if g.is_fire_mesh32() && p.blend != b'D' {
            return None;
        }
        let visual = g.visual()?;
        // A runtime index reservation has no geometry and is never drawn.
        if set.visuals[visual].kind == VisualKind::MmbUnbaked {
            return None;
        }
        let unit = if set.visuals[visual].kind.is_mmb() {
            255.
        } else {
            128.
        };
        let mut tint = [
            p.colour[0] as f32 / unit,
            p.colour[1] as f32 / unit,
            p.colour[2] as f32 / unit,
            (p.colour[3] as f32 / unit).clamp(0., 1.),
        ];
        if let Some(history) = self.scene_history.get(&p.id) {
            // O remains the proved constructor value1 for this bounded graph.
            // Prepared MMB alpha is quantized once, separately from stored A.
            tint[3] = if history.visibility < 1. {
                (p.colour[3] as f32 * history.visibility).max(0.).trunc() / unit
            } else {
                (p.colour[3] as f32 / unit).clamp(0., 1.)
            };
        }
        if tint[3] <= 1e-3 {
            return None;
        }
        let frame = self.instance_frame(p);
        let mode = (p.flags >> 6) & 7;
        let scale = (p.scale * p.particle_scale).to_array();
        let roll = p.rotation.z;
        let scale_after = p.flags & FLAG_SCALE_AFTER != 0;
        let mut matrix = particle_frame(p, frame);
        let facing = match mode {
            0 if p.flags & FLAG_BILLBOARD != 0 => Facing::Screen {
                roll,
                scale,
                scale_after,
            },
            3 => Facing::Screen {
                roll,
                scale,
                scale_after,
            },
            2 => Facing::Upright {
                roll,
                scale,
                scale_after,
            },
            1 => {
                if let Some(h) = p.heading {
                    let yaw = h.x.atan2(h.z);
                    let pitch = -h.y.atan2((h.x * h.x + h.z * h.z).sqrt());
                    let position = matrix.transform_point3(Vec3::ZERO);
                    matrix = Mat4::from_translation(position)
                        * Mat4::from_rotation_y(yaw)
                        * Mat4::from_rotation_x(pitch)
                        * Mat4::from_rotation_z(roll)
                        * Mat4::from_scale(p.scale * p.particle_scale);
                }
                Facing::Fixed
            }
            _ => Facing::Fixed,
        };
        if !matrix.is_finite() {
            return None;
        }
        Some(Draw {
            generator: p.generator,
            visual,
            frame: p.frame,
            matrix,
            facing,
            tint,
            blend: Blend::of_letter(p.blend),
            uv: p.uv,
            depth_write: p.flags & FLAG_DEPTH_WRITE != 0,
            mmb_bit28: set.visuals[visual].kind.is_mmb() && p.flags & (1 << 28) != 0,
            fire_distortion: g.is_fire_mesh32().then(|| f32::from_bits(0x3dcc_cccd)),
            fire_prepared_alpha: None,
            fire_stored_alpha: g.is_fire_mesh32().then(|| p.colour[3].clamp(0, 255) as u8),
            sort: p.sort,
            morph: p.weights,
            overlay: screen::projected(p.flags).then(|| {
                Mat4::from_translation(p.position + p.raw_origin)
                    * local_matrix(p.rotation, p.scale * p.particle_scale, p.flags)
            }),
            environment: ops_i::environment(g, p, &set.visuals[visual]),
        })
    }
}

/// A particle's world frame over its generator frame; Stage S3w: its
/// position times the frame-scale vector, its scale times the
/// particle-scale vector (SPEC-effects-2 §5.2). Stage S3x: the local
/// matrix follows the create flags ([`local_matrix`]).
fn particle_frame(p: &Particle, frame: Mat4) -> Mat4 {
    let position = (p.position * p.frame_scale).to_array();
    let scale = (p.scale * p.particle_scale).to_array();
    if p.flags & (FLAG_SCALE_AFTER | FLAG_X_FIRST) == 0 {
        return frame * placement(position, p.rotation.to_array(), scale);
    }
    frame
        * Mat4::from_translation(Vec3::from(position))
        * local_matrix(p.rotation, Vec3::from(scale), p.flags)
}

/// Stage S3x: a particle's local matrix (no translation) from its angles,
/// scale and create flags. By default the scale acts in mesh-local axes,
/// then the rotation about z, then y, then x: Rx·Ry·Rz·S. Flag bit 9
/// reverses the Euler order (x first: Rz·Ry·Rx); flag bit 1 scales after
/// the rotation (S·R).
pub fn local_matrix(rotation: Vec3, scale: Vec3, flags: u32) -> Mat4 {
    let r = if flags & FLAG_X_FIRST != 0 {
        Mat4::from_rotation_z(rotation.z)
            * Mat4::from_rotation_y(rotation.y)
            * Mat4::from_rotation_x(rotation.x)
    } else {
        Mat4::from_rotation_x(rotation.x)
            * Mat4::from_rotation_y(rotation.y)
            * Mat4::from_rotation_z(rotation.z)
    };
    let s = Mat4::from_scale(scale);
    if flags & FLAG_SCALE_AFTER != 0 {
        s * r
    } else {
        r * s
    }
}

/// Stage S3w: morph weights over `targets` normalised to sum 1; when they
/// are all (nearly) zero the target with the largest `previous` weight
/// gets 1 (SPEC-effects-2 §1.3).
fn normalised(
    weights: &[f32; MAX_MORPH_TARGETS],
    previous: &[f32; MAX_MORPH_TARGETS],
    targets: usize,
) -> [f32; MAX_MORPH_TARGETS] {
    let n = targets.min(MAX_MORPH_TARGETS);
    let sum: f32 = weights[..n].iter().sum();
    let mut out = [0.; MAX_MORPH_TARGETS];
    if !(f32::MIN_POSITIVE..f32::INFINITY).contains(&sum) {
        let mut best = 0;
        for k in 1..n {
            if previous[k] > previous[best] {
                best = k;
            }
        }
        out[best] = 1.;
    } else {
        for (o, w) in out.iter_mut().zip(weights).take(n) {
            *o = w / sum;
        }
    }
    out
}
fn reg_f(regs: &[u32; REGISTERS], i: usize) -> f32 {
    regs.get(i)
        .map(|w| f32::from_bits(*w))
        .filter(|v| v.is_finite())
        .unwrap_or(0.)
}
fn get_vec(regs: &[u32; REGISTERS], r: usize) -> Vec3 {
    Vec3::new(reg_f(regs, r), reg_f(regs, r + 1), reg_f(regs, r + 2))
}
fn set_vec(regs: &mut [u32; REGISTERS], r: usize, v: Vec3) {
    for (k, x) in v.to_array().into_iter().enumerate() {
        if let Some(w) = regs.get_mut(r + k) {
            *w = if x.is_finite() { x.to_bits() } else { 0 };
        }
    }
}
fn add_vec(regs: &mut [u32; REGISTERS], r: usize, v: Vec3) {
    let sum = get_vec(regs, r) + v;
    set_vec(regs, r, sum);
}

/// A seed for an emote start (the routine kind; every start of the same
/// emote plays the same particles).
pub fn seed(kind: u32) -> u64 {
    u64::from(kind).wrapping_mul(0x2545_f491_4f6c_dd1d)
}

// ---------------------------------------------------------------------------
// Bake: generators, curves and visuals from an emote file.

/// The vertices of a type-0x1F model (every group, its texture or a white
/// one), a type-0x21 quad set (one frame per group) or a ring disc as one
/// visual layer in source coordinates.
pub(crate) struct Geometry {
    pub(crate) frames: Vec<Vec<Vertex>>,
    pub(crate) images: Vec<engine::surface::RgbaImage>,
}

/// One source vertex: position, colour 0xAABBGGRR, uv, image index.
pub(crate) type Vertex = ([f32; 3], u32, [f32; 2], usize);

/// White 4×4 image for untextured geometry.
pub(crate) fn white() -> engine::surface::RgbaImage {
    engine::surface::RgbaImage {
        width: 4,
        height: 4,
        pixels: vec![255; 64],
    }
}

/// Build a visual layer: positions in source coordinates, vertex colour
/// and alpha with 0x80 = 1.0, zero-area triangles left out, `repeat` for
/// scrolled textures.
pub(crate) fn visual_layer(
    geometry: &Geometry,
    repeat: bool,
) -> Result<(WorldEffectLayer, Vec<u32>), String> {
    layer_of(geometry, repeat, false)
}

/// Stage S3w: a morph mesh's layer: every triangle kept (a degenerate one
/// may open up in another target) and each colour byte doubled and
/// clamped to 255 on the CPU, 255 = 1.0 (SPEC-effects-2 §1.3).
pub(crate) fn morph_layer(
    geometry: &Geometry,
    repeat: bool,
) -> Result<(WorldEffectLayer, Vec<u32>), String> {
    layer_of(geometry, repeat, true)
}

/// re738: a flare quad set's layer (see [`VisualKind::Flare`]): colour
/// and alpha bytes / 255 as the flare draw reads them.
pub(crate) fn flare_layer(geometry: &Geometry) -> Result<(WorldEffectLayer, Vec<u32>), String> {
    layer_with(geometry, false, false, true)
}

fn layer_of(
    geometry: &Geometry,
    repeat: bool,
    morph: bool,
) -> Result<(WorldEffectLayer, Vec<u32>), String> {
    layer_with(geometry, repeat, morph, false)
}

fn layer_with(
    geometry: &Geometry,
    repeat: bool,
    morph: bool,
    bytes: bool,
) -> Result<(WorldEffectLayer, Vec<u32>), String> {
    let level = |c: u8| {
        if bytes {
            f32::from(c) / 255.
        } else if morph {
            f32::from(c.saturating_mul(2)) / 255.
        } else {
            f32::from(c) / 128.
        }
    };
    let mut mesh = engine::mesh::MeshData::new();
    let mut vertices = Vec::new();
    let mut opacity = Vec::new();
    let mut frames = vec![0u32];
    for frame in &geometry.frames {
        for triangle in frame.as_chunks::<3>().0 {
            let points = triangle.map(|v| Vec3::from(v.0));
            let cross = (points[1] - points[0]).cross(points[2] - points[0]);
            if !points.iter().all(|p| p.is_finite()) {
                return Err("particle geometry".into());
            }
            if (!cross.is_finite() || cross.length_squared() == 0.) && !morph {
                continue;
            }
            let normal = cross.try_normalize().unwrap_or(Vec3::NEG_Z);
            for (point, v) in points.into_iter().zip(triangle) {
                let c = v.1.to_le_bytes();
                mesh.indices.push(mesh.vertices.len() as u32);
                mesh.vertices.push(engine::mesh::MeshVertex::new(
                    point.to_array(),
                    normal.to_array(),
                    [0, 1, 2].map(|i| level(c[i])),
                ));
                vertices.push(engine::surface::SurfaceVertex {
                    uv: v.2,
                    layer: v.3 as u32,
                    alpha_cutoff: 0.,
                    alpha_mode: engine::surface::AlphaMode::BLEND,
                    opacity: 1.,
                });
                opacity.push(level(c[3]).min(1.));
            }
        }
        let end = mesh.vertices.len() as u32;
        if end == *frames.last().unwrap() {
            return Err("empty particle frame".into());
        }
        frames.push(end);
    }
    if mesh.indices.len() > MAX_VISUAL_TRIANGLES * 3 {
        return Err("particle visual size".into());
    }
    let layer = WorldEffectLayer {
        mesh,
        surface: engine::surface::MeshSurface {
            repeat,
            vertices,
            images: geometry.images.clone(),
        },
        opacity,
        tint: [1.; 4],
        blend: EffectBlend::Alpha,
        unlit: true,
        fog: true,
        billboard: None,
        animation: Default::default(),
    };
    layer.validate()?;
    Ok((layer, frames))
}

/// The disc of a kind-0x24 particle from its op 0x3A words: radii
/// (words 0-3) with colours (words 4-7) from the centre out, as many as
/// byte 1 of word 8 plus 2 (at most 4), `segments` (byte 0 of word 8)
/// around, in the xy plane (LIKELY: SPEC-effects §4.4
/// leaves the ring meaning open; the owned discs fade from 0x80 alpha at
/// the centre to 0 at the rim).
pub(crate) fn ring_geometry(args: &[u32]) -> Result<Geometry, String> {
    let word = |i: usize| args.get(i).copied().unwrap_or(0);
    let rings = ((word(8) >> 8 & 0xff) as usize + 2).min(4);
    let radii: Vec<f32> = (0..rings).map(|i| f32::from_bits(word(i))).collect();
    let colours: Vec<u32> = (4..4 + rings).map(word).collect();
    let segments = (word(8) & 0xff) as usize;
    let widest = radii.iter().copied().fold(0., f32::max);
    if radii.iter().any(|r| !r.is_finite() || *r < 0. || *r > 100.) || !(3..=64).contains(&segments)
    {
        return Err("ring parameters".into());
    }
    let mut tris = Vec::new();
    let at = |ring: usize, s: usize| {
        let a = s as f32 * TAU / segments as f32;
        let r = radii[ring];
        (
            [r * a.cos(), r * a.sin(), 0.],
            colours[ring],
            [0.5 + 0.5 * a.cos() * r / widest.max(1e-6), 0.5],
            0usize,
        )
    };
    for (ring, radius) in radii.iter().enumerate().take(rings - 1) {
        for s in 0..segments {
            let (a0, a1) = (at(ring, s), at(ring, s + 1));
            let (b0, b1) = (at(ring + 1, s), at(ring + 1, s + 1));
            if *radius > 0. {
                tris.extend([a0, b0, a1]);
            }
            tris.extend([a1, b0, b1]);
        }
    }
    Ok(Geometry {
        frames: vec![tris],
        images: vec![white()],
    })
}

/// A type-0x1F model as one frame: every group with its image (by its
/// 16-byte name), untextured groups with a white image.
pub(crate) fn mesh_geometry(
    payload: &[u8],
    image_of: &dyn Fn([u8; 16]) -> Result<engine::surface::RgbaImage, String>,
) -> Result<Geometry, String> {
    let geometry = formats::effect::parse_type31_geometry(payload).map_err(|e| e.to_string())?;
    let mut images: Vec<(Option<usize>, engine::surface::RgbaImage)> = Vec::new();
    let mut tris = Vec::new();
    for group in &geometry.groups {
        let slot = match images.iter().position(|(k, _)| *k == group.image) {
            Some(i) => i,
            None => {
                let image = match group.image {
                    Some(i) => image_of(*geometry.image_names.get(i).ok_or("model image index")?)?,
                    None => white(),
                };
                images.push((group.image, image));
                images.len() - 1
            }
        };
        tris.extend(
            group
                .vertices
                .iter()
                .map(|v| (v.position, v.color, v.uv, slot)),
        );
    }
    if images.len() > 8 {
        return Err("model images".into());
    }
    Ok(Geometry {
        frames: vec![tris],
        images: images.into_iter().map(|(_, i)| i).collect(),
    })
}

/// A type-0x21 quad set of the emote banks: a 24-byte header (u16 0, u16
/// group count, bytes 0 / count / count / 0, the 16-byte image name), then
/// per group a word (1 | primitives << 16) and six 24-byte vertices
/// (position, colour 0xAABBGGRR, uv) per primitive, zero padding after.
/// Observed on the owned job banks (the compact layout the zone reader of
/// `formats::effect` does not take); one flip-book frame per group.
pub(crate) fn sprite_geometry(
    payload: &[u8],
    image_of: &dyn Fn([u8; 16]) -> Result<engine::surface::RgbaImage, String>,
) -> Result<Geometry, String> {
    let bad = || "quad set layout".to_string();
    let header = payload.get(..24).ok_or_else(bad)?;
    let groups = usize::from(u16::from_le_bytes([header[2], header[3]]));
    // Stage S3w: bytes 0 and 7 are flags the draw does not read (1 in the
    // system effect bank's `hit6`).
    if header[0] > 1
        || header[1] != 0
        || header[4] != 0
        || usize::from(header[5]) != groups
        || header[7] > 1
        || !(1..=MAX_FRAMES).contains(&groups)
    {
        return Err(bad());
    }
    let word = |at: usize| -> Result<u32, String> {
        Ok(u32::from_le_bytes(
            payload.get(at..at + 4).ok_or_else(bad)?.try_into().unwrap(),
        ))
    };
    let float = |at: usize| -> Result<f32, String> {
        let v = f32::from_bits(word(at)?);
        v.is_finite().then_some(v).ok_or_else(bad)
    };
    let mut at = 24;
    let mut frames = Vec::with_capacity(groups);
    for _ in 0..groups {
        let head = word(at)?;
        // The count is one byte; the byte after it is not zero in some
        // owned weapon-skill banks and counts nothing.
        let count = (head >> 16 & 0xff) as usize;
        if head & 0xffff != 1 || !(1..=16).contains(&count) {
            return Err(bad());
        }
        at += 4;
        let mut tris = Vec::with_capacity(count * 6);
        for _ in 0..count * 6 {
            tris.push((
                [float(at)?, float(at + 4)?, float(at + 8)?],
                word(at + 12)?,
                [float(at + 16)?, float(at + 20)?],
                0,
            ));
            at += 24;
        }
        frames.push(tris);
    }
    if payload[at..].iter().any(|b| *b != 0) {
        return Err(bad());
    }
    let image = image_of(header[8..24].try_into().unwrap())?;
    // re734: the quad-set loader converts texel UVs when the signed
    // halfword at +0 is positive and byte +7 is zero: every corner U is
    // divided by the named image's width and V by its height (the Lufaise
    // moon's twelve phase cells, 0..63 on a 256-texel image). Byte 7 set
    // (the system bank's `hit6`) or +0 zero keeps stored UVs
    // (SPEC-weather-sky-raster-re734 §4.3).
    if header[0] > 0 && header[7] == 0 && image.width > 0 && image.height > 0 {
        let (w, h) = (image.width as f32, image.height as f32);
        for corner in frames.iter_mut().flatten() {
            corner.2 = [corner.2[0] / w, corner.2[1] / h];
        }
    }
    Ok(Geometry {
        frames,
        images: vec![image],
    })
}

/// re738: a flare-form type-0x21 quad set (payload byte +4 nonzero; the
/// loader builds no vertex buffer for it): byte +5 is the group count,
/// +6 the total quad count, +8..+24 the image name; groups from +0x18,
/// each a 20-byte header (byte 2 the quad count, f32 +4 the line
/// parameter t) and 6 × quads vertices of 24 bytes (x, y, unused z,
/// packed colour, u, v). One frame; each vertex is (x, y, t)
/// (SPEC-weather-census-re734 §1.5).
pub(crate) fn flare_geometry(
    payload: &[u8],
    image_of: &dyn Fn([u8; 16]) -> Result<engine::surface::RgbaImage, String>,
) -> Result<Geometry, String> {
    let bad = || "flare quad set layout".to_string();
    let header = payload.get(..24).ok_or_else(bad)?;
    let groups = usize::from(header[5]);
    if header[4] == 0 || !(1..=64).contains(&groups) {
        return Err(bad());
    }
    let word = |at: usize| -> Result<u32, String> {
        Ok(u32::from_le_bytes(
            payload.get(at..at + 4).ok_or_else(bad)?.try_into().unwrap(),
        ))
    };
    let float = |at: usize| -> Result<f32, String> {
        let v = f32::from_bits(word(at)?);
        (v.is_finite() && v.abs() < 1e4)
            .then_some(v)
            .ok_or_else(bad)
    };
    let mut at = 0x18;
    let mut tris = Vec::new();
    for _ in 0..groups {
        let count = usize::from(*payload.get(at + 2).ok_or_else(bad)?);
        let t = float(at + 4)?;
        at += 20;
        for _ in 0..count * 6 {
            tris.push((
                [float(at)?, float(at + 4)?, t],
                word(at + 12)?,
                [float(at + 16)?, float(at + 20)?],
                0,
            ));
            at += 24;
        }
    }
    if tris.is_empty() || tris.len() > MAX_VISUAL_TRIANGLES * 3 {
        return Err(bad());
    }
    let image = image_of(header[8..24].try_into().unwrap())?;
    Ok(Geometry {
        frames: vec![tris],
        images: vec![image],
    })
}

/// Stage S3w: a type-0x25 morph mesh (SPEC-effects-2 §1.2): header (u16
/// version, target count in the low 7 bits of byte 2 with the alpha-test
/// bit 7, byte 3 the index offset's high byte, position count V, normal
/// count M, index offset, triangle count T, colour offset, UV offset, the
/// 16-byte image name), then N targets of V positions and M packed
/// normals, a 0xAABBGGRR colour and a UV pair per triangle corner, and
/// T × 3 position indices then T × 3 normal indices. The geometry is
/// target 0 as one frame; the targets are every corner's position per
/// target. Normals are checked but not kept (the plain morph class is
/// drawn unlit).
#[allow(clippy::type_complexity)]
pub(crate) fn morph_geometry(
    payload: &[u8],
    image_of: &dyn Fn([u8; 16]) -> Result<engine::surface::RgbaImage, String>,
) -> Result<(Geometry, Vec<Vec<[f32; 3]>>), String> {
    let bad = || "morph mesh layout".to_string();
    let header = payload.get(..0x20).ok_or_else(bad)?;
    let u16_at = |at: usize| usize::from(u16::from_le_bytes([header[at], header[at + 1]]));
    let s16_at = |at: usize| i16::from_le_bytes([header[at], header[at + 1]]);
    // Low 7 bits, sign-extended from bit 6.
    let targets = (((header[2] << 1) as i8) >> 1) as i32;
    let (v, m) = (s16_at(4), s16_at(6));
    let index_at = u16_at(8) + (usize::from(header[3]) << 16);
    let triangles = u16_at(0x0a);
    let colour_at = u16_at(0x0c);
    let mut uv_at = u16_at(0x0e);
    if uv_at <= colour_at {
        uv_at += 0x10000;
    }
    if !(1..=MAX_MORPH_TARGETS as i32).contains(&targets)
        || v <= 0
        || m < 0
        || triangles == 0
        || triangles > MAX_VISUAL_TRIANGLES
    {
        return Err(bad());
    }
    let (n, v, m) = (targets as usize, v as usize, m as usize);
    let block = (3 * v + m) * 4;
    let corners = triangles * 3;
    if 0x20 + n * block > colour_at
        || colour_at + corners * 4 > uv_at
        || uv_at + corners * 8 > index_at
        || index_at + corners * 4 > payload.len()
    {
        return Err(bad());
    }
    let word = |at: usize| u32::from_le_bytes(payload[at..at + 4].try_into().unwrap());
    let float = |at: usize| -> Result<f32, String> {
        let f = f32::from_bits(word(at));
        (f.is_finite() && f.abs() < 1e3)
            .then_some(f)
            .ok_or_else(bad)
    };
    let index = |k: usize| usize::from(u16::from_le_bytes([payload[k], payload[k + 1]]));
    let mut positions = Vec::with_capacity(corners);
    for c in 0..corners {
        let p = index(index_at + 2 * c);
        let normal = index(index_at + 2 * (corners + c));
        if p >= v || normal >= m.max(1) {
            return Err(bad());
        }
        positions.push(p);
    }
    let mut all = Vec::with_capacity(n);
    for t in 0..n {
        let base = 0x20 + t * block;
        let mut target = Vec::with_capacity(corners);
        for &p in &positions {
            let at = base + 12 * p;
            target.push([float(at)?, float(at + 4)?, float(at + 8)?]);
        }
        all.push(target);
    }
    let mut corner = Vec::with_capacity(corners);
    for (c, position) in all[0].iter().enumerate() {
        corner.push((
            *position,
            word(colour_at + 4 * c),
            [float(uv_at + 8 * c)?, float(uv_at + 8 * c + 4)?],
            0,
        ));
    }
    let image = image_of(header[0x10..0x20].try_into().unwrap())?;
    Ok((
        Geometry {
            frames: vec![corner],
            images: vec![image],
        },
        all,
    ))
}

/// Read a generator command list into ops (`create` split off section 1).
pub(crate) fn commands(
    section: &formats::effect::Section<'_>,
) -> Result<Vec<(u32, Vec<u32>)>, String> {
    let mut out = Vec::new();
    for c in &section.commands {
        if c.opcode() == 0 {
            break;
        }
        if !c.data.len().is_multiple_of(4) || c.data.len() / 4 > MAX_ARGS {
            return Err(format!("op {:02x} size", c.opcode()));
        }
        let args = c
            .data
            .chunks(4)
            .map(|w| u32::from_le_bytes(w.try_into().unwrap()))
            .collect();
        out.push((c.header, args));
    }
    if out.len() > MAX_OPS {
        return Err("too many ops".into());
    }
    Ok(out)
}

/// The create op's fields from its 44 data bytes.
pub(crate) fn create(data: &[u8]) -> Result<(Create, [u8; 4]), String> {
    if data.len() != 44 {
        return Err("particle create form".into());
    }
    let f = |at: usize| f32::from_le_bytes(data[at..at + 4].try_into().unwrap());
    let position = [f(16), f(20), f(24)];
    if position.iter().any(|v| !v.is_finite()) {
        return Err("particle position".into());
    }
    Ok((
        Create {
            flags: u32::from_le_bytes(data[0..4].try_into().unwrap()),
            position,
            kind: data[0x1d],
            life: i16::from_le_bytes([data[0x1e], data[0x1f]]),
            life_random: i16::from_le_bytes([data[0x20], data[0x21]]),
        },
        data[8..12].try_into().unwrap(),
    ))
}

/// Stage S3v: a valid one-generator particle set for codec tests (a
/// sprite of two frames with a curve, emitting from point 0).
#[cfg(test)]
pub(crate) fn sample_particles() -> Particles {
    let quad = |x: f32| {
        [
            ([x, 0., 0.], 0x8080_8080, [0., 0.], 0),
            ([x + 1., 0., 0.], 0x8080_8080, [1., 0.], 0),
            ([x, 1., 0.], 0x8080_8080, [0., 1.], 0),
        ]
        .to_vec()
    };
    let (layer, frames) = visual_layer(
        &Geometry {
            frames: vec![quad(0.), quad(1.)],
            images: vec![white()],
        },
        true,
    )
    .unwrap();
    let point = Point {
        index: 7,
        bone: 3,
        offset: [0.05, -0.13, 0.],
        rotation: [0.; 3],
    };
    Particles {
        visuals: vec![Visual {
            name: *b"tb01",
            kind: VisualKind::Sprite,
            frames,
            layer: crate::held::Held::new(layer),
            targets: Vec::new(),
            mmb_sections: Vec::new(),
        }],
        curves: vec![CurvePoints {
            points: vec![[0., 0.], [0.5, 1.], [1., 0.]],
        }],
        generators: vec![Generator {
            name: *b"pk02",
            anchor: 0x0440_0079,
            caster: point,
            target: Point {
                index: 0x30,
                bone: 0,
                offset: [0.; 3],
                rotation: [0.; 3],
            },
            interval: [8, 3],
            flags: 0,
            scale_factors: [0.; 2],
            create: Create {
                flags: FLAG_BILLBOARD,
                position: [0., -0.4, 0.],
                kind: 0x0e,
                life: 70,
                life_random: 20,
            },
            visual: Some(0),
            wave: None,
            ops: [
                vec![Op {
                    code: 0x11,
                    reg: 0,
                    args: vec![0x3ff],
                }],
                vec![
                    Op {
                        code: 0x2d,
                        reg: 0,
                        args: vec![0, 1, 0],
                    },
                    Op {
                        code: 0x1d,
                        reg: 0,
                        args: vec![0],
                    },
                ],
                vec![
                    Op {
                        code: 0x0e,
                        reg: 0,
                        args: Vec::new(),
                    },
                    Op {
                        code: 0x1b,
                        reg: 0,
                        args: Vec::new(),
                    },
                    Op {
                        code: 0x0d,
                        reg: 0,
                        args: Vec::new(),
                    },
                ],
                Vec::new(),
            ],
        }],
    }
}

/// Stage S3w: a valid two-target morph visual (one triangle that opens
/// from a line in target 0) for codec tests.
#[cfg(test)]
pub(crate) fn sample_morph_visual() -> Visual {
    let targets = vec![
        vec![[0., 0., 0.], [1., 0., 0.], [2., 0., 0.]],
        vec![[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]],
    ];
    let corners = targets[0]
        .iter()
        .map(|p| (*p, 0x4040_4040, [0., 0.], 0))
        .collect();
    let (layer, frames) = morph_layer(
        &Geometry {
            frames: vec![corners],
            images: vec![white()],
        },
        false,
    )
    .unwrap();
    Visual {
        name: *b"win ",
        kind: VisualKind::Morph,
        frames,
        layer: crate::held::Held::new(layer),
        targets,
        mmb_sections: Vec::new(),
    }
}

#[cfg(test)]
mod intern_tests {
    use super::*;

    fn layer(alpha: f32) -> WorldEffectLayer {
        let mut layer = (*Visual::unbaked_mmb(*b"test").layer).clone();
        layer.tint = [1., 1., 1., alpha];
        layer
    }

    /// re804: equal layers share one allocation while one is held; a
    /// different layer, or the same bytes naming a different value, do not.
    #[test]
    fn equal_layers_share_one_allocation_while_held() {
        let a = intern_layer(b"re804-intern-a", layer(0.25));
        let b = intern_layer(b"re804-intern-a", layer(0.25));
        assert!(std::sync::Arc::ptr_eq(&a, &b));
        let c = intern_layer(b"re804-intern-a", layer(0.5));
        assert!(!std::sync::Arc::ptr_eq(&a, &c));
        assert_eq!(c.tint[3], 0.5);
        let d = intern_layer(b"re804-intern-d", layer(0.25));
        assert!(!std::sync::Arc::ptr_eq(&a, &d));
        let weak = std::sync::Arc::downgrade(&a);
        drop((a, b));
        assert!(weak.upgrade().is_none(), "the table keeps no strong handle");
        let e = intern_layer(b"re804-intern-a", layer(0.25));
        assert_eq!(*e, layer(0.25));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// re708 (SPEC-battle-fx §5): the special hit points 0x31/0x32 are the
    /// actor's chest-ring point (13..=20) nearest the other actor; other
    /// indices, and a table without the ring, are not hit points.
    #[test]
    fn hit_points_take_the_ring_point_facing_the_other_actor() {
        let mut points = Point::root_table();
        for (n, angle) in (13..=20).zip((0..8).map(|k| k as f32 * TAU / 8.)) {
            points[n].bone = 1;
            points[n].offset = [0.4 * angle.sin(), -1.1, 0.4 * angle.cos()];
        }
        let bones = [
            Mat4::IDENTITY,
            Mat4::from_translation(Vec3::new(0., 0., 0.)),
        ];
        let world = Mat4::from_translation(Vec3::new(10., 0., 0.));
        // The other actor stands on +x: the ring point at angle pi/2 (15).
        let hit = hit_point(0x31, &points, &bones, world, Vec3::new(20., 0., 0.)).unwrap();
        assert!(hit.distance(Vec3::new(10.4, -1.1, 0.)) < 1e-4, "{hit}");
        // On -z: the point at angle pi (17); 0x32 resolves the same way.
        let hit = hit_point(0x32, &points, &bones, world, Vec3::new(10., 0., -9.)).unwrap();
        assert!(hit.distance(Vec3::new(10., -1.1, -0.4)) < 1e-4, "{hit}");
        assert_eq!(hit_point(0x30, &points, &bones, world, Vec3::ZERO), None);
        assert_eq!(hit_point(0x33, &points, &bones, world, Vec3::ZERO), None);
        assert_eq!(
            hit_point(0x31, &points[..13], &bones, world, Vec3::ZERO),
            None
        );
    }

    fn white_visual(kind: VisualKind, frames: usize) -> Visual {
        let quad = |x: f32| {
            [
                ([x, 0., 0.], 0x8080_8080, [0., 0.], 0),
                ([x + 1., 0., 0.], 0x8080_8080, [1., 0.], 0),
                ([x, 1., 0.], 0x8080_8080, [0., 1.], 0),
            ]
            .to_vec()
        };
        let g = Geometry {
            frames: (0..frames).map(|f| quad(f as f32)).collect(),
            images: vec![white()],
        };
        let (layer, frames) = visual_layer(&g, false).unwrap();
        Visual {
            name: *b"test",
            kind,
            frames,
            layer: crate::held::Held::new(layer),
            targets: Vec::new(),
            mmb_sections: Vec::new(),
        }
    }

    fn point() -> Point {
        Point {
            index: 0,
            bone: 0,
            offset: [0.; 3],
            rotation: [0.; 3],
        }
    }

    fn op(code: u8, reg: u8, args: &[f32]) -> Op {
        Op {
            code,
            reg,
            args: args.iter().map(|v| v.to_bits()).collect(),
        }
    }
    fn wop(code: u8, reg: u8, args: &[u32]) -> Op {
        Op {
            code,
            reg,
            args: args.to_vec(),
        }
    }

    fn generator(init: Vec<Op>, update: Vec<Op>, interval: [i16; 2], flags: u32) -> Generator {
        Generator {
            name: *b"test",
            anchor: 0x0440_02b1,
            caster: point(),
            target: point(),
            interval,
            flags,
            scale_factors: [0.; 2],
            create: Create {
                flags: 0,
                position: [0.; 3],
                kind: 0x0b,
                life: 10,
                life_random: 0,
            },
            visual: Some(0),
            wave: None,
            ops: [vec![wop(0x11, 0, &[0x3ff])], init, update, Vec::new()],
        }
    }

    fn pose(bones: &[Mat4]) -> Pose<'_> {
        Pose {
            world: Mat4::IDENTITY,
            bones,
            size: 1.,
            light: None,
            ground: None,
        }
    }

    #[test]
    fn position_only_proxy_requires_bounded_positions_and_no_inherited_quaternion() {
        let points = Point::position_only_table();
        assert_eq!(points.len(), 128);
        for (index, point) in points.iter().enumerate() {
            assert_eq!(usize::from(point.index()), index);
            assert_eq!(
                usize::from(point.bone()),
                if index < 48 { index } else { 0 }
            );
            assert_eq!(point.offset, [0.; 3]);
        }
        let mut root = generator(Vec::new(), Vec::new(), [0; 2], 0);
        root.anchor = 0x402;
        root.target.index = 1;
        assert!(root.supports_position_only_proxy());
        let mut init = [0u32; 10];
        root.ops[Section::Init as usize].push(wop(0x1f, 0, &init));
        assert!(root.supports_position_only_proxy());
        init[9] = 1;
        root.ops[Section::Init as usize][0] = wop(0x1f, 0, &init);
        assert!(!root.supports_position_only_proxy());
        init[9] = 0;
        root.ops[Section::Init as usize][0] = wop(0x1f, 0, &init);
        root.target.index = 48;
        assert!(!root.supports_position_only_proxy());
        root.target.index = 1;
        root.ops[Section::Init as usize].push(wop(0x53, 0, &[0, 2]));
        assert!(
            !root.supports_position_only_proxy(),
            "local check cannot establish descendant safety"
        );
        let mut child = generator(vec![wop(0x1f, 0, &init)], Vec::new(), [0; 2], 0);
        child.anchor = 0x402;
        child.target.index = 1;
        let mut set = Particles {
            generators: vec![root, child],
            ..Default::default()
        };
        assert!(set.supports_position_only_proxy(0));
        init[9] = 1;
        set.generators[1].ops[Section::Init as usize][0] = wop(0x1f, 0, &init);
        assert!(
            !set.supports_position_only_proxy(0),
            "descendant consumes inherited quaternion"
        );
        init[9] = 0;
        set.generators[1].ops[Section::Init as usize][0] = wop(0x1f, 0, &init);
        set.generators[1].ops[Section::Init as usize].push(wop(0x53, 0, &[0, 1]));
        assert!(
            !set.supports_position_only_proxy(0),
            "recursive generator cycle"
        );
        assert!(!set.supports_position_only_proxy(2), "unknown generator");
    }

    #[test]
    fn position_only_endpoint_guard_checks_used_sides_and_transitive_children() {
        let mut source = generator(Vec::new(), Vec::new(), [0; 2], 0);
        source.anchor = 0x171; // type1, source point23
        source.caster.index = 23;
        source.target.index = 120; // type1 does not query a target point
        source.ops[Section::Init as usize].push(wop(0x44, 0, &[0, 2]));
        let mut child = generator(Vec::new(), Vec::new(), [0; 2], 0);
        child.anchor = 1;
        child.caster.index = 0;
        let mut set = Particles {
            generators: vec![source, child],
            ..Default::default()
        };
        assert!(set.supports_position_only_endpoints(0, true, true));
        set.generators[1].caster.index = 48;
        assert!(!set.supports_position_only_endpoints(0, true, false));
        assert!(set.supports_position_only_endpoints(0, false, true));
        set.generators[1].caster.index = 0;
        let mut args = [0u32; 10];
        args[9] = 1;
        set.generators[1].ops[Section::Init as usize].push(wop(0x1f, 0, &args));
        assert!(!set.supports_position_only_endpoints(0, true, false));
        set.generators[1].ops[Section::Init as usize].clear();
        set.generators[1].anchor = 9;
        assert!(!set.supports_position_only_endpoints(0, true, false));
        set.generators[1].anchor = 1;
        set.generators[1].ops[Section::Death as usize].push(wop(1, 0, &[0, 1]));
        assert!(!set.supports_position_only_endpoints(0, true, false));
        set.generators[1].ops[Section::Death as usize].clear();
        set.generators[0].ops[Section::Init as usize].clear();
        for (kind, source_used, target_used) in [
            (1, true, false),
            (2, false, true),
            (3, true, true),
            (4, false, true),
            (5, true, false),
            (6, true, true),
            (8, false, true),
        ] {
            set.generators[0].anchor = kind;
            set.generators[0].caster.index = 48;
            set.generators[0].target.index = 48;
            assert_eq!(
                set.supports_position_only_endpoints(0, true, false),
                !source_used
            );
            assert_eq!(
                set.supports_position_only_endpoints(0, false, true),
                !target_used
            );
        }
        for kind in [0, 7, 9, 10, 11, 12] {
            set.generators[0].anchor = kind;
            assert!(!set.supports_position_only_endpoints(0, true, true));
        }
    }

    #[test]
    fn s3v_anchor_word_fields() {
        assert_eq!(anchor_type(0x0440_02b1), 1);
        assert_eq!(caster_point(0x0440_02b1), 43);
        // The S3u corrections: PUP gl03/gl04 point 22, MNK gl03 point 43.
        assert_eq!(
            (anchor_type(0x0440_c169), caster_point(0x0440_c169)),
            (9, 22)
        );
        assert_eq!(caster_point(0x0440_56b1), 43);
        assert_eq!(
            (anchor_type(0x0440_c061), caster_point(0x0440_c061)),
            (1, 6)
        );
        assert_eq!(caster_point(0x0440_0079), 7);
        assert_eq!(anchor_type(0x0001_0002), 18);
        assert_eq!(caster_point(0x0004_0000), 64);
        assert_eq!(target_point(0x0000_fc00), 63);
    }

    #[test]
    fn s3v_emission_batches_intervals_and_keep_one() {
        let bones = [Mat4::IDENTITY];
        let set = |g: Generator| Particles {
            visuals: vec![white_visual(VisualKind::Mesh, 1)],
            curves: Vec::new(),
            generators: vec![g],
        };
        // F = 19, R = 0, one per batch: a particle every 20 ticks.
        let s = set(generator(Vec::new(), vec![wop(0x0e, 0, &[])], [19, 0], 0));
        assert!(s.validate(1).is_ok());
        let schedule = Schedule {
            launches: vec![Launch {
                at: 0,
                duration: 100,
                generator: 0,
            }],
            stops: Vec::new(),
            handoffs: Vec::new(),
        };
        let mut sim = Simulation::new(1);
        sim.advance_to(&s, &schedule, 1, &pose(&bones));
        assert_eq!(sim.live_particles(), 1, "first batch on the first tick");
        let mut births = 1;
        for t in 1..100 {
            let before = sim.next_id;
            sim.advance_to(&s, &schedule, t + 1, &pose(&bones));
            births += sim.next_id - before;
        }
        assert_eq!(births, 5);
        // Count = flags + 1; one batch when 1 + F >= D.
        let s = set(generator(Vec::new(), Vec::new(), [699, 0], 2));
        let mut sim = Simulation::new(1);
        let schedule = Schedule {
            launches: vec![Launch {
                at: 0,
                duration: 600,
                generator: 0,
            }],
            stops: Vec::new(),
            handoffs: Vec::new(),
        };
        sim.advance_to(&s, &schedule, 600, &pose(&bones));
        assert_eq!(sim.next_id, 3);
        // Keep one: a new particle whenever none is alive.
        let s = set(generator(Vec::new(), Vec::new(), [0, 0], GEN_KEEP_ONE));
        let mut sim = Simulation::new(1);
        sim.advance_to(&s, &schedule, 35, &pose(&bones));
        assert_eq!(sim.live_particles(), 1);
        assert_eq!(sim.next_id, 4);
        // A stop ends the emission.
        let stopped = Schedule {
            launches: schedule.launches.clone(),
            stops: vec![(5, 0)],
            handoffs: Vec::new(),
        };
        let s = set(generator(Vec::new(), Vec::new(), [0, 0], 0));
        let mut sim = Simulation::new(1);
        sim.advance_to(&s, &stopped, 40, &pose(&bones));
        assert_eq!(sim.next_id, 5);
        assert_eq!(sim.live_particles(), 0);
    }
    #[test]
    fn scene_particle_batches_keep_order_zero_duration_and_atomic_refusal() {
        let bones = [Mat4::IDENTITY];
        let p = pose(&bones);
        let set = Particles {
            visuals: vec![white_visual(VisualKind::Mesh, 1)],
            curves: Vec::new(),
            generators: vec![generator(Vec::new(), Vec::new(), [0, 0], 0)],
        };
        let launch = ActionOp::Launch {
            generator: 0,
            duration: 0,
        };
        let mut sim = Simulation::new(42);
        let mut other = sim.clone();
        sim.advance_scene_tick_between_points(&set, &[launch], &p, &p, &[], &[])
            .unwrap();
        other
            .advance_scene_tick_between_points(&set, &[launch], &p, &p, &[], &[])
            .unwrap();
        assert_eq!(sim.live_particles(), 1);
        let born = sim.next_id;
        sim.advance_scene_tick_between_points(&set, &[], &p, &p, &[], &[])
            .unwrap();
        assert_eq!(
            sim.next_id, born,
            "D0 emits once; fresh empty batch must not replay it"
        );
        let before = format!("{sim:?}");
        assert!(sim
            .advance_scene_tick_between_points(
                &set,
                &[launch, ActionOp::HardStop(99)],
                &p,
                &p,
                &[],
                &[]
            )
            .is_err());
        assert_eq!(
            format!("{sim:?}"),
            before,
            "invalid later op must not publish earlier launch"
        );
        sim.advance_scene_tick_between_points(
            &set,
            &[launch, ActionOp::HardStop(0)],
            &p,
            &p,
            &[],
            &[],
        )
        .unwrap();
        assert_eq!(sim.live_particles(), 0);
        assert_eq!(
            other.live_particles(),
            1,
            "another scene owner must survive cleanup"
        );
        sim.advance_scene_tick_between_points(
            &set,
            &[ActionOp::HardStop(0), launch],
            &p,
            &p,
            &[],
            &[],
        )
        .unwrap();
        assert_eq!(
            sim.live_particles(),
            1,
            "cleanup followed by launch must preserve the new particle"
        );
        assert_eq!(sim.tick(), 4);
    }
    #[test]
    fn owned_action_cleanup_soft_keeps_all_clone_tails_hard_removes_without_death_bursts() {
        let bones = [Mat4::IDENTITY];
        let p = pose(&bones);
        let mut root = generator(Vec::new(), Vec::new(), [0, 0], 0);
        root.ops[Section::Death as usize] = vec![wop(1, 0, &[0, 2])];
        let set = Particles {
            visuals: vec![white_visual(VisualKind::Mesh, 1)],
            curves: Vec::new(),
            generators: vec![root, generator(Vec::new(), Vec::new(), [999, 0], 0)],
        };
        let launches = vec![
            ActionCommand {
                at: 0,
                op: ActionOp::Launch {
                    generator: 0,
                    duration: 100,
                },
            },
            ActionCommand {
                at: 0,
                op: ActionOp::Launch {
                    generator: 0,
                    duration: 100,
                },
            },
        ];
        let mut soft = Simulation::new(1);
        soft.advance_actions_between_points(&set, &launches, 3, &p, &p, &[], &[])
            .unwrap();
        let count = soft.live_particles();
        let next = soft.next_id;
        let life = soft.particles[0].life;
        assert_eq!(soft.cleanup_generator(0, false), 2);
        assert_eq!(soft.live_particles(), count);
        assert!(soft.instances.iter().flatten().all(|i| i.elapsed >= 100.));
        soft.advance_actions_between_points(&set, &launches, 4, &p, &p, &[], &[])
            .unwrap();
        assert_eq!(soft.next_id, next);
        assert!(
            soft.particles[0].life < life,
            "old particles keep simulating"
        );
        let mut hard = Simulation::new(1);
        hard.advance_actions_between_points(&set, &launches, 3, &p, &p, &[], &[])
            .unwrap();
        let births = hard.next_id;
        assert_eq!(hard.cleanup_generator(0, true), 2);
        assert_eq!(hard.live_particles(), 0);
        hard.advance_actions_between_points(&set, &launches, 4, &p, &p, &[], &[])
            .unwrap();
        assert_eq!(
            hard.next_id, births,
            "forced cleanup never dispatches death bursts"
        );
    }
    #[test]
    fn event_distance_opacity_reads_the_previous_updates_view_point() {
        let bones = [Mat4::IDENTITY];
        let p = pose(&bones);
        let fade = wop(0x2e, 0, &[0f32.to_bits(), 100f32.to_bits(), 0]);
        let set = Particles {
            visuals: vec![white_visual(VisualKind::Mesh, 1)],
            curves: Vec::new(),
            generators: vec![generator(Vec::new(), vec![fade], [999, 0], 0)],
        };
        let commands = [ActionCommand {
            at: 0,
            op: ActionOp::Launch {
                generator: 0,
                duration: 100,
            },
        }];
        let camera = weather::Camera {
            view: Mat4::from_translation(Vec3::new(0., 0., -50.)),
            distance: 100.,
        };
        // The ordinary advance plays 2E: without a path view it fades
        // nothing; with one it fades by the previous view point, as the
        // event path does (ops_j).
        let mut plain = Simulation::new(1);
        plain
            .advance_actions_between_points(&set, &commands, 3, &p, &p, &[], &[])
            .unwrap();
        assert!(plain.weather_factors.is_empty());
        let mut viewed = Simulation::new(1);
        viewed
            .set_path_view(Some(ops_j::PathView {
                camera,
                day_phase: 0.5,
                calendar: [0; 3],
            }))
            .unwrap();
        viewed
            .advance_actions_between_points(&set, &commands, 3, &p, &p, &[], &[])
            .unwrap();
        assert!(
            viewed
                .weather_factors
                .values()
                .any(|f| (f - 0.5).abs() < 1e-4),
            "{:?}",
            viewed.weather_factors
        );
        assert!((viewed.draws(&set)[0].tint[3] - plain.draws(&set)[0].tint[3] * 0.5).abs() < 1e-4);
        let factors = |sim: &Simulation| sim.weather_factors.values().copied().collect::<Vec<_>>();
        let mut sim = Simulation::new(1);
        sim.advance_event_actions_between_points(
            &set,
            &commands,
            &[],
            2,
            &p,
            &p,
            &[],
            &[],
            Some(camera),
        )
        .unwrap();
        assert!(!sim.particles.is_empty());
        let first = factors(&sim);
        sim.advance_event_actions_between_points(
            &set,
            &commands,
            &[],
            3,
            &p,
            &p,
            &[],
            &[],
            Some(camera),
        )
        .unwrap();
        let second = factors(&sim);
        assert!(
            second.iter().any(|f| (f - 0.5).abs() < 1e-4),
            "{first:?} -> {second:?}"
        );
        // Without a camera the cache never refreshes: invisible.
        let mut blind = Simulation::new(1);
        blind
            .advance_event_actions_between_points(&set, &commands, &[], 4, &p, &p, &[], &[], None)
            .unwrap();
        assert!(!blind.particles.is_empty());
        assert!(factors(&blind).iter().all(|f| *f == 0.));
        assert!(blind.event_draws(&set).is_empty());
        assert!(!sim.event_draws(&set).is_empty());
    }
    #[test]
    fn owned_action_cleanup_clears_riding_child_backlinks_before_instance_slot_reuse() {
        let bones = [Mat4::IDENTITY];
        let p = pose(&bones);
        let root = generator(vec![wop(0x44, 0, &[0, 2])], Vec::new(), [999, 0], 0);
        let set = Particles {
            visuals: vec![white_visual(VisualKind::Mesh, 1)],
            curves: Vec::new(),
            generators: vec![
                root,
                generator(Vec::new(), Vec::new(), [999, 0], 0),
                generator(Vec::new(), Vec::new(), [999, 0], 0),
            ],
        };
        let commands = [ActionCommand {
            at: 0,
            op: ActionOp::Launch {
                generator: 0,
                duration: 1,
            },
        }];
        let mut sim = Simulation::new(1);
        sim.advance_actions_between_points(&set, &commands, 1, &p, &p, &[], &[])
            .unwrap();
        assert!(sim.particles.iter().any(|p| p.child.is_some()));
        assert!(sim.cleanup_generator(1, true) > 0);
        assert!(sim
            .particles
            .iter()
            .filter(|p| p.generator == 0)
            .all(|p| p.child.is_none()));
        let slot = sim.launch(&set, 2, Some(100.), &p).unwrap();
        assert!(sim.instances[slot].is_some());
        sim.advance_actions_between_points(&set, &commands, 11, &p, &p, &[], &[])
            .unwrap();
        assert!(
            sim.instances[slot].is_some(),
            "old parent's expiry cannot clear the reused child slot"
        );
    }
    #[test]
    fn owned_action_sound_hard_cleanup_is_particle_specific_and_preserves_other_resources() {
        let bones = [Mat4::IDENTITY];
        let p = pose(&bones);
        let mut sound = generator(Vec::new(), Vec::new(), [999, 0], 0);
        sound.name = *b"gn2s";
        sound.create.kind = KIND_SOUND;
        sound.create.life = 30;
        sound.visual = None;
        sound.wave = Some(5032);
        let set = Particles {
            visuals: Vec::new(),
            curves: Vec::new(),
            generators: vec![sound.clone(), sound],
        };
        let commands = [
            ActionCommand {
                at: 0,
                op: ActionOp::Launch {
                    generator: 0,
                    duration: 100,
                },
            },
            ActionCommand {
                at: 0,
                op: ActionOp::Launch {
                    generator: 0,
                    duration: 100,
                },
            },
            ActionCommand {
                at: 0,
                op: ActionOp::Launch {
                    generator: 1,
                    duration: 100,
                },
            },
        ];
        let mut one = Simulation::new(1);
        one.advance_actions_between_points(&set, &commands, 1, &p, &p, &[], &[])
            .unwrap();
        assert_eq!(one.live_sound_particles(), 3);
        let starts = one.drain_sound_events();
        assert_eq!(starts.len(), 3);
        assert!(starts
            .iter()
            .all(|e| matches!(e, SoundEvent::Start { wave: 5032, .. })));
        let mut other = one.clone();
        assert_eq!(one.cleanup_generator(0, true), 2);
        assert_eq!(one.live_sound_particles(), 1);
        let stops = one.drain_sound_events();
        assert_eq!(stops.len(), 2);
        assert!(stops.iter().all(|e| matches!(
            e,
            SoundEvent::Stop {
                total: 30.,
                hard: true,
                ..
            }
        )));
        assert_eq!(
            other.live_sound_particles(),
            3,
            "another source/target simulation is untouched"
        );
        assert_eq!(one.cleanup_generator(0, true), 0);
        assert!(one.drain_sound_events().is_empty());
        one.advance_actions_between_points(&set, &commands, 40, &p, &p, &[], &[])
            .unwrap();
        assert_eq!(
            one.live_sound_particles(),
            1,
            "authored30 is a fade parameter, not an automatic sound cutoff"
        );
        assert!(one.drain_sound_events().is_empty());
        let remaining = one.sound_particles[0].id;
        assert!(one.finish_sound_particle(remaining));
        assert!(!one.finish_sound_particle(remaining));
        assert_eq!(one.live_sound_particles(), 0);
        other
            .advance_actions_between_points(&set, &commands, 1, &p, &p, &[], &[])
            .unwrap();
        assert!(
            other.drain_sound_events().is_empty(),
            "paused clock does not replay starts"
        );
    }

    #[test]
    fn single_file_sprite_with_init56_draws_its_cluster() {
        let bones = [Mat4::IDENTITY];
        // Five quads a batch (flags 4 + single file), radius 2, flying out
        // at 0.5 a tick; init 0x06 must not move the particle itself.
        let mut g = generator(
            vec![
                op(0x06, 0, &[2.]),
                op(0x08, 12, &[0.5]),
                op(0x02, 12, &[0., -1., 0.]),
                wop(0x56, 0, &[]),
            ],
            vec![wop(0x0e, 0, &[]), wop(0x02, 12, &[])],
            [999, 0],
            GEN_SINGLE_FILE | 4,
        );
        g.create.kind = 0x0e;
        let set = Particles {
            visuals: vec![white_visual(VisualKind::Sprite, 1)],
            curves: Vec::new(),
            generators: vec![g],
        };
        let schedule = Schedule {
            launches: vec![Launch {
                at: 0,
                duration: 1,
                generator: 0,
            }],
            stops: Vec::new(),
            handoffs: Vec::new(),
        };
        let mut sim = Simulation::new(7);
        sim.advance_to(&set, &schedule, 4, &pose(&bones));
        assert_eq!(sim.particles.len(), 1);
        let p = &sim.particles[0];
        assert_eq!(p.position, Vec3::ZERO, "0x06 and 0x02 skip the particle");
        let d = sim.draws(&set);
        assert_eq!(d.len(), 5);
        let parameters = cluster::read(&set.generators[0]);
        let age = (p.total - p.life - 1.).max(0.);
        let quads = cluster::subquads(cluster::SEED, p.id, 0, 5, parameters);
        for (draw, quad) in d.iter().zip(quads) {
            let at = draw.matrix.transform_point3(Vec3::ZERO);
            assert!((at - parameters.position(quad, age)).length() < 1e-4);
        }
        // Without init 0x56 the particle draws one quad, as before.
        let mut plain = set.clone();
        plain.generators[0].ops[1].retain(|o| o.code != 0x56);
        let mut sim = Simulation::new(7);
        sim.advance_to(&plain, &schedule, 4, &pose(&bones));
        assert_eq!(sim.draws(&plain).len(), 1);
    }

    #[test]
    fn s3v_motion_ops_integrate_registers() {
        let bones = [Mat4::IDENTITY];
        // Velocity (0, -0.1, 0) at word 12, gravity +0.01, damping 0.5.
        let g = generator(
            vec![op(0x02, 12, &[0., -0.1, 0.]), op(0x12, 3, &[0.1, 0.1, 0.1])],
            vec![
                wop(0x0e, 0, &[]),
                wop(0x02, 12, &[]),
                op(0x03, 12, &[0., 0.01, 0.]),
                op(0x2c, 12, &[0.5, 0.]),
                wop(0x08, 3, &[]),
            ],
            [999, 0],
            0,
        );
        let set = Particles {
            visuals: vec![white_visual(VisualKind::Mesh, 1)],
            curves: Vec::new(),
            generators: vec![g],
        };
        let schedule = Schedule {
            launches: vec![Launch {
                at: 0,
                duration: 1,
                generator: 0,
            }],
            stops: Vec::new(),
            handoffs: Vec::new(),
        };
        let mut sim = Simulation::new(7);
        sim.advance_to(&set, &schedule, 2, &pose(&bones));
        let p = &sim.particles[0];
        // Tick 1: y = -0.1, v = (-0.1 + 0.01) × 0.5; tick 2: y += v.
        let v1 = (-0.1f32 + 0.01) * 0.5;
        assert!((p.position.y - (-0.1 + v1)).abs() < 1e-6, "{}", p.position);
        assert!((p.scale.x - 1.2).abs() < 1e-6);
        assert!((p.t - 0.2).abs() < 1e-6);
        let d = sim.draws(&set);
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].blend, Blend::Additive);
        assert_eq!(d[0].tint, [1.; 4]);
        // Expired after its life.
        sim.advance_to(&set, &schedule, 11, &pose(&bones));
        assert_eq!(sim.live_particles(), 0);
    }

    #[test]
    fn owned_action_particle_sway_adds_heading_oriented_motion_in_order() {
        let bones = [Mat4::IDENTITY];
        let make = |third| Particles {
            visuals: vec![white_visual(VisualKind::Mesh, 1)],
            curves: Vec::new(),
            generators: vec![generator(
                Vec::new(),
                vec![
                    op(0x29, 9, &[60., PI / 2., third]),
                    op(0x2b, 9, &[60., PI / 2., 0.]),
                ],
                [999, 0],
                0,
            )],
        };
        let run = |third, heading: f32| {
            let set = make(third);
            assert!(set.validate(1).is_ok());
            let mut sim = Simulation::new(1);
            sim.advance_to(&set, &once(0, 1, 0), 1, &pose(&bones));
            let p = &mut sim.particles[0];
            p.position = Vec3::ZERO;
            p.life = p.total;
            p.regs[9] = 0.04f32.to_bits();
            p.regs[11] = 0.03f32.to_bits();
            p.regs[12] = heading.to_bits();
            let life = p.life;
            let colour = p.colour;
            sim.update(&set, 0, &pose(&bones));
            assert_eq!(
                (sim.particles[0].life, sim.particles[0].colour),
                (life, colour)
            );
            sim.particles[0].position
        };
        let forward = run(99., 0.);
        assert!((forward - Vec3::new(0.04, 0., 0.03)).length() < 1e-6);
        assert_eq!(forward, run(-17., 0.), "third payload float is ignored");
        let turned = run(0., PI / 2.);
        assert!((turned - Vec3::new(0.03, 0., 0.04)).length() < 1e-6);
    }

    #[test]
    fn s3v_curves_colour_rates_flipbook_and_children() {
        let bones = [Mat4::IDENTITY];
        let curve = CurvePoints {
            points: vec![[0., 0.], [1., 1.]],
        };
        let mut child = generator(Vec::new(), vec![wop(0x0e, 0, &[])], [0, 0], 0);
        child.name = *b"chld";
        let parent = generator(
            vec![
                wop(0x16, 0, &[0x8040_2010]),
                wop(0x19, 3, &[0xff00_0100, 0x0000_0000]),
                wop(0x2d, 6, &[0, 1, 0]),
                wop(0x1d, 0, &[0]),
                wop(0x1e, 0, &[u32::from(b'D')]),
                wop(0x44, 0, &[0, 2]),
            ],
            vec![
                wop(0x0e, 0, &[]),
                wop(0x0b, 3, &[]),
                wop(0x1b, 6, &[]),
                wop(0x0d, 0, &[]),
                wop(0x25, 0, &[]),
            ],
            [999, 0],
            0,
        );
        let mut parent = parent;
        parent.visual = Some(1);
        parent.create.kind = 0x0e;
        let set = Particles {
            visuals: vec![
                white_visual(VisualKind::Mesh, 1),
                white_visual(VisualKind::Sprite, 5),
            ],
            curves: vec![curve],
            generators: vec![parent, child],
        };
        assert!(set.validate(1).is_ok());
        let schedule = Schedule {
            launches: vec![Launch {
                at: 0,
                duration: 1,
                generator: 0,
            }],
            stops: Vec::new(),
            handoffs: Vec::new(),
        };
        let mut sim = Simulation::new(3);
        sim.advance_to(&set, &schedule, 5, &pose(&bones));
        let p = sim
            .particles
            .iter()
            .find(|p| p.generator == 0)
            .unwrap()
            .clone();
        // Red +1 per tick, green -1 per tick (0xff00 = -256/256).
        assert_eq!(p.colour[0], 0x10 + 5);
        assert_eq!(p.colour[1], 0x20 - 5);
        // Alpha curve from base 0x80/255 toward 1 at t = 0.5.
        let expect = (0x80 as f32 / 255. + (1. - 0x80 as f32 / 255.) * 0.5) * 255.;
        assert_eq!(p.colour[3], expect as i32);
        // Five frames over ten ticks: frame 2 after five ticks.
        assert_eq!(p.frame, 2);
        // The child generator emits while the parent lives.
        assert!(sim.particles.iter().filter(|p| p.generator == 1).count() >= 4);
        let draws = sim.draws(&set);
        assert!(draws
            .iter()
            .any(|d| d.blend == Blend::Alpha && d.frame == 2));
        // Deterministic: the same seed gives the same draws.
        let mut again = Simulation::new(3);
        again.advance_to(&set, &schedule, 5, &pose(&bones));
        assert_eq!(again.draws(&set), draws);
    }

    #[test]
    fn s3v_blend_letters() {
        assert_eq!(Blend::of_letter(b'H'), Blend::Additive);
        assert_eq!(Blend::of_letter(b'D'), Blend::Alpha);
        assert_eq!(Blend::of_letter(b'F'), Blend::Darken);
        assert_eq!(Blend::of_letter(b'G'), Blend::Darken);
        assert_eq!(Blend::of_letter(b'A'), Blend::Subtractive);
        assert_eq!(Blend::of_letter(0), Blend::Alpha);
    }

    #[test]
    fn s3v_ring_disc_fades_outward() {
        let words = [0f32, 2., 3., 0.].map(f32::to_bits);
        let args = [
            words[0],
            words[1],
            words[2],
            words[3],
            0x8080_8080,
            0x4080_8080,
            0x0080_8080,
            0,
            0x120,
        ];
        let g = ring_geometry(&args).unwrap();
        let (layer, frames) = visual_layer(&g, false).unwrap();
        assert_eq!(frames.len(), 2);
        assert_eq!(layer.mesh.indices.len(), 32 * 3 * 3);
        assert!(layer.opacity.contains(&1.) && layer.opacity.contains(&0.));
        assert!(ring_geometry(&[0; 9]).is_err());
    }

    fn once(at: u16, duration: u16, generator: u16) -> Schedule {
        Schedule {
            launches: vec![Launch {
                at,
                duration,
                generator,
            }],
            stops: Vec::new(),
            handoffs: Vec::new(),
        }
    }

    #[test]
    fn s3w_morph_layout_blend_and_normalised_weights() {
        // Two targets of three positions, one triangle, normals 1 each.
        let (v, m, t) = (3usize, 1usize, 1usize);
        let block = (3 * v + m) * 4;
        let colour_at = 0x20 + 2 * block;
        let uv_at = colour_at + 12;
        let index_at = uv_at + 24;
        let mut p = vec![0u8; index_at + 12];
        p[0] = 1;
        p[2] = 2;
        p[4..6].copy_from_slice(&(v as u16).to_le_bytes());
        p[6..8].copy_from_slice(&(m as u16).to_le_bytes());
        p[8..10].copy_from_slice(&(index_at as u16).to_le_bytes());
        p[10..12].copy_from_slice(&(t as u16).to_le_bytes());
        p[12..14].copy_from_slice(&(colour_at as u16).to_le_bytes());
        p[14..16].copy_from_slice(&(uv_at as u16).to_le_bytes());
        p[16..32].copy_from_slice(b"eff     tori    ");
        let targets = [
            [[0f32, 0., 0.], [1., 0., 0.], [2., 0., 0.]],
            [[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]],
        ];
        for (k, target) in targets.iter().enumerate() {
            for (i, q) in target.iter().enumerate() {
                for (a, f) in q.iter().enumerate() {
                    let at = 0x20 + k * block + 12 * i + 4 * a;
                    p[at..at + 4].copy_from_slice(&f.to_le_bytes());
                }
            }
        }
        for c in 0..3 {
            let at = colour_at + 4 * c;
            p[at..at + 4].copy_from_slice(&0x4080_2040u32.to_le_bytes());
            let at = index_at + 2 * c;
            p[at..at + 2].copy_from_slice(&(2 - c as u16).to_le_bytes());
        }
        let named = std::cell::Cell::new([0u8; 16]);
        let image_of = |name: [u8; 16]| {
            named.set(name);
            Ok(white())
        };
        let (geometry, all) = morph_geometry(&p, &image_of).unwrap();
        assert_eq!(&named.get(), b"eff     tori    ");
        assert_eq!(all.len(), 2);
        // Corners follow the position indices (2, 1, 0).
        assert_eq!(all[1], vec![[0., 1., 0.], [1., 0., 0.], [0., 0., 0.]]);
        let (layer, frames) = morph_layer(&geometry, false).unwrap();
        // The degenerate triangle of target 0 is kept; colours doubled.
        assert_eq!(frames, vec![0, 3]);
        let c = layer.mesh.vertices[0].color;
        assert!((c[0] - 0x80 as f32 / 255.).abs() < 1e-6, "{c:?}");
        assert!((c[1] - 0x40 as f32 / 255.).abs() < 1e-6 && (c[2] - 1.).abs() < 1e-6);
        assert!((layer.opacity[0] - 0x80 as f32 / 255.).abs() < 1e-6);
        let visual = Visual {
            name: *b"win ",
            kind: VisualKind::Morph,
            frames,
            layer: crate::held::Held::new(layer),
            targets: all,
            mmb_sections: Vec::new(),
        };
        assert!(visual.validate().is_ok());
        let half = visual.blend(&[0.5, 0.5, 0., 0.]);
        assert_eq!(half[0], [1., 0.5, 0.]);
        // Out-of-range indices and too many targets are refused.
        let mut bad = p.clone();
        bad[index_at..index_at + 2].copy_from_slice(&3u16.to_le_bytes());
        assert!(morph_geometry(&bad, &image_of).is_err());
        let mut bad = p.clone();
        bad[2] = 5;
        assert!(morph_geometry(&bad, &image_of).is_err());
        // Weights: normalised to sum 1; all zero picks the previous largest.
        let w = normalised(&[2., 2., 9., 0.], &[1., 0., 0., 0.], 2);
        assert_eq!(w, [0.5, 0.5, 0., 0.]);
        let w = normalised(&[0.; 4], &[0.1, 0.7, 0.2, 0.], 3);
        assert_eq!(w, [0., 1., 0., 0.]);
    }

    #[test]
    fn s3w_morph_particles_draw_their_weights() {
        let bones = [Mat4::IDENTITY];
        let mut g = generator(
            vec![wop(0x33, 0, &[0, 1, 0]), wop(0x34, 3, &[0, 0, 0])],
            vec![wop(0x0e, 0, &[]), wop(0x1e, 0, &[]), wop(0x1f, 3, &[])],
            [999, 0],
            0,
        );
        g.create.kind = KIND_MORPH;
        g.create.life = 20;
        let set = Particles {
            visuals: vec![sample_morph_visual()],
            curves: vec![CurvePoints {
                points: vec![[0., 1.], [1., 0.]],
            }],
            generators: vec![g],
        };
        assert!(set.validate(1).is_ok());
        let schedule = once(0, 1, 0);
        let mut sim = Simulation::new(3);
        sim.advance_to(&set, &schedule, 6, &pose(&bones));
        let d = sim.draws(&set);
        assert_eq!(d.len(), 1);
        // The one weight curve alone normalises to 1 on target 0.
        assert_eq!(d[0].morph, [1., 0., 0., 0.]);
    }

    #[test]
    fn s3w_sprite_header_flags_and_system_bank_texture_name() {
        let mut p = vec![0u8; 24 + 4 + 6 * 24 + 4];
        p[0] = 1;
        p[2] = 1;
        p[5] = 1;
        p[6] = 1;
        p[7] = 1;
        p[8..24].copy_from_slice(b"hit3    hit31   ");
        p[24..28].copy_from_slice(&(1u32 | 1 << 16).to_le_bytes());
        let corners = [[-1f32, -1.], [0.938, -1.], [-1., 0.938]];
        for k in 0..6 {
            let at = 28 + 24 * k;
            let c = corners[k % 3];
            p[at..at + 4].copy_from_slice(&c[0].to_le_bytes());
            p[at + 4..at + 8].copy_from_slice(&c[1].to_le_bytes());
            p[at + 12..at + 16].copy_from_slice(&0x8080_8080u32.to_le_bytes());
        }
        let named = std::cell::Cell::new([0u8; 16]);
        let image_of = |name: [u8; 16]| {
            named.set(name);
            Ok(white())
        };
        let g = sprite_geometry(&p, &image_of).unwrap();
        assert_eq!(g.frames.len(), 1);
        assert_eq!(&named.get(), b"hit3    hit31   ");
        let mut bad = p.clone();
        bad[7] = 2;
        assert!(sprite_geometry(&bad, &image_of).is_err());
        // re734: +0 positive with byte 7 clear marks texel UVs, divided by
        // the image size (a 4×2 image here); byte 7 set keeps them.
        let mut texel = p.clone();
        texel[7] = 0;
        let at = 28 + 16;
        texel[at..at + 4].copy_from_slice(&2f32.to_le_bytes());
        texel[at + 4..at + 8].copy_from_slice(&1f32.to_le_bytes());
        let wide = |_: [u8; 16]| {
            Ok(engine::surface::RgbaImage {
                width: 4,
                height: 2,
                pixels: vec![255; 32],
            })
        };
        assert_eq!(
            sprite_geometry(&texel, &wide).unwrap().frames[0][0].2,
            [0.5, 0.5]
        );
        texel[7] = 1;
        assert_eq!(
            sprite_geometry(&texel, &wide).unwrap().frames[0][0].2,
            [2., 1.]
        );
    }

    #[test]
    fn s3w_handoff_replaces_each_particle_with_one_batch_where_it_was() {
        let bones = [Mat4::from_translation(Vec3::new(0.3, -1., 0.))];
        // A: rides at its spawn point (0, -0.5, 0) with a child generator.
        let mut a = generator(
            vec![wop(0x44, 0, &[0, 3])],
            vec![wop(0x0e, 0, &[]), wop(0x25, 0, &[])],
            [999, 0],
            0,
        );
        a.create.position = [0., -0.5, 0.];
        a.create.life = 120;
        // B: its init 0x45 takes A's place, then rises.
        let mut b = generator(
            vec![wop(0x45, 0, &[]), op(0x02, 12, &[0., -0.12, 0.])],
            vec![wop(0x0e, 0, &[]), wop(0x02, 12, &[])],
            [119, 0],
            0,
        );
        b.create.life = 60;
        let child = generator(Vec::new(), vec![wop(0x0e, 0, &[])], [0, 0], 0);
        let set = Particles {
            visuals: vec![white_visual(VisualKind::Mesh, 1)],
            curves: Vec::new(),
            generators: vec![a, b, child],
        };
        assert!(set.validate(1).is_ok());
        let mut schedule = once(0, 120, 0);
        schedule.handoffs.push(Handoff {
            at: 10,
            from: 0,
            to: 1,
        });
        assert!(schedule.validate(3, 200).is_ok());
        let mut sim = Simulation::new(5);
        sim.advance_to(&set, &schedule, 10, &pose(&bones));
        assert!(sim.particles.iter().any(|p| p.generator == 0));
        assert!(sim.particles.iter().any(|p| p.generator == 2));
        sim.advance_to(&set, &schedule, 11, &pose(&bones));
        assert!(!sim
            .particles
            .iter()
            .any(|p| p.generator == 0 || p.generator == 2));
        let born: Vec<_> = sim.particles.iter().filter(|p| p.generator == 1).collect();
        assert_eq!(born.len(), 1, "one batch");
        // Born at A's world point (bone + spawn), moved once by its velocity.
        let world = sim
            .instance_frame(born[0])
            .transform_point3(born[0].position);
        assert!(
            world.distance(Vec3::new(0.3, -1.5 - 0.12, 0.)) < 1e-4,
            "{world}"
        );
        // A is not relaunched by the hand-off and B ends with its life.
        sim.advance_to(&set, &schedule, 80, &pose(&bones));
        assert_eq!(sim.live_particles(), 0);
        // A hand-off to the same generator is refused.
        schedule.handoffs[0].to = 0;
        assert!(schedule.validate(3, 200).is_err());
    }

    #[test]
    fn s3w_actor_size_modes_scale_frame_and_particle() {
        let mut g = generator(Vec::new(), Vec::new(), [0, 0], 0);
        // Modes 4/4 (all axes), factors 0.5.
        g.anchor = 0x0440_0001;
        g.scale_factors = [0.5, 0.5];
        let (f, p) = g.size_scales(0.8);
        assert!(f.distance(Vec3::splat(0.9)) < 1e-6 && p.distance(Vec3::splat(0.9)) < 1e-6);
        // Mode 1 (x and z), mode 2 (y); k = 0 reads as 1.
        g.anchor = 0x0210_0001;
        g.scale_factors = [0., 0.25];
        let (f, p) = g.size_scales(2.);
        assert_eq!(f, Vec3::new(2., 1., 2.));
        assert_eq!(p, Vec3::new(1., 1.25, 1.));
        // Mode 0 is off; target modes 5-8 read as 1-4.
        g.anchor = 0x0800_0001;
        let (f, p) = g.size_scales(2.);
        assert_eq!((f, p), (Vec3::ONE, Vec3::splat(1.25)));
        // The particle-scale vector multiplies the drawn size.
        let bones = [Mat4::IDENTITY];
        let mut g = generator(
            vec![op(0x0f, 0, &[2., 2., 2.])],
            vec![wop(0x0e, 0, &[])],
            [999, 0],
            0,
        );
        g.anchor = 0x0440_0001;
        g.scale_factors = [0.5, 0.5];
        g.create.position = [0., -1., 0.];
        let set = Particles {
            visuals: vec![white_visual(VisualKind::Mesh, 1)],
            curves: Vec::new(),
            generators: vec![g],
        };
        let mut small = pose(&bones);
        small.size = 0.6;
        let mut sim = Simulation::new(1);
        sim.advance_to(&set, &once(0, 1, 0), 1, &small);
        let d = sim.draws(&set);
        let (scale, _, at) = d[0].matrix.to_scale_rotation_translation();
        assert!(scale.distance(Vec3::splat(1.6)) < 1e-5, "{scale}");
        assert!(at.distance(Vec3::new(0., -0.8, 0.)) < 1e-5, "{at}");
    }

    #[test]
    fn s3w_scale_factors_admit_five_and_refuse_past_the_bound() {
        // The owned Enmity Douse file (4412 + 238) carries [0.5, 5.0].
        let g = generator(Vec::new(), Vec::new(), [0, 0], 0);
        let set = |k: [f32; 2]| {
            let mut g = g.clone();
            g.scale_factors = k;
            Particles {
                visuals: vec![white_visual(VisualKind::Mesh, 1)],
                curves: Vec::new(),
                generators: vec![g],
            }
        };
        assert!(set([0.5, 5.]).validate(1).is_ok());
        assert!(set([0., MAX_SCALE_FACTOR]).validate(1).is_ok());
        assert!(set([0., MAX_SCALE_FACTOR + 0.5]).validate(1).is_err());
        assert!(set([-0.5, 1.]).validate(1).is_err());
        assert!(set([f32::NAN, 1.]).validate(1).is_err());
    }

    #[test]
    fn s3w_zone_light_ground_ray_and_death_below_one() {
        assert_eq!(
            zone_light([0.25; 3], &[[0.5; 3], [0.25, 0.25, 0.]]),
            Some([0.75; 3])
        );
        assert_eq!(zone_light([0.25; 3], &[]), None);
        let bones = [Mat4::IDENTITY];
        let g = generator(
            vec![
                wop(0x16, 0, &[0x8080_8080]),
                wop(0x91, 4, &[0]),
                wop(0x90, 0, &[]),
                wop(0x42, 0, &[]),
            ],
            vec![wop(0x0e, 0, &[]), wop(0x69, 4, &[])],
            [999, 0],
            0,
        );
        let set = Particles {
            visuals: vec![white_visual(VisualKind::Mesh, 1)],
            curves: Vec::new(),
            generators: vec![g],
        };
        let schedule = once(0, 1, 0);
        // Without a zone: no tint, no ground hit.
        let mut sim = Simulation::new(1);
        sim.advance_to(&set, &schedule, 2, &pose(&bones));
        assert_eq!(sim.particles[0].colour, [0x80; 4]);
        assert_eq!(sim.particles[0].position, Vec3::ZERO);
        // A zone: the light tints (floored), the ray finds the floor below.
        let calls = std::cell::RefCell::new(Vec::new());
        let ray = |a: Vec3, b: Vec3| {
            calls.borrow_mut().push((a, b));
            Some(Vec3::new(a.x, 2., a.z))
        };
        let mut lit = pose(&bones);
        lit.light = Some([0.5, 0.75, 1.5]);
        lit.ground = Some(&ray);
        let mut sim = Simulation::new(1);
        sim.advance_to(&set, &schedule, 2, &lit);
        assert_eq!(sim.particles[0].colour, [0x40, 0x60, 0xc0, 0x80]);
        assert_eq!(sim.particles[0].position, Vec3::new(0., 2., 0.));
        assert_eq!(
            calls.borrow()[0],
            (Vec3::new(0., -1., 0.), Vec3::new(0., 6., 0.))
        );
        // Ten ticks of life: removed on the tick its remaining life
        // drops under one.
        let mut sim = Simulation::new(1);
        sim.advance_to(&set, &schedule, 9, &pose(&bones));
        assert_eq!(sim.live_particles(), 1);
        assert!((sim.particles[0].life - 1.).abs() < 1e-6);
        sim.advance_to(&set, &schedule, 10, &pose(&bones));
        assert_eq!(sim.live_particles(), 0);
    }

    #[test]
    fn s3x_local_matrix_follows_the_euler_and_scale_flags() {
        use std::f32::consts::FRAC_PI_2;
        let r = Vec3::new(0.3, -0.7, 1.1);
        let sc = Vec3::new(2., 0.5, -1.5);
        let (rx, ry, rz) = (
            Mat4::from_rotation_x(r.x),
            Mat4::from_rotation_y(r.y),
            Mat4::from_rotation_z(r.z),
        );
        let s = Mat4::from_scale(sc);
        for (flags, expect) in [
            (0, rx * ry * rz * s),
            (FLAG_X_FIRST, rz * ry * rx * s),
            (FLAG_SCALE_AFTER, s * rx * ry * rz),
            (FLAG_X_FIRST | FLAG_SCALE_AFTER, s * rz * ry * rx),
        ] {
            assert!(
                local_matrix(r, sc, flags).abs_diff_eq(expect, 1e-6),
                "{flags:#x}"
            );
        }
        // The default is the S3w placement order.
        let placed = placement([0.; 3], r.to_array(), sc.to_array());
        assert!(local_matrix(r, sc, 0).abs_diff_eq(placed, 1e-6));
        // Default: z acts first; bit 9: x acts first.
        let a = Vec3::new(FRAC_PI_2, 0., FRAC_PI_2);
        let x = |flags| local_matrix(a, Vec3::ONE, flags).transform_vector3(Vec3::X);
        assert!(x(0).distance(Vec3::Z) < 1e-6);
        assert!(x(FLAG_X_FIRST).distance(Vec3::Y) < 1e-6);
        // Bit 1: the scale is along the frame's axes after the turn.
        let turn = Vec3::new(0., 0., FRAC_PI_2);
        let stretch = Vec3::new(2., 1., 1.);
        let x = |flags| local_matrix(turn, stretch, flags).transform_vector3(Vec3::X);
        assert!(x(0).distance(Vec3::new(0., 2., 0.)) < 1e-6);
        assert!(x(FLAG_SCALE_AFTER).distance(Vec3::Y) < 1e-6);
        let y = local_matrix(turn, stretch, FLAG_SCALE_AFTER).transform_vector3(Vec3::Y);
        assert!(y.distance(Vec3::new(-2., 0., 0.)) < 1e-6);
        // Other flag bits leave the default build.
        assert_eq!(local_matrix(r, sc, 0x1001), local_matrix(r, sc, 0));
    }

    #[test]
    fn s3x_drawn_particles_take_their_create_flags() {
        use std::f32::consts::FRAC_PI_2;
        let bones = [Mat4::IDENTITY];
        let drawn = |flags: u32| {
            let mut g = generator(
                vec![
                    op(0x09, 0, &[FRAC_PI_2, 0., FRAC_PI_2]),
                    op(0x0f, 0, &[2., 1., 1.]),
                ],
                vec![wop(0x0e, 0, &[])],
                [999, 0],
                0,
            );
            g.create.flags = flags;
            g.create.position = [0.5, 0., 0.];
            let set = Particles {
                visuals: vec![white_visual(VisualKind::Mesh, 1)],
                curves: Vec::new(),
                generators: vec![g],
            };
            let mut sim = Simulation::new(1);
            sim.advance_to(&set, &once(0, 1, 0), 1, &pose(&bones));
            sim.draws(&set)[0]
        };
        let x = |d: Draw| d.matrix.transform_vector3(Vec3::X);
        assert!(x(drawn(0)).distance(Vec3::new(0., 0., 2.)) < 1e-5);
        assert!(x(drawn(FLAG_X_FIRST)).distance(Vec3::new(0., 2., 0.)) < 1e-5);
        assert!(x(drawn(FLAG_SCALE_AFTER)).distance(Vec3::Z) < 1e-5);
        for flags in [0, FLAG_X_FIRST, FLAG_SCALE_AFTER] {
            let at = drawn(flags).matrix.transform_point3(Vec3::ZERO);
            assert!(at.distance(Vec3::new(0.5, 0., 0.)) < 1e-6, "{flags:#x}");
        }
        // A camera-facing particle hands bit 1 to the facing build.
        let d = drawn(FLAG_BILLBOARD | FLAG_SCALE_AFTER);
        assert!(matches!(
            d.facing,
            Facing::Screen {
                scale_after: true,
                ..
            }
        ));
        assert!(matches!(
            drawn(FLAG_BILLBOARD).facing,
            Facing::Screen {
                scale_after: false,
                ..
            }
        ));
    }

    #[test]
    #[allow(clippy::approx_constant)]
    fn s3x_rotation_curves_overwrite_the_angle_wrapped_once() {
        assert_eq!(wrap_once(1.), 1.);
        assert_eq!(wrap_once(3.1416), 3.1416 - 6.283);
        assert_eq!(wrap_once(-3.1416), -3.1416 + 6.283);
        // One step only: 3.5π stays past π.
        assert!((wrap_once(3.5 * PI) - (3.5 * PI - 6.283)).abs() < 1e-6);
        assert_eq!(wrap_once(f32::NAN), 0.);
        let bones = [Mat4::IDENTITY];
        // The x angle starts at 0.4 (curve base 0.4/π) and the y angle at
        // 0.2; the x curve runs to 3.5 (×π) over the life.
        let g = generator(
            vec![op(0x09, 0, &[0.4, 0.2, 0.]), wop(0x24, 4, &[0, 1, 0])],
            vec![wop(0x0e, 0, &[]), wop(0x12, 4, &[])],
            [999, 0],
            0,
        );
        let set = Particles {
            visuals: vec![white_visual(VisualKind::Mesh, 1)],
            curves: vec![CurvePoints {
                points: vec![[0., 0.], [1., 3.5]],
            }],
            generators: vec![g],
        };
        assert!(set.validate(1).is_ok());
        let mut sim = Simulation::new(1);
        for tick in 2..=9 {
            sim.advance_to(&set, &once(0, 1, 0), tick, &pose(&bones));
            let p = &sim.particles[0];
            let curve = set.curves[0].at(0, Some(0.4 / PI), p.t);
            assert_eq!(p.rotation.x, wrap_once(curve * PI), "tick {tick}");
            assert_eq!(p.rotation.y, 0.2, "the other angles stay");
        }
        assert!(
            sim.particles[0].rotation.x > PI,
            "{}",
            sim.particles[0].rotation.x
        );
    }

    #[test]
    fn s3x_anchor_types_11_and_12_turn_local_x_onto_the_point_z() {
        for (anchor, yaw) in [(0x0440_000b, 0.), (0x0440_000c, 0.7)] {
            let bones = [Mat4::from_rotation_y(yaw) * Mat4::from_rotation_x(0.4)];
            let mut g = generator(Vec::new(), vec![wop(0x0e, 0, &[])], [999, 0], 0);
            g.anchor = anchor;
            let set = Particles {
                visuals: vec![white_visual(VisualKind::Mesh, 1)],
                curves: Vec::new(),
                generators: vec![g],
            };
            let mut sim = Simulation::new(1);
            sim.advance_to(&set, &once(0, 1, 0), 1, &pose(&bones));
            let m = sim.draws(&set)[0].matrix;
            let bz = bones[0].transform_vector3(Vec3::Z);
            let flat = Vec3::new(bz.x, 0., bz.z).normalize();
            assert!(
                m.transform_vector3(Vec3::X).distance(flat) < 1e-5,
                "{anchor:#x}"
            );
            assert!(m.transform_vector3(Vec3::Y).distance(Vec3::Y) < 1e-5);
        }
    }

    /// The largest distance from a vertex of `a` to the nearest vertex of
    /// `b` reflected through the plane z = 0.
    fn mirror_error(a: &[Vec3], b: &[Vec3]) -> f32 {
        a.iter()
            .map(|p| {
                b.iter()
                    .map(|q| p.distance(Vec3::new(q.x, q.y, -q.z)))
                    .fold(f32::INFINITY, f32::min)
            })
            .fold(0., f32::max)
    }

    #[test]
    fn s3x_owned_drg_wings_and_bst_ears_are_mirror_symmetric() {
        // The owned HumeM bind pose: the Dragoon's wings (default order)
        // and the Beastmaster's ears (flag bit 9) mirror each other about
        // the actor's mid plane; the ears' reversed order matters.
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let race = formats::pc_tables::LookRace::HumeMale;
        let tables = crate::pc_geometry::Tables::open(root).unwrap();
        let body = crate::pc_geometry::Body::load_default(root, &tables, race).unwrap();
        let bind = body.bind_pose().unwrap();
        let emotes = crate::original_emote::load_extra(root, race, bind.len()).unwrap();
        let set = emotes.particles().unwrap().clone();
        let find = |name: &[u8; 4], visual: Option<&[u8; 4]>| {
            let found: Vec<usize> = (0..set.generators.len())
                .filter(|&i| {
                    let g = &set.generators[i];
                    g.name == *name
                        && visual.is_none_or(|n| {
                            g.visual
                                .is_some_and(|v| set.visuals[usize::from(v)].name == *n)
                        })
                })
                .collect();
            assert_eq!(found.len(), 1, "{}", String::from_utf8_lossy(name));
            found[0]
        };
        // Point 7 (the neck) in the bind pose.
        let wing = find(b"win1", Some(b"hne1"));
        let g = &set.generators[wing];
        assert_eq!((g.anchor_type(), g.caster.index), (9, 7));
        let neck = g.caster.frame(bind[usize::from(g.caster.bone)]);
        let close = |v: Vec3, e: [f32; 3]| v.distance(Vec3::from(e)) < 0.02;
        assert!(close(
            neck.transform_point3(Vec3::ZERO),
            [0.165, -1.322, 0.]
        ));
        assert!(close(neck.transform_vector3(Vec3::X), [-0.19, -0.98, 0.]));
        assert!(close(neck.transform_vector3(Vec3::Z), [0., 0., -1.]));
        let pose = Pose {
            world: Mat4::IDENTITY,
            bones: &bind,
            size: 1.,
            light: None,
            ground: None,
        };
        // The vertices of the two generators' first particles at `tick`.
        let shapes = |set: &Particles, pair: [usize; 2], tick: u32| -> [Vec<Vec3>; 2] {
            pair.map(|generator| {
                let mut sim = Simulation::new(1);
                sim.advance_to(set, &once(0, 600, generator as u16), tick, &pose);
                let visual = set.generators[generator].visual.map(usize::from);
                let d = sim
                    .draws(set)
                    .into_iter()
                    .find(|d| Some(d.visual) == visual)
                    .unwrap();
                set.visuals[d.visual]
                    .layer()
                    .mesh
                    .vertices
                    .iter()
                    .map(|v| d.matrix.transform_point3(Vec3::from(v.position)))
                    .collect()
            })
        };
        let drg = [wing, find(b"win2", Some(b"hne2"))];
        let [a, b] = shapes(&set, drg, 2);
        let error = mirror_error(&a, &b).max(mirror_error(&b, &a));
        eprintln!("DRG wings mirror error {error}");
        assert!(error < 0.01, "DRG wings {error}");
        let top = a
            .iter()
            .copied()
            .reduce(|p, q| if q.y < p.y { q } else { p })
            .unwrap();
        eprintln!("DRG wing tip {top}");
        assert!(top.y < -2.5 && top.z.abs() > 1.2, "DRG wing tip {top}");
        // The BST ears: bit 9 set; the default order breaks the mirror.
        let ears = [find(b"mmr0", None), find(b"mml0", None)];
        for e in ears {
            assert_ne!(set.generators[e].create.flags & FLAG_X_FIRST, 0);
        }
        let [a, b] = shapes(&set, ears, 2);
        let error = mirror_error(&a, &b).max(mirror_error(&b, &a));
        eprintln!("BST ears mirror error {error}");
        assert!(error < 1e-3, "BST ears {error}");
        let mut default = set.clone();
        for e in ears {
            default.generators[e].create.flags &= !FLAG_X_FIRST;
        }
        let [a, b] = shapes(&default, ears, 2);
        let error = mirror_error(&a, &b).max(mirror_error(&b, &a));
        eprintln!("BST ears in the default order {error}");
        assert!(error > 0.05, "BST ears in the default order {error}");
    }
    #[test]
    fn ordinary_action_anchors_use_distinct_actor_frames_and_target_semantics() {
        let bones = [Mat4::IDENTITY, Mat4::from_translation(Vec3::Y * 3.)];
        let mut source = pose(&bones);
        source.world = Mat4::from_translation(Vec3::new(-4., 0., 1.));
        let mut target = pose(&bones);
        target.world =
            Mat4::from_rotation_translation(Quat::from_rotation_y(1.2), Vec3::new(7., 0., -2.));
        let source_points = [Point {
            index: 0,
            bone: 0,
            offset: [1., 0., 0.],
            rotation: [0.; 3],
        }];
        let target_points = [Point {
            index: 0,
            bone: 1,
            offset: [0., 0., 2.],
            rotation: [0.; 3],
        }];
        let mut simulation = Simulation::new(1);
        let empty = Particles::default();
        simulation.advance_to_between_points(
            &empty,
            &Schedule::default(),
            0,
            &source,
            &target,
            &source_points,
            &target_points,
        );
        let mut g = generator(Vec::new(), Vec::new(), [0, 0], 0);
        let a = source
            .world
            .transform_point3(source_points[0].position(bones[0]));
        let b = target
            .world
            .transform_point3(target_points[0].position(bones[1]));
        for anchor in [1, 2, 4, 5, 9, 10, 11, 12] {
            g.anchor = anchor;
            let (frame, _, _) = simulation.anchor(&g, &source);
            let expected = if matches!(anchor, 2 | 4 | 10 | 12) {
                b
            } else {
                a
            };
            assert!(
                frame.transform_point3(Vec3::ZERO).distance(expected) < 1e-5,
                "anchor {anchor}"
            );
        }
        for anchor in [3, 6] {
            g.anchor = anchor;
            let (frame, _, length) = simulation.anchor(&g, &source);
            assert!((length - a.distance(b)).abs() < 1e-5);
            assert!(
                frame.transform_point3(Vec3::Z * length).distance(b) < 1e-4,
                "beam reaches actual target"
            );
        }
    }

    #[test]
    fn ordinary_action_particle_clock_freezes_and_reconstructs_beyond_thirty_ticks() {
        let bones = [Mat4::IDENTITY];
        let source = pose(&bones);
        let mut target = pose(&bones);
        target.world = Mat4::from_translation(Vec3::X * 6.);
        let mut g = generator(Vec::new(), Vec::new(), [0, 0], 0);
        g.anchor = 2;
        g.create.life = 180;
        let set = Particles {
            visuals: vec![white_visual(VisualKind::Mesh, 1)],
            curves: Vec::new(),
            generators: vec![g],
        };
        let schedule = Schedule {
            launches: vec![Launch {
                at: 0,
                duration: 1,
                generator: 0,
            }],
            stops: Vec::new(),
            handoffs: Vec::new(),
        };
        let mut live = Simulation::new(77);
        live.advance_to_between(&set, &schedule, 90, &source, &target);
        let expected = live.draws(&set);
        assert!(
            !expected.is_empty(),
            "owned child life extends beyond30ticks"
        );
        live.advance_to_between(&set, &schedule, 90, &source, &target);
        assert_eq!(
            live.draws(&set),
            expected,
            "same host tick freezes particles"
        );
        let mut continued = Simulation::new(77);
        continued.advance_to_between(&set, &schedule, 90, &source, &target);
        assert_eq!(
            continued.draws(&set),
            expected,
            "cold reconstruction uses same accepted identity and age"
        );
    }
    #[test]
    fn ordinary_action_size_modes_select_the_correct_actor() {
        let mut g = generator(Vec::new(), Vec::new(), [0, 0], 0);
        g.anchor = 1 | (4 << 20) | (8 << 24);
        assert_eq!(
            g.size_scales_between(0.8, 1.4),
            (Vec3::splat(0.8), Vec3::splat(1.4))
        );
        assert_eq!(
            g.size_scales(0.8),
            g.size_scales_between(0.8, 0.8),
            "emote size behavior is unchanged"
        );
    }
    // Keep clean-spec owned f32 fixture decimals verbatim; rounding risks bit drift.
    #[allow(clippy::excessive_precision)]
    fn owned_vb00() -> CurvePoints {
        CurvePoints {
            points: vec![
                [0., 0.9999991655349731],
                [0.21208299696445465, 1.0599991083145142],
                [0.3156246244907379, 0.5399996638298035],
                [0.3739578425884247, 0.7199994325637817],
                [0.4939572811126709, 0.7199994921684265],
                [0.6337491869926453, 0.4399997889995575],
                [0.6883327960968018, 0.9999991655349731],
                [0.8827075362205505, 0.9999991655349731],
                [1., 0.0000004023313522338867],
            ],
        }
    }
    #[test]
    fn owned_action_feedback82_local_identity_flags_and_fallback_are_not_race_tests() {
        let scope = ActorScope {
            source: Some(0),
            target: Some(7),
            local: Some(0),
        };
        assert_eq!(scope.scalar(2, 0.3), 0.3, "local source excluded by flags2");
        assert_eq!(
            ActorScope {
                target: Some(0),
                ..scope
            }
            .scalar(2, 0.3),
            1.
        );
        assert_eq!(
            ActorScope {
                source: Some(8),
                target: Some(7),
                ..scope
            }
            .scalar(0, 0.3),
            0.3
        );
        assert_eq!(ActorScope::default().scalar(0, 0.), 0.5);
        assert_eq!(scope.scalar(1, 0.), 1.);
        assert_eq!(
            ActorScope {
                source: Some(8),
                target: Some(7),
                ..scope
            }
            .scalar(1, 0.3),
            1.
        );
        assert_eq!(scope.scalar(1, 0.3), 0.3);
        assert_eq!(
            ActorScope {
                target: None,
                ..scope
            }
            .scalar(2, 0.3),
            0.3
        );
    }
    #[test]
    // Keep clean-spec owned f32 fixture decimals verbatim; rounding risks bit drift.
    #[allow(clippy::excessive_precision)]
    fn owned_action_feedback5f_owned_curve_multiplier_distance_and_unclamped_sum() {
        let set = Particles {
            curves: vec![owned_vb00()],
            ..Default::default()
        };
        for (u, d, local, other) in [
            (0., 0., 254, 76),
            (0., 2., 254, 76),
            (0., 6., 127, 38),
            (1. / 150., 0., 255, 76),
            (0.21208299696445465, 0., 270, 81),
            (0.21208299696445465, 6., 135, 40),
            (0.5, 0., 180, 54),
            (0.5, 6., 90, 27),
        ] {
            for (scale, want) in [(1., local), (0.3, other)] {
                let descriptor = FeedbackDescriptor {
                    curve: Some(0),
                    mode: 0,
                    scale,
                };
                let value = descriptor
                    .evaluate(&set, u, d, [2., 10.], 0.)
                    .unwrap()
                    .unwrap();
                assert_eq!(value.intensity, want, "u={u} d={d} scale={scale}");
                assert_eq!(value.camera_impulse, None);
            }
        }
        let descriptor = FeedbackDescriptor {
            curve: Some(0),
            mode: 0,
            scale: 1.,
        };
        assert!(descriptor
            .evaluate(&set, 0., 10., [2., 10.], 0.)
            .unwrap()
            .is_none());
        assert!(descriptor
            .evaluate(&set, 0., 12., [2., 10.], 0.)
            .unwrap()
            .is_none());
        assert!(descriptor.evaluate(&set, 0., 0., [2., 2.], 0.).is_err());
        let peak = descriptor
            .evaluate(&set, 0.21208299696445465, 0., [2., 10.], 0.25)
            .unwrap()
            .unwrap();
        assert_eq!(peak.intensity, 270);
        assert_eq!(peak.camera_impulse, Some(67.5));
        let request = HapticRequest {
            at: 0,
            particle: 0,
            descriptor,
            position: [0.; 3],
            actors: None,
            value: peak,
        };
        assert_eq!(feedback_total(&[request, request]), (true, 540));
        assert_eq!(feedback_total(&[]), (false, 0));
        let null = FeedbackDescriptor {
            curve: None,
            ..descriptor
        }
        .evaluate(&set, 0., 0., [2., 10.], 0.)
        .unwrap()
        .unwrap();
        assert_eq!(null.intensity, 0);
        assert_eq!(
            feedback_total(&[HapticRequest {
                value: null,
                ..request
            }]),
            (true, 0)
        );
    }
    #[test]
    fn owned_action_null_vib0_descriptor_lifetime_feedback_and_pause_submit_no_geometry() {
        let mut g = generator(
            vec![wop(0x82, 0, &[0, 1, 0, 0.3f32.to_bits(), 2])],
            vec![wop(0x0e, 0, &[]), op(0x5f, 0, &[2., 10., 0.])],
            [0, 0],
            0,
        );
        g.anchor = 1;
        g.create.kind = KIND_NULL;
        g.create.flags = 1;
        g.create.life = 150;
        g.visual = None;
        let set = Particles {
            visuals: Vec::new(),
            curves: vec![owned_vb00()],
            generators: vec![g],
        };
        set.validate(1).unwrap();
        let bones = [Mat4::IDENTITY];
        let pose = pose(&bones);
        let schedule = Schedule {
            launches: vec![
                Launch {
                    at: 0,
                    duration: 1,
                    generator: 0,
                },
                Launch {
                    at: 1,
                    duration: 1,
                    generator: 0,
                },
            ],
            ..Default::default()
        };
        let mut sim = Simulation::new(7);
        sim.set_actor_scope(Some(ActorScope {
            source: Some(0),
            target: Some(7),
            local: Some(0),
        }));
        sim.set_feedback_context(Some(FeedbackContext {
            eye: [0.; 3],
            eligible: true,
        }));
        sim.advance_to(&set, &schedule, 1, &pose);
        assert!(sim.draws(&set).is_empty());
        assert_eq!(sim.particles[0].total, 150.);
        assert_eq!(f32::from_bits(sim.particles[0].regs[2]), 0.3);
        let first = sim.drain_haptic_requests();
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].value.intensity, 76);
        assert_eq!(first[0].descriptor.scale, 0.3);
        assert_eq!(first[0].value.camera_impulse, None);
        sim.advance_to(&set, &schedule, 1, &pose);
        assert!(
            sim.drain_haptic_requests().is_empty(),
            "paused step cannot repeat feedback"
        );
        sim.set_actor_scope(Some(ActorScope {
            source: Some(7),
            target: Some(0),
            local: Some(0),
        }));
        sim.advance_to(&set, &schedule, 2, &pose);
        let two = sim.drain_haptic_requests();
        assert_eq!(two.len(), 2);
        assert_eq!(
            two.iter().map(|r| r.descriptor.scale).collect::<Vec<_>>(),
            [0.3, 1.]
        );
        assert_eq!(feedback_total(&two), (true, 331));
        sim.set_feedback_context(Some(FeedbackContext {
            eye: [0., 0., 10.],
            eligible: true,
        }));
        sim.advance_to(&set, &schedule, 3, &pose);
        assert!(sim.drain_haptic_requests().is_empty());
        sim.set_feedback_context(Some(FeedbackContext {
            eye: [0.; 3],
            eligible: false,
        }));
        sim.advance_to(&set, &schedule, 4, &pose);
        assert!(sim.drain_haptic_requests().is_empty());
        assert_eq!(sim.live_particles(), 2);
        assert!(sim.draws(&set).is_empty());
    }
    #[test]
    fn owned_action_distortion32_is_metadata_without_invented_alpha_position_or_life() {
        let mut g = generator(vec![op(0x32, 0, &[0., 0.1])], Vec::new(), [0, 0], 0);
        g.create.kind = KIND_RING;
        g.create.flags = FLAG_DISTORTION;
        g.create.life = 60;
        let mut set = Particles {
            visuals: vec![white_visual(VisualKind::Ring, 1)],
            curves: Vec::new(),
            generators: vec![g],
        };
        set.validate(1).unwrap();
        assert_eq!(set.generators[0].distortion_scalar32(), Some(0.1));
        let bones = [Mat4::IDENTITY];
        let pose = pose(&bones);
        let schedule = Schedule {
            launches: vec![Launch {
                at: 0,
                duration: 1,
                generator: 0,
            }],
            ..Default::default()
        };
        let mut first = Simulation::new(7);
        first.advance_to(&set, &schedule, 10, &pose);
        set.generators[0].ops[1][0].args[1] = 0.9f32.to_bits();
        let mut second = Simulation::new(7);
        second.advance_to(&set, &schedule, 10, &pose);
        assert_eq!(first.draws(&set), second.draws(&set));
        assert_eq!(first.particles[0].life, second.particles[0].life);
        set.generators[0].create.flags = 0;
        assert_eq!(set.generators[0].distortion_scalar32(), None);
        set.generators[0].create.kind = KIND_MESH[0];
        assert!(
            set.validate(1).is_err(),
            "uninspected subtype override stays unsupported"
        );
    }

    #[test]
    fn fire_prepared_alpha_keeps_bytes_and_rejects_unknown_visibility() {
        assert_eq!(prepare_fire_alpha(124, 1., 1., false, true), Some(124));
        assert_eq!(prepare_fire_alpha(255, 0.5, 1., false, true), Some(127));
        assert_eq!(prepare_fire_alpha(128, 0.99, 1., false, true), Some(126));
        assert_eq!(prepare_fire_alpha(128, 0.009, 1., false, true), None);
        assert_eq!(prepare_fire_alpha(128, 1., 1., true, true), None);
        assert_eq!(prepare_fire_alpha(128, 1., 1., false, false), None);
        assert_eq!(prepare_fire_alpha(128, f32::NAN, 1., false, true), None);
    }
    // Keep clean-spec owned f32 fixture decimals verbatim; rounding risks bit drift.
    #[allow(clippy::excessive_precision)]
    fn owned_kn32() -> CurvePoints {
        CurvePoints {
            points: vec![
                [0., 0.9989990592002869],
                [0.670312225818634, 0.99899822473526],
                [0.8710936903953552, 0.557999312877655],
                [1., 0.5800004005432129],
            ],
        }
    }
    // Keep clean-spec owned f32 fixture decimals verbatim; rounding risks bit drift.
    #[allow(clippy::excessive_precision)]
    fn damping69_set(curve: bool, target: bool) -> Particles {
        let init = vec![
            op(0x02, 9, &[10., 0., 0.]),
            wop(0x69, 0, &[0, u32::from(curve), 0]),
        ];
        let mut update = vec![
            wop(0x0e, 0, &[]),
            wop(0x02, 9, &[]),
            op(0x26, 9, &[0., 0., 0.]),
            wop(0x44, 0, &[]),
        ];
        if target {
            update.push(op(0x2c, 9, &[0.5743111968040466, 0.]));
        }
        let mut g = generator(init, update, [0, 0], 0);
        g.anchor = 1;
        g.create.life = 60;
        g.create.flags = 1;
        Particles {
            visuals: vec![white_visual(VisualKind::Mesh, 1)],
            curves: if curve {
                vec![owned_kn32()]
            } else {
                Vec::new()
            },
            generators: vec![g],
        }
    }
    #[test]
    // Keep clean-spec owned f32 fixture decimals verbatim; rounding risks bit drift.
    #[allow(clippy::excessive_precision)]
    fn owned_action_ninjutsu69_captures_opcode_target_and44_replaces_operand_without_moving_position(
    ) {
        assert_eq!(reference(Section::Init, 0x69), Reference::Curve);
        assert_eq!(reference(Section::Update, 0x69), Reference::None);
        let set = damping69_set(true, true);
        set.validate(1).unwrap();
        let immutable = set.generators[0].ops.clone();
        let bones = [Mat4::IDENTITY];
        let pose = pose(&bones);
        let schedule = Schedule {
            launches: vec![Launch {
                at: 0,
                duration: 1,
                generator: 0,
            }],
            ..Default::default()
        };
        let mut sim = Simulation::new(7);
        sim.advance_to(&set, &schedule, 1, &pose);
        assert_eq!(
            sim.particles[0].regs[2], 5,
            "r0 descriptor captures update-index4 despite target register9"
        );
        assert_eq!(sim.particles[0].total, 60.);
        assert!(
            (sim.particles[0].position.x - 10.).abs() < 1e-6,
            "movement must precede damping"
        );
        assert!(get_vec(&sim.particles[0].regs, 9).x > 9.98);
        for (u, want) in [
            (0., 9.9899906),
            (0.670312225818634, 9.989982),
            (0.8710936903953552, 5.579993),
        ] {
            let p = &mut sim.particles[0];
            p.life = p.total * (1. - u);
            p.position = Vec3::ZERO;
            set_vec(&mut p.regs, 9, Vec3::X * 10.);
            sim.update(&set, 0, &pose);
            assert!(
                (get_vec(&sim.particles[0].regs, 9).x - want).abs() < 1e-5,
                "u{u}: {:?}",
                get_vec(&sim.particles[0].regs, 9)
            );
            assert!((sim.particles[0].position.x - 10.).abs() < 1e-6);
        }
        assert_eq!(
            set.generators[0].ops, immutable,
            "runtime override cannot mutate shared converted instructions"
        );
    }
    #[test]
    fn owned_action_ninjutsu69_missing_curve_or_target_preserves_fallback_and_other_instances() {
        let bones = [Mat4::IDENTITY];
        let pose = pose(&bones);
        let schedule = Schedule {
            launches: vec![Launch {
                at: 0,
                duration: 1,
                generator: 0,
            }],
            ..Default::default()
        };
        let missing = damping69_set(false, true);
        missing.validate(1).unwrap();
        let mut sim = Simulation::new(7);
        sim.advance_to(&missing, &schedule, 1, &pose);
        assert!((get_vec(&sim.particles[0].regs, 9).x - 5.743112).abs() < 1e-5);
        let no_target = damping69_set(true, false);
        no_target.validate(1).unwrap();
        let mut no = Simulation::new(7);
        no.advance_to(&no_target, &schedule, 1, &pose);
        assert_eq!(no.particles[0].regs[2], 0);
        assert_eq!(get_vec(&no.particles[0].regs, 9).x, 10.);
        assert_eq!(no.live_particles(), 1);
        let set = damping69_set(true, true);
        let mut a = Simulation::new(7);
        let mut b = Simulation::new(7);
        a.advance_to(&set, &schedule, 1, &pose);
        b.advance_to(&set, &schedule, 1, &pose);
        let early = get_vec(&b.particles[0].regs, 9);
        a.advance_to(&set, &schedule, 50, &pose);
        assert_eq!(
            get_vec(&b.particles[0].regs, 9),
            early,
            "other action has no shared mutable damping operand"
        );
    }
}
