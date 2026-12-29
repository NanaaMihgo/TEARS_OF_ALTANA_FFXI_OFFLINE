//! Own, versioned exploration bundle. Reads converted values, never DAT records.
//! Cache files contain user-owned content and belong outside the repository.
use crate::character::{AnimatedCharacter, Locomotion, BASE_TAGS, BODY_TAGS};
use engine::{
    mesh::{MeshData, MeshVertex},
    surface::{MeshSurface, RgbaImage, SurfaceVertex},
};
use formats::{
    motion::{BoneTracks, Motion, Track},
    skeleton::{Bone, Skeleton},
    skinned::{CharacterMesh, Face, SkinVertex},
};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};

const MAGIC: &[u8; 8] = b"FFXIBAKE";
const HEADER: usize = 36;
/// re867: V15 carries the zone visual's per-vertex opacity (the blended
/// overlays' vertex alpha); V14 and older load with opacity one.
const MAX_VERSION: u32 = 15;
/// The visual layout of the sidecar blobs ([`encode_visual`]): V14's, with
/// re867's opacity as an optional trailer, so blobs baked before it load.
const BLOB_VISUAL_VERSION: u32 = 14;
/// The largest bundle file. 1 GiB (was 512 MiB until the game builder): V15's
/// per-vertex opacity byte puts the Grand Palace of Hu'Xzoi (7.2 million
/// visual vertices, 60 water layers) past 512 MiB. Nothing else depends on
/// it: the header's length is a u64 and every section has its own count
/// bound; a load allocates the file's size once.
const MAX_BYTES: usize = 1024 * 1024 * 1024;

/// Whether a bundle file of `len` bytes (header included) is within the
/// bound the writer and the reader share.
fn size_admitted(len: usize) -> bool {
    (HEADER..=MAX_BYTES).contains(&len)
}
static TEMP: AtomicU64 = AtomicU64::new(0);
type Result<T> = std::result::Result<T, String>;

pub struct ExplorationBundle {
    /// Zone-content and coordinate identity, also used by exploration saves.
    pub zone: u64,
    pub terrain: MeshData,
    pub visual: Option<(MeshData, MeshSurface)>,
    pub character: AnimatedCharacter,
    /// Optional independently assembled opponent presentation (V7).
    pub creature: Option<crate::creature::Creature>,
    /// Explicit own camera-follow sky presentation (V8), independent of source
    /// weather activation. Older bundles have no sky layer.
    pub sky: Option<engine::sky::SkyLayer>,
    /// Own world-anchored, clock-scrolled water layers (V9).
    pub water: Vec<engine::water::WaterLayer>,
    /// Explicit static world effect presentations (V10), without source scripts.
    pub world_effects: Vec<engine::world_effect::WorldEffectLayer>,
    /// Explicit local Cure casting/healing assets (V12), with authored phase
    /// mapping. No source scripts or guessed effect controller are serialized.
    pub cure_visuals: Option<engine::spell_effect::CureVisuals>,
    /// Optional Cure marker and required Stone pair in V13. Source scripts are
    /// not serialized; the viewer maps saved host phases to these local assets.
    pub stone_visuals: Option<engine::spell_effect::StoneVisuals>,
    pub font: Vec<u8>,
    /// Converted caller-selected BGM, with no source path needed at runtime.
    pub music: Option<formats::bgw::Music>,
}

/// The bundle's visual vertex bound (unchanged since V3; named in 27K so the
/// zone bake can tell when a lossless re-index is needed).
pub const MAX_VISUAL_VERTICES: usize = 8_000_000;

fn validate_visual(mesh: &MeshData, surface: &MeshSurface) -> Result<()> {
    if mesh.is_empty()
        || mesh.vertices.len() > MAX_VISUAL_VERTICES
        || mesh.indices.len() > 24_000_000
        || !mesh.indices.len().is_multiple_of(3)
        || mesh
            .indices
            .iter()
            .any(|i| *i as usize >= mesh.vertices.len())
        || mesh.vertices.iter().any(|v| {
            v.position
                .iter()
                .chain(&v.normal)
                .chain(&v.color)
                .any(|x| !x.is_finite())
        })
        || surface.vertices.len() != mesh.vertices.len()
        || surface.images.is_empty()
        || surface.images.len() > 256
        || surface.images.iter().any(|i| {
            i.width == 0
                || i.height == 0
                || i.pixels.len() > 64 * 1024 * 1024
                || u64::from(i.width) * u64::from(i.height) * 4 != i.pixels.len() as u64
        })
        || surface.vertices.iter().any(|v| {
            v.layer as usize >= surface.images.len()
                || !v.alpha_mode.valid()
                || !v.alpha_cutoff.is_finite()
                || !(0.0..=1.0).contains(&v.alpha_cutoff)
                || engine::surface::opacity_byte(v.opacity).is_none()
                || v.uv
                    .iter()
                    .any(|x| !x.is_finite() || (!surface.repeat && !(0.0..=1.0).contains(x)))
        })
    {
        return Err("invalid baked visual mesh/surface".into());
    }
    for tri in mesh.indices.as_chunks::<3>().0 {
        let first = surface.vertices[tri[0] as usize];
        if tri.iter().any(|i| {
            let v = surface.vertices[*i as usize];
            v.layer != first.layer
                || v.alpha_cutoff != first.alpha_cutoff
                || v.alpha_mode != first.alpha_mode
        }) {
            return Err("visual triangle crosses material boundaries".into());
        }
    }
    Ok(())
}

fn hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
    })
}
struct Writer(Vec<u8>);
impl Writer {
    fn raw(&mut self, v: &[u8]) {
        self.0.extend_from_slice(v);
    }
    fn u8(&mut self, v: u8) {
        self.raw(&[v]);
    }
    fn u16(&mut self, v: u16) {
        self.raw(&v.to_le_bytes());
    }
    fn u32(&mut self, v: u32) {
        self.raw(&v.to_le_bytes());
    }
    fn count(&mut self, v: usize) {
        self.u32(u32::try_from(v).expect("validated bundle count"));
    }
    fn floats(&mut self, v: &[f32]) {
        for f in v {
            self.raw(&f.to_le_bytes());
        }
    }
    fn optional<const N: usize>(&mut self, v: Option<[u8; N]>) {
        self.u8(u8::from(v.is_some()));
        if let Some(v) = v {
            self.raw(&v);
        }
    }
    fn track(&mut self, v: &Track) {
        self.u8(if v.reference == 0x80000000 {
            1
        } else if v.samples.is_empty() {
            0
        } else {
            2
        });
        self.floats(&[v.constant]);
        self.count(v.samples.len());
        self.floats(&v.samples);
    }
}
struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}
impl<'a> Reader<'a> {
    fn raw(&mut self, n: usize) -> Result<&'a [u8]> {
        let end = self.at.checked_add(n).ok_or("bundle offset overflow")?;
        let v = self.bytes.get(self.at..end).ok_or("truncated bundle")?;
        self.at = end;
        Ok(v)
    }
    fn array<const N: usize>(&mut self) -> Result<[u8; N]> {
        Ok(self.raw(N)?.try_into().unwrap())
    }
    fn u8(&mut self) -> Result<u8> {
        Ok(self.array::<1>()?[0])
    }
    fn u16(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes(self.array()?))
    }
    fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.array()?))
    }
    fn count(&mut self, max: usize, min_size: usize) -> Result<usize> {
        let n = self.u32()? as usize;
        if n > max || n > self.bytes.len().saturating_sub(self.at) / min_size.max(1) {
            return Err("invalid bundle count".into());
        }
        Ok(n)
    }
    fn floats<const N: usize>(&mut self) -> Result<[f32; N]> {
        let mut out = [0.; N];
        for v in &mut out {
            *v = f32::from_le_bytes(self.array()?);
            if !v.is_finite() {
                return Err("nonfinite bundle value".into());
            }
        }
        Ok(out)
    }
    fn optional<const N: usize>(&mut self) -> Result<Option<[u8; N]>> {
        match self.u8()? {
            0 => Ok(None),
            1 => Ok(Some(self.array()?)),
            _ => Err("invalid optional marker".into()),
        }
    }
    fn track(&mut self, frames: usize) -> Result<Track> {
        let kind = self.u8()?;
        let constant = self.floats::<1>()?[0];
        let n = self.count(frames, 4)?;
        if kind > 2 || (kind == 2 && n != frames) || (kind != 2 && n != 0) {
            return Err("invalid baked motion track".into());
        }
        let mut samples = Vec::with_capacity(n);
        for _ in 0..n {
            samples.push(self.floats::<1>()?[0]);
        }
        Ok(Track {
            reference: match kind {
                0 => 0,
                1 => 0x80000000,
                _ => 1,
            },
            constant,
            samples,
        })
    }
    fn tracks<const N: usize>(&mut self, frames: usize) -> Result<[Track; N]> {
        (0..N)
            .map(|_| self.track(frames))
            .collect::<Result<Vec<_>>>()?
            .try_into()
            .map_err(|_| "track count mismatch".into())
    }
}

/// Whether any surface vertex has an opacity other than one (re867).
fn feathered(surface: &MeshSurface) -> bool {
    surface.vertices.iter().any(|v| v.opacity != 1.)
}

/// re867: a marker, then (1) one alpha byte per surface vertex
/// ([`engine::surface::opacity_byte`]; 0x80 is one) or (0) nothing.
fn write_opacity(w: &mut Writer, surface: &MeshSurface) {
    let any = feathered(surface);
    w.u8(u8::from(any));
    if any {
        for v in &surface.vertices {
            w.u8(engine::surface::opacity_byte(v.opacity).unwrap_or(0x80));
        }
    }
}

fn read_opacity(r: &mut Reader<'_>, vertices: &mut [SurfaceVertex]) -> Result<()> {
    match r.u8()? {
        0 => Ok(()),
        1 => {
            let bytes = r.raw(vertices.len())?;
            for (v, a) in vertices.iter_mut().zip(bytes) {
                v.opacity = engine::surface::zone_vertex_opacity(*a);
            }
            Ok(())
        }
        _ => Err("invalid visual opacity marker".into()),
    }
}

fn write_visual(w: &mut Writer, mesh: &MeshData, surface: &MeshSurface, version: u32) {
    w.count(mesh.vertices.len());
    w.count(mesh.indices.len());
    for v in &mesh.vertices {
        w.floats(&v.position);
        w.floats(&v.normal);
        w.floats(&v.color);
    }
    for i in &mesh.indices {
        w.u32(*i);
    }
    w.u8(u8::from(surface.repeat));
    for v in &surface.vertices {
        w.floats(&v.uv);
        w.u32(v.layer);
        w.floats(&[v.alpha_cutoff]);
        if version >= 5 {
            w.u32(v.alpha_mode.encoded());
        }
    }
    if version >= 15 {
        write_opacity(w, surface);
    }
    w.count(surface.images.len());
    for image in &surface.images {
        w.u32(image.width);
        w.u32(image.height);
        w.count(image.pixels.len());
        w.raw(&image.pixels);
    }
}

fn read_visual(
    r: &mut Reader<'_>,
    version: u32,
    max_vertices: usize,
    max_indices: usize,
) -> Result<(MeshData, MeshSurface)> {
    let nv = r.count(max_vertices, 36)?;
    let ni = r.count(max_indices, 4)?;
    let mut mesh = MeshData::new();
    // re804: exact sizes (a growing push left up to half of each mesh's
    // vertex and index buffers unused, for every world and effect visual).
    mesh.vertices.reserve_exact(nv);
    mesh.indices.reserve_exact(ni);
    for _ in 0..nv {
        mesh.vertices
            .push(MeshVertex::new(r.floats()?, r.floats()?, r.floats()?));
    }
    for _ in 0..ni {
        mesh.indices.push(r.u32()?);
    }
    let repeat = match r.u8()? {
        0 => false,
        1 => true,
        _ => return Err("invalid repeat marker".into()),
    };
    if nv > r.bytes.len().saturating_sub(r.at) / if version >= 5 { 20 } else { 16 } {
        return Err("truncated visual surface".into());
    }
    let mut vertices = Vec::with_capacity(nv);
    for _ in 0..nv {
        vertices.push(SurfaceVertex {
            uv: r.floats()?,
            layer: r.u32()?,
            alpha_cutoff: r.floats::<1>()?[0],
            alpha_mode: if version >= 5 {
                engine::surface::AlphaMode::decode(r.u32()?).ok_or("invalid visual alpha mode")?
            } else {
                engine::surface::AlphaMode::OPAQUE
            },
            opacity: 1.,
        });
    }
    if version >= 15 {
        read_opacity(r, &mut vertices)?;
    }
    let n = r.count(256, 12)?;
    let mut images = Vec::with_capacity(n);
    for _ in 0..n {
        let width = r.u32()?;
        let height = r.u32()?;
        let n = r.count(64 * 1024 * 1024, 1)?;
        images.push(RgbaImage {
            width,
            height,
            pixels: r.raw(n)?.to_vec(),
        });
    }
    Ok((
        mesh,
        MeshSurface {
            repeat,
            vertices,
            images,
        },
    ))
}

/// One validated visual mesh and surface in the bundle's current visual
/// layout (sidecars that carry a whole placed model, such as the event
/// sub-area models, reuse it).
pub(crate) fn encode_visual(mesh: &MeshData, surface: &MeshSurface) -> Result<Vec<u8>> {
    validate_visual(mesh, surface)?;
    let mut w = Writer(Vec::new());
    write_visual(&mut w, mesh, surface, BLOB_VISUAL_VERSION);
    if feathered(surface) {
        write_opacity(&mut w, surface);
    }
    Ok(w.0)
}

/// The inverse of [`encode_visual`]: the whole input must be one visual.
pub(crate) fn decode_visual(bytes: &[u8]) -> Result<(MeshData, MeshSurface)> {
    let mut r = Reader { bytes, at: 0 };
    let (mesh, mut surface) =
        read_visual(&mut r, BLOB_VISUAL_VERSION, MAX_VISUAL_VERTICES, 24_000_000)?;
    if r.at != bytes.len() {
        read_opacity(&mut r, &mut surface.vertices)?;
    }
    if r.at != bytes.len() {
        return Err("trailing bytes after a baked visual".into());
    }
    validate_visual(&mesh, &surface)?;
    Ok((mesh, surface))
}

fn write_sky(w: &mut Writer, sky: &engine::sky::SkyLayer) {
    write_visual(w, &sky.mesh, &sky.surface, 8);
    w.floats(&sky.opacity);
    w.u8(match sky.color.mode {
        engine::sky::CurveMode::Replace => 0,
        engine::sky::CurveMode::Multiply => 1,
    });
    w.u8(match sky.blend {
        engine::sky::SkyBlend::Alpha => 0,
        engine::sky::SkyBlend::Additive => 1,
    });
    w.floats(&sky.color.constant);
    for track in &sky.color.tracks {
        w.count(track.len());
        for point in track {
            w.floats(point);
        }
    }
}

fn read_sky(r: &mut Reader<'_>) -> Result<engine::sky::SkyLayer> {
    use engine::sky::{CurveMode, SkyBlend, SkyColor, SkyLayer};
    let (mesh, surface) = read_visual(r, 8, engine::sky::MAX_VERTICES, engine::sky::MAX_INDICES)?;
    let mut opacity = Vec::with_capacity(mesh.vertices.len());
    for _ in &mesh.vertices {
        opacity.push(r.floats::<1>()?[0]);
    }
    let mode = match r.u8()? {
        0 => CurveMode::Replace,
        1 => CurveMode::Multiply,
        _ => return Err("invalid sky curve mode".into()),
    };
    let blend = match r.u8()? {
        0 => SkyBlend::Alpha,
        1 => SkyBlend::Additive,
        _ => return Err("invalid sky blend".into()),
    };
    let constant = r.floats()?;
    let mut tracks = std::array::from_fn(|_| Vec::new());
    for track in &mut tracks {
        let n = r.count(engine::sky::MAX_POINTS, 8)?;
        for _ in 0..n {
            track.push(r.floats()?);
        }
    }
    Ok(SkyLayer {
        mesh,
        surface,
        opacity,
        color: SkyColor {
            constant,
            tracks,
            mode,
        },
        blend,
    })
}

fn write_world_effect(
    w: &mut Writer,
    layer: &engine::world_effect::WorldEffectLayer,
    version: u32,
) {
    write_visual(w, &layer.mesh, &layer.surface, 10);
    w.floats(&layer.opacity);
    w.floats(&layer.tint);
    w.u8(match layer.blend {
        engine::world_effect::EffectBlend::Alpha => 0,
        engine::world_effect::EffectBlend::Additive => 1,
        // Only reachable at V14: `version()` selects it for any such layer.
        engine::world_effect::EffectBlend::Subtractive => 2,
    });
    w.u8(u8::from(layer.unlit));
    w.u8(u8::from(layer.fog));
    if version >= 11 {
        w.u8(u8::from(layer.billboard.is_some()));
        if let Some(billboard) = layer.billboard {
            w.u8(match billboard.mode {
                engine::world_effect::BillboardMode::Vertical => 0,
                engine::world_effect::BillboardMode::Spherical => 1,
            });
            w.floats(&billboard.pivot);
            w.floats(&billboard.normal);
        }
    }
    if version >= 14 {
        let animation = &layer.animation;
        w.floats(&animation.uv_per_tick);
        w.u8(u8::from(animation.spin.is_some()));
        if let Some(spin) = animation.spin {
            w.floats(&spin.pivot);
            w.floats(&[spin.turns_per_tick]);
        }
    }
}

fn read_world_effect(
    r: &mut Reader<'_>,
    version: u32,
) -> Result<engine::world_effect::WorldEffectLayer> {
    use engine::world_effect::{EffectBlend, WorldEffectLayer, MAX_INDICES, MAX_VERTICES};
    let (mesh, surface) = read_visual(r, 10, MAX_VERTICES, MAX_INDICES)?;
    let opacity = (0..mesh.vertices.len())
        .map(|_| r.floats::<1>().map(|v| v[0]))
        .collect::<Result<Vec<_>>>()?;
    let tint = r.floats()?;
    let blend = match r.u8()? {
        0 => EffectBlend::Alpha,
        1 => EffectBlend::Additive,
        2 if version >= 14 => EffectBlend::Subtractive,
        _ => return Err("invalid world effect blend".into()),
    };
    let mut boolean = || -> Result<bool> {
        match r.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err("invalid world effect flag".into()),
        }
    };
    let unlit = boolean()?;
    let fog = boolean()?;
    let billboard = if version >= 11 && boolean()? {
        let mode = match r.u8()? {
            0 => engine::world_effect::BillboardMode::Vertical,
            1 => engine::world_effect::BillboardMode::Spherical,
            _ => return Err("invalid billboard mode".into()),
        };
        Some(engine::world_effect::Billboard {
            mode,
            pivot: r.floats()?,
            normal: r.floats()?,
        })
    } else {
        None
    };
    let animation = if version >= 14 {
        let uv_per_tick = r.floats()?;
        let spin = match r.u8()? {
            0 => None,
            1 => Some(engine::world_effect::Spin {
                pivot: r.floats()?,
                turns_per_tick: r.floats::<1>()?[0],
            }),
            _ => return Err("invalid world effect spin flag".into()),
        };
        engine::world_effect::EffectAnimation { uv_per_tick, spin }
    } else {
        engine::world_effect::EffectAnimation::default()
    };
    let layer = WorldEffectLayer {
        mesh,
        surface,
        opacity,
        tint,
        blend,
        unlit,
        fog,
        billboard,
        animation,
    };
    layer.validate()?;
    Ok(layer)
}

fn write_water(w: &mut Writer, water: &engine::water::WaterLayer) {
    write_visual(w, &water.mesh, &water.surface, 9);
    w.floats(&water.opacity);
    w.floats(&water.tint);
    w.floats(&water.uv_per_tick);
    w.u8(match water.blend {
        engine::water::WaterBlend::Alpha => 0,
        engine::water::WaterBlend::Additive => 1,
        // re742: written only by bakes that select such a layer.
        engine::water::WaterBlend::Subtractive => 2,
        engine::water::WaterBlend::Darken => 3,
    });
}

fn read_water(r: &mut Reader<'_>) -> Result<engine::water::WaterLayer> {
    use engine::water::{WaterBlend, WaterLayer, MAX_INDICES, MAX_VERTICES};
    let (mesh, surface) = read_visual(r, 9, MAX_VERTICES, MAX_INDICES)?;
    let mut opacity = Vec::with_capacity(mesh.vertices.len());
    for _ in &mesh.vertices {
        opacity.push(r.floats::<1>()?[0]);
    }
    let tint = r.floats()?;
    let uv_per_tick = r.floats()?;
    let blend = match r.u8()? {
        0 => WaterBlend::Alpha,
        1 => WaterBlend::Additive,
        2 => WaterBlend::Subtractive,
        3 => WaterBlend::Darken,
        _ => return Err("invalid water blend".into()),
    };
    Ok(WaterLayer {
        mesh,
        surface,
        opacity,
        tint,
        uv_per_tick,
        blend,
    })
}

fn hume_tags(c: &AnimatedCharacter) -> Vec<[u8; 4]> {
    let mut tags = BASE_TAGS.to_vec();
    if c.has_body_states() {
        tags.extend(BODY_TAGS);
    }
    tags
}
fn write_clip(w: &mut Writer, m: &Motion) {
    w.raw(&m.tag);
    w.u16(m.frame_count);
    w.floats(&[m.timing]);
    w.count(m.bones.len());
    for b in &m.bones {
        w.u32(b.bone_index);
        for t in b.rotation.iter().chain(&b.translation).chain(&b.scale) {
            w.track(t);
        }
    }
}
fn read_clip(r: &mut Reader<'_>, nb: usize, previous: &[Motion]) -> Result<Motion> {
    let tag = r.array()?;
    let frame_count = r.u16()?;
    let timing = r.floats::<1>()?[0];
    if frame_count == 0
        || frame_count > 4096
        || timing <= 0.
        || previous.iter().any(|m: &Motion| m.tag == tag)
    {
        return Err("invalid baked motion header".into());
    }
    let n = r.count(256, 94)?;
    let mut bones = Vec::with_capacity(n);
    let mut seen = [false; 256];
    for _ in 0..n {
        let bone_index = r.u32()?;
        if bone_index as usize >= nb || seen[bone_index as usize] {
            return Err("invalid baked motion bone".into());
        }
        seen[bone_index as usize] = true;
        bones.push(BoneTracks {
            bone_index,
            rotation: r.tracks(frame_count as usize)?,
            translation: r.tracks(frame_count as usize)?,
            scale: r.tracks(frame_count as usize)?,
        });
    }
    Ok(Motion {
        tag,
        record_offset: 0,
        header_word: 0,
        frame_count,
        timing,
        bones: bones.into(),
    })
}

const ORIGINAL_MARKER: &[u8; 8] = b"ORIGCLP1";
fn write_original(w: &mut Writer, o: &crate::character::OriginalClips) {
    w.raw(ORIGINAL_MARKER);
    w.floats(&[o.scale]);
    w.u16(o.weapon_bone);
    w.u8(o.strike_animation);
    for parts in &o.gestures {
        w.count(parts.len());
        for clip in parts {
            write_clip(w, clip);
        }
    }
}
const ARMORY_MARKER: &[u8; 8] = b"ARMORY01";
/// Second armory format: the first plus ranged models and the shield
/// movement clips. Written only when the armory has either, so first-format
/// caches stay canonical.
const ARMORY_MARKER_2: &[u8; 8] = b"ARMORY02";
/// Third armory format (Stage S3l): the second plus the ranged routines and
/// their hook sounds. Written only when the armory has a ranged routine.
const ARMORY_MARKER_3: &[u8; 8] = b"ARMORY03";
/// Fourth armory format (Stage S3n): the third (shield and ranged sections
/// always present) plus every bank's op 0x05 clip commands (D, blend-in,
/// blend-out per draw/stow and swing) and the ranged routines' op 0x75
/// visibility. Written exactly when the commands are cached.
const ARMORY_MARKER_4: &[u8; 8] = b"ARMORY04";
/// Fifth armory format (Stage S3o): the fourth plus every bank's overlay
/// pose clips and the body-state routines (rest, death, cast, release),
/// the reactions and their clips. Written exactly when the states are
/// cached.
const ARMORY_MARKER_5: &[u8; 8] = b"ARMORY05";
/// Sixth armory format (Stage S3p): the fifth plus the standing emotes
/// beyond Wave and Bow (command id, code, op 0x05 timing, parts 0 and 1).
/// Written exactly when the emotes are cached.
const ARMORY_MARKER_6: &[u8; 8] = b"ARMORY06";
fn write_emotes(w: &mut Writer, e: &crate::original_emote::Emotes) {
    w.count(e.entries.len());
    for entry in &e.entries {
        w.u8(entry.id);
        w.u16(entry.code);
        write_command(w, &entry.command);
        write_clips(w, &entry.parts);
    }
}
fn read_emotes(r: &mut Reader<'_>, nb: usize) -> Result<crate::original_emote::Emotes> {
    let n = r.count(64, 20)?;
    let mut entries = Vec::with_capacity(n);
    for _ in 0..n {
        entries.push(crate::original_emote::Entry {
            id: r.u8()?,
            code: r.u16()?,
            command: read_command(r)?,
            parts: read_clips(r, nb, 2)?,
            cues: Vec::new(),
        });
    }
    Ok(crate::original_emote::Emotes {
        entries,
        waves: None,
        routines: None,
        sounded: false,
        models: None,
        particles: None,
    })
}
/// Seventh armory format (Stage S3q): the sixth plus the emote waves (id,
/// owned `.spw` bytes) and each emote's sound cues (time, chunk name,
/// wave id), after the emotes. Written exactly when the sounds are cached.
const ARMORY_MARKER_7: &[u8; 8] = b"ARMORY07";
fn write_emote_sounds(w: &mut Writer, e: &crate::original_emote::Emotes) {
    w.count(e.waves().len());
    for wave in e.waves() {
        w.u32(wave.id);
        w.count(wave.bytes.len());
        w.raw(&wave.bytes);
    }
    for entry in &e.entries {
        w.count(entry.cues.len());
        for cue in &entry.cues {
            w.u16(cue.at);
            w.raw(&cue.name);
            w.u32(cue.wave);
        }
    }
}
fn read_emote_sounds(r: &mut Reader<'_>, e: &mut crate::original_emote::Emotes) -> Result<()> {
    let n = r.count(128, 8)?;
    let mut waves = Vec::with_capacity(n);
    for _ in 0..n {
        let id = r.u32()?;
        let len = r.count(crate::original_emote::MAX_WAVE_BYTES, 1)?;
        waves.push(crate::original_emote::Wave {
            id,
            bytes: r.raw(len)?.to_vec(),
            decoded: None,
        });
    }
    for entry in &mut e.entries {
        let n = r.count(8, 10)?;
        for _ in 0..n {
            entry.cues.push(crate::original_emote::Cue {
                at: r.u16()?,
                name: r.array()?,
                wave: r.u32()?,
                until: None,
            });
        }
    }
    e.waves = Some(waves);
    Ok(())
}
/// Eighth armory format (Stage S3r): the seventh plus the routine emotes
/// (wire value, code, clip steps, parts 0 and 1 of every step family) after
/// the sounds. Written exactly when the routines are cached.
const ARMORY_MARKER_8: &[u8; 8] = b"ARMORY08";
fn write_emote_routines(w: &mut Writer, e: &crate::original_emote::Emotes) {
    w.count(e.routines().len());
    for routine in e.routines() {
        w.u32(routine.kind);
        w.u16(routine.code);
        w.count(routine.steps.len());
        for step in &routine.steps {
            w.raw(&step.family);
            w.u16(step.start);
            write_command(w, &step.command);
            w.u8(step.loops);
        }
        write_clips(w, &routine.clips);
    }
}
fn read_emote_routines(
    r: &mut Reader<'_>,
    nb: usize,
    e: &mut crate::original_emote::Emotes,
) -> Result<()> {
    let n = r.count(128, 20)?;
    let mut routines = Vec::with_capacity(n);
    for _ in 0..n {
        let kind = r.u32()?;
        let code = r.u16()?;
        let count = r.count(crate::original_emote::MAX_STEPS, 10)?;
        let mut steps = Vec::with_capacity(count);
        for _ in 0..count {
            steps.push(crate::original_emote::Step {
                family: r.array()?,
                start: r.u16()?,
                command: read_command(r)?,
                loops: r.u8()?,
            });
        }
        routines.push(crate::original_emote::Routine {
            kind,
            code,
            steps,
            clips: read_clips(r, nb, 2 * crate::original_emote::MAX_STEPS)?,
            cues: Vec::new(),
            hooks: Vec::new(),
            length: 0,
            effects: Default::default(),
        });
    }
    e.routines = Some(routines);
    Ok(())
}
/// Ninth armory format (Stage S3s): the eighth (now holding every routine
/// kind) plus each routine's length, sounds (time, chunk name, wave id,
/// stop tick or 0xFFFF) and op 0x57 hooks (time, name), after the routines.
/// Written exactly when the routine sounds are cached.
const ARMORY_MARKER_9: &[u8; 8] = b"ARMORY09";
const NO_STOP: u16 = 0xffff;
fn write_emote_routine_sounds(w: &mut Writer, e: &crate::original_emote::Emotes) {
    for routine in e.routines() {
        w.u16(routine.length);
        w.count(routine.cues.len());
        for cue in &routine.cues {
            w.u16(cue.at);
            w.raw(&cue.name);
            w.u32(cue.wave);
            w.u16(cue.until.unwrap_or(NO_STOP));
        }
        write_hooks(w, &routine.hooks);
    }
}
fn read_emote_routine_sounds(
    r: &mut Reader<'_>,
    e: &mut crate::original_emote::Emotes,
) -> Result<()> {
    for routine in e.routines.iter_mut().flatten() {
        routine.length = r.u16()?;
        let n = r.count(32, 12)?;
        for _ in 0..n {
            let cue = crate::original_emote::Cue {
                at: r.u16()?,
                name: r.array()?,
                wave: r.u32()?,
                until: match r.u16()? {
                    NO_STOP => None,
                    t => Some(t),
                },
            };
            routine.cues.push(cue);
        }
        routine.hooks = read_hooks(r)?;
    }
    e.sounded = true;
    Ok(())
}
/// Tenth armory format (Stage S3t): the ninth plus, after the routine
/// sounds, the provenance of every wave decoded at bake by the external
/// tool (wave id, the owned ATRAC3 source's sha256, the note
/// [`crate::external_decode::DECODED_NOTE`]); those waves' bytes are the
/// decoded mono PCM16 `.spw` image. Written exactly when a wave was
/// decoded.
const ARMORY_MARKER_10: &[u8; 8] = b"ARMORY10";
fn write_decoded_waves(w: &mut Writer, e: &crate::original_emote::Emotes) {
    let decoded: Vec<_> = e.waves().iter().filter(|w| w.decoded.is_some()).collect();
    w.count(decoded.len());
    for wave in decoded {
        w.u32(wave.id);
        w.raw(wave.decoded.as_ref().unwrap());
        let note = crate::external_decode::DECODED_NOTE.as_bytes();
        w.count(note.len());
        w.raw(note);
    }
}
fn read_decoded_waves(
    r: &mut Reader<'_>,
    e: &mut crate::original_emote::Emotes,
    allow_empty: bool,
) -> Result<()> {
    let n = r.count(crate::original_emote::ATRAC3_WAVES.len(), 40)?;
    let mut last = None;
    for _ in 0..n {
        let id = r.u32()?;
        let sha = r.array::<32>()?;
        let len = r.count(64, 1)?;
        if r.raw(len)? != crate::external_decode::DECODED_NOTE.as_bytes()
            || last.is_some_and(|l| l >= id)
        {
            return Err("Invalid decoded emote wave record".into());
        }
        last = Some(id);
        let wave = e
            .waves
            .iter_mut()
            .flatten()
            .find(|w| w.id == id)
            .ok_or("Decoded emote wave record without its wave")?;
        wave.decoded = Some(sha);
    }
    if n == 0 && !allow_empty {
        return Err("Noncanonical decoded emote wave records".into());
    }
    Ok(())
}
/// Eleventh armory format (Stage S3u): the ninth, then the decoded-wave
/// records of the tenth (possibly none), then the effect models (name and
/// cached layer) and every routine's effects in routine order: props (name,
/// model, start, life, anchor point/mode/bone/offset/rotation, translation,
/// rotation, scale, colour
/// bytes, curves: channel, eased, points) and colour drives (time, D,
/// colour). Written exactly when the effects are cached.
const ARMORY_MARKER_11: &[u8; 8] = b"ARMORY11";
fn write_emote_effects(w: &mut Writer, e: &crate::original_emote::Emotes) {
    w.count(e.models().len());
    for model in e.models() {
        w.raw(&model.name);
        write_world_effect(w, &model.layer, 14);
    }
    for routine in e.routines() {
        let fx = &routine.effects;
        w.count(fx.props.len());
        for p in &fx.props {
            w.raw(&p.name);
            w.u16(p.model);
            w.u16(p.start);
            w.u16(p.life);
            w.u8(p.anchor.point);
            w.u8(p.anchor.mode);
            w.u16(p.anchor.bone);
            w.floats(&p.anchor.offset);
            w.floats(&p.anchor.rotation);
            w.floats(&p.translation);
            w.floats(&p.rotation);
            w.floats(&p.scale);
            w.raw(&p.colour);
            w.count(p.curves.len());
            for c in &p.curves {
                w.u8(c.channel as u8);
                w.u8(u8::from(c.eased));
                w.count(c.points.len());
                for point in &c.points {
                    w.floats(point);
                }
            }
        }
        w.count(fx.fades.len());
        for f in &fx.fades {
            w.u16(f.at);
            w.u16(f.ticks);
            w.u32(f.colour);
        }
    }
}
fn read_emote_effects(r: &mut Reader<'_>, e: &mut crate::original_emote::Emotes) -> Result<()> {
    use crate::original_emote_effect::{self as fx, Channel};
    let n = r.count(fx::MAX_MODELS, 64)?;
    let mut models = Vec::with_capacity(n);
    for _ in 0..n {
        let name = r.array()?;
        let layer = read_world_effect(r, 14)?;
        models.push(fx::Model { name, layer });
    }
    for routine in e.routines.iter_mut().flatten() {
        let n = r.count(fx::MAX_PROPS, 80)?;
        let mut props = Vec::with_capacity(n);
        for _ in 0..n {
            let name = r.array()?;
            let model = r.u16()?;
            let start = r.u16()?;
            let life = r.u16()?;
            let anchor = fx::Anchor {
                point: r.u8()?,
                mode: r.u8()?,
                bone: r.u16()?,
                offset: r.floats()?,
                rotation: r.floats()?,
            };
            let translation = r.floats()?;
            let rotation = r.floats()?;
            let scale = r.floats()?;
            let colour = r.array()?;
            let count = r.count(4, 6)?;
            let mut curves = Vec::with_capacity(count);
            for _ in 0..count {
                let channel = Channel::decode(r.u8()?).ok_or("Invalid emote prop curve")?;
                let eased = match r.u8()? {
                    0 => false,
                    1 => true,
                    _ => return Err("Invalid emote prop curve mode".into()),
                };
                let points = r.count(fx::MAX_CURVE_POINTS, 8)?;
                let points = (0..points)
                    .map(|_| r.floats::<2>())
                    .collect::<Result<Vec<_>>>()?;
                curves.push(fx::Curve {
                    channel,
                    eased,
                    points,
                });
            }
            props.push(fx::Prop {
                name,
                model,
                start,
                life,
                anchor,
                translation,
                rotation,
                scale,
                colour,
                curves,
            });
        }
        let n = r.count(fx::MAX_FADES, 8)?;
        let mut fades = Vec::with_capacity(n);
        for _ in 0..n {
            fades.push(fx::Fade {
                at: r.u16()?,
                ticks: r.u16()?,
                colour: r.u32()?,
            });
        }
        routine.effects = fx::Effects {
            props,
            fades,
            schedule: Default::default(),
        };
    }
    e.models = Some(models);
    Ok(())
}
/// Twelfth armory format (Stage S3v): the eleventh (no props, no effect
/// models), then the particle data: visuals (name, kind, frame starts,
/// layer V14), curves (points), generators (name, anchor word, caster and
/// target points, interval, flags, create op, visual, four op lists:
/// code, register, argument words) and every routine's schedule in
/// routine order (launches: tick, D, generator; stops: tick, generator).
/// Written exactly when the particles are cached.
const ARMORY_MARKER_12: &[u8; 8] = b"ARMORY12";
/// Thirteenth armory format (Stage S3w): the twelfth with each visual's
/// morph targets after its layer (count, then per target its vertex
/// positions), each generator's two actor-size factors after its flags,
/// and each routine's op 0x3F hand-offs after its stops (tick, from, to).
/// Written exactly when some particle data needs them.
const ARMORY_MARKER_13: &[u8; 8] = b"ARMORY13";
/// The back step's clips (`original_armory::BACK_TAGS`): written before the
/// armory's own marker, and only when the armory has them, so caches baked
/// before the back step stay canonical and are still read.
const ARMORY_BACK_MARKER: &[u8; 8] = b"ARMORYBK";
/// The side steps' clips (`original_armory::SIDE_TAGS`): written after the
/// back step's section, before the armory's own marker, and only when the
/// armory has them, so caches baked before the side steps stay canonical
/// and are still read.
const ARMORY_SIDE_MARKER: &[u8; 8] = b"ARMORYSD";
/// The banks' off-hand swings (`original_armory::Bank::off_swings`): written
/// first, and only when some bank has them, so caches baked before them stay
/// canonical and are still read. Per such bank, in class order: its class,
/// its off-hand swing families and their clip commands (the clips themselves
/// are among the bank's clips).
const ARMORY_OFF_HAND_MARKER: &[u8; 8] = b"ARMORYOH";
/// Shared bounded particle encoding used by the separate action-effect cache.
/// This reuses the exact visual/generator codec used by original emotes.
pub(crate) fn encode_action_particles(
    set: &crate::original_emote_particle::Particles,
    schedules: &[crate::original_emote_particle::Schedule],
) -> Result<Vec<u8>> {
    set.validate(256)?;
    encode_particles_unchecked(set, schedules)
}

/// re738: [`encode_action_particles`] for a weather folder (update 0x60
/// admitted).
pub(crate) fn encode_weather_particles(
    set: &crate::original_emote_particle::Particles,
    schedules: &[crate::original_emote_particle::Schedule],
) -> Result<Vec<u8>> {
    set.validate_weather(256)?;
    encode_particles_unchecked(set, schedules)
}

fn encode_particles_unchecked(
    set: &crate::original_emote_particle::Particles,
    schedules: &[crate::original_emote_particle::Schedule],
) -> Result<Vec<u8>> {
    if set
        .visuals
        .iter()
        .any(|v| v.kind == crate::original_emote_particle::VisualKind::MmbUnbaked)
    {
        return Err("Unbaked event MMB reservations cannot be cached".into());
    }
    if schedules.len() > 64 {
        return Err("Too many action effect tracks".into());
    }
    let e = particle_container(set.clone(), schedules.to_vec());
    let mut writer = Writer(Vec::new());
    writer.count(schedules.len());
    write_emote_particles(&mut writer, &e, true);
    Ok(writer.0)
}

/// re738: [`decode_action_particles`] for a weather folder: update 0x60
/// (the live screen flash) is admitted.
pub(crate) fn decode_weather_particles(
    bytes: &[u8],
) -> Result<(
    crate::original_emote_particle::Particles,
    Vec<crate::original_emote_particle::Schedule>,
)> {
    decode_particles_with(bytes, true)
}

pub(crate) fn decode_action_particles(
    bytes: &[u8],
) -> Result<(
    crate::original_emote_particle::Particles,
    Vec<crate::original_emote_particle::Schedule>,
)> {
    decode_particles_with(bytes, false)
}

fn decode_particles_with(
    bytes: &[u8],
    weather: bool,
) -> Result<(
    crate::original_emote_particle::Particles,
    Vec<crate::original_emote_particle::Schedule>,
)> {
    let mut reader = Reader { bytes, at: 0 };
    let count = reader.count(64, 1)?;
    let mut e = particle_container(Default::default(), vec![Default::default(); count]);
    read_emote_particles(&mut reader, &mut e, true)?;
    if reader.at != bytes.len() {
        return Err("Trailing action particle bytes".into());
    }
    let set = e.particles.take().ok_or("Missing action particles")?;
    if weather {
        set.validate_weather(256)?;
    } else {
        set.validate(256)?;
    }
    Ok((
        set,
        e.routines
            .unwrap_or_default()
            .into_iter()
            .map(|r| r.effects.schedule)
            .collect(),
    ))
}

fn particle_container(
    set: crate::original_emote_particle::Particles,
    schedules: Vec<crate::original_emote_particle::Schedule>,
) -> crate::original_emote::Emotes {
    crate::original_emote::Emotes {
        entries: Vec::new(),
        waves: None,
        sounded: false,
        models: None,
        particles: Some(set),
        routines: Some(
            schedules
                .into_iter()
                .map(|schedule| crate::original_emote::Routine {
                    kind: 0,
                    code: 0,
                    steps: Vec::new(),
                    clips: Vec::new(),
                    cues: Vec::new(),
                    hooks: Vec::new(),
                    length: 0,
                    effects: crate::original_emote_effect::Effects {
                        props: Vec::new(),
                        fades: Vec::new(),
                        schedule,
                    },
                })
                .collect(),
        ),
    }
}

fn write_emote_particles(w: &mut Writer, e: &crate::original_emote::Emotes, morphed: bool) {
    let set = e.particles().expect("particled emotes");
    w.count(set.visuals.len());
    for v in &set.visuals {
        w.raw(&v.name);
        w.u8(v.kind as u8);
        w.count(v.frames.len());
        for f in &v.frames {
            w.u32(*f);
        }
        write_world_effect(w, &v.layer, 14);
        if morphed {
            w.count(v.targets.len());
            for target in &v.targets {
                w.count(target.len());
                for p in target {
                    w.floats(p);
                }
            }
        }
        if v.kind.is_mmb() {
            w.count(v.mmb_sections.len());
            for s in &v.mmb_sections {
                w.u16(s.piece);
                w.u16(s.model);
                w.u32(s.start);
                w.u32(s.end);
                w.u16(s.material);
                w.raw(&s.texture);
            }
        }
    }
    w.count(set.curves.len());
    for c in &set.curves {
        w.count(c.points.len());
        for p in &c.points {
            w.floats(p);
        }
    }
    w.count(set.generators.len());
    for g in &set.generators {
        w.raw(&g.name);
        w.u32(g.anchor);
        for p in [&g.caster, &g.target] {
            w.u8(p.index);
            w.u16(p.bone);
            w.floats(&p.offset);
            w.floats(&p.rotation);
        }
        for v in g.interval {
            w.u16(v as u16);
        }
        w.u32(g.flags);
        if morphed {
            w.floats(&g.scale_factors);
        }
        w.u32(g.create.flags);
        w.floats(&g.create.position);
        w.u8(g.create.kind);
        w.u16(g.create.life as u16);
        w.u16(g.create.life_random as u16);
        w.u16(g.visual.unwrap_or(u16::MAX));
        w.u32(g.wave.unwrap_or(u32::MAX));
        for ops in &g.ops {
            w.count(ops.len());
            for op in ops {
                w.u8(op.code);
                w.u8(op.reg);
                w.count(op.args.len());
                for a in &op.args {
                    w.u32(*a);
                }
            }
        }
    }
    for routine in e.routines() {
        let s = &routine.effects.schedule;
        w.count(s.launches.len());
        for l in &s.launches {
            w.u16(l.at);
            w.u16(l.duration);
            w.u16(l.generator);
        }
        w.count(s.stops.len());
        for (at, g) in &s.stops {
            w.u16(*at);
            w.u16(*g);
        }
        if morphed {
            w.count(s.handoffs.len());
            for h in &s.handoffs {
                w.u16(h.at);
                w.u16(h.from);
                w.u16(h.to);
            }
        }
    }
}
fn read_emote_particles(
    r: &mut Reader<'_>,
    e: &mut crate::original_emote::Emotes,
    morphed: bool,
) -> Result<()> {
    use crate::original_emote_particle as px;
    let n = r.count(px::MAX_VISUALS, 32)?;
    let mut visuals = Vec::with_capacity(n);
    for _ in 0..n {
        let name = r.array()?;
        let kind = px::VisualKind::decode(r.u8()?).ok_or("Invalid emote particle visual")?;
        let count = r.count(px::MAX_FRAMES + 1, 4)?;
        let frames = (0..count).map(|_| r.u32()).collect::<Result<Vec<_>>>()?;
        let start = r.at;
        let layer = read_world_effect(r, 14)?;
        let bytes = &r.bytes[start..r.at];
        let layer = crate::held::Held::from_bytes(bytes, px::intern_layer(bytes, layer), |b| {
            let mut r = Reader { bytes: b, at: 0 };
            let layer = read_world_effect(&mut r, 14).map_err(|e| e.to_string())?;
            Ok(px::intern_layer(b, layer))
        });
        let mut targets = Vec::new();
        if morphed {
            let n = r.count(px::MAX_MORPH_TARGETS, 4)?;
            for _ in 0..n {
                let count = r.count(px::MAX_VISUAL_TRIANGLES * 3, 12)?;
                targets.push(
                    (0..count)
                        .map(|_| r.floats::<3>())
                        .collect::<Result<Vec<_>>>()?,
                );
            }
        }
        let mut mmb_sections = Vec::new();
        if kind.is_mmb() {
            let count = r.count(64 * 50, 30)?;
            for _ in 0..count {
                mmb_sections.push(px::MmbSection {
                    piece: r.u16()?,
                    model: r.u16()?,
                    start: r.u32()?,
                    end: r.u32()?,
                    material: r.u16()?,
                    texture: r.array()?,
                });
            }
        }
        visuals.push(px::Visual {
            name,
            kind,
            frames,
            layer,
            targets,
            mmb_sections,
        });
    }
    let n = r.count(px::MAX_CURVES, 4)?;
    let mut curves = Vec::with_capacity(n);
    for _ in 0..n {
        let count = r.count(crate::original_emote_effect::MAX_CURVE_POINTS, 8)?;
        let points = (0..count)
            .map(|_| r.floats::<2>())
            .collect::<Result<Vec<_>>>()?;
        curves.push(px::CurvePoints { points });
    }
    let n = r.count(px::MAX_GENERATORS, 64)?;
    let mut generators = Vec::with_capacity(n);
    for _ in 0..n {
        let name = r.array()?;
        let anchor = r.u32()?;
        let mut point = || -> Result<px::Point> {
            Ok(px::Point {
                index: r.u8()?,
                bone: r.u16()?,
                offset: r.floats()?,
                rotation: r.floats()?,
            })
        };
        let caster = point()?;
        let target = point()?;
        let interval = [r.u16()? as i16, r.u16()? as i16];
        let flags = r.u32()?;
        let scale_factors = if morphed { r.floats()? } else { [0.; 2] };
        let create = px::Create {
            flags: r.u32()?,
            position: r.floats()?,
            kind: r.u8()?,
            life: r.u16()? as i16,
            life_random: r.u16()? as i16,
        };
        let visual = match r.u16()? {
            u16::MAX => None,
            v => Some(v),
        };
        let wave = match r.u32()? {
            u32::MAX => None,
            v => Some(v),
        };
        let mut ops: [Vec<px::Op>; 4] = Default::default();
        for list in &mut ops {
            let count = r.count(px::MAX_OPS, 3)?;
            for _ in 0..count {
                let code = r.u8()?;
                let reg = r.u8()?;
                let args = r.count(
                    px::MAX_ARGS
                        .max(px::ops_d::MAX_PATH_ARGS)
                        .max(px::ops_h::MAX_POINT_ARGS)
                        .max(px::ops_g::MAX_LINE_ARGS),
                    4,
                )?;
                let args = (0..args).map(|_| r.u32()).collect::<Result<Vec<_>>>()?;
                list.push(px::Op { code, reg, args });
            }
        }
        generators.push(px::Generator {
            name,
            anchor,
            caster,
            target,
            interval,
            flags,
            scale_factors,
            create,
            visual,
            wave,
            ops,
        });
    }
    for routine in e.routines.iter_mut().flatten() {
        let n = r.count(px::MAX_LAUNCHES, 6)?;
        let mut launches = Vec::with_capacity(n);
        for _ in 0..n {
            launches.push(px::Launch {
                at: r.u16()?,
                duration: r.u16()?,
                generator: r.u16()?,
            });
        }
        let n = r.count(px::MAX_LAUNCHES, 4)?;
        let mut stops = Vec::with_capacity(n);
        for _ in 0..n {
            stops.push((r.u16()?, r.u16()?));
        }
        let mut handoffs = Vec::new();
        if morphed {
            let n = r.count(px::MAX_HANDOFFS, 6)?;
            for _ in 0..n {
                handoffs.push(px::Handoff {
                    at: r.u16()?,
                    from: r.u16()?,
                    to: r.u16()?,
                });
            }
        }
        routine.effects.schedule = px::Schedule {
            launches,
            stops,
            handoffs,
        };
    }
    e.particles = Some(px::Particles {
        visuals,
        curves,
        generators,
    });
    Ok(())
}
fn write_clips(w: &mut Writer, clips: &[Motion]) {
    w.count(clips.len());
    for clip in clips {
        write_clip(w, clip);
    }
}
fn read_clips(r: &mut Reader<'_>, nb: usize, max: usize) -> Result<Vec<Motion>> {
    let count = r.count(max, 14)?;
    let mut clips = Vec::with_capacity(count);
    for _ in 0..count {
        let clip = read_clip(r, nb, &clips)?;
        clips.push(clip);
    }
    Ok(clips)
}
/// Additive sidecar codec using the existing canonical converted motion format.
/// It does not change any actor, creature or exploration-bundle bytes.
pub(crate) fn encode_motion_set(clips: &[Motion]) -> Vec<u8> {
    let mut w = Writer(Vec::new());
    write_clips(&mut w, clips);
    w.0
}
pub(crate) fn decode_motion_set(bytes: &[u8], bones: usize, max: usize) -> Result<Vec<Motion>> {
    let mut r = Reader { bytes, at: 0 };
    let clips = read_clips(&mut r, bones, max)?;
    if r.at != bytes.len() || encode_motion_set(&clips) != bytes {
        return Err("noncanonical motion sidecar".into());
    }
    Ok(clips)
}
fn write_states(w: &mut Writer, s: &crate::original_states::States) {
    for routine in &s.routines {
        w.count(routine.steps.len());
        for step in &routine.steps {
            w.raw(&step.family);
            for v in [step.start, step.duration, step.blend_in, step.blend_out] {
                w.u16(v);
            }
            w.u8(step.loops);
        }
        w.u16(routine.length);
    }
    for r in &s.reactions {
        w.floats(&[r.amplitude]);
        w.u8(r.loops);
        w.u16(r.blend_in);
        w.u16(r.blend_out);
    }
    write_clips(w, &s.clips);
    write_clips(w, &s.overlays);
}
fn read_states(r: &mut Reader<'_>, nb: usize) -> Result<crate::original_states::States> {
    use crate::original_states::{Act, Reaction, ReactionCommand, Routine, States, Step};
    let mut routines = Vec::with_capacity(Act::ALL.len());
    for _ in Act::ALL {
        let n = r.count(8, 12)?;
        let mut steps = Vec::with_capacity(n);
        for _ in 0..n {
            steps.push(Step {
                family: r.array()?,
                start: r.u16()?,
                duration: r.u16()?,
                blend_in: r.u16()?,
                blend_out: r.u16()?,
                loops: r.u8()?,
            });
        }
        routines.push(Routine {
            steps,
            length: r.u16()?,
        });
    }
    let mut reactions = Vec::with_capacity(Reaction::ALL.len());
    for _ in Reaction::ALL {
        reactions.push(ReactionCommand {
            amplitude: r.floats::<1>()?[0],
            loops: r.u8()?,
            blend_in: r.u16()?,
            blend_out: r.u16()?,
        });
    }
    Ok(States {
        routines,
        reactions,
        clips: read_clips(r, nb, 32)?,
        overlays: read_clips(r, nb, 8)?,
    })
}
fn write_command(w: &mut Writer, c: &crate::original_blend::Command) {
    for v in [c.duration, c.blend_in, c.blend_out] {
        w.u16(v);
    }
}
fn read_command(r: &mut Reader<'_>) -> Result<crate::original_blend::Command> {
    Ok(crate::original_blend::Command::new(
        r.u16()?,
        r.u16()?,
        r.u16()?,
    ))
}
fn write_shown(w: &mut Writer, shown: &[(u16, crate::original_blend::Visibility)]) {
    w.count(shown.len());
    for (t, v) in shown {
        w.u16(*t);
        w.u8(u8::from(v.hide));
        w.u8(v.slot as u8);
        w.u8(u8::from(v.engaged_only));
        w.u16(v.duration);
    }
}
fn read_shown(r: &mut Reader<'_>) -> Result<Vec<(u16, crate::original_blend::Visibility)>> {
    use crate::original_blend::{Visibility, WeaponSlot};
    let n = r.count(16, 7)?;
    let mut shown = Vec::with_capacity(n);
    for _ in 0..n {
        let t = r.u16()?;
        let flag = |v: u8| match v {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err("Noncanonical original visibility flag".to_string()),
        };
        let hide = flag(r.u8()?)?;
        let slot = match r.u8()? {
            0 => WeaponSlot::Main,
            1 => WeaponSlot::Sub,
            2 => WeaponSlot::Ranged,
            _ => return Err("Invalid original visibility slot".into()),
        };
        let engaged_only = flag(r.u8()?)?;
        shown.push((
            t,
            Visibility {
                hide,
                slot,
                engaged_only,
                duration: r.u16()?,
            },
        ));
    }
    Ok(shown)
}
fn write_steps(w: &mut Writer, steps: &[crate::original_ranged::Step]) {
    w.count(steps.len());
    for s in steps {
        w.raw(&s.family);
        for v in [s.start, s.duration, s.blend_in, s.blend_out] {
            w.u16(v);
        }
    }
}
fn read_steps(r: &mut Reader<'_>) -> Result<Vec<crate::original_ranged::Step>> {
    let n = r.count(8, 11)?;
    let mut steps = Vec::with_capacity(n);
    for _ in 0..n {
        steps.push(crate::original_ranged::Step {
            family: r.array()?,
            start: r.u16()?,
            duration: r.u16()?,
            blend_in: r.u16()?,
            blend_out: r.u16()?,
        });
    }
    Ok(steps)
}
fn write_hooks(w: &mut Writer, hooks: &[(u16, [u8; 4])]) {
    w.count(hooks.len());
    for (t, n) in hooks {
        w.u16(*t);
        w.raw(n);
    }
}
fn read_hooks(r: &mut Reader<'_>) -> Result<Vec<(u16, [u8; 4])>> {
    let n = r.count(8, 6)?;
    let mut hooks = Vec::with_capacity(n);
    for _ in 0..n {
        hooks.push((r.u16()?, r.array()?));
    }
    Ok(hooks)
}
fn write_armory(w: &mut Writer, a: &crate::original_armory::Armory) {
    let off: Vec<_> = a
        .banks
        .iter()
        .filter(|b| !b.off_swings.is_empty())
        .collect();
    if !off.is_empty() {
        w.raw(ARMORY_OFF_HAND_MARKER);
        w.count(off.len());
        for bank in off {
            w.u8(bank.class);
            w.count(bank.off_swings.len());
            for (swing, command) in bank.off_swings.iter().zip(&bank.off_swing_commands) {
                w.raw(swing);
                write_command(w, command);
            }
        }
    }
    if !a.back_moves.is_empty() {
        w.raw(ARMORY_BACK_MARKER);
        w.count(a.back_moves.len());
        for clip in &a.back_moves {
            write_clip(w, clip);
        }
    }
    if !a.side_moves.is_empty() {
        w.raw(ARMORY_SIDE_MARKER);
        w.count(a.side_moves.len());
        for clip in &a.side_moves {
            write_clip(w, clip);
        }
    }
    let morphed = a.morphed();
    let particled = a.particled() || morphed;
    let effected = a.effected() || particled;
    let decoded = a.decoded();
    let sounded = a.sounded() || decoded || effected;
    let routed = a.routed() || sounded;
    let voiced = a.voiced() || routed;
    let emoting = a.emoting() || voiced;
    let staged = a.staged() || emoting;
    let timed = a.timed() || staged;
    let extended = a.extended() || timed;
    let ranged = a.ranged_motion() || timed;
    w.raw(if morphed {
        ARMORY_MARKER_13
    } else if particled {
        ARMORY_MARKER_12
    } else if effected {
        ARMORY_MARKER_11
    } else if decoded {
        ARMORY_MARKER_10
    } else if sounded {
        ARMORY_MARKER_9
    } else if routed {
        ARMORY_MARKER_8
    } else if voiced {
        ARMORY_MARKER_7
    } else if emoting {
        ARMORY_MARKER_6
    } else if staged {
        ARMORY_MARKER_5
    } else if timed {
        ARMORY_MARKER_4
    } else if ranged {
        ARMORY_MARKER_3
    } else if extended {
        ARMORY_MARKER_2
    } else {
        ARMORY_MARKER
    });
    w.count(a.banks.len());
    for bank in &a.banks {
        write_bank(w, bank, timed, staged);
    }
    w.count(a.weapons.len());
    for weapon in &a.weapons {
        w.u8(weapon.slot);
        w.u16(weapon.model);
        w.raw(&weapon.info);
        write_parts(w, &weapon.parts);
        write_images(w, &weapon.images);
    }
    if extended || ranged {
        w.count(a.shield_moves.len());
        for clip in &a.shield_moves {
            write_clip(w, clip);
        }
    }
    if ranged {
        w.count(a.ranged.len());
        for routine in &a.ranged {
            write_routine(w, routine, timed);
        }
        w.count(a.sounds.len());
        for sound in &a.sounds {
            write_sound(w, sound);
        }
    }
    if let Some(states) = &a.states {
        write_states(w, states);
    }
    if let Some(emotes) = &a.emotes {
        write_emotes(w, emotes);
        if voiced {
            write_emote_sounds(w, emotes);
        }
        if routed {
            write_emote_routines(w, emotes);
        }
        if sounded {
            write_emote_routine_sounds(w, emotes);
        }
        if decoded || effected {
            write_decoded_waves(w, emotes);
        }
        if effected {
            write_emote_effects(w, emotes);
        }
        if particled {
            write_emote_particles(w, emotes, morphed);
        }
    }
}
fn write_bank(w: &mut Writer, bank: &crate::original_armory::Bank, timed: bool, staged: bool) {
    w.u8(bank.class);
    w.count(bank.clips.len());
    for clip in &bank.clips {
        write_clip(w, clip);
    }
    w.count(bank.draws.len());
    for (variant, draw, stow) in &bank.draws {
        w.u8(*variant);
        w.raw(draw);
        w.raw(stow);
    }
    w.count(bank.swings.len());
    for swing in &bank.swings {
        w.raw(swing);
    }
    if timed {
        for pair in &bank.draw_commands {
            for c in pair {
                write_command(w, c);
            }
        }
        for c in &bank.swing_commands {
            write_command(w, c);
        }
    }
    if staged {
        write_clips(w, &bank.overlays);
    }
}
fn read_bank(
    r: &mut Reader<'_>,
    nb: usize,
    timed: bool,
    staged: bool,
) -> Result<crate::original_armory::Bank> {
    let class = r.u8()?;
    let count = r.count(64, 14)?;
    let mut clips = Vec::with_capacity(count);
    for _ in 0..count {
        let clip = read_clip(r, nb, &clips)?;
        clips.push(clip);
    }
    let count = r.count(10, 7)?;
    let mut draws = Vec::with_capacity(count);
    for _ in 0..count {
        draws.push((r.u8()?, r.array()?, r.array()?));
    }
    let count = r.count(3, 3)?;
    let mut swings = Vec::with_capacity(count);
    for _ in 0..count {
        swings.push(r.array()?);
    }
    let mut draw_commands = Vec::new();
    let mut swing_commands = Vec::new();
    if timed {
        for _ in 0..draws.len() {
            draw_commands.push([read_command(r)?, read_command(r)?]);
        }
        for _ in 0..swings.len() {
            swing_commands.push(read_command(r)?);
        }
    }
    let overlays = if staged {
        read_clips(r, nb, 8)?
    } else {
        Vec::new()
    };
    Ok(crate::original_armory::Bank {
        class,
        clips,
        draws,
        swings,
        draw_commands,
        swing_commands,
        off_swings: Vec::new(),
        off_swing_commands: Vec::new(),
        overlays,
        seconds: Vec::new(),
    })
}
fn write_routine(w: &mut Writer, routine: &crate::original_ranged::Routine, timed: bool) {
    w.u8(routine.class);
    write_steps(w, &routine.aim);
    w.u16(routine.aim_length);
    write_steps(w, &routine.release);
    w.u16(routine.release_length);
    write_hooks(w, &routine.aim_hooks);
    write_hooks(w, &routine.release_hooks);
    if timed {
        write_shown(w, &routine.aim_shown);
        write_shown(w, &routine.release_shown);
    }
    w.count(routine.clips.len());
    for clip in &routine.clips {
        write_clip(w, clip);
    }
}
fn read_routine(
    r: &mut Reader<'_>,
    nb: usize,
    timed: bool,
) -> Result<crate::original_ranged::Routine> {
    let class = r.u8()?;
    let aim = read_steps(r)?;
    let aim_length = r.u16()?;
    let release = read_steps(r)?;
    let release_length = r.u16()?;
    let aim_hooks = read_hooks(r)?;
    let release_hooks = read_hooks(r)?;
    let (aim_shown, release_shown) = if timed {
        (read_shown(r)?, read_shown(r)?)
    } else {
        (Vec::new(), Vec::new())
    };
    let count = r.count(32, 14)?;
    let mut clips = Vec::with_capacity(count);
    for _ in 0..count {
        let clip = read_clip(r, nb, &clips)?;
        clips.push(clip);
    }
    Ok(crate::original_ranged::Routine {
        class,
        aim,
        aim_length,
        release,
        release_length,
        aim_hooks,
        release_hooks,
        aim_shown,
        release_shown,
        clips,
    })
}
fn write_sound(w: &mut Writer, sound: &crate::original_ranged::Sound) {
    w.u8(sound.slot);
    w.u16(sound.model);
    w.raw(&sound.name);
    w.u32(sound.wave);
    w.count(sound.bytes.len());
    w.raw(&sound.bytes);
}
fn read_sound(r: &mut Reader<'_>) -> Result<crate::original_ranged::Sound> {
    let slot = r.u8()?;
    let model = r.u16()?;
    let name = r.array()?;
    let wave = r.u32()?;
    let len = r.count(crate::original_ranged::MAX_SOUND_BYTES, 1)?;
    Ok(crate::original_ranged::Sound {
        slot,
        model,
        name,
        wave,
        bytes: r.raw(len)?.to_vec(),
    })
}
/// Gate S4a: a wardrobe's weapon fragment (battle banks, shield movement,
/// ranged routines and their sounds) in the armory's own encodings, always
/// in the timed and staged layout.
pub(crate) fn encode_outfit_fragment(f: &crate::original_outfit::Fragment) -> Vec<u8> {
    let mut w = Writer(Vec::new());
    w.count(f.banks.len());
    for bank in &f.banks {
        write_bank(&mut w, bank, true, true);
    }
    write_clips(&mut w, &f.shield_moves);
    w.count(f.ranged.len());
    for routine in &f.ranged {
        write_routine(&mut w, routine, true);
    }
    w.count(f.sounds.len());
    for sound in &f.sounds {
        write_sound(&mut w, sound);
    }
    w.0
}
/// Decode [`encode_outfit_fragment`]; returns the bytes consumed.
pub(crate) fn decode_outfit_fragment(
    bytes: &[u8],
    nb: usize,
) -> Result<(crate::original_outfit::Fragment, usize)> {
    let mut r = Reader { bytes, at: 0 };
    let n = r.count(64, 13)?;
    let mut banks = Vec::with_capacity(n);
    for _ in 0..n {
        banks.push(read_bank(&mut r, nb, true, true)?);
    }
    let shield_moves = read_clips(&mut r, nb, crate::original_armory::SHIELD_TAGS.len())?;
    // Ranged classes are two decimal digits; a wardrobe holds up to three
    // hook sounds for each of its ranged models.
    let n = r.count(100, 60)?;
    let mut ranged = Vec::with_capacity(n);
    for _ in 0..n {
        ranged.push(read_routine(&mut r, nb, true)?);
    }
    let n = r.count(4096, 15)?;
    let mut sounds = Vec::with_capacity(n);
    for _ in 0..n {
        sounds.push(read_sound(&mut r)?);
    }
    Ok((
        crate::original_outfit::Fragment {
            banks,
            shield_moves,
            ranged,
            sounds,
            dual: Default::default(),
        },
        r.at,
    ))
}
/// The two hands' banks of a wardrobe's dual wield section
/// ([`crate::original_dual`]): the skeleton's semantic joints, the hands that
/// draw and stow first, then per hand its banks, each with the motion
/// classes that select it.
pub(crate) fn encode_dual(d: &crate::original_dual::Dual) -> Vec<u8> {
    let mut w = Writer(Vec::new());
    w.count(d.joints.len());
    for joint in &d.joints {
        w.u16(*joint);
    }
    w.raw(&d.first);
    for hands in [&d.mains, &d.subs] {
        w.count(hands.len());
        for hand in hands {
            w.count(hand.classes.len());
            w.raw(&hand.classes);
            write_bank(&mut w, &hand.bank, true, true);
        }
    }
    w.0
}
/// Decode [`encode_dual`]; returns the bytes consumed.
pub(crate) fn decode_dual(bytes: &[u8], nb: usize) -> Result<(crate::original_dual::Dual, usize)> {
    use crate::original_dual::{Dual, Hand, MAX_BANKS, NO_JOINT};
    let mut r = Reader { bytes, at: 0 };
    let n = r.count(formats::skeleton::point::COUNT, 2)?;
    let joints = (0..n).map(|_| r.u16()).collect::<Result<Vec<_>>>()?;
    let first = r.array()?;
    let mut hands = || -> Result<Vec<Hand>> {
        let n = r.count(MAX_BANKS, 13)?;
        let mut hands = Vec::with_capacity(n);
        for _ in 0..n {
            let classes = r.count(MAX_BANKS, 1)?;
            let classes = r.raw(classes)?.to_vec();
            let bank = read_bank(&mut r, nb, true, true)?;
            hands.push(Hand { classes, bank });
        }
        Ok(hands)
    };
    let dual = Dual {
        joints,
        first,
        mains: hands()?,
        subs: hands()?,
    };
    let fits = |j: &u16| *j == NO_JOINT || (*j != 0 && usize::from(*j) < nb);
    if !dual.valid() || !dual.joints.iter().all(fits) {
        return Err("Noncanonical dual wield banks".into());
    }
    Ok((dual, r.at))
}
fn read_armory(r: &mut Reader<'_>, nb: usize) -> Result<crate::original_armory::Armory> {
    use crate::original_armory::{Armory, Weapon, BACK_TAGS, SIDE_TAGS};
    let mut marker = r.array::<8>()?;
    let mut off_hands: Vec<(u8, Vec<[u8; 3]>, Vec<crate::original_blend::Command>)> = Vec::new();
    if &marker == ARMORY_OFF_HAND_MARKER {
        let count = r.count(16, 4)?;
        if count == 0 {
            return Err("Noncanonical original off-hand swings".into());
        }
        for _ in 0..count {
            let class = r.u8()?;
            let n = r.count(2, 9)?;
            if n == 0 || off_hands.last().is_some_and(|(c, _, _)| *c >= class) {
                return Err("Noncanonical original off-hand swings".into());
            }
            let mut swings = Vec::with_capacity(n);
            let mut commands = Vec::with_capacity(n);
            for _ in 0..n {
                swings.push(r.array()?);
                commands.push(read_command(r)?);
            }
            off_hands.push((class, swings, commands));
        }
        marker = r.array::<8>()?;
    }
    let mut back_moves = Vec::new();
    if &marker == ARMORY_BACK_MARKER {
        let count = r.count(BACK_TAGS.len(), 13)?;
        if count == 0 {
            return Err("Noncanonical original back step clips".into());
        }
        for _ in 0..count {
            let clip = read_clip(r, nb, &back_moves)?;
            back_moves.push(clip);
        }
        marker = r.array::<8>()?;
    }
    let mut side_moves = Vec::new();
    if &marker == ARMORY_SIDE_MARKER {
        let count = r.count(SIDE_TAGS.len(), 13)?;
        if count == 0 {
            return Err("Noncanonical original side step clips".into());
        }
        for _ in 0..count {
            let clip = read_clip(r, nb, &side_moves)?;
            side_moves.push(clip);
        }
        marker = r.array::<8>()?;
    }
    let morphed = &marker == ARMORY_MARKER_13;
    let particled = &marker == ARMORY_MARKER_12 || morphed;
    let effected = &marker == ARMORY_MARKER_11 || particled;
    let records = &marker == ARMORY_MARKER_10 || effected;
    let sounded = &marker == ARMORY_MARKER_9 || records;
    let (extended, ranged_format, timed, staged, emoting, voiced, routed) = match &marker {
        ARMORY_MARKER => (false, false, false, false, false, false, false),
        ARMORY_MARKER_2 => (true, false, false, false, false, false, false),
        ARMORY_MARKER_3 => (true, true, false, false, false, false, false),
        ARMORY_MARKER_4 => (true, true, true, false, false, false, false),
        ARMORY_MARKER_5 => (true, true, true, true, false, false, false),
        ARMORY_MARKER_6 => (true, true, true, true, true, false, false),
        ARMORY_MARKER_7 => (true, true, true, true, true, true, false),
        ARMORY_MARKER_8 | ARMORY_MARKER_9 | ARMORY_MARKER_10 | ARMORY_MARKER_11
        | ARMORY_MARKER_12 | ARMORY_MARKER_13 => (true, true, true, true, true, true, true),
        _ => return Err("Missing original armory extension".into()),
    };
    let n = r.count(16, 13)?;
    let mut banks = Vec::with_capacity(n);
    for _ in 0..n {
        banks.push(read_bank(r, nb, timed, staged)?);
    }
    for (class, swings, commands) in off_hands {
        let bank = banks
            .iter_mut()
            .find(|b| b.class == class)
            .ok_or("Original off-hand swings without their bank")?;
        bank.off_swings = swings;
        bank.off_swing_commands = commands;
    }
    let n = r.count(16, 27)?;
    let mut weapons = Vec::with_capacity(n);
    for _ in 0..n {
        weapons.push(Weapon {
            slot: r.u8()?,
            model: r.u16()?,
            info: r.array()?,
            parts: read_parts(r)?,
            images: read_images(r)?,
        });
    }
    let mut shield_moves = Vec::new();
    if extended {
        let count = r.count(crate::original_armory::SHIELD_TAGS.len(), 13)?;
        for _ in 0..count {
            let clip = read_clip(r, nb, &shield_moves)?;
            shield_moves.push(clip);
        }
    }
    let mut ranged = Vec::new();
    let mut sounds = Vec::new();
    if ranged_format {
        let n = r.count(16, 60)?;
        for _ in 0..n {
            ranged.push(read_routine(r, nb, timed)?);
        }
        let n = r.count(64, 15)?;
        for _ in 0..n {
            sounds.push(read_sound(r)?);
        }
    }
    let states = if staged {
        Some(read_states(r, nb)?)
    } else {
        None
    };
    let emotes = if emoting {
        let mut emotes = read_emotes(r, nb)?;
        if voiced {
            read_emote_sounds(r, &mut emotes)?;
        }
        if routed {
            // Stage S3s: the routine set is checked against its format.
            emotes.sounded = sounded;
            read_emote_routines(r, nb, &mut emotes)?;
        }
        if sounded {
            read_emote_routine_sounds(r, &mut emotes)?;
        }
        if records {
            read_decoded_waves(r, &mut emotes, effected)?;
        }
        if effected {
            read_emote_effects(r, &mut emotes)?;
        }
        if particled {
            read_emote_particles(r, &mut emotes, morphed)?;
        }
        Some(std::sync::Arc::new(emotes))
    } else {
        None
    };
    let armory = Armory {
        banks,
        weapons,
        shield_moves,
        ranged,
        sounds,
        states,
        emotes,
        back_moves,
        side_moves,
        pair: None,
    };
    let decoded = &marker == ARMORY_MARKER_10 || (effected && armory.decoded());
    if armory.morphed() != morphed
        || armory.particled() != particled
        || armory.effected() != effected
        || armory.decoded() != decoded
        || armory.sounded() != sounded
        || armory.routed() != routed
        || armory.voiced() != voiced
        || armory.emoting() != emoting
        || armory.staged() != staged
        || armory.timed() != timed
        || (!timed && (armory.ranged_motion() != ranged_format || armory.extended() != extended))
    {
        return Err("Noncanonical original armory format".into());
    }
    armory.validate(nb)?;
    Ok(armory)
}
/// Digest of the canonical original gesture clips (not the parameters,
/// which the closed definition binds separately).
pub(crate) fn original_clips_identity(o: &crate::character::OriginalClips) -> Result<u64> {
    let mut w = Writer(b"own-original-gesture-clips-v1".to_vec());
    for parts in &o.gestures {
        w.count(parts.len());
        for clip in parts {
            write_clip(&mut w, clip);
        }
    }
    Ok(world_core::area::fingerprint(&w.0))
}

fn write_parts(w: &mut Writer, parts: &[CharacterMesh]) {
    w.count(parts.len());
    for p in parts {
        w.raw(&p.tag);
        for h in p.header_words {
            w.u16(h);
        }
        w.count(p.bone_palette.len());
        for b in &p.bone_palette {
            w.u16(*b);
        }
        w.count(p.vertices.len());
        for v in &p.vertices {
            w.u8(v.influence_count);
            for b in v.bindings {
                w.u16(b);
            }
            for p in v.positions {
                w.floats(&p);
            }
            for n in v.normals {
                w.floats(&n);
            }
            w.floats(&v.weights);
        }
        w.count(p.faces.len());
        for f in &p.faces {
            for i in f.indices {
                w.u16(i);
            }
            w.u8(u8::from(f.uv.is_some()));
            if let Some(uv) = f.uv {
                for v in uv {
                    w.floats(&v);
                }
            }
            w.optional(f.texture);
            w.optional(f.material);
            w.optional(f.color);
        }
    }
}
fn write_images(w: &mut Writer, images: &[([u8; 16], RgbaImage)]) {
    w.count(images.len());
    for (name, image) in images {
        w.raw(name);
        w.u32(image.width);
        w.u32(image.height);
        w.count(image.pixels.len());
        w.raw(&image.pixels);
    }
}
fn write_actor(w: &mut Writer, c: &AnimatedCharacter, tags: &[[u8; 4]]) -> Result<()> {
    w.count(c.skeleton.bones.len());
    for b in &c.skeleton.bones {
        w.u8(b.parent);
        w.u8(b.flags);
        w.floats(&b.rotation);
        w.floats(&b.translation);
    }
    write_parts(w, &c.parts);
    w.count(tags.len());
    for &tag in tags {
        let m = c
            .clips
            .iter()
            .find(|m| m.tag == tag)
            .ok_or("missing locomotion clip")?;
        write_clip(w, m);
    }
    write_images(w, &c.images);
    Ok(())
}
pub(crate) fn character_identity(character: &AnimatedCharacter) -> Result<u64> {
    let mut w = Writer(b"own-bundled-hume-presentation-v1".to_vec());
    write_actor(&mut w, character, &hume_tags(character))?;
    let vertices = character.alternate_surface.as_deref().unwrap_or(&[]);
    w.count(vertices.len());
    for vertex in vertices {
        w.floats(&vertex.uv);
        w.u32(vertex.layer);
        w.floats(&[vertex.alpha_cutoff]);
        w.u32(vertex.alpha_mode.encoded());
    }
    Ok(world_core::area::fingerprint(&w.0))
}

type NamedImages = Vec<([u8; 16], RgbaImage)>;

/// One head of a head cache: its skinned parts and images, in the shared
/// part/image encoding.
pub(crate) fn encode_head(parts: &[CharacterMesh], images: &[([u8; 16], RgbaImage)]) -> Vec<u8> {
    let mut writer = Writer(Vec::new());
    write_parts(&mut writer, parts);
    write_images(&mut writer, images);
    writer.0
}

/// Decode one head written by [`encode_head`]; returns the bytes consumed.
pub(crate) fn decode_head(bytes: &[u8]) -> Result<(Vec<CharacterMesh>, NamedImages, usize)> {
    let mut reader = Reader { bytes, at: 0 };
    let parts = read_parts(&mut reader)?;
    let images = read_images(&mut reader)?;
    Ok((parts, images, reader.at))
}

/// New standalone avatar payload only. Frozen world-bundle codecs stay intact.
pub(crate) fn encode_avatar_actor(character: &AnimatedCharacter) -> Result<Vec<u8>> {
    if character.alternate_surface.is_some() {
        return Err("Standalone avatar cannot contain an alternate surface".into());
    }
    let tags: Vec<_> = BASE_TAGS.into_iter().chain(BODY_TAGS).collect();
    let mut writer = Writer(Vec::new());
    write_actor(&mut writer, character, &tags)?;
    if writer.0.len() > 8 * 1024 * 1024 - 48 {
        return Err("Standalone avatar payload exceeds limit".into());
    }
    Ok(writer.0)
}

pub(crate) fn decode_avatar_actor(bytes: &[u8]) -> Result<AnimatedCharacter> {
    if bytes.len() > 8 * 1024 * 1024 - 48 {
        return Err("Standalone avatar payload exceeds limit".into());
    }
    let mut reader = Reader { bytes, at: 0 };
    let character = read_actor(&mut reader, &[10])?;
    if reader.at != bytes.len() || encode_avatar_actor(&character)? != bytes {
        return Err("Noncanonical standalone avatar payload".into());
    }
    Ok(character)
}

/// Original-clip standalone avatar payload: the ordinary ten-clip actor
/// followed by the original gesture extension.
pub(crate) fn encode_original_avatar_actor(character: &AnimatedCharacter) -> Result<Vec<u8>> {
    let original = character
        .original
        .as_deref()
        .ok_or("Original avatar payload requires original clips")?;
    if character.alternate_surface.is_some() {
        return Err("Standalone avatar cannot contain an alternate surface".into());
    }
    original
        .validate(&character.skeleton)
        .map_err(|e| e.to_string())?;
    let tags: Vec<_> = BASE_TAGS.into_iter().chain(BODY_TAGS).collect();
    let mut writer = Writer(Vec::new());
    write_actor(&mut writer, character, &tags)?;
    write_original(&mut writer, original);
    if let Some(armory) = &original.armory {
        write_armory(&mut writer, armory);
    }
    if writer.0.len() > MAX_ORIGINAL_AVATAR_PAYLOAD {
        return Err(format!(
            "Standalone avatar payload exceeds limit ({} bytes)",
            writer.0.len()
        ));
    }
    Ok(writer.0)
}

/// Stage S3s: an original-clip avatar payload fills the avatar cache (32
/// MiB with its emote waves) less its 40-byte header and 8-byte checksum.
const MAX_ORIGINAL_AVATAR_PAYLOAD: usize = crate::avatar::MAX_CACHE_BYTES - 48;

pub(crate) fn decode_original_avatar_actor(bytes: &[u8]) -> Result<AnimatedCharacter> {
    if bytes.len() > MAX_ORIGINAL_AVATAR_PAYLOAD {
        return Err("Standalone avatar payload exceeds limit".into());
    }
    let mut r = Reader { bytes, at: 0 };
    let mut character = read_actor(&mut r, &[10])?;
    if r.array::<8>()? != *ORIGINAL_MARKER {
        return Err("Missing original clip extension".into());
    }
    let scale = r.floats::<1>()?[0];
    let weapon_bone = r.u16()?;
    let strike_animation = r.u8()?;
    let nb = character.skeleton.bones.len();
    let mut gestures: [Vec<Motion>; 3] = Default::default();
    for parts in &mut gestures {
        let n = r.count(3, 14)?;
        for _ in 0..n {
            let clip = read_clip(&mut r, nb, parts)?;
            parts.push(clip);
        }
    }
    character = character
        .with_original(crate::character::OriginalClips {
            scale,
            weapon_bone,
            strike_animation,
            gestures,
            armory: None,
        })
        .map_err(|e| e.to_string())?;
    if r.at != bytes.len() {
        character = character
            .with_armory(read_armory(&mut r, nb)?)
            .map_err(|e| e.to_string())?;
    }
    if r.at != bytes.len() || encode_original_avatar_actor(&character)? != bytes {
        return Err("Noncanonical original avatar payload".into());
    }
    Ok(character)
}

pub(crate) fn creature_identity(creature: &crate::creature::Creature) -> Result<u64> {
    creature.validate().map_err(|e| e.to_string())?;
    let mut w = Writer(b"own-bundled-creature-presentation-v1".to_vec());
    write_actor(
        &mut w,
        &creature.character,
        &[*b"idl0", *b"run0", *b"at00", *b"ded0"],
    )?;
    Ok(world_core::area::fingerprint(&w.0))
}

/// Additive Mammet body+companion cache. Legacy four-clip creature payloads
/// remain byte-identical and are never interpreted as this richer assembly.
pub(crate) fn mammet_identity(mammet: &crate::mammet::Mammet) -> Result<u64> {
    mammet.validate().map_err(|e| e.to_string())?;
    let mut w = Writer(b"own-mammet-body-companion-v1".to_vec());
    w.u16(mammet.companion);
    let tags: Vec<_> = crate::mammet::TAGS
        .into_iter()
        .chain(crate::mammet::EXTRA)
        .collect();
    write_actor(&mut w, &mammet.actor, &tags)?;
    Ok(world_core::area::fingerprint(&w.0))
}
pub(crate) fn encode_mammet(mammet: &crate::mammet::Mammet) -> Result<Vec<u8>> {
    let identity = mammet_identity(mammet)?;
    let mut w = Writer(b"FFXIMAMM".to_vec());
    w.u32(1);
    w.raw(&identity.to_le_bytes());
    w.u16(mammet.companion);
    let tags: Vec<_> = crate::mammet::TAGS
        .into_iter()
        .chain(crate::mammet::EXTRA)
        .collect();
    write_actor(&mut w, &mammet.actor, &tags)?;
    let checksum = world_core::area::fingerprint(&w.0);
    w.raw(&checksum.to_le_bytes());
    if identity == 0 || w.0.len() > 32 * 1024 * 1024 {
        return Err("Oversized or reserved Mammet cache".into());
    }
    Ok(w.0)
}
pub(crate) fn decode_mammet(bytes: &[u8]) -> Result<crate::mammet::Mammet> {
    if !(30..=32 * 1024 * 1024).contains(&bytes.len())
        || &bytes[..8] != b"FFXIMAMM"
        || bytes[8..12] != 1u32.to_le_bytes()
        || world_core::area::fingerprint(&bytes[..bytes.len() - 8])
            != u64::from_le_bytes(bytes[bytes.len() - 8..].try_into().unwrap())
    {
        return Err("Invalid Mammet cache framing".into());
    }
    let mut r = Reader {
        bytes: &bytes[20..bytes.len() - 8],
        at: 0,
    };
    let companion = r.u16()?;
    let actor = read_actor_with_clip_bound(&mut r, &[31], 31)?;
    let mammet = crate::mammet::Mammet { actor, companion };
    if r.at != r.bytes.len()
        || mammet.identity()? != u64::from_le_bytes(bytes[12..20].try_into().unwrap())
        || encode_mammet(&mammet)? != bytes
    {
        return Err("Noncanonical Mammet cache".into());
    }
    Ok(mammet)
}

/// Standalone converted creature cache; shares the bundle's canonical actor codec.
pub(crate) fn encode_creature_reactions(bank: &crate::creature_reactions::Bank) -> Result<Vec<u8>> {
    use crate::creature_reactions::Owner;
    bank.validate()?;
    let mut w = Writer(b"FFXICRX1".to_vec());
    w.u32(1);
    w.raw(&bank.identity.to_le_bytes());
    w.u8(match bank.owner {
        Owner::Creature => 0,
        Owner::Mammet => 1,
        Owner::Battle => 2,
    });
    w.u16(bank.bones as u16);
    write_clips(&mut w, &bank.clips);
    let checksum = world_core::area::fingerprint(&w.0);
    w.raw(&checksum.to_le_bytes());
    if w.0.len() > crate::creature_reactions::MAX_BYTES {
        return Err("reaction bank exceeds capacity".into());
    }
    Ok(w.0)
}
pub(crate) fn decode_creature_reactions(bytes: &[u8]) -> Result<crate::creature_reactions::Bank> {
    use crate::creature_reactions::{Bank, Owner};
    if !(35..=crate::creature_reactions::MAX_BYTES).contains(&bytes.len())
        || &bytes[..8] != b"FFXICRX1"
        || bytes[8..12] != 1u32.to_le_bytes()
        || world_core::area::fingerprint(&bytes[..bytes.len() - 8])
            != u64::from_le_bytes(bytes[bytes.len() - 8..].try_into().unwrap())
    {
        return Err("invalid reaction bank header or checksum".into());
    }
    let identity = u64::from_le_bytes(bytes[12..20].try_into().unwrap());
    let mut r = Reader {
        bytes: &bytes[20..bytes.len() - 8],
        at: 0,
    };
    let owner = match r.u8()? {
        0 => Owner::Creature,
        1 => Owner::Mammet,
        2 => Owner::Battle,
        _ => return Err("invalid reaction owner".into()),
    };
    let bones = usize::from(r.u16()?);
    let clips = read_clips(&mut r, bones, 4)?;
    let bank = Bank {
        owner,
        identity,
        bones,
        clips,
    };
    if r.at != r.bytes.len() || encode_creature_reactions(&bank)? != bytes {
        return Err("noncanonical reaction bank".into());
    }
    Ok(bank)
}

/// The four presentation clips of every creature cache, then (version 2
/// only) the corpse loop.
const CREATURE_TAGS: [[u8; 4]; 5] = [
    *b"idl0",
    *b"run0",
    *b"at00",
    *b"ded0",
    crate::creature::CORPSE,
];
/// A standalone creature cache is version 1 (the four presentation clips,
/// byte-identical to the caches written before the corpse loop) or version
/// 2 (the four, then the corpse loop `cor0`). The identity covers the four
/// alone, so a rebake that adds the corpse loop keeps every fingerprint the
/// tables and registries name; a version-1 cache keeps holding the death
/// clip's last frame until it is baked again.
pub(crate) fn encode_creature(creature: &crate::creature::Creature) -> Result<Vec<u8>> {
    let identity = creature_identity(creature)?;
    let corpse = creature.has_corpse();
    let mut w = Writer(b"FFXICREA".to_vec());
    w.u32(if corpse { 2 } else { 1 });
    w.raw(&identity.to_le_bytes());
    write_actor(
        &mut w,
        &creature.character,
        &CREATURE_TAGS[..if corpse { 5 } else { 4 }],
    )?;
    let checksum = world_core::area::fingerprint(&w.0);
    w.raw(&checksum.to_le_bytes());
    if identity == 0 || w.0.len() > crate::creature::MAX_CACHE_BYTES {
        return Err("Reserved creature identity or oversized creature cache.".into());
    }
    Ok(w.0)
}

/// The rider's mount: a creature cache that also keeps the rider's
/// walking, back-step and getting-off clips
/// (`crate::creature::MOUNT_EXTRA_CLIPS`). Its own magic, so a four-clip
/// creature cache is never read as one.
fn mount_tags() -> [[u8; 4]; 7] {
    let e = crate::creature::MOUNT_EXTRA_CLIPS;
    [*b"idl0", *b"run0", *b"at00", *b"ded0", e[0], e[1], e[2]]
}
fn mount_identity(creature: &crate::creature::Creature) -> Result<u64> {
    creature.validate().map_err(|e| e.to_string())?;
    let mut w = Writer(b"own-riders-mount-presentation-v1".to_vec());
    write_actor(&mut w, &creature.character, &mount_tags())?;
    Ok(world_core::area::fingerprint(&w.0))
}
pub(crate) fn encode_mount(creature: &crate::creature::Creature) -> Result<Vec<u8>> {
    let identity = mount_identity(creature)?;
    let mut w = Writer(b"FFXIMOUN".to_vec());
    w.u32(1);
    w.raw(&identity.to_le_bytes());
    write_actor(&mut w, &creature.character, &mount_tags())?;
    let checksum = world_core::area::fingerprint(&w.0);
    w.raw(&checksum.to_le_bytes());
    if identity == 0 || w.0.len() > crate::creature::MAX_CACHE_BYTES {
        return Err("Reserved mount identity or oversized mount cache.".into());
    }
    Ok(w.0)
}
pub(crate) fn decode_mount(bytes: &[u8]) -> Result<crate::creature::Creature> {
    if !(28..=crate::creature::MAX_CACHE_BYTES).contains(&bytes.len())
        || &bytes[..8] != b"FFXIMOUN"
        || bytes[8..12] != 1u32.to_le_bytes()
        || world_core::area::fingerprint(&bytes[..bytes.len() - 8])
            != u64::from_le_bytes(bytes[bytes.len() - 8..].try_into().unwrap())
    {
        return Err("Invalid mount cache header/extent/checksum.".into());
    }
    let mut r = Reader {
        bytes: &bytes[20..bytes.len() - 8],
        at: 0,
    };
    let creature = crate::creature::Creature {
        character: read_actor(&mut r, &[7])?,
    };
    if r.at != r.bytes.len()
        || mount_identity(&creature)? != u64::from_le_bytes(bytes[12..20].try_into().unwrap())
        || encode_mount(&creature)? != bytes
    {
        return Err("Noncanonical mount cache or identity mismatch.".into());
    }
    Ok(creature)
}

pub(crate) fn decode_creature(bytes: &[u8]) -> Result<crate::creature::Creature> {
    if !(28..=crate::creature::MAX_CACHE_BYTES).contains(&bytes.len())
        || &bytes[..8] != b"FFXICREA"
        || ![1u32.to_le_bytes(), 2u32.to_le_bytes()].contains(&bytes[8..12].try_into().unwrap())
        || world_core::area::fingerprint(&bytes[..bytes.len() - 8])
            != u64::from_le_bytes(bytes[bytes.len() - 8..].try_into().unwrap())
    {
        return Err("Invalid creature cache header/extent/checksum.".into());
    }
    let clips = if bytes[8] == 2 { 5 } else { 4 };
    let mut r = Reader {
        bytes: &bytes[20..bytes.len() - 8],
        at: 0,
    };
    let creature = crate::creature::Creature {
        character: read_actor(&mut r, &[clips])?,
    };
    if r.at != r.bytes.len()
        || creature.identity()? != u64::from_le_bytes(bytes[12..20].try_into().unwrap())
        || encode_creature(&creature)? != bytes
    {
        return Err("Noncanonical creature cache or identity mismatch.".into());
    }
    Ok(creature)
}

fn read_actor(r: &mut Reader<'_>, allowed_counts: &[usize]) -> Result<AnimatedCharacter> {
    read_actor_with_clip_bound(r, allowed_counts, 10)
}

/// Additive automaton payload only. Legacy actor readers retain their original
/// ten-clip bound and count grammar through `read_actor`.
pub(crate) fn encode_puppetmaster_actor(
    character: &AnimatedCharacter,
    tags: &[[u8; 4]],
) -> Result<Vec<u8>> {
    if ![11, 14].contains(&tags.len())
        || character.clips.len() != tags.len()
        || tags.iter().enumerate().any(|(index, tag)| {
            tags[..index].contains(tag)
                || character
                    .clips
                    .iter()
                    .filter(|clip| clip.tag == *tag)
                    .count()
                    != 1
        })
    {
        return Err("Invalid automaton payload clip selection".into());
    }
    let mut writer = Writer(Vec::new());
    write_actor(&mut writer, character, tags)?;
    if writer.0.len() > 32 * 1024 * 1024 {
        return Err("Automaton actor payload exceeds bound".into());
    }
    Ok(writer.0)
}

pub(crate) fn decode_puppetmaster_actor(bytes: &[u8]) -> Result<AnimatedCharacter> {
    if bytes.len() > 32 * 1024 * 1024 {
        return Err("Automaton actor payload exceeds bound".into());
    }
    let mut reader = Reader { bytes, at: 0 };
    let actor = read_actor_with_clip_bound(&mut reader, &[11, 14], 16)?;
    let tags = actor.clips.iter().map(|clip| clip.tag).collect::<Vec<_>>();
    if reader.at != bytes.len() || encode_puppetmaster_actor(&actor, &tags)? != bytes {
        return Err("Noncanonical automaton actor payload".into());
    }
    Ok(actor)
}

fn read_parts(r: &mut Reader<'_>) -> Result<Vec<CharacterMesh>> {
    let np = r.count(64, 22)?;
    let mut parts = Vec::with_capacity(np);
    for _ in 0..np {
        let tag = r.array()?;
        let header_words = [r.u16()?, r.u16()?, r.u16()?];
        let n = r.count(256, 2)?;
        let mut bone_palette = Vec::with_capacity(n);
        for _ in 0..n {
            bone_palette.push(r.u16()?);
        }
        let n = r.count(65536, 61)?;
        let mut vertices = Vec::with_capacity(n);
        for _ in 0..n {
            let v = SkinVertex {
                influence_count: r.u8()?,
                bindings: [r.u16()?, r.u16()?],
                positions: [r.floats()?, r.floats()?],
                normals: [r.floats()?, r.floats()?],
                weights: r.floats()?,
            };
            if !(1..=2).contains(&v.influence_count)
                || v.weights.iter().any(|w| !(0.0..=1.0).contains(w))
                || (v.weights.iter().sum::<f32>() - 1.).abs() > 0.0001
            {
                return Err("invalid baked skin weights".into());
            }
            vertices.push(v);
        }
        let n = r.count(1_000_000, 10)?;
        let mut faces = Vec::with_capacity(n);
        for _ in 0..n {
            let indices = [r.u16()?, r.u16()?, r.u16()?];
            let uv = match r.u8()? {
                0 => None,
                1 => Some([r.floats()?, r.floats()?, r.floats()?]),
                _ => return Err("invalid UV marker".into()),
            };
            faces.push(Face {
                indices,
                uv,
                texture: r.optional()?,
                material: r.optional()?,
                color: r.optional()?,
            });
        }
        parts.push(CharacterMesh {
            tag,
            record_offset: 0,
            header_words,
            bone_palette,
            vertices,
            faces,
            trailing_bytes: 0,
        });
    }
    Ok(parts)
}
fn read_images(r: &mut Reader<'_>) -> Result<Vec<([u8; 16], RgbaImage)>> {
    let n = r.count(256, 28)?;
    let mut images = Vec::with_capacity(n);
    for _ in 0..n {
        let name = r.array()?;
        let width = r.u32()?;
        let height = r.u32()?;
        let n = r.count(64 * 1024 * 1024, 1)?;
        if width == 0
            || height == 0
            || u64::from(width) * u64::from(height) * 4 != n as u64
            || images.iter().any(|(id, _)| *id == name)
        {
            return Err("invalid baked image".into());
        }
        images.push((
            name,
            RgbaImage {
                width,
                height,
                pixels: r.raw(n)?.to_vec(),
            },
        ));
    }
    Ok(images)
}
fn read_actor_with_clip_bound(
    r: &mut Reader<'_>,
    allowed_counts: &[usize],
    clip_bound: usize,
) -> Result<AnimatedCharacter> {
    let nb = r.count(256, 30)?;
    let mut bones = Vec::with_capacity(nb);
    for _ in 0..nb {
        bones.push(Bone {
            parent: r.u8()?,
            flags: r.u8()?,
            rotation: r.floats()?,
            translation: r.floats()?,
        });
    }
    let skeleton = Skeleton {
        tag: *b"bake",
        record_offset: 0,
        header_word: 0,
        bones,
        opaque_tail_len: 0,
    };
    let parts = read_parts(r)?;
    let n = r.count(clip_bound, 14)?;
    if !allowed_counts.contains(&n) {
        return Err("bundle motion count does not match version".into());
    }
    let mut clips = Vec::with_capacity(n);
    for _ in 0..n {
        let clip = read_clip(r, nb, &clips)?;
        clips.push(clip);
    }
    let images = read_images(r)?;
    Ok(AnimatedCharacter {
        binding: Default::default(),
        skeleton,
        parts,
        clips,
        images,
        alternate_surface: None,
        original: None,
    })
}

impl ExplorationBundle {
    /// Selection hint only: full reading validates the contents before publication.
    pub fn zone_hint(path: &Path) -> Result<u64> {
        let mut bytes = [0; 20];
        File::open(path)
            .and_then(|mut f| f.read_exact(&mut bytes))
            .map_err(|e| format!("Read bundle identity: {e}"))?;
        if &bytes[..8] != MAGIC
            || !(1..=MAX_VERSION).contains(&u32::from_le_bytes(bytes[8..12].try_into().unwrap()))
        {
            return Err("Unsupported bundle identity header".into());
        }
        Ok(u64::from_le_bytes(bytes[12..20].try_into().unwrap()))
    }
    fn body(&self) -> Result<Vec<u8>> {
        self.validate()?;
        let version = self.version();
        let mut w = Writer(Vec::new());
        w.count(self.terrain.vertices.len());
        w.count(self.terrain.indices.len());
        for v in &self.terrain.vertices {
            w.floats(&v.position);
            w.floats(&v.normal);
            w.floats(&v.color);
        }
        for i in &self.terrain.indices {
            w.u32(*i);
        }
        w.count(self.font.len());
        w.raw(&self.font);
        let c = &self.character;
        write_actor(&mut w, c, &hume_tags(c))?;
        w.u8(u8::from(self.visual.is_some()));
        if let Some((mesh, surface)) = &self.visual {
            write_visual(&mut w, mesh, surface, version);
        }
        w.u8(u8::from(self.music.is_some()));
        if let Some(music) = &self.music {
            w.u32(music.rate);
            w.u16(music.channels);
            w.u32(music.loop_start.map_or(u32::MAX, |f| f as u32));
            w.count(music.samples.len());
            for sample in &music.samples {
                w.raw(&sample.to_le_bytes());
            }
        }
        if version >= 6 {
            let vertices = c.alternate_surface.as_deref().unwrap_or(&[]);
            w.count(vertices.len());
            for vertex in vertices {
                w.floats(&vertex.uv);
                w.u32(vertex.layer);
                w.floats(&[vertex.alpha_cutoff]);
                w.u32(vertex.alpha_mode.encoded());
            }
        }
        if version >= 7 {
            w.u8(u8::from(self.creature.is_some()));
            if let Some(creature) = &self.creature {
                write_actor(
                    &mut w,
                    &creature.character,
                    &[*b"idl0", *b"run0", *b"at00", *b"ded0"],
                )?;
            }
        }
        if version >= 8 {
            w.u8(u8::from(self.sky.is_some()));
            if let Some(sky) = &self.sky {
                write_sky(&mut w, sky);
            }
        }
        if version >= 9 {
            w.count(self.water.len());
            for water in &self.water {
                write_water(&mut w, water);
            }
        }
        if version >= 10 {
            w.count(self.world_effects.len());
            for layer in &self.world_effects {
                write_world_effect(&mut w, layer, version);
            }
        }
        if version >= 13 {
            w.u8(u8::from(self.cure_visuals.is_some()));
        }
        if let Some(cure) = &self.cure_visuals {
            write_world_effect(&mut w, &cure.casting, 12);
            write_world_effect(&mut w, &cure.healing, 12);
        }
        if version >= 14 {
            // V13 always carried Stone; V14 makes it optional with a marker.
            w.u8(u8::from(self.stone_visuals.is_some()));
        }
        if let Some(stone) = &self.stone_visuals {
            write_world_effect(&mut w, &stone.casting, 13);
            write_world_effect(&mut w, &stone.impact, 13);
        }
        if !size_admitted(HEADER + w.0.len()) {
            return Err("bundle exceeds size limit".into());
        }
        Ok(w.0)
    }
    fn validate(&self) -> Result<()> {
        if let Some(stone) = &self.stone_visuals {
            stone.validate()?;
            for layer in [&stone.casting, &stone.impact] {
                validate_visual(&layer.mesh, &layer.surface)?;
            }
        }
        if let Some(cure) = &self.cure_visuals {
            cure.validate()?;
            for layer in [&cure.casting, &cure.healing] {
                validate_visual(&layer.mesh, &layer.surface)?;
            }
        }
        if self.world_effects.len() > engine::world_effect::MAX_LAYERS {
            return Err("too many world effect layers".into());
        }
        // Spell visuals keep their frozen V12/V13 encodings.
        if self
            .cure_visuals
            .iter()
            .flat_map(|c| [&c.casting, &c.healing])
            .chain(
                self.stone_visuals
                    .iter()
                    .flat_map(|s| [&s.casting, &s.impact]),
            )
            .any(|layer| layer.needs_extension())
        {
            return Err("spell visuals cannot use V14 world effect extensions".into());
        }
        for layer in &self.world_effects {
            layer.validate()?;
            validate_visual(&layer.mesh, &layer.surface)?;
        }
        if self.water.len() > engine::water::MAX_LAYERS {
            return Err("too many water layers".into());
        }
        for water in &self.water {
            water.validate()?;
            validate_visual(&water.mesh, &water.surface)?;
        }
        if let Some(sky) = &self.sky {
            sky.validate()?;
            validate_visual(&sky.mesh, &sky.surface)?;
        }
        if let Some(creature) = &self.creature {
            creature
                .validate()
                .map_err(|e| format!("invalid baked creature: {e}"))?;
        }
        if let Some(music) = &self.music {
            music.validate().map_err(|e| e.to_string())?;
        }
        if self.terrain.vertices.len() > 8_000_000
            || self.terrain.indices.len() > 24_000_000
            || self.terrain.is_empty()
            || !self.terrain.indices.len().is_multiple_of(3)
            || self
                .terrain
                .indices
                .iter()
                .any(|i| *i as usize >= self.terrain.vertices.len())
            || self.terrain.vertices.iter().any(|v| {
                v.position
                    .iter()
                    .chain(&v.normal)
                    .chain(&v.color)
                    .any(|f| !f.is_finite())
            })
        {
            return Err("invalid baked terrain".into());
        }
        if self.font.is_empty() || self.font.len() > 16 * 1024 * 1024 {
            return Err("invalid bundled font size".into());
        }
        if let Some((mesh, surface)) = &self.visual {
            validate_visual(mesh, surface)?;
        }
        let c = &self.character;
        if c.skeleton.bones.is_empty()
            || c.skeleton.bones.len() > 256
            || c.parts.is_empty()
            || c.parts.len() > 64
            || c.images.len() > 256
            || c.parts.iter().any(|p| {
                p.vertices.is_empty()
                    || p.vertices.len() > 65536
                    || p.faces.is_empty()
                    || p.faces.len() > 1_000_000
                    || p.bone_palette.len() > 256
            })
        {
            return Err("invalid baked character counts".into());
        }
        if c.parts.iter().flat_map(|p| &p.vertices).any(|v| {
            !(1..=2).contains(&v.influence_count)
                || v.weights
                    .iter()
                    .any(|w| !w.is_finite() || !(0.0..=1.0).contains(w))
                || (v.weights.iter().sum::<f32>() - 1.).abs() > 0.0001
                || v.positions
                    .iter()
                    .flatten()
                    .chain(v.normals.iter().flatten())
                    .any(|f| !f.is_finite())
        }) {
            return Err("invalid baked skin values".into());
        }
        for state in [Locomotion::Idle, Locomotion::Walk, Locomotion::Run] {
            c.mesh(state, 0.).map_err(|e| e.to_string())?;
        }
        let mut tags = BASE_TAGS.to_vec();
        if c.has_body_states() {
            tags.extend(BODY_TAGS);
            for state in [Locomotion::Rest, Locomotion::Downed] {
                c.mesh(state, 0.).map_err(|e| e.to_string())?;
                c.mesh(state, c.period(state).map_err(|e| e.to_string())?)
                    .map_err(|e| e.to_string())?;
            }
        }
        for tag in tags {
            let clip = c
                .clips
                .iter()
                .find(|m| m.tag == tag)
                .ok_or("missing locomotion clip")?;
            if clip.frame_count == 0
                || clip.frame_count > 4096
                || clip.bones.is_empty()
                || clip.bones.len() > 256
            {
                return Err("invalid baked motion counts".into());
            }
            if !clip.timing.is_finite()
                || clip.timing <= 0.
                || clip
                    .bones
                    .iter()
                    .flat_map(|b| b.rotation.iter().chain(&b.translation).chain(&b.scale))
                    .any(|t| {
                        !t.constant.is_finite()
                            || t.samples.iter().any(|v| !v.is_finite())
                            || (!t.samples.is_empty()
                                && t.samples.len() != usize::from(clip.frame_count))
                            || (t.reference == 0x80000000 && !t.samples.is_empty())
                    })
            {
                return Err("invalid baked motion values".into());
            }
            for frame in 0..clip.frame_count {
                crate::character::sample_pose(&c.skeleton, &[clip], f32::from(frame))
                    .map_err(|e| e.to_string())?;
            }
        }
        let surface = c.surface().map_err(|e| e.to_string())?;
        if c.alternate_surface.is_some() {
            let alternate = c
                .surface_for_head(crate::character::HumeHead::Alternate)
                .map_err(|e| e.to_string())?;
            validate_visual(
                &c.mesh(Locomotion::Idle, 0.).map_err(|e| e.to_string())?,
                &alternate,
            )?;
            if alternate.vertices.iter().any(|v| {
                v.alpha_mode != engine::surface::AlphaMode::OPAQUE || v.alpha_cutoff != 0.5
            }) {
                return Err("invalid alternate character material".into());
            }
        }
        if surface.vertices.iter().any(|v| {
            v.uv.iter()
                .any(|f| !f.is_finite() || !(0.0..=1.0).contains(f))
        }) || surface.images.iter().any(|i| {
            i.width == 0
                || i.height == 0
                || i.pixels.len() > 64 * 1024 * 1024
                || u64::from(i.width) * u64::from(i.height) * 4 != i.pixels.len() as u64
        }) {
            return Err("invalid baked surface".into());
        }
        Ok(())
    }
    fn version(&self) -> u32 {
        // V14 only when a layer opts in; every older bundle keeps its version.
        // re867: V15 only for a visual with vertex alpha.
        if self.visual.as_ref().is_some_and(|(_, s)| feathered(s)) {
            15
        } else if self.world_effects.iter().any(|l| l.needs_extension()) {
            14
        } else if self.stone_visuals.is_some() {
            13
        } else if self.cure_visuals.is_some() {
            12
        } else if self
            .world_effects
            .iter()
            .any(|layer| layer.billboard.is_some())
        {
            11
        } else if !self.world_effects.is_empty() {
            10
        } else if !self.water.is_empty() {
            9
        } else if self.sky.is_some() {
            8
        } else if self.creature.is_some() {
            7
        } else if self.character.alternate_surface.is_some() {
            6
        } else if self.visual.as_ref().is_some_and(|(_, surface)| {
            surface
                .vertices
                .iter()
                .any(|v| v.alpha_mode == engine::surface::AlphaMode::BLEND)
        }) {
            5
        } else if self.character.has_body_states() {
            4
        } else {
            3
        }
    }
    /// Exclusive authoring of one selected creature while checking the entire
    /// canonical remainder, including character clips and all world layers.
    pub fn write_creature_upgrade(
        mut self,
        creature: crate::creature::Creature,
        path: &Path,
        replace_existing: bool,
    ) -> Result<()> {
        if self.creature.is_some() && !replace_existing {
            return Err("Cache already has a creature; refuse replacement".into());
        }
        let identity = creature.identity()?;
        self.creature = Some(creature);
        self.write(path)?;
        let mut checked = Self::read(path)?;
        if checked.zone != self.zone
            || checked
                .creature
                .as_ref()
                .ok_or("Creature missing after upgrade")?
                .identity()?
                != identity
        {
            return Err("Creature upgrade identity mismatch".into());
        }
        self.creature = None;
        checked.creature = None;
        if checked.body()? != self.body()? {
            return Err("Creature upgrade changed unrelated cached content".into());
        }
        Ok(())
    }
    /// The exact bytes [`Self::write`] stores (header and body).
    pub fn encode(&self) -> Result<Vec<u8>> {
        let body = self.body()?;
        let mut header = Vec::from(MAGIC.as_slice());
        header.extend(self.version().to_le_bytes());
        header.extend(self.zone.to_le_bytes());
        header.extend((body.len() as u64).to_le_bytes());
        let check = hash(&header).wrapping_add(hash(&body));
        header.extend(check.to_le_bytes());
        header.extend(body);
        Ok(header)
    }
    /// Decode bundle bytes as [`Self::read`] does.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        Self::decode(bytes)
    }
    /// Format version this bundle encodes at: the lowest that holds its content.
    pub fn format_version(&self) -> u32 {
        self.version()
    }
    pub fn write(&self, path: &Path) -> Result<()> {
        let bytes = self.encode()?;
        let name = path
            .file_name()
            .ok_or("bundle needs a filename")?
            .to_string_lossy();
        let temp = path.with_file_name(format!(
            ".{name}.{}-{}.tmp",
            std::process::id(),
            TEMP.fetch_add(1, Ordering::Relaxed)
        ));
        // Exclusive output creation protects an existing cache or DAT from overwrite.
        let result = (|| -> std::io::Result<()> {
            let mut f = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&temp)?;
            f.write_all(&bytes)?;
            f.sync_all()?;
            fs::hard_link(&temp, path)?;
            Ok(())
        })();
        let _ = fs::remove_file(&temp);
        result.map_err(|e| format!("write bundle {}: {e}", path.display()))
    }
    pub fn read(path: &Path) -> Result<Self> {
        let f = File::open(path).map_err(|e| format!("read bundle {}: {e}", path.display()))?;
        // re850: one allocation of the file's size (no doubling growth past
        // it while a zone loads); an oversized file is still refused below.
        let len = f
            .metadata()
            .map_or(0, |m| m.len())
            .min(MAX_BYTES as u64 + 1);
        let mut bytes = Vec::with_capacity(len as usize);
        f.take(MAX_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        Self::decode(&bytes)
    }
    fn decode(bytes: &[u8]) -> Result<Self> {
        if !size_admitted(bytes.len()) || &bytes[..8] != MAGIC {
            return Err("invalid bundle header/size".into());
        }
        let version = u32::from_le_bytes(bytes[8..12].try_into().unwrap());
        if !(1..=MAX_VERSION).contains(&version) {
            return Err("unsupported bundle version".into());
        }
        let zone = u64::from_le_bytes(bytes[12..20].try_into().unwrap());
        let len = u64::from_le_bytes(bytes[20..28].try_into().unwrap());
        let check = u64::from_le_bytes(bytes[28..36].try_into().unwrap());
        if len != (bytes.len() - HEADER) as u64
            || check != hash(&bytes[..28]).wrapping_add(hash(&bytes[HEADER..]))
        {
            return Err("bundle length/checksum mismatch".into());
        }
        Self::decode_body_version(zone, &bytes[HEADER..], version)
    }
    #[cfg(test)]
    fn decode_body(zone: u64, bytes: &[u8]) -> Result<Self> {
        Self::decode_body_version(zone, bytes, 3)
    }
    fn decode_body_version(zone: u64, bytes: &[u8], version: u32) -> Result<Self> {
        let mut r = Reader { bytes, at: 0 };
        let nv = r.count(8_000_000, 36)?;
        let ni = r.count(24_000_000, 4)?;
        let mut terrain = MeshData {
            vertices: Vec::with_capacity(nv),
            indices: Vec::with_capacity(ni),
        };
        for _ in 0..nv {
            terrain
                .vertices
                .push(MeshVertex::new(r.floats()?, r.floats()?, r.floats()?));
        }
        for _ in 0..ni {
            terrain.indices.push(r.u32()?);
        }
        let nf = r.count(16 * 1024 * 1024, 1)?;
        let font = r.raw(nf)?.to_vec();
        let allowed = if version < 4 {
            &[6][..]
        } else if version == 4 {
            &[10][..]
        } else {
            &[6, 10][..]
        };
        let mut character = read_actor(&mut r, allowed)?;
        let clips = &character.clips;
        if (version == 4 || (version >= 5 && clips.len() == 10))
            && !BODY_TAGS
                .iter()
                .all(|tag| clips.iter().any(|c| c.tag == *tag))
        {
            return Err("bundle v4 missing body-state clips".into());
        }
        let visual = if version == 1 {
            None
        } else {
            match r.u8()? {
                0 => None,
                1 => Some(read_visual(&mut r, version, 8_000_000, 24_000_000)?),
                _ => return Err("invalid visual marker".into()),
            }
        };
        let music = if version < 3 {
            None
        } else {
            match r.u8()? {
                0 => None,
                1 => {
                    let rate = r.u32()?;
                    let channels = r.u16()?;
                    let loop_frame = r.u32()?;
                    let loop_start = (loop_frame != u32::MAX).then_some(loop_frame as usize);
                    let count = r.count(64 * 1024 * 1024, 2)?;
                    formats::bgw::validate_pcm(rate, channels, loop_start, count)
                        .map_err(|e| e.to_string())?;
                    let mut samples = Vec::with_capacity(count);
                    for _ in 0..count {
                        samples.push(i16::from_le_bytes(r.array()?));
                    }
                    Some(formats::bgw::Music {
                        rate,
                        channels,
                        loop_start,
                        samples,
                    })
                }
                _ => return Err("invalid music marker".into()),
            }
        };
        let alternate_surface = if version >= 6 {
            let count = r.count(8_000_000, 20)?;
            if count == 0 && version == 6 {
                return Err("missing alternate appearance".into());
            }
            let mut vertices = Vec::with_capacity(count);
            for _ in 0..count {
                vertices.push(SurfaceVertex {
                    uv: r.floats()?,
                    layer: r.u32()?,
                    alpha_cutoff: r.floats::<1>()?[0],
                    alpha_mode: engine::surface::AlphaMode::decode(r.u32()?)
                        .ok_or("invalid alternate material mode")?,
                    opacity: 1.,
                });
            }
            (!vertices.is_empty()).then_some(vertices)
        } else {
            None
        };
        character.alternate_surface = alternate_surface;
        let creature = if version >= 7 {
            match r.u8()? {
                0 => None,
                1 => Some(crate::creature::Creature {
                    character: read_actor(&mut r, &[4])?,
                }),
                _ => return Err("invalid creature marker".into()),
            }
        } else {
            None
        };
        let sky = if version >= 8 {
            match r.u8()? {
                1 => Some(read_sky(&mut r)?),
                0 if version >= 9 => None,
                _ => return Err("missing/invalid sky marker".into()),
            }
        } else {
            None
        };
        let water = if version >= 9 {
            let count = r.count(engine::water::MAX_LAYERS, 1)?;
            if count == 0 && version == 9 {
                return Err("missing water layers".into());
            }
            (0..count)
                .map(|_| read_water(&mut r))
                .collect::<Result<Vec<_>>>()?
        } else {
            Vec::new()
        };
        let world_effects = if version >= 10 {
            let count = r.count(engine::world_effect::MAX_LAYERS, 1)?;
            if count == 0 && version <= 11 {
                return Err("missing world effect layers".into());
            }
            (0..count)
                .map(|_| read_world_effect(&mut r, version))
                .collect::<Result<Vec<_>>>()?
        } else {
            Vec::new()
        };
        if version == 11 && world_effects.iter().all(|layer| layer.billboard.is_none()) {
            return Err("missing billboard layers".into());
        }
        if version == 14 && !world_effects.iter().any(|layer| layer.needs_extension()) {
            return Err("missing V14 world effect extension layers".into());
        }
        let has_cure = match version {
            13..=15 => match r.u8()? {
                0 => false,
                1 => true,
                _ => return Err("invalid Cure marker".into()),
            },
            12 => true,
            _ => false,
        };
        let cure_visuals = if has_cure {
            Some(engine::spell_effect::CureVisuals {
                casting: read_world_effect(&mut r, 12)?,
                healing: read_world_effect(&mut r, 12)?,
            })
        } else {
            None
        };
        let has_stone = match version {
            14 | 15 => match r.u8()? {
                0 => false,
                1 => true,
                _ => return Err("invalid Stone marker".into()),
            },
            13 => true,
            _ => false,
        };
        let stone_visuals = if has_stone {
            Some(engine::spell_effect::StoneVisuals {
                casting: read_world_effect(&mut r, 13)?,
                impact: read_world_effect(&mut r, 13)?,
            })
        } else {
            None
        };
        if r.at != bytes.len() {
            return Err("trailing bundle data".into());
        }
        let out = Self {
            zone,
            terrain,
            visual,
            character,
            creature,
            sky,
            water,
            world_effects,
            cure_visuals,
            stone_visuals,
            font,
            music,
        };
        out.validate()?;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The writer's and the reader's size bound admits the Grand Palace of
    /// Hu'Xzoi as baked now (540,460,313 bytes: v135's 533,236,192 plus V15's
    /// opacity byte for each of its 7,224,114 visual vertices), which the old
    /// 512 MiB bound refused, and still refuses a file past the bound.
    #[test]
    fn the_size_bound_admits_huxzoi_at_v15() {
        assert!(!size_admitted(HEADER - 1));
        assert!(size_admitted(HEADER));
        assert!(size_admitted(540_460_313));
        assert!(size_admitted(MAX_BYTES));
        assert!(!size_admitted(MAX_BYTES + 1));
    }
    #[test]
    fn off_hand_swings_lead_the_armory_only_when_cached() {
        use crate::original_armory::tests;
        let mut w = Writer(Vec::new());
        write_armory(&mut w, &tests::extended_sample());
        let without = w.0;
        assert_ne!(&without[..8], ARMORY_OFF_HAND_MARKER);
        let mut armory = tests::off_hand_sample();
        armory.back_moves = crate::original_armory::BACK_TAGS
            .iter()
            .map(tests::clip)
            .collect();
        let mut w = Writer(Vec::new());
        write_armory(&mut w, &armory);
        let bytes = w.0;
        assert_eq!(&bytes[..8], ARMORY_OFF_HAND_MARKER);
        let mut r = Reader {
            bytes: &bytes,
            at: 0,
        };
        assert_eq!(read_armory(&mut r, 4).unwrap(), armory);
        assert_eq!(r.at, bytes.len());
        // An empty section, or one naming a bank the armory lacks, is refused.
        for patch in [(8, 0u32), (12, 3)] {
            let mut broken = bytes.clone();
            if patch.0 == 8 {
                broken[8..12].copy_from_slice(&patch.1.to_le_bytes());
            } else {
                broken[12] = patch.1 as u8;
            }
            assert!(read_armory(
                &mut Reader {
                    bytes: &broken,
                    at: 0
                },
                4
            )
            .is_err());
        }
    }
    #[test]
    fn back_step_clips_lead_the_armory_only_when_cached() {
        use crate::original_armory::{tests, BACK_TAGS};
        for mut armory in [tests::sample(), tests::staged_sample()] {
            let mut w = Writer(Vec::new());
            write_armory(&mut w, &armory);
            let without = w.0;
            assert_ne!(&without[..8], ARMORY_BACK_MARKER);
            armory.back_moves = BACK_TAGS.iter().map(tests::clip).collect();
            let mut w = Writer(Vec::new());
            write_armory(&mut w, &armory);
            let bytes = w.0;
            assert_eq!(&bytes[..8], ARMORY_BACK_MARKER);
            assert!(bytes.ends_with(&without));
            let mut r = Reader {
                bytes: &bytes,
                at: 0,
            };
            assert_eq!(read_armory(&mut r, 4).unwrap(), armory);
            assert_eq!(r.at, bytes.len());
            // An empty or repeated back step section is refused.
            let mut empty = ARMORY_BACK_MARKER.to_vec();
            empty.extend(0u32.to_le_bytes());
            empty.extend(&without);
            assert!(read_armory(
                &mut Reader {
                    bytes: &empty,
                    at: 0
                },
                4
            )
            .is_err());
            let mut twice = bytes[..bytes.len() - without.len()].to_vec();
            twice.extend(&bytes);
            assert!(read_armory(
                &mut Reader {
                    bytes: &twice,
                    at: 0
                },
                4
            )
            .is_err());
        }
    }
    #[test]
    fn side_step_clips_follow_the_back_step_only_when_cached() {
        use crate::original_armory::{tests, BACK_TAGS, SIDE_TAGS};
        let read = |bytes: &[u8]| read_armory(&mut Reader { bytes, at: 0 }, 4);
        let mut armory = tests::staged_sample();
        armory.back_moves = BACK_TAGS.iter().map(tests::clip).collect();
        let mut w = Writer(Vec::new());
        write_armory(&mut w, &armory);
        let without = w.0;
        assert!(!without.windows(8).any(|m| m == ARMORY_SIDE_MARKER));
        armory.side_moves = SIDE_TAGS.iter().map(tests::clip).collect();
        let mut w = Writer(Vec::new());
        write_armory(&mut w, &armory);
        let bytes = w.0;
        assert_eq!(&bytes[..8], ARMORY_BACK_MARKER);
        let mut r = Reader {
            bytes: &bytes,
            at: 0,
        };
        assert_eq!(read_armory(&mut r, 4).unwrap(), armory);
        assert_eq!(r.at, bytes.len());
        // The side steps alone (no back step) round-trip too.
        let mut alone = armory.clone();
        alone.back_moves.clear();
        let mut w = Writer(Vec::new());
        write_armory(&mut w, &alone);
        assert_eq!(&w.0[..8], ARMORY_SIDE_MARKER);
        assert_eq!(read(&w.0).unwrap(), alone);
        // Out of order (side before back), empty or repeated: refused.
        let back_len = bytes
            .windows(8)
            .position(|m| m == ARMORY_SIDE_MARKER)
            .unwrap();
        let side_len = bytes.len() - back_len - (without.len() - back_len);
        let side = &bytes[back_len..back_len + side_len];
        let mut swapped = side.to_vec();
        swapped.extend(&bytes[..back_len]);
        swapped.extend(&without[back_len..]);
        assert!(read(&swapped).is_err());
        let mut empty = bytes[..back_len].to_vec();
        empty.extend(ARMORY_SIDE_MARKER);
        empty.extend(0u32.to_le_bytes());
        empty.extend(&without[back_len..]);
        assert!(read(&empty).is_err());
        let mut twice = bytes[..back_len + side_len].to_vec();
        twice.extend(&bytes[back_len..]);
        assert!(read(&twice).is_err());
    }
    #[test]
    fn armory_extension_round_trips_canonically_and_rejects_damage() {
        let armory = crate::original_armory::tests::sample();
        let mut w = Writer(Vec::new());
        write_armory(&mut w, &armory);
        let bytes = w.0;
        let mut r = Reader {
            bytes: &bytes,
            at: 0,
        };
        assert_eq!(read_armory(&mut r, 4).unwrap(), armory);
        assert_eq!(r.at, bytes.len());
        for n in 0..bytes.len() {
            let mut r = Reader {
                bytes: &bytes[..n],
                at: 0,
            };
            assert!(read_armory(&mut r, 4).is_err());
        }
        let mut damaged = bytes.clone();
        damaged[0] ^= 1;
        assert!(read_armory(
            &mut Reader {
                bytes: &damaged,
                at: 0
            },
            4
        )
        .is_err());
        assert!(read_armory(
            &mut Reader {
                bytes: &bytes,
                at: 0
            },
            2
        )
        .is_err()); // The first format is unchanged; ranged models or shield clips take
                    // the second, and a relabelled marker is refused.
        assert_eq!(&bytes[..8], ARMORY_MARKER);
        let extended = crate::original_armory::tests::extended_sample();
        let mut w = Writer(Vec::new());
        write_armory(&mut w, &extended);
        let mut bytes = w.0;
        assert_eq!(&bytes[..8], ARMORY_MARKER_2);
        let mut r = Reader {
            bytes: &bytes,
            at: 0,
        };
        assert_eq!(read_armory(&mut r, 4).unwrap(), extended);
        assert_eq!(r.at, bytes.len());
        bytes[..8].copy_from_slice(ARMORY_MARKER);
        assert!(read_armory(
            &mut Reader {
                bytes: &bytes,
                at: 0
            },
            4
        )
        .is_err());
        // Ranged routines take the third format; any truncation or a
        // relabelled marker is refused.
        let ranged = crate::original_armory::tests::ranged_sample();
        let mut w = Writer(Vec::new());
        write_armory(&mut w, &ranged);
        let mut bytes = w.0;
        assert_eq!(&bytes[..8], ARMORY_MARKER_3);
        let mut r = Reader {
            bytes: &bytes,
            at: 0,
        };
        assert_eq!(read_armory(&mut r, 4).unwrap(), ranged);
        assert_eq!(r.at, bytes.len());
        for n in 0..bytes.len() {
            let mut r = Reader {
                bytes: &bytes[..n],
                at: 0,
            };
            assert!(read_armory(&mut r, 4).is_err());
        }
        bytes[..8].copy_from_slice(ARMORY_MARKER_2);
        let mut r = Reader {
            bytes: &bytes,
            at: 0,
        };
        let relabelled = read_armory(&mut r, 4);
        assert!(relabelled.is_err() || r.at != bytes.len());
        // Stage S3o: the body-state routines take the fifth format.
        let staged = crate::original_armory::tests::staged_sample();
        let mut w = Writer(Vec::new());
        write_armory(&mut w, &staged);
        let mut bytes = w.0;
        assert_eq!(&bytes[..8], ARMORY_MARKER_5);
        let mut r = Reader {
            bytes: &bytes,
            at: 0,
        };
        assert_eq!(read_armory(&mut r, 4).unwrap(), staged);
        assert_eq!(r.at, bytes.len());
        for n in (0..bytes.len()).step_by(7) {
            let mut r = Reader {
                bytes: &bytes[..n],
                at: 0,
            };
            assert!(read_armory(&mut r, 4).is_err());
        }
        bytes[..8].copy_from_slice(ARMORY_MARKER_4);
        let mut r = Reader {
            bytes: &bytes,
            at: 0,
        };
        let relabelled = read_armory(&mut r, 4);
        assert!(relabelled.is_err() || r.at != bytes.len());
        // Stage S3p/S3q: the emotes take the sixth format, their sounds the
        // seventh; the sixth still reads (no cues), a relabelled marker or
        // any truncation is refused.
        // Stage S3s: the routine sounds take the ninth.
        for (voiced, routed, sounded, marker) in [
            (false, false, false, ARMORY_MARKER_6),
            (true, false, false, ARMORY_MARKER_7),
            (true, true, false, ARMORY_MARKER_8),
            (true, true, true, ARMORY_MARKER_9),
        ] {
            let mut armory = crate::original_armory::tests::staged_sample();
            let mut emotes = crate::original_emote::tests::sample(voiced);
            if routed {
                emotes.routines = Some(crate::original_emote::tests::sample_routines());
            }
            if sounded {
                emotes = crate::original_emote::tests::sample_sounded();
            }
            armory.emotes = Some(emotes.into());
            let mut w = Writer(Vec::new());
            write_armory(&mut w, &armory);
            let mut bytes = w.0;
            assert_eq!(&bytes[..8], marker);
            let mut r = Reader {
                bytes: &bytes,
                at: 0,
            };
            let read = read_armory(&mut r, 4).unwrap();
            assert_eq!(read, armory);
            assert_eq!(
                (read.voiced(), read.routed(), read.sounded()),
                (voiced, routed, sounded)
            );
            assert_eq!(r.at, bytes.len());
            for n in (0..bytes.len()).step_by(11) {
                let mut r = Reader {
                    bytes: &bytes[..n],
                    at: 0,
                };
                assert!(read_armory(&mut r, 4).is_err());
            }
            bytes[..8].copy_from_slice(match (voiced, routed) {
                (_, true) if sounded => ARMORY_MARKER_8,
                (_, true) => ARMORY_MARKER_9,
                (true, false) => ARMORY_MARKER_8,
                _ => ARMORY_MARKER_7,
            });
            let mut r = Reader {
                bytes: &bytes,
                at: 0,
            };
            let relabelled = read_armory(&mut r, 4);
            assert!(relabelled.is_err() || r.at != bytes.len());
        }
    }
    /// A mono PCM16 `.spw` image of `id` (two samples).
    fn pcm16_wave(id: u32) -> Vec<u8> {
        let mut b = vec![0u8; formats::sewave::HEADER_SIZE];
        b[..8].copy_from_slice(formats::sewave::SEWAVE_MAGIC);
        for (at, v) in [
            (0x08, 0x34u32),
            (0x0C, 1),
            (0x10, id),
            (0x14, 2),
            (0x18, u32::MAX),
            (0x1C, 48000),
            (0x24, 0x30),
        ] {
            b[at..at + 4].copy_from_slice(&v.to_le_bytes());
        }
        b[0x2A] = 1;
        b[0x2B] = 16;
        b.extend([1, 0, 0xFF, 0xFF]);
        b
    }
    #[test]
    fn s3t_decoded_waves_take_the_tenth_armory_format() {
        use crate::original_emote::Cue;
        use world_core::emote::Kind;
        // The Scholar plays an ATRAC3 wave decoded at bake.
        let decoded = || {
            let mut emotes = crate::original_emote::tests::sample_sounded();
            let waves = emotes.waves.as_mut().unwrap();
            waves.push(crate::original_emote::Wave {
                id: 41014,
                bytes: pcm16_wave(41014),
                decoded: Some([7; 32]),
            });
            let r = emotes
                .routines
                .as_mut()
                .unwrap()
                .iter_mut()
                .find(|r| r.kind == Kind::JobScholar as u32)
                .unwrap();
            let at = r.cues.last().unwrap().at;
            r.cues.push(Cue {
                at,
                name: *b"1014",
                wave: 41014,
                until: None,
            });
            emotes
        };
        let encode = |emotes: crate::original_emote::Emotes| {
            let mut armory = crate::original_armory::tests::staged_sample();
            armory.emotes = Some(emotes.into());
            let mut w = Writer(Vec::new());
            write_armory(&mut w, &armory);
            (armory, w.0)
        };
        let read = |bytes: &[u8]| {
            let mut r = Reader { bytes, at: 0 };
            read_armory(&mut r, 4).map(|a| (a, r.at))
        };
        let (armory, bytes) = encode(decoded());
        assert_eq!(&bytes[..8], ARMORY_MARKER_10);
        let (back, at) = read(&bytes).unwrap();
        assert_eq!((back.clone(), at), (armory, bytes.len()));
        assert!(back.decoded() && back.sounded());
        let wave = back.emotes().unwrap().wave(41014).unwrap();
        assert_eq!(wave.decoded_source(), Some(&[7; 32]));
        assert_eq!(wave.pcm().unwrap().samples, [1, -1]);
        for n in (0..bytes.len()).step_by(13).chain([bytes.len() - 1]) {
            assert!(read(&bytes[..n]).is_err(), "prefix {n}");
        }
        // Relabelled ninth: the decoded wave reads as an owned one, which
        // an ATRAC3 id may not be; the records are left over.
        let mut bad = bytes.clone();
        bad[..8].copy_from_slice(ARMORY_MARKER_9);
        assert!(read(&bad).map_or(true, |(_, at)| at != bad.len()));
        // The provenance note is closed.
        let note = crate::external_decode::DECODED_NOTE.as_bytes();
        let at = bytes.len() - note.len();
        assert_eq!(&bytes[at..], note);
        let mut bad = bytes.clone();
        bad[at] ^= 1;
        assert!(read(&bad).is_err());
        // Without the tool the bake keeps the ninth format: an ATRAC3 cue
        // needs its decoded wave, and a decoded wave a PCM16 image under
        // a listed ATRAC3 id.
        let (_, ninth) = encode(crate::original_emote::tests::sample_sounded());
        assert_eq!(&ninth[..8], ARMORY_MARKER_9);
        let mut emotes = decoded();
        emotes.waves.as_mut().unwrap()[1].decoded = None;
        assert!(emotes.validate(4).is_err());
        let mut emotes = decoded();
        emotes.waves.as_mut().unwrap().pop();
        assert!(emotes.validate(4).is_err());
        let mut emotes = decoded();
        emotes.waves.as_mut().unwrap()[1].bytes = pcm16_wave(41005);
        assert!(emotes.validate(4).is_err());
        let mut emotes = decoded();
        emotes.waves.as_mut().unwrap()[0].decoded = Some([1; 32]);
        assert!(emotes.validate(4).is_err());
        assert!(decoded().validate(4).is_ok());
    }
    #[test]
    fn s3u_routine_effects_take_the_eleventh_armory_format() {
        use crate::original_emote_effect as fx;
        use world_core::emote::Kind;
        let layer = || {
            let mut mesh = MeshData::new();
            mesh.push_triangle(
                [0., 0., 0.],
                [1., 0., 0.],
                [0., -1., 0.],
                [0., 0., 1.],
                [1.; 3],
            );
            engine::world_effect::WorldEffectLayer {
                surface: MeshSurface {
                    repeat: false,
                    vertices: vec![
                        SurfaceVertex {
                            uv: [0.; 2],
                            layer: 0,
                            alpha_cutoff: 0.,
                            alpha_mode: engine::surface::AlphaMode::BLEND,
                            opacity: 1.,
                        };
                        3
                    ],
                    images: vec![RgbaImage {
                        width: 1,
                        height: 1,
                        pixels: vec![255; 4],
                    }],
                },
                opacity: vec![1.; 3],
                tint: [1.; 4],
                blend: engine::world_effect::EffectBlend::Alpha,
                unlit: true,
                fog: true,
                billboard: None,
                animation: Default::default(),
                mesh,
            }
        };
        // The Samurai's banner and the Ninja's vanish.
        let effected = || {
            let mut emotes = crate::original_emote::tests::sample_sounded();
            emotes.models = Some(vec![fx::Model {
                name: *b"fla1",
                layer: layer(),
            }]);
            for r in emotes.routines.as_mut().unwrap() {
                if r.kind == Kind::JobSamurai as u32 {
                    r.effects.props.push(fx::Prop {
                        name: *b"f000",
                        model: 0,
                        start: 10,
                        life: 600,
                        anchor: fx::Anchor {
                            point: 7,
                            mode: 9,
                            bone: 3,
                            offset: [0.05, -0.13, 0.],
                            rotation: [0.; 3],
                        },
                        translation: [0., 0.25, 0.],
                        rotation: [-1.5, 0.1, 1.5],
                        scale: [0.7, 0.5, 1.3],
                        colour: [0x58, 0x58, 0x58, 0],
                        curves: vec![fx::Curve {
                            channel: fx::Channel::Alpha,
                            eased: true,
                            points: vec![[0., 0.], [0.03, 0.5], [1., 0.]],
                        }],
                    });
                }
                if r.kind == Kind::JobNinja as u32 {
                    r.effects.fades = vec![
                        fx::Fade {
                            at: 0,
                            ticks: 0,
                            colour: 0x0080_8080,
                        },
                        fx::Fade {
                            at: 30,
                            ticks: 6,
                            colour: 0x7f80_8080,
                        },
                    ];
                }
            }
            emotes
        };
        let encode = |emotes: crate::original_emote::Emotes| {
            let mut armory = crate::original_armory::tests::staged_sample();
            armory.emotes = Some(emotes.into());
            let mut w = Writer(Vec::new());
            write_armory(&mut w, &armory);
            (armory, w.0)
        };
        let read = |bytes: &[u8]| {
            let mut r = Reader { bytes, at: 0 };
            read_armory(&mut r, 4).map(|a| (a, r.at))
        };
        assert!(effected().validate(4).is_ok());
        let (armory, bytes) = encode(effected());
        assert_eq!(&bytes[..8], ARMORY_MARKER_11);
        let (back, at) = read(&bytes).unwrap();
        assert_eq!((back.clone(), at), (armory, bytes.len()));
        assert!(back.effected() && back.sounded() && !back.decoded());
        let samurai = back.emotes().unwrap().routine(Kind::JobSamurai).unwrap();
        assert_eq!(samurai.effects().props()[0].anchor().point(), 7);
        for n in (0..bytes.len()).step_by(17).chain([bytes.len() - 1]) {
            assert!(read(&bytes[..n]).is_err(), "prefix {n}");
        }
        // Relabelled tenth or ninth: the effect records are left over.
        for marker in [ARMORY_MARKER_10, ARMORY_MARKER_9] {
            let mut bad = bytes.clone();
            bad[..8].copy_from_slice(marker);
            assert!(read(&bad).map_or(true, |(_, at)| at != bad.len()));
        }
        // Effects need their model, a playing kind and a valid anchor; a
        // model needs a prop and the effect layer policy.
        let mut bad = effected();
        bad.models.as_mut().unwrap().clear();
        assert!(bad.validate(4).is_err());
        let mut bad = effected();
        bad.models.as_mut().unwrap()[0].layer.blend = engine::world_effect::EffectBlend::Additive;
        assert!(bad.validate(4).is_err());
        let mut bad = effected();
        for r in bad.routines.as_mut().unwrap() {
            r.effects = Default::default();
        }
        assert!(bad.validate(4).is_err());
        let mut bad = effected();
        let dance = bad
            .routines
            .as_mut()
            .unwrap()
            .iter_mut()
            .find(|r| r.kind == Kind::Dance1 as u32)
            .unwrap();
        dance.effects.fades.push(fx::Fade {
            at: 0,
            ticks: 0,
            colour: 0,
        });
        assert!(bad.validate(4).is_err());
        let mut bad = effected();
        for r in bad.routines.as_mut().unwrap() {
            for p in &mut r.effects.props {
                p.anchor.bone = 4;
            }
        }
        assert!(bad.validate(4).is_err());
        // Without effects the bake keeps the earlier format.
        let (_, ninth) = encode(crate::original_emote::tests::sample_sounded());
        assert_eq!(&ninth[..8], ARMORY_MARKER_9);
    }
    #[test]
    fn s3v_routine_particles_take_the_twelfth_armory_format() {
        use crate::original_emote_particle as px;
        use world_core::emote::Kind;
        let particled = || {
            let mut emotes = crate::original_emote::tests::sample_sounded();
            emotes.models = Some(Vec::new());
            emotes.particles = Some(px::sample_particles());
            for r in emotes.routines.as_mut().unwrap() {
                if r.kind == Kind::JobWarrior as u32 {
                    r.effects.schedule = px::Schedule {
                        launches: vec![px::Launch {
                            at: 1,
                            duration: 600,
                            generator: 0,
                        }],
                        stops: vec![(100, 0)],
                        handoffs: Vec::new(),
                    };
                }
            }
            emotes
        };
        let encode = |emotes: crate::original_emote::Emotes| {
            let mut armory = crate::original_armory::tests::staged_sample();
            armory.emotes = Some(emotes.into());
            let mut w = Writer(Vec::new());
            write_armory(&mut w, &armory);
            (armory, w.0)
        };
        let read = |bytes: &[u8]| {
            let mut r = Reader { bytes, at: 0 };
            read_armory(&mut r, 4).map(|a| (a, r.at))
        };
        assert!(particled().validate(4).is_ok());
        let (armory, bytes) = encode(particled());
        assert_eq!(&bytes[..8], ARMORY_MARKER_12);
        let (back, at) = read(&bytes).unwrap();
        assert_eq!((back.clone(), at), (armory, bytes.len()));
        assert!(back.particled() && back.effected() && back.sounded());
        let warrior = back.emotes().unwrap().routine(Kind::JobWarrior).unwrap();
        assert_eq!(warrior.effects().schedule().launches()[0].duration(), 600);
        for n in (0..bytes.len()).step_by(23).chain([bytes.len() - 1]) {
            assert!(read(&bytes[..n]).is_err(), "prefix {n}");
        }
        // Relabelled eleventh: the particle records are left over.
        let mut bad = bytes.clone();
        bad[..8].copy_from_slice(ARMORY_MARKER_11);
        assert!(read(&bad).map_or(true, |(_, at)| at != bad.len()));
        // A schedule needs its generator inside the world window; a
        // generator its references, a known op and a matching visual.
        let mut bad = particled();
        bad.particles.as_mut().unwrap().generators.clear();
        assert!(bad.validate(4).is_err());
        let mut bad = particled();
        for r in bad.routines.as_mut().unwrap() {
            if r.kind == Kind::JobWarrior as u32 {
                r.effects.schedule.launches[0].at = Kind::JobWarrior.ticks();
            }
        }
        assert!(bad.validate(4).is_err());
        let mut bad = particled();
        bad.particles.as_mut().unwrap().generators[0].ops[1][0].args[1] = 2;
        assert!(bad.validate(4).is_err());
        let mut bad = particled();
        bad.particles.as_mut().unwrap().generators[0].ops[2][0].code = 0x7f;
        assert!(bad.validate(4).is_err());
        let mut bad = particled();
        bad.particles.as_mut().unwrap().generators[0].create.kind = 0x0b;
        assert!(bad.validate(4).is_err());
        let mut bad = particled();
        bad.particles.as_mut().unwrap().generators[0].caster.bone = 4;
        assert!(bad.validate(4).is_err());
        // Particles need the eleventh's effect set (no props, no models).
        let mut bad = particled();
        bad.models = None;
        assert!(bad.validate(4).is_err());
    }
    #[test]
    fn s3w_morph_meshes_size_factors_and_handoffs_take_the_thirteenth_format() {
        use crate::original_emote_particle as px;
        use world_core::emote::Kind;
        let morphed = || {
            let mut emotes = crate::original_emote::tests::sample_sounded();
            emotes.models = Some(Vec::new());
            let mut set = px::sample_particles();
            set.visuals.push(px::sample_morph_visual());
            let mut morph = set.generators[0].clone();
            morph.name = *b"win ";
            morph.create.kind = px::KIND_MORPH;
            morph.visual = Some(1);
            morph.scale_factors = [0.5, 0.25];
            set.generators.push(morph);
            emotes.particles = Some(set);
            for r in emotes.routines.as_mut().unwrap() {
                if r.kind == Kind::JobCorsair as u32 {
                    r.effects.schedule = px::Schedule {
                        launches: vec![px::Launch {
                            at: 20,
                            duration: 120,
                            generator: 0,
                        }],
                        stops: Vec::new(),
                        handoffs: vec![px::Handoff {
                            at: 125,
                            from: 0,
                            to: 1,
                        }],
                    };
                }
            }
            emotes
        };
        let encode = |emotes: crate::original_emote::Emotes| {
            let mut armory = crate::original_armory::tests::staged_sample();
            armory.emotes = Some(emotes.into());
            let mut w = Writer(Vec::new());
            write_armory(&mut w, &armory);
            (armory, w.0)
        };
        let read = |bytes: &[u8]| {
            let mut r = Reader { bytes, at: 0 };
            read_armory(&mut r, 4).map(|a| (a, r.at))
        };
        assert!(morphed().validate(4).is_ok());
        let (armory, bytes) = encode(morphed());
        assert_eq!(&bytes[..8], ARMORY_MARKER_13);
        let (back, at) = read(&bytes).unwrap();
        assert_eq!((back.clone(), at), (armory, bytes.len()));
        assert!(back.morphed() && back.particled() && back.effected());
        let set = back.emotes().unwrap().particles().unwrap();
        assert_eq!(set.visuals()[1].kind(), px::VisualKind::Morph);
        assert_eq!(set.visuals()[1].targets().len(), 2);
        assert_eq!(set.generators()[1].scale_factors(), [0.5, 0.25]);
        let corsair = back.emotes().unwrap().routine(Kind::JobCorsair).unwrap();
        assert_eq!(corsair.effects().schedule().handoffs()[0].at(), 125);
        for n in (0..bytes.len()).step_by(29).chain([bytes.len() - 1]) {
            assert!(read(&bytes[..n]).is_err(), "prefix {n}");
        }
        // Relabelled twelfth: the extra records are left over or misread.
        let mut bad = bytes.clone();
        bad[..8].copy_from_slice(ARMORY_MARKER_12);
        assert!(read(&bad).map_or(true, |(_, at)| at != bad.len()));
        // Each extension alone selects the thirteenth format: hand-offs
        // (the second generator a plain sprite), a size factor, a morph.
        for case in 0..3 {
            let mut one = morphed();
            let set = one.particles.as_mut().unwrap();
            if case != 2 {
                set.visuals.pop();
                let g = &mut set.generators[1];
                g.create.kind = 0x0e;
                g.visual = Some(0);
                g.scale_factors = [0.; 2];
            } else {
                set.generators[1].scale_factors = [0.; 2];
            }
            if case == 1 {
                set.generators[0].scale_factors = [0.5, 0.];
            }
            if case != 0 {
                for r in one.routines.as_mut().unwrap() {
                    r.effects.schedule.handoffs.clear();
                }
            }
            assert!(one.validate(4).is_ok(), "{case}");
            let (_, bytes) = encode(one);
            assert_eq!(&bytes[..8], ARMORY_MARKER_13, "{case}");
        }
        // Without any of them the twelfth stays.
        let mut plain = morphed();
        let set = plain.particles.as_mut().unwrap();
        set.generators.pop();
        set.visuals.pop();
        for r in plain.routines.as_mut().unwrap() {
            r.effects.schedule.handoffs.clear();
        }
        let (_, bytes) = encode(plain);
        assert_eq!(&bytes[..8], ARMORY_MARKER_12);
        // A morph visual needs its targets; a hand-off two generators.
        let mut bad = morphed();
        bad.particles.as_mut().unwrap().visuals[1].targets.clear();
        assert!(bad.validate(4).is_err());
        let mut bad = morphed();
        bad.particles.as_mut().unwrap().visuals[1].targets[0].pop();
        assert!(bad.validate(4).is_err());
        let mut bad = morphed();
        for r in bad.routines.as_mut().unwrap() {
            if r.kind == Kind::JobCorsair as u32 {
                r.effects.schedule.handoffs[0].to = 0;
            }
        }
        assert!(bad.validate(4).is_err());
        let mut bad = morphed();
        bad.particles.as_mut().unwrap().generators[1].scale_factors[0] = f32::NAN;
        assert!(bad.validate(4).is_err());
    }
    fn local_cure() -> engine::spell_effect::CureVisuals {
        use engine::world_effect::{Billboard, BillboardMode, EffectBlend, WorldEffectLayer};
        let mut mesh = MeshData::new();
        mesh.push_triangle(
            [-1., -1., 0.],
            [1., -1., 0.],
            [0., 1., 0.],
            [0., 0., 1.],
            [1.; 3],
        );
        let layer = WorldEffectLayer {
            mesh,
            surface: MeshSurface {
                repeat: false,
                vertices: vec![
                    SurfaceVertex {
                        uv: [0.5; 2],
                        layer: 0,
                        alpha_cutoff: 0.,
                        alpha_mode: engine::surface::AlphaMode::BLEND,
                        opacity: 1.,
                    };
                    3
                ],
                images: vec![RgbaImage {
                    width: 1,
                    height: 1,
                    pixels: vec![255; 4],
                }],
            },
            opacity: vec![0.5; 3],
            tint: [1.; 4],
            blend: EffectBlend::Additive,
            unlit: true,
            fog: true,
            billboard: Some(Billboard {
                pivot: [0.; 3],
                normal: [0., 0., 1.],
                mode: BillboardMode::Spherical,
            }),
            animation: Default::default(),
        };
        engine::spell_effect::CureVisuals {
            casting: layer.clone(),
            healing: WorldEffectLayer {
                tint: [0.5, 1., 1., 0.75],
                ..layer
            },
        }
    }

    fn local_stone() -> engine::spell_effect::StoneVisuals {
        let cure = local_cure();
        let mut impact = cure.healing;
        impact.billboard = None;
        engine::spell_effect::StoneVisuals {
            casting: cure.casting,
            impact,
        }
    }

    #[test]
    fn stone_v13_roundtrips_with_or_without_cure_and_downgrades_exactly() {
        for with_cure in [false, true] {
            let mut bundle = synthetic();
            if with_cure {
                bundle.cure_visuals = Some(local_cure());
            }
            let previous = bundle.body().unwrap();
            let previous_version = bundle.version();
            let prefix = if with_cure {
                bundle.cure_visuals = None;
                let n = bundle.body().unwrap().len();
                bundle.cure_visuals = Some(local_cure());
                // V3 fixture gains alternate-count, creature, sky, water and effect envelopes.
                n + 14
            } else {
                previous.len() + 14
            };
            bundle.stone_visuals = Some(local_stone());
            assert_eq!(bundle.version(), 13);
            let body = bundle.body().unwrap();
            assert_eq!(
                &body[..previous.len().min(prefix)],
                &previous[..previous.len().min(prefix)]
            );
            assert_eq!(body[prefix], u8::from(with_cure));
            if with_cure {
                assert_eq!(
                    &body[prefix + 1..prefix + 1 + previous.len() - prefix],
                    &previous[prefix..]
                );
            }
            let mut loaded = ExplorationBundle::decode(&encoded(bundle.zone, 13, &body)).unwrap();
            assert_eq!(loaded.stone_visuals, bundle.stone_visuals);
            assert_eq!(loaded.cure_visuals, bundle.cure_visuals);
            loaded.stone_visuals = None;
            assert_eq!(loaded.version(), previous_version);
            assert_eq!(loaded.body().unwrap(), previous);
        }
    }

    #[test]
    fn stone_v13_rejects_missing_truncated_invalid_and_trailing_assets() {
        let mut bundle = synthetic();
        bundle.cure_visuals = Some(local_cure());
        let previous = bundle.body().unwrap();
        bundle.stone_visuals = Some(local_stone());
        let body = bundle.body().unwrap();
        for n in previous.len()..body.len() {
            assert!(ExplorationBundle::decode(&encoded(bundle.zone, 13, &body[..n])).is_err());
        }
        let mut trailing = body.clone();
        trailing.push(0);
        assert!(ExplorationBundle::decode(&encoded(bundle.zone, 13, &trailing)).is_err());
        for mutation in 0..7 {
            let mut stone = local_stone();
            match mutation {
                0 => stone.casting.billboard = None,
                1 => stone.impact.billboard = stone.casting.billboard,
                2 => stone.impact.opacity[0] = f32::NAN,
                3 => stone.impact.mesh.vertices[0].position[0] = f32::INFINITY,
                4 => stone.impact.surface.images[0].pixels.clear(),
                5 => {
                    stone.impact.surface.vertices[0].alpha_mode = engine::surface::AlphaMode::OPAQUE
                }
                _ => stone.casting.billboard.as_mut().unwrap().pivot[0] = 1.,
            }
            bundle.stone_visuals = Some(stone);
            assert!(bundle.body().is_err());
        }
        bundle.stone_visuals = None;
        assert_eq!(bundle.body().unwrap(), previous);
    }
    #[test]
    fn cure_v12_roundtrips_without_world_layers_and_preserves_legacy_writing() {
        let mut bundle = synthetic();
        let old = bundle.body().unwrap();
        let version = bundle.version();
        let before = ExplorationBundle::decode(&encoded(bundle.zone, version, &old)).unwrap();
        assert!(before.cure_visuals.is_none());
        bundle.cure_visuals = Some(local_cure());
        assert_eq!(bundle.version(), 12);
        let body = bundle.body().unwrap();
        let mut loaded = ExplorationBundle::decode(&encoded(bundle.zone, 12, &body)).unwrap();
        assert_eq!(loaded.cure_visuals, bundle.cure_visuals);
        assert_eq!(loaded.terrain, bundle.terrain);
        assert_eq!(loaded.visual, bundle.visual);
        assert!(loaded.world_effects.is_empty() && loaded.water.is_empty() && loaded.sky.is_none());
        loaded.cure_visuals = None;
        assert_eq!(loaded.version(), version);
        assert_eq!(loaded.body().unwrap(), old);
        assert!(ExplorationBundle::decode(&encoded(bundle.zone, 12, &old)).is_err());
    }
    #[test]
    fn cure_v12_preserves_v11_and_rejects_truncated_missing_or_invalid_assets() {
        let mut bundle = synthetic();
        let cure = local_cure();
        bundle.world_effects = vec![cure.casting.clone()];
        let old = bundle.body().unwrap();
        assert_eq!(bundle.version(), 11);
        bundle.cure_visuals = Some(cure.clone());
        let body = bundle.body().unwrap();
        assert_eq!(&body[..old.len()], old);
        let loaded = ExplorationBundle::decode(&encoded(bundle.zone, 12, &body)).unwrap();
        assert_eq!(loaded.world_effects, bundle.world_effects);
        assert_eq!(loaded.cure_visuals, bundle.cure_visuals);
        for length in old.len()..body.len() {
            assert!(ExplorationBundle::decode(&encoded(bundle.zone, 12, &body[..length])).is_err());
        }
        let mut trailing = body.clone();
        trailing.push(0);
        assert!(ExplorationBundle::decode(&encoded(bundle.zone, 12, &trailing)).is_err());
        for count in [0u32, u32::MAX] {
            let mut invalid = body.clone();
            invalid[old.len()..old.len() + 4].copy_from_slice(&count.to_le_bytes());
            assert!(ExplorationBundle::decode(&encoded(bundle.zone, 12, &invalid)).is_err());
        }
        for kind in 0..6 {
            let mut invalid = cure.clone();
            match kind {
                0 => invalid.casting.billboard = None,
                1 => invalid.casting.billboard.as_mut().unwrap().pivot = [1., 0., 0.],
                2 => {
                    invalid.healing.billboard.as_mut().unwrap().mode =
                        engine::world_effect::BillboardMode::Vertical
                }
                3 => invalid.healing.mesh.vertices[0].position[0] = f32::NAN,
                4 => invalid.casting.surface.images[0].pixels.clear(),
                5 => invalid.healing.opacity.clear(),
                _ => unreachable!(),
            }
            bundle.cure_visuals = Some(invalid);
            assert!(bundle.body().is_err());
        }
        bundle.cure_visuals = None;
        assert_eq!(bundle.version(), 11);
        assert_eq!(bundle.body().unwrap(), old);
    }
    #[test]
    fn billboard_v11_preserves_v10_payload_and_rejects_invalid_facing_geometry() {
        use engine::world_effect::{Billboard, BillboardMode, EffectBlend, WorldEffectLayer};
        let mut bundle = synthetic();
        let mut mesh = bundle.terrain.clone();
        for vertex in &mut mesh.vertices {
            vertex.position = [vertex.position[0], vertex.position[2], 0.];
            vertex.normal = [0., 0., 1.];
        }
        let layer = WorldEffectLayer {
            mesh,
            surface: MeshSurface {
                repeat: false,
                vertices: vec![
                    SurfaceVertex {
                        uv: [0.5; 2],
                        layer: 0,
                        alpha_cutoff: 0.,
                        alpha_mode: engine::surface::AlphaMode::BLEND,
                        opacity: 1.,
                    };
                    3
                ],
                images: vec![RgbaImage {
                    width: 1,
                    height: 1,
                    pixels: vec![255; 4],
                }],
            },
            opacity: vec![1.; 3],
            tint: [1.; 4],
            blend: EffectBlend::Alpha,
            unlit: true,
            fog: true,
            billboard: None,
            animation: Default::default(),
        };
        let facing = Billboard {
            pivot: [1., 2., 3.],
            normal: [0., 0., 1.],
            mode: BillboardMode::Vertical,
        };
        bundle.world_effects.push(layer.clone());
        let old = bundle.body().unwrap();
        assert_eq!(bundle.version(), 10);
        bundle.world_effects[0].billboard = Some(facing);
        assert_eq!(bundle.version(), 11);
        let body = bundle.body().unwrap();
        assert_eq!(&body[..old.len()], old);
        assert_eq!(body.len(), old.len() + 26);
        let loaded = ExplorationBundle::decode(&encoded(bundle.zone, 11, &body)).unwrap();
        assert_eq!(loaded.world_effects, bundle.world_effects);
        assert_eq!(loaded.terrain, bundle.terrain);
        assert!(loaded.water.is_empty() && loaded.sky.is_none());
        let mut downgraded = loaded;
        downgraded.world_effects[0].billboard = None;
        assert_eq!(downgraded.version(), 10);
        assert_eq!(downgraded.body().unwrap(), old);
        for length in old.len()..body.len() {
            assert!(ExplorationBundle::decode(&encoded(bundle.zone, 11, &body[..length])).is_err());
        }
        for (offset, value) in [(old.len(), 2), (old.len() + 1, 2), (old.len() + 1, 255)] {
            let mut bad = body.clone();
            bad[offset] = value;
            assert!(ExplorationBundle::decode(&encoded(bundle.zone, 11, &bad)).is_err());
        }
        for (offset, value) in [
            (old.len() + 2, f32::NAN),
            (old.len() + 6, f32::INFINITY),
            (old.len() + 22, 0.),
            (old.len() + 22, 2.),
            (old.len() + 14, f32::NAN),
        ] {
            let mut bad = body.clone();
            bad[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
            assert!(ExplorationBundle::decode(&encoded(bundle.zone, 11, &bad)).is_err());
        }
        let mut bad = old.clone();
        bad.push(0);
        assert!(ExplorationBundle::decode(&encoded(bundle.zone, 11, &bad)).is_err());
        let mut bad = body.clone();
        bad.push(0);
        assert!(ExplorationBundle::decode(&encoded(bundle.zone, 11, &bad)).is_err());
        assert!(ExplorationBundle::decode(&encoded(bundle.zone, 10, &body)).is_err());
        bundle.world_effects.push(layer.clone());
        bundle.world_effects.push(WorldEffectLayer {
            billboard: Some(Billboard {
                mode: BillboardMode::Spherical,
                ..facing
            }),
            ..layer.clone()
        });
        let loaded =
            ExplorationBundle::decode(&encoded(bundle.zone, 11, &bundle.body().unwrap())).unwrap();
        assert_eq!(
            loaded.world_effects, bundle.world_effects,
            "mixed fixed/vertical/spherical layers preserve policy"
        );
        for invalid in [
            Billboard {
                normal: [0.; 3],
                ..facing
            },
            Billboard {
                normal: [0., 1., 0.],
                ..facing
            },
            Billboard {
                pivot: [f32::INFINITY, 0., 0.],
                ..facing
            },
        ] {
            bundle.world_effects = vec![WorldEffectLayer {
                billboard: Some(invalid),
                ..layer.clone()
            }];
            assert!(bundle.body().is_err());
        }
        for invalid_normal in [[0.; 3], [f32::NAN, 0., 1.], [1., 0., 1.]] {
            let mut invalid = layer.clone();
            invalid.billboard = Some(facing);
            invalid.mesh.vertices[0].normal = invalid_normal;
            assert!(invalid.validate().is_err());
        }
        let mut invalid = layer;
        invalid.billboard = Some(facing);
        invalid.mesh.vertices[1].position[2] += 0.1;
        assert!(invalid.validate().is_err());
    }
    #[test]
    fn world_effect_v14_subtractive_and_animation_roundtrip_and_legacy_versions_are_unchanged() {
        use engine::world_effect::{EffectAnimation, EffectBlend, Spin, WorldEffectLayer};
        let mut bundle = synthetic();
        let layer = WorldEffectLayer {
            mesh: bundle.terrain.clone(),
            surface: MeshSurface {
                repeat: true,
                vertices: vec![
                    SurfaceVertex {
                        uv: [0.25, 0.75],
                        layer: 0,
                        alpha_cutoff: 0.,
                        alpha_mode: engine::surface::AlphaMode::BLEND,
                        opacity: 1.,
                    };
                    3
                ],
                images: vec![RgbaImage {
                    width: 1,
                    height: 1,
                    pixels: vec![255, 128, 64, 128],
                }],
            },
            opacity: vec![0., 0.5, 1.],
            tint: [0.4, 0.4, 0.4, 1.],
            blend: EffectBlend::Alpha,
            unlit: true,
            fog: false,
            billboard: None,
            animation: Default::default(),
        };
        // Legacy content keeps its version and its exact bytes.
        bundle.world_effects = vec![layer.clone()];
        assert_eq!(bundle.version(), 10);
        let v10 = bundle.encode().unwrap();
        assert_eq!(&v10[8..12], &10u32.to_le_bytes());
        assert_eq!(
            ExplorationBundle::from_bytes(&v10)
                .unwrap()
                .encode()
                .unwrap(),
            v10
        );
        bundle.stone_visuals = Some(local_stone());
        assert_eq!(bundle.version(), 13);
        let v13 = bundle.encode().unwrap();
        assert_eq!(
            ExplorationBundle::from_bytes(&v13)
                .unwrap()
                .encode()
                .unwrap(),
            v13
        );
        bundle.stone_visuals = None;
        // Each extension alone selects V14 and round-trips.
        let subtractive = WorldEffectLayer {
            blend: EffectBlend::Subtractive,
            ..layer.clone()
        };
        let scrolled = WorldEffectLayer {
            blend: EffectBlend::Additive,
            animation: EffectAnimation {
                uv_per_tick: [0., -0.0005],
                spin: None,
            },
            ..layer.clone()
        };
        let spinning = WorldEffectLayer {
            animation: EffectAnimation {
                uv_per_tick: [0.; 2],
                spin: Some(Spin {
                    pivot: [520., -1., 520.],
                    turns_per_tick: -0.00007,
                }),
            },
            ..subtractive.clone()
        };
        for extension in [&subtractive, &scrolled, &spinning] {
            assert!(extension.needs_extension());
            bundle.world_effects = vec![layer.clone(), extension.clone()];
            assert_eq!(bundle.version(), 14);
            let bytes = bundle.encode().unwrap();
            assert_eq!(&bytes[8..12], &14u32.to_le_bytes());
            let loaded = ExplorationBundle::from_bytes(&bytes).unwrap();
            assert_eq!(loaded.world_effects, bundle.world_effects);
            assert_eq!(loaded.encode().unwrap(), bytes);
        }
        // Optional Cure and Stone survive V14 in every combination.
        bundle.world_effects = vec![subtractive.clone(), scrolled.clone(), spinning.clone()];
        for (cure, stone) in [(false, false), (true, false), (false, true), (true, true)] {
            bundle.cure_visuals = cure.then(local_cure);
            bundle.stone_visuals = stone.then(local_stone);
            let bytes = bundle.encode().unwrap();
            let loaded = ExplorationBundle::from_bytes(&bytes).unwrap();
            assert_eq!(loaded.cure_visuals, bundle.cure_visuals);
            assert_eq!(loaded.stone_visuals, bundle.stone_visuals);
            assert_eq!(loaded.world_effects, bundle.world_effects);
            assert_eq!(loaded.encode().unwrap(), bytes);
        }
        bundle.cure_visuals = None;
        bundle.stone_visuals = None;
        // Spell visuals never use the extension.
        let mut cure = local_cure();
        cure.healing.blend = EffectBlend::Subtractive;
        cure.healing.fog = false;
        bundle.cure_visuals = Some(cure);
        assert!(bundle.encode().is_err());
        bundle.cure_visuals = None;
        // Malformed V14 and blend 2 below V14 refuse.
        bundle.world_effects = vec![subtractive.clone()];
        let body = bundle.body().unwrap();
        assert!(ExplorationBundle::decode(&encoded(bundle.zone, 14, &body)).is_ok());
        for length in 0..body.len() {
            assert!(ExplorationBundle::decode(&encoded(bundle.zone, 14, &body[..length])).is_err());
        }
        let mut trailing = body.clone();
        trailing.push(0);
        assert!(ExplorationBundle::decode(&encoded(bundle.zone, 14, &trailing)).is_err());
        let mut plain = synthetic();
        plain.world_effects = vec![layer.clone()];
        let plain_v10 = plain.body().unwrap();
        // V10 bytes are not a valid V14 body (missing extension fields).
        assert!(ExplorationBundle::decode(&encoded(bundle.zone, 14, &plain_v10)).is_err());
        // A V14 body whose layers need no extension is not canonical.
        let mut canonical = plain_v10.clone();
        canonical.push(0); // no billboard (V11+)
        canonical.extend_from_slice(&[0; 8]); // uv
        canonical.push(0); // no spin
        canonical.push(0); // no cure
        canonical.push(0); // no stone
        assert!(ExplorationBundle::decode(&encoded(bundle.zone, 14, &canonical)).is_err());
        // Blend 2 inside a V10/V13 body refuses.
        let mut bad = plain_v10.clone();
        let at = bad.len() - 3;
        assert_eq!(bad[at], 0, "alpha blend byte");
        bad[at] = 2;
        assert!(ExplorationBundle::decode(&encoded(bundle.zone, 10, &bad)).is_err());
        // Spin flag must be 0/1, and invalid animation values refuse.
        let spin_body = {
            bundle.world_effects = vec![spinning.clone()];
            bundle.body().unwrap()
        };
        // ..., spin flag, pivot (12), rate (4), Cure marker, Stone marker.
        let flag_at = spin_body.len() - 2 - 16 - 1;
        assert_eq!(spin_body[flag_at], 1);
        let mut bad = spin_body.clone();
        bad[flag_at] = 2;
        assert!(ExplorationBundle::decode(&encoded(bundle.zone, 14, &bad)).is_err());
        let mut bad = spin_body.clone();
        let rate_at = spin_body.len() - 2 - 4;
        bad[rate_at..rate_at + 4].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(ExplorationBundle::decode(&encoded(bundle.zone, 14, &bad)).is_err());
        for invalid in [
            WorldEffectLayer {
                fog: true,
                ..subtractive.clone()
            },
            WorldEffectLayer {
                animation: EffectAnimation {
                    uv_per_tick: [f32::INFINITY, 0.],
                    spin: None,
                },
                ..layer.clone()
            },
            WorldEffectLayer {
                animation: EffectAnimation {
                    uv_per_tick: [0.; 2],
                    spin: Some(Spin {
                        pivot: [0.; 3],
                        turns_per_tick: 0.,
                    }),
                },
                ..layer.clone()
            },
        ] {
            bundle.world_effects = vec![invalid];
            assert!(bundle.body().is_err());
        }
    }
    #[test]
    fn owned_bundles_reencode_byte_identically() {
        // FFXI_BUNDLE_IDENTITY_LIST: a file naming one existing bundle per
        // line; each FFXIBAKE bundle must re-encode to exactly its bytes.
        let Some(list) = std::env::var_os("FFXI_BUNDLE_IDENTITY_LIST") else {
            return;
        };
        let mut checked = std::collections::BTreeMap::<u32, usize>::new();
        for line in fs::read_to_string(list).unwrap().lines() {
            let path = Path::new(line.trim());
            if line.trim().is_empty() {
                continue;
            }
            let bytes = fs::read(path).unwrap();
            if bytes.get(..8) != Some(MAGIC.as_slice()) {
                continue;
            }
            let bundle = ExplorationBundle::from_bytes(&bytes)
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            assert!(
                bundle.encode().unwrap() == bytes,
                "{} re-encodes differently",
                path.display()
            );
            *checked
                .entry(u32::from_le_bytes(bytes[8..12].try_into().unwrap()))
                .or_default() += 1;
        }
        assert!(!checked.is_empty());
        eprintln!("PASS owned bundle identity by version: {checked:?}");
    }
    #[test]
    fn world_effect_v10_preserves_legacy_world_layers_and_rejects_malformed_extensions() {
        use engine::world_effect::{EffectBlend, WorldEffectLayer};
        let mut bundle = synthetic();
        let legacy = bundle.body().unwrap();
        let layer = WorldEffectLayer {
            mesh: bundle.terrain.clone(),
            surface: MeshSurface {
                repeat: false,
                vertices: vec![
                    SurfaceVertex {
                        uv: [0.25, 0.75],
                        layer: 0,
                        alpha_cutoff: 0.,
                        alpha_mode: engine::surface::AlphaMode::BLEND,
                        opacity: 1.,
                    };
                    3
                ],
                images: vec![RgbaImage {
                    width: 1,
                    height: 1,
                    pixels: vec![255, 128, 64, 128],
                }],
            },
            opacity: vec![0., 0.5, 1.],
            tint: [2., 0.5, 1., 0.25],
            blend: EffectBlend::Alpha,
            unlit: true,
            fog: false,
            billboard: None,
            animation: Default::default(),
        };
        bundle.world_effects = vec![layer.clone(), layer.clone()];
        bundle.world_effects[1].blend = EffectBlend::Additive;
        bundle.world_effects[1].unlit = false;
        bundle.world_effects[1].fog = true;
        assert_eq!(bundle.version(), 10);
        let body = bundle.body().unwrap();
        let loaded = ExplorationBundle::decode(&encoded(bundle.zone, 10, &body)).unwrap();
        assert_eq!(loaded.world_effects, bundle.world_effects);
        assert_eq!(loaded.zone, bundle.zone);
        assert_eq!(loaded.terrain, bundle.terrain);
        assert_eq!(loaded.visual, bundle.visual);
        assert!(loaded.sky.is_none());
        assert!(loaded.water.is_empty());
        let count_at = legacy.len() + 10; // alternate, creature, sky, water count
        assert_eq!(&body[count_at..count_at + 4], &2u32.to_le_bytes());
        for length in count_at..body.len() {
            assert!(ExplorationBundle::decode(&encoded(bundle.zone, 10, &body[..length])).is_err());
        }
        for count in [0, engine::world_effect::MAX_LAYERS as u32 + 1, u32::MAX] {
            let mut bad = body.clone();
            bad[count_at..count_at + 4].copy_from_slice(&count.to_le_bytes());
            assert!(ExplorationBundle::decode(&encoded(bundle.zone, 10, &bad)).is_err());
        }
        let opacity_at = count_at + 4 + 209;
        assert_eq!(&body[opacity_at + 4..opacity_at + 8], &0.5f32.to_le_bytes());
        for (at, value) in [
            (opacity_at, -0.1),
            (opacity_at, 1.1),
            (opacity_at, f32::NAN),
            (opacity_at + 12, -0.1),
            (opacity_at + 24, 1.1),
        ] {
            let mut bad = body.clone();
            bad[at..at + 4].copy_from_slice(&value.to_le_bytes());
            assert!(ExplorationBundle::decode(&encoded(bundle.zone, 10, &bad)).is_err());
        }
        for at in [opacity_at + 28, opacity_at + 29, opacity_at + 30] {
            let mut bad = body.clone();
            bad[at] = 2;
            assert!(ExplorationBundle::decode(&encoded(bundle.zone, 10, &bad)).is_err());
        }
        let mut bad = body.clone();
        bad.push(0);
        assert!(ExplorationBundle::decode(&encoded(bundle.zone, 10, &bad)).is_err());
        assert!(ExplorationBundle::decode(&encoded(bundle.zone, 9, &body)).is_err());
        assert!(ExplorationBundle::decode(&encoded(bundle.zone, 12, &body)).is_err());
        let mut repeated = layer.surface.clone();
        repeated.repeat = true;
        bundle.water.push(engine::water::WaterLayer {
            mesh: layer.mesh.clone(),
            surface: repeated.clone(),
            opacity: layer.opacity.clone(),
            tint: layer.tint,
            uv_per_tick: [0.001, -0.002],
            blend: engine::water::WaterBlend::Additive,
        });
        bundle.sky = Some(engine::sky::SkyLayer {
            mesh: layer.mesh.clone(),
            surface: repeated,
            opacity: layer.opacity.clone(),
            color: engine::sky::SkyColor {
                constant: [1.; 4],
                tracks: std::array::from_fn(|_| vec![[0., 0.2], [1., 0.8]]),
                mode: engine::sky::CurveMode::Replace,
            },
            blend: engine::sky::SkyBlend::Alpha,
        });
        let loaded =
            ExplorationBundle::decode(&encoded(bundle.zone, 10, &bundle.body().unwrap())).unwrap();
        assert_eq!(loaded.world_effects, bundle.world_effects);
        assert_eq!(loaded.water, bundle.water);
        assert_eq!(loaded.sky, bundle.sky);
        bundle.world_effects.clear();
        assert_eq!(bundle.version(), 9);
        let v9 = bundle.body().unwrap();
        let mut downgraded = loaded;
        downgraded.world_effects.clear();
        assert_eq!(downgraded.body().unwrap(), v9);
        bundle.water.clear();
        bundle.sky = None;
        assert_eq!(bundle.body().unwrap(), legacy);
        assert!(ExplorationBundle::decode(&encoded(bundle.zone, 3, &legacy))
            .unwrap()
            .world_effects
            .is_empty());
        for invalid in [
            WorldEffectLayer {
                opacity: vec![0.5],
                ..layer.clone()
            },
            WorldEffectLayer {
                tint: [1., 1., 1., 1.1],
                ..layer.clone()
            },
        ] {
            bundle.world_effects = vec![invalid];
            assert!(bundle.body().is_err());
        }
        let mut invalid = layer.clone();
        invalid.surface.vertices[0].uv[0] = 1.1;
        bundle.world_effects = vec![invalid];
        assert!(bundle.body().is_err());
        let mut invalid = layer.clone();
        invalid.surface.vertices[0].alpha_mode = engine::surface::AlphaMode::OPAQUE;
        bundle.world_effects = vec![invalid];
        assert!(bundle.body().is_err());
        bundle.world_effects = vec![layer; engine::world_effect::MAX_LAYERS + 1];
        assert!(bundle.body().is_err());
    }
    #[test]
    fn water_v9_preserves_world_and_sky_and_rejects_malformed_layers() {
        use engine::water::{WaterBlend, WaterLayer};
        let mut bundle = synthetic();
        let legacy = bundle.body().unwrap();
        let layer = WaterLayer {
            mesh: bundle.terrain.clone(),
            surface: MeshSurface {
                repeat: true,
                vertices: vec![
                    SurfaceVertex {
                        uv: [-0.1, 1.2],
                        layer: 0,
                        alpha_cutoff: 0.,
                        alpha_mode: engine::surface::AlphaMode::BLEND,
                        opacity: 1.,
                    };
                    3
                ],
                images: vec![RgbaImage {
                    width: 1,
                    height: 1,
                    pixels: vec![255, 128, 64, 128],
                }],
            },
            opacity: vec![0., 0.5, 1.],
            tint: [2., 0.5, 1., 0.25],
            uv_per_tick: [0.001, -0.002],
            blend: WaterBlend::Alpha,
        };
        bundle.water = vec![layer.clone(), layer.clone()];
        assert_eq!(bundle.version(), 9);
        let body = bundle.body().unwrap();
        let loaded = ExplorationBundle::decode(&encoded(bundle.zone, 9, &body)).unwrap();
        assert_eq!(loaded.water, bundle.water);
        assert_eq!(loaded.terrain, bundle.terrain);
        assert!(loaded.sky.is_none());
        let count_at = legacy.len() + 6; // absent alternate (4), creature (1), sky (1)
        assert_eq!(&body[count_at..count_at + 4], &2u32.to_le_bytes());
        for length in count_at..body.len() {
            assert!(ExplorationBundle::decode(&encoded(bundle.zone, 9, &body[..length])).is_err());
        }
        for count in [0, engine::water::MAX_LAYERS as u32 + 1, u32::MAX] {
            let mut bad = body.clone();
            bad[count_at..count_at + 4].copy_from_slice(&count.to_le_bytes());
            assert!(ExplorationBundle::decode(&encoded(bundle.zone, 9, &bad)).is_err());
        }
        let visual_at = count_at + 4;
        let opacity_at = visual_at + 209;
        assert_eq!(&body[opacity_at + 4..opacity_at + 8], &0.5f32.to_le_bytes());
        for (at, value) in [
            (opacity_at, -0.1),
            (opacity_at, 1.1),
            (opacity_at, f32::NAN),
            (opacity_at + 12, -0.1),
            (opacity_at + 24, 1.1),
            (opacity_at + 28, 1.1),
            (opacity_at + 28, f32::INFINITY),
        ] {
            let mut bad = body.clone();
            bad[at..at + 4].copy_from_slice(&value.to_le_bytes());
            assert!(ExplorationBundle::decode(&encoded(bundle.zone, 9, &bad)).is_err());
        }
        // re742: blend bytes 2 and 3 are the subtractive and darkening
        // layers; 4 and above stay invalid.
        for (byte, blend) in [(2, WaterBlend::Subtractive), (3, WaterBlend::Darken)] {
            let mut other = body.clone();
            other[opacity_at + 36] = byte;
            let back = ExplorationBundle::decode(&encoded(bundle.zone, 9, &other)).unwrap();
            assert_eq!(back.water[0].blend, blend);
        }
        let mut bad = body.clone();
        bad[opacity_at + 36] = 4;
        assert!(ExplorationBundle::decode(&encoded(bundle.zone, 9, &bad)).is_err());
        let mut bad = body.clone();
        bad.push(0);
        assert!(ExplorationBundle::decode(&encoded(bundle.zone, 9, &bad)).is_err());
        assert!(ExplorationBundle::decode(&encoded(bundle.zone, 8, &body)).is_err());
        bundle.water[1].blend = WaterBlend::Additive;
        bundle.sky = Some(engine::sky::SkyLayer {
            mesh: layer.mesh.clone(),
            surface: layer.surface.clone(),
            opacity: layer.opacity.clone(),
            color: engine::sky::SkyColor {
                constant: [1.; 4],
                tracks: std::array::from_fn(|_| vec![[0., 0.2], [1., 0.8]]),
                mode: engine::sky::CurveMode::Replace,
            },
            blend: engine::sky::SkyBlend::Alpha,
        });
        let loaded =
            ExplorationBundle::decode(&encoded(bundle.zone, 9, &bundle.body().unwrap())).unwrap();
        assert_eq!(loaded.sky, bundle.sky);
        assert_eq!(loaded.water, bundle.water);
        bundle.sky = None;
        bundle.water.clear();
        assert_eq!(bundle.body().unwrap(), legacy);
        assert!(ExplorationBundle::decode(&encoded(bundle.zone, 3, &legacy))
            .unwrap()
            .water
            .is_empty());
        let mut invalid = layer.clone();
        invalid.surface.repeat = false;
        bundle.water = vec![invalid];
        assert!(bundle.body().is_err());
        bundle.water = vec![layer; engine::water::MAX_LAYERS + 1];
        assert!(bundle.body().is_err());
    }

    #[test]
    fn sky_v8_roundtrip_legacy_identity_and_malformed_extensions_reject() {
        use engine::sky::{CurveMode, SkyBlend, SkyColor, SkyLayer};
        let mut bundle = synthetic();
        let legacy = bundle.body().unwrap();
        let sky = SkyLayer {
            mesh: bundle.terrain.clone(),
            surface: MeshSurface {
                repeat: true,
                vertices: vec![
                    SurfaceVertex {
                        uv: [-0.1, 1.2],
                        layer: 0,
                        alpha_cutoff: 0.,
                        alpha_mode: engine::surface::AlphaMode::BLEND,
                        opacity: 1.,
                    };
                    3
                ],
                images: vec![RgbaImage {
                    width: 1,
                    height: 1,
                    pixels: vec![255, 128, 64, 128],
                }],
            },
            opacity: vec![0., 0.5, 1.],
            color: SkyColor {
                constant: [1., 0.5, 2., 0.25],
                tracks: std::array::from_fn(|_| vec![[0., 0.1], [0.5, 0.2], [0.5, 0.8], [1., 2.]]),
                mode: CurveMode::Multiply,
            },
            blend: SkyBlend::Alpha,
        };
        bundle.sky = Some(sky.clone());
        assert_eq!(bundle.version(), 8);
        let body = bundle.body().unwrap();
        let loaded = ExplorationBundle::decode(&encoded(bundle.zone, 8, &body)).unwrap();
        assert_eq!(loaded.zone, bundle.zone);
        assert_eq!(loaded.terrain, bundle.terrain);
        assert_eq!(loaded.sky.as_ref(), Some(&sky));
        let start = legacy.len() + 5; // V8 includes absent alternate/creature fields.
        assert_eq!(body[start], 1);
        for length in start..body.len() {
            assert!(ExplorationBundle::decode(&encoded(bundle.zone, 8, &body[..length])).is_err());
        }
        for marker in [0, 2, 255] {
            let mut bad = body.clone();
            bad[start] = marker;
            assert!(ExplorationBundle::decode(&encoded(bundle.zone, 8, &bad)).is_err());
        }
        let mut bad = body.clone();
        bad[start + 1..start + 5].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(ExplorationBundle::decode(&encoded(bundle.zone, 8, &bad)).is_err());
        // The small known fixture's visual is 209 bytes, followed by12 opacity
        // bytes, modes and RGBA. Corrupt each validated extension field.
        let opacity_at = start + 1 + 209;
        assert_eq!(&body[opacity_at..opacity_at + 4], &0f32.to_le_bytes());
        assert_eq!(&body[opacity_at + 4..opacity_at + 8], &0.5f32.to_le_bytes());
        for bytes in [
            f32::NAN.to_le_bytes(),
            (-0.1f32).to_le_bytes(),
            (1.1f32).to_le_bytes(),
        ] {
            let mut bad = body.clone();
            bad[opacity_at..opacity_at + 4].copy_from_slice(&bytes);
            assert!(ExplorationBundle::decode(&encoded(bundle.zone, 8, &bad)).is_err());
        }
        for at in [opacity_at + 12, opacity_at + 13] {
            let mut bad = body.clone();
            bad[at] = 2;
            assert!(ExplorationBundle::decode(&encoded(bundle.zone, 8, &bad)).is_err());
        }
        let first_track = opacity_at + 12 + 2 + 16;
        let mut bad = body.clone();
        bad[first_track..first_track + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(ExplorationBundle::decode(&encoded(bundle.zone, 8, &bad)).is_err());
        let mut bad = body.clone();
        bad.push(0);
        assert!(ExplorationBundle::decode(&encoded(bundle.zone, 8, &bad)).is_err());
        assert!(ExplorationBundle::decode(&encoded(bundle.zone, 7, &body)).is_err());
        bundle.sky.as_mut().unwrap().blend = SkyBlend::Additive;
        bundle.sky.as_mut().unwrap().color.mode = CurveMode::Replace;
        let loaded =
            ExplorationBundle::decode(&encoded(bundle.zone, 8, &bundle.body().unwrap())).unwrap();
        assert_eq!(loaded.sky.unwrap().blend, SkyBlend::Additive);
        bundle.sky = None;
        assert_eq!(
            bundle.body().unwrap(),
            legacy,
            "absent sky preserves legacy bytes and version"
        );
        assert!(ExplorationBundle::decode(&encoded(bundle.zone, 3, &legacy))
            .unwrap()
            .sky
            .is_none());
    }

    fn synthetic_creature() -> crate::creature::Creature {
        let mut character = synthetic().character;
        character.clips.truncate(4);
        for (clip, tag) in character
            .clips
            .iter_mut()
            .zip([*b"idl0", *b"run0", *b"at00", *b"ded0"])
        {
            clip.tag = tag;
        }
        crate::creature::Creature { character }
    }
    /// A creature with its corpse loop writes a version-2 cache that keeps
    /// the four-clip identity; without one the cache stays version 1, byte
    /// for byte, and a version-1 cache decodes without a corpse loop.
    #[test]
    fn standalone_creature_corpse_loop_is_version_two_with_the_same_identity() {
        use crate::creature::{Creature, Motion};
        let plain = synthetic_creature();
        let v1 = plain.encode().unwrap();
        assert_eq!(v1[8..12], 1u32.to_le_bytes());
        assert!(!Creature::decode(&v1).unwrap().has_corpse());
        let mut with = synthetic_creature();
        let mut corpse = with.character.clips[3].clone();
        corpse.tag = crate::creature::CORPSE;
        with.character.clips.push(corpse);
        let v2 = with.encode().unwrap();
        assert_eq!(v2[8..12], 2u32.to_le_bytes());
        assert!(v2.len() > v1.len());
        let decoded = Creature::decode(&v2).unwrap();
        assert!(decoded.has_corpse());
        assert_eq!(decoded.identity().unwrap(), plain.identity().unwrap());
        assert_eq!(
            decoded.mesh(Motion::Corpse, 1.).unwrap(),
            with.mesh(Motion::Corpse, 1.).unwrap()
        );
        // The version word must agree with the clip count.
        let mut lying = v1.clone();
        lying[8] = 2;
        let end = lying.len() - 8;
        let hash = world_core::area::fingerprint(&lying[..end]);
        lying[end..].copy_from_slice(&hash.to_le_bytes());
        assert!(Creature::decode(&lying).is_err());
        let mut lying = v2.clone();
        lying[8] = 1;
        let end = lying.len() - 8;
        let hash = world_core::area::fingerprint(&lying[..end]);
        lying[end..].copy_from_slice(&hash.to_le_bytes());
        assert!(Creature::decode(&lying).is_err());
    }
    #[test]
    fn standalone_creature_preserves_all_frames_and_rejects_resealed_corruption() {
        let creature = synthetic_creature();
        let bytes = creature.encode().unwrap();
        let decoded = crate::creature::Creature::decode(&bytes).unwrap();
        assert_eq!(decoded.identity().unwrap(), creature.identity().unwrap());
        assert_eq!(decoded.surface().unwrap(), creature.surface().unwrap());
        for motion in [
            crate::creature::Motion::Idle,
            crate::creature::Motion::Move,
            crate::creature::Motion::Strike,
            crate::creature::Motion::Downed,
        ] {
            for time in [0., 0.5, 1., 2.] {
                assert_eq!(
                    decoded.mesh(motion, time).unwrap(),
                    creature.mesh(motion, time).unwrap()
                );
            }
        }
        for end in 0..bytes.len() {
            assert!(crate::creature::Creature::decode(&bytes[..end]).is_err());
        }
        for offset in [0, 8, 12, 20] {
            let mut corrupt = bytes.clone();
            corrupt[offset] ^= 0x80;
            let end = corrupt.len() - 8;
            let hash = world_core::area::fingerprint(&corrupt[..end]);
            corrupt[end..].copy_from_slice(&hash.to_le_bytes());
            assert!(crate::creature::Creature::decode(&corrupt).is_err());
        }
        let mut trailing = bytes[..bytes.len() - 8].to_vec();
        trailing.push(0);
        let hash = world_core::area::fingerprint(&trailing);
        trailing.extend(hash.to_le_bytes());
        assert!(crate::creature::Creature::decode(&trailing).is_err());
    }
    #[test]
    fn registry_loads_once_per_family_with_independent_lifetime_and_exact_bindings() {
        use crate::{
            area_presentation::{Binding, Definition, Kind},
            creature_registry::Registry,
        };
        use std::sync::Arc;
        let creature = synthetic_creature();
        let first = creature.identity().unwrap();
        let mut second_creature = synthetic_creature();
        second_creature.character.images[0].1.pixels[0] ^= 1;
        let second = second_creature.identity().unwrap();
        assert_ne!(first, second);
        let dir = std::env::temp_dir().join(format!(
            "ffxi-creature-registry-{}-{}",
            std::process::id(),
            TEMP.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("area.creatures");
        creature.write(&dir.join("one.creature")).unwrap();
        assert!(second_creature.write(&dir.join("one.creature")).is_err());
        second_creature.write(&dir.join("two.creature")).unwrap();
        let manifest =
            format!("FFXI_CREATURES_V1\n{first:016x}\tone.creature\n{second:016x}\ttwo.creature\n");
        fs::write(&path, &manifest).unwrap();
        let registry = Registry::read(&path).unwrap();
        let binding = world_core::area::Binding {
            scene: 71,
            area_ordinal: 110,
            entity_slot: 6830,
            entity_source: 91,
            area_source: 92,
        };
        let area = world_core::area::Definition::new(
            binding,
            [11, 12, 13, 14]
                .into_iter()
                .map(|row| world_core::area::Actor {
                    id: 0x0106e000 + row,
                    source_row: row,
                    name: format!("Fixture {row}"),
                    home: glam::Vec3::new(row as f32, 0., 0.),
                    radius: 0.3,
                    height: 1.8,
                    role: if row == 14 {
                        world_core::area::Role::Interactable
                    } else {
                        world_core::area::Role::Hostile
                    },
                })
                .collect(),
        )
        .unwrap();
        let mut bindings: Vec<_> = [first, second, first]
            .into_iter()
            .enumerate()
            .map(|(i, model)| Binding {
                id: 0x0106e00b + i as u32,
                kind: Kind::RegisteredCreature,
                model,
                scale: 1.,
                yaw: 0.,
            })
            .collect();
        bindings.push(Binding {
            id: 0x0106e00e,
            kind: Kind::BundledHume,
            model: 0,
            scale: 1.,
            yaw: 0.,
        });
        let character = synthetic().character;
        let def =
            Definition::new_with_hume(&area, 0, character.identity().unwrap(), bindings).unwrap();
        assert_eq!(def.encode()[8], 4);
        assert_eq!(Definition::decode(&def.encode(), &area).unwrap(), def);
        def.validate_registry(&area, None, Some(&character), &registry)
            .unwrap();
        assert!(def.validate_registry(&area, None, None, &registry).is_err());
        assert!(def.validate_models(&area, None, None).is_err());
        let a = registry.get(first).unwrap().clone();
        let b = registry.get(first).unwrap().clone();
        assert!(Arc::ptr_eq(&a, &b));
        let weak = Arc::downgrade(&a);
        drop(registry);
        drop(a);
        assert!(weak.upgrade().is_some());
        drop(b);
        assert!(weak.upgrade().is_none());
        fs::write(
            &path,
            manifest.replace(&format!("{first:016x}"), "0000000000000001"),
        )
        .unwrap();
        assert!(Registry::read(&path).is_err());
        fs::write(&path, manifest.replace("one.creature", "missing.creature")).unwrap();
        assert!(Registry::read(&path).is_err());
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("/dev/null", dir.join("escape.creature")).unwrap();
            fs::write(&path, manifest.replace("one.creature", "escape.creature")).unwrap();
            assert!(Registry::read(&path).is_err());
        }
        fs::remove_dir_all(dir).unwrap();
    }

    /// The event creature registry read on demand
    /// (`creature_registry::Shelf::open_event`): opening it checks the
    /// manifest and paths and decodes no rig (a corrupt rig is found only
    /// when asked for); a rig decodes on first use and is shared after.
    #[test]
    fn event_shelf_opens_without_decoding_and_decodes_a_rig_on_first_use() {
        use crate::creature_registry::Shelf;
        use std::sync::Arc;
        let creature = synthetic_creature();
        let first = creature.identity().unwrap();
        let mut second_creature = synthetic_creature();
        second_creature.character.images[0].1.pixels[0] ^= 1;
        let second = second_creature.identity().unwrap();
        let dir = std::env::temp_dir().join(format!(
            "ffxi-event-shelf-{}-{}",
            std::process::id(),
            TEMP.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("event-creatures.registry");
        creature.write(&dir.join("one.creature")).unwrap();
        // The second rig's file is corrupt: an eager read refuses the whole
        // registry, the shelf only that rig.
        let mut corrupt = second_creature.encode().unwrap();
        corrupt[12] ^= 0x80;
        fs::write(dir.join("two.creature"), &corrupt).unwrap();
        fs::write(
            &path,
            format!("FFXI_CREATURES_V1\n{first:016x}\tone.creature\n{second:016x}\ttwo.creature\n"),
        )
        .unwrap();
        assert!(crate::creature_registry::Registry::read(&path).is_err());
        let shelf = Shelf::open_event(&path).unwrap();
        assert_eq!(shelf.kept(), (0, 0));
        assert!(shelf.contains(first) && shelf.contains(second));
        assert_eq!(shelf.identities().count(), 2);
        let a = shelf.get(first).unwrap().unwrap();
        assert_eq!(a.identity().unwrap(), first);
        let size = fs::metadata(dir.join("one.creature")).unwrap().len() as usize;
        assert_eq!(shelf.kept(), (1, size));
        assert!(Arc::ptr_eq(&a, &shelf.get(first).unwrap().unwrap()));
        assert!(shelf.get(second).is_err());
        assert_eq!(shelf.kept(), (1, size));
        assert!(shelf.get(0x1234).unwrap().is_none());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn creature_v7_roundtrip_and_malformed_extension_reject() {
        let mut bundle = synthetic();
        let legacy = bundle.body().unwrap();
        let mut actor = synthetic().character;
        actor.clips.truncate(4);
        for (clip, tag) in actor
            .clips
            .iter_mut()
            .zip([*b"idl0", *b"run0", *b"at00", *b"ded0"])
        {
            clip.tag = tag;
        }
        bundle.creature = Some(crate::creature::Creature { character: actor });
        assert_eq!(bundle.version(), 7);
        let body = bundle.body().unwrap();
        let loaded = ExplorationBundle::decode(&encoded(bundle.zone, 7, &body)).unwrap();
        assert!(loaded.character.alternate_surface.is_none());
        let creature = loaded.creature.as_ref().unwrap();
        let identity = bundle.creature.as_ref().unwrap().identity().unwrap();
        assert_ne!(identity, 0);
        assert_eq!(creature.identity().unwrap(), identity);
        let mut changed = ExplorationBundle::decode(&encoded(bundle.zone, 7, &body))
            .unwrap()
            .creature
            .unwrap();
        changed.character.images[0].1.pixels[0] ^= 1;
        assert_ne!(changed.identity().unwrap(), identity);
        changed = ExplorationBundle::decode(&encoded(bundle.zone, 7, &body))
            .unwrap()
            .creature
            .unwrap();
        changed.character.skeleton.bones[0].translation[0] += 0.125;
        assert_ne!(changed.identity().unwrap(), identity);
        use world_core::area::{Actor, Binding, Definition, Role};
        let area = Definition::new(
            Binding {
                scene: 71,
                area_ordinal: 110,
                entity_slot: 6830,
                entity_source: 91,
                area_source: 92,
            },
            vec![Actor {
                id: 0x0106e00b,
                source_row: 11,
                name: "Fixture enemy".into(),
                home: glam::Vec3::ZERO,
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            }],
        )
        .unwrap();
        let presentation = crate::area_presentation::Definition::new(
            &area,
            identity,
            vec![crate::area_presentation::Binding {
                id: 0x0106e00b,
                kind: crate::area_presentation::Kind::BundledBat,
                model: 0,
                scale: 1.,
                yaw: 0.,
            }],
        )
        .unwrap();
        presentation
            .validate_content(&area, Some(creature))
            .unwrap();
        assert!(presentation
            .validate_content(&area, Some(&changed))
            .is_err());
        assert!(presentation.validate_content(&area, None).is_err());
        assert_eq!(
            creature.surface().unwrap(),
            bundle.creature.as_ref().unwrap().surface().unwrap()
        );
        for motion in [
            crate::creature::Motion::Idle,
            crate::creature::Motion::Move,
            crate::creature::Motion::Strike,
            crate::creature::Motion::Downed,
        ] {
            assert_eq!(
                creature.mesh(motion, 0.5).unwrap(),
                bundle.creature.as_ref().unwrap().mesh(motion, 0.5).unwrap()
            );
        }
        assert!(ExplorationBundle::decode(&encoded(bundle.zone, 3, &legacy))
            .unwrap()
            .creature
            .is_none());
        let mut damaged = body.clone();
        damaged[legacy.len() + 4] = 2; // after optional alternate surface count
        assert!(ExplorationBundle::decode(&encoded(bundle.zone, 7, &damaged)).is_err());
        damaged = body;
        damaged.pop();
        assert!(ExplorationBundle::decode(&encoded(bundle.zone, 7, &damaged)).is_err());
    }

    #[test]
    fn owned_creature_v7_preserves_each_motion_frame_and_exact_images() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let mut bundle = synthetic();
        bundle.creature = Some(crate::creature::Creature::load_bat(Path::new(&root)).unwrap());
        let body = bundle.body().unwrap();
        let loaded = ExplorationBundle::decode(&encoded(bundle.zone, 7, &body)).unwrap();
        let before = bundle.creature.as_ref().unwrap();
        let after = loaded.creature.as_ref().unwrap();
        assert_eq!(before.surface().unwrap(), after.surface().unwrap());
        for motion in [
            crate::creature::Motion::Idle,
            crate::creature::Motion::Move,
            crate::creature::Motion::Strike,
            crate::creature::Motion::Downed,
        ] {
            for frame in 0..=before.period(motion).unwrap() as u32 {
                assert_eq!(
                    before.mesh(motion, frame as f32).unwrap(),
                    after.mesh(motion, frame as f32).unwrap()
                );
            }
        }
    }

    #[test]
    fn appearance_v6_roundtrip_rejects_incompatible_and_invalid_surfaces() {
        let mut bundle = synthetic();
        let mut vertices = bundle.character.surface().unwrap().vertices;
        vertices[0].uv = [0.25, 0.75];
        bundle.character.alternate_surface = Some(vertices);
        assert_eq!(bundle.version(), 6);
        let root = temp_dir();
        let path = root.join("appearances.bin");
        bundle.write(&path).unwrap();
        assert_eq!(ExplorationBundle::zone_hint(&path).unwrap(), bundle.zone);
        assert!(ExplorationBundle::read(&path)
            .unwrap()
            .character
            .supports_head(crate::character::HumeHead::Alternate));
        fs::remove_dir_all(root).unwrap();
        let body = bundle.body().unwrap();
        let loaded = ExplorationBundle::decode(&encoded(bundle.zone, 6, &body)).unwrap();
        assert_eq!(
            loaded
                .character
                .surface_for_head(crate::character::HumeHead::Alternate)
                .unwrap(),
            bundle
                .character
                .surface_for_head(crate::character::HumeHead::Alternate)
                .unwrap()
        );
        assert!(ExplorationBundle::decode(&encoded(bundle.zone, 5, &body)).is_err());
        for length in 0..body.len() {
            assert!(ExplorationBundle::decode(&encoded(bundle.zone, 6, &body[..length])).is_err());
        }
        let at = body.len() - 3 * 20;
        for (offset, word) in [
            (0, f32::NAN.to_bits()),
            (0, 2f32.to_bits()),
            (8, 999),
            (12, (-1f32).to_bits()),
            (16, 1),
            (16, 99),
        ] {
            let mut bad = body.clone();
            bad[at + offset..at + offset + 4].copy_from_slice(&word.to_le_bytes());
            assert!(ExplorationBundle::decode(&encoded(bundle.zone, 6, &bad)).is_err());
        }
        let mut missing = body;
        missing.truncate(at);
        missing[at - 4..at].copy_from_slice(&0u32.to_le_bytes());
        assert!(ExplorationBundle::decode(&encoded(bundle.zone, 6, &missing)).is_err());
        let legacy = synthetic();
        let loaded =
            ExplorationBundle::decode(&encoded(legacy.zone, 3, &legacy.body().unwrap())).unwrap();
        assert!(!loaded
            .character
            .supports_head(crate::character::HumeHead::Alternate));
        assert!(loaded
            .character
            .surface_for_head(crate::character::HumeHead::Alternate)
            .is_err());
    }

    #[test]
    fn owned_both_appearances_roundtrip_with_exact_images_and_uvs() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let mut bundle = synthetic();
        bundle.character = AnimatedCharacter::load_hume_appearances(root).unwrap();
        let body = bundle.body().unwrap();
        let loaded = ExplorationBundle::decode(&encoded(bundle.zone, 6, &body)).unwrap();
        let gpu = renderer::Headless::new().expect("owned appearance cache proof requires a GPU");
        for head in [
            crate::character::HumeHead::Default,
            crate::character::HumeHead::Alternate,
        ] {
            let source = AnimatedCharacter::load_hume_with_head(root, head).unwrap();
            let source_surface = source.surface().unwrap();
            let surface = loaded.character.surface_for_head(head).unwrap();
            let mesh = loaded.character.mesh(Locomotion::Idle, 0.).unwrap();
            let eye = glam::Vec3::new(0.1, 1.65, 1.2);
            let vp = renderer::perspective(0.65, 1., 0.05, 100.)
                * glam::Mat4::look_at_rh(eye, glam::Vec3::new(0., 1.65, 0.), glam::Vec3::Y);
            let capture = |surface: &MeshSurface| {
                let mut actor = renderer::mesh::MeshRenderer::new(
                    &gpu.device,
                    wgpu::TextureFormat::Rgba8UnormSrgb,
                );
                actor.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
                actor
                    .attach_surface(&gpu.device, &gpu.queue, &mesh, surface)
                    .unwrap();
                actor.render_offscreen(&gpu.device, &gpu.queue, vp, eye, 512, 512)
            };
            let baked_capture = capture(&surface);
            assert!(baked_capture.non_background_count() > 5000);
            assert_eq!(
                baked_capture.pixels,
                capture(&source_surface).pixels,
                "cached appearance differs from owned assembly"
            );
            assert_eq!(surface.vertices.len(), source_surface.vertices.len());
            for (actual, expected) in surface.vertices.iter().zip(&source_surface.vertices) {
                assert_eq!(actual.uv, expected.uv);
                assert_eq!(
                    surface.images[actual.layer as usize],
                    source_surface.images[expected.layer as usize]
                );
            }
            for state in [
                Locomotion::Idle,
                Locomotion::Walk,
                Locomotion::Run,
                Locomotion::Rest,
                Locomotion::Downed,
            ] {
                assert_eq!(
                    loaded.character.mesh(state, 0.).unwrap(),
                    source.mesh(state, 0.).unwrap()
                );
            }
        }
    }

    #[test]
    fn explicit_hume_npc_requires_exact_appearance_and_supported_head() {
        use crate::area_presentation::{Binding, Definition, Kind};
        let character = synthetic().character;
        let identity = character.identity().unwrap();
        let area = world_core::area::Definition::new(
            world_core::area::Binding {
                scene: 71,
                area_ordinal: 110,
                entity_slot: 6830,
                entity_source: 91,
                area_source: 92,
            },
            vec![world_core::area::Actor {
                id: 0x0106e00b,
                source_row: 11,
                name: "Merchant".into(),
                home: glam::Vec3::ZERO,
                radius: 0.3,
                height: 1.8,
                role: world_core::area::Role::Interactable,
            }],
        )
        .unwrap();
        let binding = Binding {
            id: 0x0106e00b,
            kind: Kind::BundledHume,
            model: 0,
            scale: 1.,
            yaw: 0.,
        };
        let def = Definition::new_with_hume(&area, 0, identity, vec![binding]).unwrap();
        def.validate_models(&area, None, Some(&character)).unwrap();
        assert!(def.validate_models(&area, None, None).is_err());
        assert!(Definition::new(&area, 0, vec![binding]).is_err());
        let bytes = def.encode();
        assert_eq!(bytes[8], 3);
        assert_eq!(Definition::decode(&bytes, &area).unwrap(), def);
        for end in 0..bytes.len() {
            assert!(Definition::decode(&bytes[..end], &area).is_err());
        }
        for version in [1u32, 2] {
            let mut downgraded = bytes.clone();
            downgraded[8..12].copy_from_slice(&version.to_le_bytes());
            let end = downgraded.len() - 8;
            let hash = world_core::area::fingerprint(&downgraded[..end]);
            downgraded[end..].copy_from_slice(&hash.to_le_bytes());
            assert!(Definition::decode(&downgraded, &area).is_err());
        }
        let alternate = Definition::new_with_hume(
            &area,
            0,
            identity,
            vec![Binding {
                kind: Kind::BundledHumeAlternate,
                ..binding
            }],
        )
        .unwrap();
        assert!(alternate
            .validate_models(&area, None, Some(&character))
            .is_err());
        for field in 0..3 {
            let mut changed = synthetic().character;
            match field {
                0 => changed.images[0].1.pixels[0] ^= 1,
                1 => changed.skeleton.bones[0].translation[0] += 0.125,
                _ => changed.clips[0].bones[0].translation[0].samples[0] += 0.125,
            }
            assert_ne!(changed.identity().unwrap(), identity);
            assert!(def.validate_models(&area, None, Some(&changed)).is_err());
        }
    }

    fn synthetic() -> ExplorationBundle {
        let constant = |v| Track {
            reference: 0,
            constant: v,
            samples: Vec::new(),
        };
        let clips = [*b"idl0", *b"idl1", *b"wlk0", *b"wlk1", *b"run0", *b"run1"]
            .into_iter()
            .map(|tag| Motion {
                tag,
                record_offset: 123,
                header_word: 0,
                frame_count: 3,
                timing: 1.,
                bones: vec![BoneTracks {
                    bone_index: 0,
                    rotation: [constant(0.), constant(0.), constant(0.), constant(1.)],
                    translation: [
                        Track {
                            reference: 4,
                            constant: 0.,
                            samples: vec![0., 1., 0.],
                        },
                        constant(0.),
                        constant(0.),
                    ],
                    scale: [
                        constant(1.),
                        constant(1.),
                        Track {
                            reference: 0x80000000,
                            constant: 7.,
                            samples: Vec::new(),
                        },
                    ],
                }]
                .into(),
            })
            .collect();
        let vertices = [[0., 0., 0.], [1., 0., 0.], [0., -1., 0.]]
            .into_iter()
            .map(|position| SkinVertex {
                influence_count: 1,
                bindings: [0x4000, 0],
                positions: [position, [0.; 3]],
                normals: [[0., 0., 1.], [0.; 3]],
                weights: [1., 0.],
            })
            .collect();
        let character = AnimatedCharacter {
            binding: Default::default(),
            alternate_surface: None,
            original: None,
            skeleton: Skeleton {
                tag: *b"test",
                record_offset: 1,
                header_word: 0,
                opaque_tail_len: 4,
                bones: vec![Bone {
                    parent: 0,
                    flags: 0,
                    rotation: [0., 0., 0., 1.],
                    translation: [0.; 3],
                }],
            },
            parts: vec![CharacterMesh {
                tag: *b"part",
                record_offset: 2,
                header_words: [0; 3],
                bone_palette: Vec::new(),
                vertices,
                faces: vec![Face {
                    indices: [0, 1, 2],
                    uv: Some([[0., 0.], [1., 0.], [0., 1.]]),
                    texture: Some(*b"test image      "),
                    material: Some([5; 44]),
                    color: Some([9; 4]),
                }],
                trailing_bytes: 0,
            }],
            clips,
            images: vec![(
                *b"test image      ",
                RgbaImage {
                    width: 1,
                    height: 1,
                    pixels: vec![255; 4],
                },
            )],
        };
        ExplorationBundle {
            creature: None,
            sky: None,
            water: Vec::new(),
            world_effects: Vec::new(),
            cure_visuals: None,
            stone_visuals: None,
            zone: 456,
            terrain: MeshData {
                vertices: vec![MeshVertex::new([0.; 3], [0., 1., 0.], [1.; 3]); 3],
                indices: vec![0, 1, 2],
            },
            character,
            visual: None,
            font: vec![1, 2, 3],
            music: None,
        }
    }
    #[test]
    fn visual_roundtrip_and_legacy_compatibility() {
        let mut bundle = synthetic();
        let legacy_body = bundle.body().unwrap();
        let legacy = ExplorationBundle::decode_body_version(
            bundle.zone,
            &legacy_body[..legacy_body.len() - 2],
            1,
        )
        .unwrap();
        assert!(legacy.visual.is_none());
        let mesh = bundle.terrain.clone();
        let surface = MeshSurface {
            repeat: true,
            vertices: vec![
                SurfaceVertex {
                    uv: [-2., 3.],
                    layer: 0,
                    alpha_cutoff: 0.,
                    alpha_mode: engine::surface::AlphaMode::OPAQUE,
                    opacity: 1.,
                };
                3
            ],
            images: vec![RgbaImage {
                width: 1,
                height: 1,
                pixels: vec![128; 4],
            }],
        };
        bundle.visual = Some((mesh, surface.clone()));
        let body = bundle.body().unwrap();
        let loaded = ExplorationBundle::decode_body(bundle.zone, &body).unwrap();
        assert_eq!(loaded.visual.as_ref().unwrap().1, surface);
        assert_eq!(loaded.visual.as_ref().unwrap().0.indices, vec![0, 1, 2]);
        for len in legacy_body.len()..body.len() {
            assert!(ExplorationBundle::decode_body(bundle.zone, &body[..len]).is_err());
        }
        bundle.visual.as_mut().unwrap().1.vertices[0].layer = 99;
        assert!(bundle.body().is_err());
        bundle.visual.as_mut().unwrap().1.vertices[0].layer = 0;
        bundle.visual.as_mut().unwrap().1.vertices[0].alpha_cutoff = 0.5;
        assert!(bundle.body().is_err());
    }
    fn encoded(zone: u64, version: u32, body: &[u8]) -> Vec<u8> {
        let mut header = Vec::from(MAGIC.as_slice());
        header.extend(version.to_le_bytes());
        header.extend(zone.to_le_bytes());
        header.extend((body.len() as u64).to_le_bytes());
        header.extend(hash(&header).wrapping_add(hash(body)).to_le_bytes());
        header.extend(body);
        header
    }
    /// re867: a visual with vertex alpha is V15; older bundles and sidecar
    /// blobs load with opacity one, and every byte of it round-trips.
    #[test]
    fn vertex_alpha_v15_roundtrips_and_older_bundles_and_blobs_load_at_one() {
        use engine::surface::{zone_vertex_opacity, AlphaMode};
        let mut bundle = synthetic();
        let surface = MeshSurface {
            repeat: true,
            vertices: vec![
                SurfaceVertex {
                    uv: [0.5, 0.5],
                    layer: 0,
                    alpha_cutoff: 0.,
                    alpha_mode: AlphaMode::BLEND,
                    opacity: 1.,
                };
                3
            ],
            images: vec![RgbaImage {
                width: 1,
                height: 1,
                pixels: vec![255; 4],
            }],
        };
        bundle.visual = Some((bundle.terrain.clone(), surface));
        // No vertex alpha: still V5, byte for byte as before re867.
        let v5 = bundle.encode().unwrap();
        assert_eq!(bundle.version(), 5);
        let blob = encode_visual(&bundle.terrain, &bundle.visual.as_ref().unwrap().1).unwrap();
        for (v, a) in bundle
            .visual
            .as_mut()
            .unwrap()
            .1
            .vertices
            .iter_mut()
            .zip([0u8, 0x3f, 0xff])
        {
            v.opacity = zone_vertex_opacity(a);
        }
        let v15 = bundle.encode().unwrap();
        assert_eq!(bundle.version(), 15);
        // The marker and one byte per surface vertex (and the empty
        // markers and counts of V6-V14).
        assert!(v15.len() >= v5.len() + 1 + 3);
        let loaded = ExplorationBundle::from_bytes(&v15).unwrap();
        assert_eq!(loaded.visual, bundle.visual);
        let opacity: Vec<f32> = loaded
            .visual
            .as_ref()
            .unwrap()
            .1
            .vertices
            .iter()
            .map(|v| v.opacity)
            .collect();
        assert_eq!(opacity, [0., 0x3f as f32 / 128., 255. / 128.]);
        // Builds before re867 refuse the V15 header (their maximum is 14).
        assert_eq!(u32::from_le_bytes(v15[8..12].try_into().unwrap()), 15);
        assert_eq!(u32::from_le_bytes(v5[8..12].try_into().unwrap()), 5);
        let old = ExplorationBundle::from_bytes(&v5).unwrap();
        assert!(old
            .visual
            .unwrap()
            .1
            .vertices
            .iter()
            .all(|v| v.opacity == 1.));
        // An opacity no byte stands for is refused.
        bundle.visual.as_mut().unwrap().1.vertices[0].opacity = 0.3;
        assert!(bundle.encode().is_err());
        bundle.visual.as_mut().unwrap().1.vertices[0].opacity = 0.;
        // Sidecar blobs: a blob without opacity is the V14 layout (blobs
        // baked before re867 load at one); with it, a trailer.
        let (_, back) = decode_visual(&blob).unwrap();
        assert!(back.vertices.iter().all(|v| v.opacity == 1.));
        let (mesh, surface) = bundle.visual.clone().unwrap();
        let feathered = encode_visual(&mesh, &surface).unwrap();
        assert_eq!(feathered.len(), blob.len() + 1 + 3);
        assert_eq!(&feathered[..blob.len()], &blob[..]);
        assert_eq!(decode_visual(&feathered).unwrap().1, surface);
        assert!(decode_visual(&feathered[..feathered.len() - 1]).is_err());
        let mut bad = feathered.clone();
        bad[blob.len()] = 2;
        assert!(decode_visual(&bad).is_err());
    }
    #[test]
    fn blended_v5_roundtrips_rejects_unknown_modes_and_preserves_legacy_materials() {
        use engine::surface::AlphaMode;
        let mut bundle = synthetic();
        let surface = MeshSurface {
            repeat: true,
            vertices: vec![
                SurfaceVertex {
                    uv: [-2., 3.],
                    layer: 0,
                    alpha_cutoff: 0.,
                    alpha_mode: AlphaMode::OPAQUE,
                    opacity: 1.,
                };
                3
            ],
            images: vec![RgbaImage {
                width: 1,
                height: 1,
                pixels: vec![255; 4],
            }],
        };
        bundle.visual = Some((bundle.terrain.clone(), surface));
        let legacy = bundle.body().unwrap();
        assert_eq!(bundle.version(), 3);
        let loaded = ExplorationBundle::decode(&encoded(bundle.zone, 3, &legacy)).unwrap();
        assert!(loaded
            .visual
            .unwrap()
            .1
            .vertices
            .iter()
            .all(|v| v.alpha_mode == AlphaMode::OPAQUE));
        for v in &mut bundle.visual.as_mut().unwrap().1.vertices {
            v.alpha_mode = AlphaMode::BLEND;
        }
        let body = bundle.body().unwrap();
        assert_eq!(bundle.version(), 5);
        assert_eq!(body.len(), legacy.len() + 12);
        let loaded = ExplorationBundle::decode(&encoded(bundle.zone, 5, &body)).unwrap();
        assert_eq!(loaded.visual, bundle.visual);
        assert!(!loaded.character.has_body_states());
        let path = std::env::temp_dir().join(format!(
            "ffxi-alpha-v5-{}-{}.bin",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        bundle.write(&path).unwrap();
        assert_eq!(
            u32::from_le_bytes(std::fs::read(&path).unwrap()[8..12].try_into().unwrap()),
            5
        );
        assert_eq!(ExplorationBundle::zone_hint(&path).unwrap(), bundle.zone);
        assert_eq!(
            ExplorationBundle::read(&path).unwrap().visual,
            bundle.visual
        );
        std::fs::remove_file(&path).unwrap();
        assert!(ExplorationBundle::decode(&encoded(bundle.zone, 3, &body)).is_err());
        for len in 0..body.len() {
            assert!(ExplorationBundle::decode(&encoded(bundle.zone, 5, &body[..len])).is_err());
        }
        let mut marker = Vec::new();
        marker.extend((-2f32).to_le_bytes());
        marker.extend(3f32.to_le_bytes());
        marker.extend(0u32.to_le_bytes());
        marker.extend(0f32.to_le_bytes());
        marker.extend(1u32.to_le_bytes());
        let first = body
            .windows(marker.len())
            .position(|p| p == marker)
            .unwrap();
        for mode in [0u32, 2, u32::MAX] {
            let mut bad = body.clone();
            bad[first + 16..first + 20].copy_from_slice(&mode.to_le_bytes());
            assert!(
                ExplorationBundle::decode(&encoded(bundle.zone, 5, &bad)).is_err(),
                "mixed or unknown triangle mode accepted"
            );
        }
        for tag in BODY_TAGS {
            let mut clip = bundle.character.clips[0].clone();
            clip.tag = tag;
            bundle.character.clips.push(clip);
        }
        let full = bundle.body().unwrap();
        assert!(ExplorationBundle::decode(&encoded(bundle.zone, 5, &full))
            .unwrap()
            .character
            .has_body_states());
        let mut marker = Vec::from(10u32.to_le_bytes());
        marker.extend(bundle.character.clips[0].tag);
        marker.extend(bundle.character.clips[0].frame_count.to_le_bytes());
        marker.extend(bundle.character.clips[0].timing.to_le_bytes());
        let count_at = full
            .windows(marker.len())
            .position(|p| p == marker)
            .unwrap();
        let mut partial = full.clone();
        partial[count_at..count_at + 4].copy_from_slice(&9u32.to_le_bytes());
        assert!(ExplorationBundle::decode(&encoded(bundle.zone, 5, &partial)).is_err());
    }
    #[test]
    fn body_motion_v4_roundtrips_and_rejects_wrong_version_or_missing_pair() {
        let legacy = synthetic();
        let legacy_body = legacy.body().unwrap();
        let loaded = ExplorationBundle::decode(&encoded(legacy.zone, 3, &legacy_body)).unwrap();
        assert!(!loaded.character.has_body_states());
        assert!(ExplorationBundle::decode(&encoded(legacy.zone, 4, &legacy_body)).is_err());
        let mut modern = synthetic();
        for tag in BODY_TAGS {
            let mut clip = modern.character.clips[0].clone();
            clip.tag = tag;
            modern.character.clips.push(clip);
        }
        let body = modern.body().unwrap();
        let loaded = ExplorationBundle::decode(&encoded(modern.zone, 4, &body)).unwrap();
        assert!(loaded.character.has_body_states());
        assert_eq!(
            loaded.character.mesh(Locomotion::Downed, 100.).unwrap(),
            modern.character.mesh(Locomotion::Downed, 100.).unwrap()
        );
        assert!(ExplorationBundle::decode(&encoded(modern.zone, 3, &body)).is_err());
        let mut forged = body.clone();
        let tag = forged.windows(4).position(|b| b == b"si10").unwrap();
        forged[tag..tag + 4].copy_from_slice(b"xxxx");
        assert!(ExplorationBundle::decode(&encoded(modern.zone, 4, &forged)).is_err());
    }
    #[test]
    fn music_roundtrip_legacy_and_invalid_metadata_with_valid_checksum() {
        let mut bundle = synthetic();
        let empty = bundle.body().unwrap();
        for (version, trim) in [(1, 2), (2, 1), (3, 0)] {
            let loaded = ExplorationBundle::decode(&encoded(
                bundle.zone,
                version,
                &empty[..empty.len() - trim],
            ))
            .unwrap();
            assert!(loaded.music.is_none());
            assert_eq!(loaded.zone, bundle.zone);
        }
        bundle.music = Some(formats::bgw::Music {
            rate: 48000,
            channels: 2,
            loop_start: Some(1),
            samples: vec![i16::MIN, i16::MAX, -1000, 1000, -1, 1],
        });
        let body = bundle.body().unwrap();
        let loaded = ExplorationBundle::decode(&encoded(bundle.zone, 3, &body)).unwrap();
        assert_eq!(loaded.music, bundle.music);
        let start = empty.len() - 1;
        for (offset, bytes) in [
            (0, vec![2]),
            (1, 7999u32.to_le_bytes().to_vec()),
            (5, 0u16.to_le_bytes().to_vec()),
            (5, 3u16.to_le_bytes().to_vec()),
            (7, 3u32.to_le_bytes().to_vec()),
            (11, 0u32.to_le_bytes().to_vec()),
            (11, u32::MAX.to_le_bytes().to_vec()),
            (11, 5u32.to_le_bytes().to_vec()),
        ] {
            let mut bad = body.clone();
            bad[start + offset..start + offset + bytes.len()].copy_from_slice(&bytes);
            assert!(ExplorationBundle::decode(&encoded(bundle.zone, 3, &bad)).is_err());
        }
        for length in start..body.len() {
            assert!(ExplorationBundle::decode(&encoded(bundle.zone, 3, &body[..length])).is_err());
        }
        bundle.music.as_mut().unwrap().loop_start = Some(3);
        assert!(bundle.body().is_err());
        bundle.music.as_mut().unwrap().loop_start = None;
        let loaded =
            ExplorationBundle::decode(&encoded(bundle.zone, 3, &bundle.body().unwrap())).unwrap();
        assert_eq!(loaded.music, bundle.music);
    }
    fn temp_dir() -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!(
            "ffxi-bundle-{}-{}",
            std::process::id(),
            TEMP.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        path
    }
    #[test]
    fn own_bundle_roundtrips_animation_surface_and_preserves_existing_output() {
        let bundle = synthetic();
        let root = temp_dir();
        let path = root.join("scene.bin");
        bundle.write(&path).unwrap();
        let original = fs::read(&path).unwrap();
        let baked = ExplorationBundle::read(&path).unwrap();
        assert_eq!(baked.zone, bundle.zone);
        assert_eq!(baked.terrain, bundle.terrain);
        assert_eq!(baked.music, bundle.music);
        assert_eq!(baked.font, bundle.font);
        assert_eq!(
            baked.character.surface().unwrap(),
            bundle.character.surface().unwrap()
        );
        for state in [Locomotion::Idle, Locomotion::Walk, Locomotion::Run] {
            for frame in [-0.5, 0., 0.1, 0.75, 1., 1.5, 2., 100.] {
                assert_eq!(
                    baked.character.mesh(state, frame).unwrap(),
                    bundle.character.mesh(state, frame).unwrap()
                );
            }
        }
        assert!(bundle.write(&path).is_err());
        assert_eq!(fs::read(&path).unwrap(), original);
        assert_eq!(
            fs::read_dir(&root).unwrap().count(),
            1,
            "temporary output leaked"
        );
        for i in 0..original.len() {
            assert!(ExplorationBundle::decode(&original[..i]).is_err());
        }
        let mut damaged = original.clone();
        damaged[50] ^= 1;
        assert!(ExplorationBundle::decode(&damaged).is_err());
        damaged = original.clone();
        damaged[8] = 4;
        assert!(ExplorationBundle::decode(&damaged).is_err());
        damaged = original;
        damaged.push(0);
        assert!(ExplorationBundle::decode(&damaged).is_err());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn baked_values_validate_bounds_without_trusting_checksum() {
        let bundle = synthetic();
        let body = bundle.body().unwrap();
        let mut bad = body.clone();
        bad[..4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(ExplorationBundle::decode_body(1, &bad).is_err());
        bad = body.clone();
        bad[8..12].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(ExplorationBundle::decode_body(1, &bad).is_err());
        bad = body.clone();
        bad[116..120].copy_from_slice(&3u32.to_le_bytes());
        assert!(ExplorationBundle::decode_body(1, &bad).is_err());
        bad = body;
        bad.push(0);
        assert!(ExplorationBundle::decode_body(1, &bad).is_err());
    }
    #[test]
    fn owned_alternate_head_roundtrips_without_source_paths_or_uv_loss() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let mut bundle = synthetic();
        bundle.character = AnimatedCharacter::load_hume_with_head(
            std::path::Path::new(&root),
            crate::character::HumeHead::Alternate,
        )
        .unwrap();
        let body = bundle.body().unwrap();
        let baked =
            ExplorationBundle::decode_body_version(bundle.zone, &body, bundle.version()).unwrap();
        assert_eq!(
            baked.character.surface().unwrap(),
            bundle.character.surface().unwrap()
        );
        for state in [
            Locomotion::Idle,
            Locomotion::Walk,
            Locomotion::Run,
            Locomotion::Rest,
            Locomotion::Downed,
        ] {
            let end = bundle.character.period(state).unwrap();
            for frame in [0., end * 0.5, end] {
                assert_eq!(
                    baked.character.mesh(state, frame).unwrap(),
                    bundle.character.mesh(state, frame).unwrap()
                );
            }
        }
    }

    #[test]
    fn owned_bundle_retains_every_locomotion_pose_and_image() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        let bytes = fs::read(root.join("ROM/0/126.DAT")).unwrap();
        let bundle = ExplorationBundle {
            zone: hash(&bytes),
            terrain: crate::zone::world_mesh(&bytes).unwrap(),
            visual: Some(
                crate::zone::decoded_visual_mesh(
                    &bytes,
                    &fs::read(root.join("ROM/0/75.DAT")).unwrap(),
                )
                .unwrap(),
            ),
            character: AnimatedCharacter::load_hume(&root).unwrap(),
            creature: None,
            sky: None,
            water: Vec::new(),
            world_effects: Vec::new(),
            cure_visuals: None,
            stone_visuals: None,
            font: vec![1],
            // Any owned version-0 BGW proves the round-trip. music030 is
            // absent from this install (sound/win/music/data starts at
            // music040, whose 040-074 files are the unsupported version 3).
            music: Some(
                crate::music::load(&root.join("sound/win/music/data/music075.bgw")).unwrap(),
            ),
        };
        // re867: its blended overlays carry vertex alpha (feathered corners),
        // so the owned zone selects V15.
        assert_eq!(bundle.version(), 15, "owned feathered overlays select V15");
        let (mesh, surface) = bundle.visual.as_ref().unwrap();
        assert_eq!(
            mesh.indices
                .as_chunks::<3>()
                .0
                .iter()
                .filter(|tri| surface.vertices[tri[0] as usize].alpha_mode
                    == engine::surface::AlphaMode::BLEND)
                .count(),
            33_968,
            "owned Rolanberry Fields transparent triangle census"
        );
        let body = bundle.body().unwrap();
        let baked =
            ExplorationBundle::decode_body_version(bundle.zone, &body, bundle.version()).unwrap();
        assert_eq!(
            baked.visual, bundle.visual,
            "V5 retains every world image, vertex and material mode"
        );
        assert_eq!(baked.terrain, bundle.terrain);
        assert_eq!(baked.music, bundle.music);
        assert_eq!(
            baked.character.surface().unwrap(),
            bundle.character.surface().unwrap()
        );
        for state in [
            Locomotion::Idle,
            Locomotion::Walk,
            Locomotion::Run,
            Locomotion::Rest,
            Locomotion::Downed,
        ] {
            assert_eq!(
                baked.character.period(state).unwrap(),
                bundle.character.period(state).unwrap()
            );
            for step in -1..=160 {
                let frame = step as f32 * 0.25;
                assert_eq!(
                    baked.character.mesh(state, frame).unwrap(),
                    bundle.character.mesh(state, frame).unwrap()
                );
            }
        }
    }
}
