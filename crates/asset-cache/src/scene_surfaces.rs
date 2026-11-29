//! Content-bound apparatus surfaces. Source placement/corner identity survives
//! ordinary visual vertex merging; runtime reads this sidecar, never DAT files.
//! The material uses recovered source equations with explicit uncompressed,
//! level-zero image and null-stage policies, not native-device pixel parity.
use engine::{
    mesh::{MeshData, MeshVertex},
    surface::{AlphaMode, MeshSurface, RgbaImage, SurfaceVertex},
    terrain_material::{Environment, Material, PointLight, TextureStages},
};
use formats::{landscape, mmb, rom};
use glam::{Mat3, Mat4, Vec3};
use std::{collections::BTreeMap, ops::Range, path::Path};

mod codec;
#[cfg(test)]
mod tests;

pub const SCENE: u64 = world_core::windurst_charge::OUTER_SCENE;
const MAX_BYTES: usize = 128 * 1024 * 1024;
const MAX_PARTS: usize = 256;
const MAX_VERTICES: usize = 300_000;
const MAX_CORNERS: usize = 24_000_000;
const MZB_RECORD: u32 = 611600;
const BUMP_SLOT: u32 = 40025;
const BUMP_SHA: &str = "92b07990d803ba3efa2444064a52d759fa162985d4ff5d6be287916a3db97f17";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BumpPolicy {
    Disabled,
    /// Recovered pre-upload normal bytes; no claim of native DXT3/mip output.
    UncompressedLevelZero,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LightRef {
    pub source_index: u16,
    pub name: [u8; 4],
}
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub placement: u32,
    pub placement_record: u32,
    pub placement_tag: [u8; 4],
    pub model_name: [u8; 16],
    pub model_record: u32,
    pub model_sha256: [u8; 32],
    pub piece: u16,
    pub section: u16,
    /// Exact ordered baseline corners, not a range in a deduplicated vertex array.
    pub corners: Range<u32>,
    pub source_vertices: Vec<u16>,
    pub source_placement: [[f32; 4]; 4],
    pub lights: [Option<LightRef>; 4],
    pub material_word: u16,
    pub alpha_test: bool,
    pub(crate) base_image: Option<u16>,
    pub(crate) bump_image: Option<u16>,
    pub(crate) mesh: MeshData,
    pub(crate) uv: Vec<[f32; 2]>,
    pub(crate) alpha: Vec<f32>,
    pub(crate) tangents: Vec<[f32; 3]>,
}
impl Part {
    pub fn mesh(&self) -> &MeshData {
        &self.mesh
    }
    pub fn engine_model(&self) -> Mat4 {
        Mat4::from_scale(Vec3::new(1., -1., 1.)) * Mat4::from_cols_array_2d(&self.source_placement)
    }
    /// All inputs remain native source-world values until this exact inverse
    /// placement. RGB and strength are distinct; packed source alpha is absent.
    pub fn local_light(
        &self,
        position: [f32; 3],
        range: f32,
        rgb: [f32; 3],
        strength: f32,
    ) -> Result<PointLight, String> {
        let inverse = inverse_affine(Mat4::from_cols_array_2d(&self.source_placement))?;
        let light = PointLight {
            position: inverse.transform_point3(Vec3::from(position)).to_array(),
            range,
            rgb,
            strength,
        };
        light.validate()?;
        Ok(light)
    }
    /// Convert a supplied engine-world environment direction to this source
    /// frame. Scene/environment selection remains the caller's responsibility.
    pub fn local_environment(&self, environment: Environment) -> Result<Environment, String> {
        environment.validate()?;
        let inverse = inverse_affine(self.engine_model())?;
        let value = Environment {
            direction: inverse
                .transform_vector3(Vec3::from(environment.direction))
                .to_array(),
            ..environment
        };
        value.validate()?;
        Ok(value)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub provider: u32,
    pub record: u32,
    pub source_sha256: [u8; 32],
    pub name: [u8; 16],
    pub bump: bool,
    pub pixels: RgbaImage,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Cache {
    pub scene: u64,
    pub source_sha256: [u8; 32],
    pub bump_source_sha256: [u8; 32],
    pub policy: BumpPolicy,
    pub baseline_sha256: [u8; 32],
    pub baseline_corners: u32,
    pub parts: Vec<Part>,
    pub images: Vec<Image>,
}

fn inverse_affine(matrix: Mat4) -> Result<Mat4, String> {
    let linear = Mat3::from_mat4(matrix);
    let d = linear.determinant();
    if !matrix.is_finite()
        || matrix.x_axis.w != 0.
        || matrix.y_axis.w != 0.
        || matrix.z_axis.w != 0.
        || matrix.w_axis.w != 1.
        || !d.is_finite()
        || d == 0.
    {
        return Err("invalid apparatus placement".into());
    }
    let inverse = linear.inverse();
    let translation = -(inverse * matrix.w_axis.truncate());
    let out = Mat4::from_cols(
        inverse.x_axis.extend(0.),
        inverse.y_axis.extend(0.),
        inverse.z_axis.extend(0.),
        translation.extend(1.),
    );
    if !out.is_finite() {
        return Err("apparatus inverse overflow".into());
    }
    Ok(out)
}
fn sha(bytes: &[u8]) -> [u8; 32] {
    crate::external_decode::sha256(bytes)
}
fn source_hash(text: &str) -> Result<[u8; 32], String> {
    crate::event_effects::sha(text)
}

fn model_label(name: &[u8; 16]) -> &[u8] {
    let end = name
        .iter()
        .rposition(|b| !matches!(b, 0 | b' '))
        .map_or(0, |i| i + 1);
    &name[..end]
}
fn model_identity(name: &[u8]) -> Option<(u32, u16)> {
    Some(match name {
        b"_madouki01" => (8188224, 3),
        b"madouki02" => (7612464, 2),
        b"madoukyu01" => (7676176, 2),
        b"mj_lvr01" => (7702000, 1),
        b"m_jikken_p1" => (7372272, 11),
        b"m_jikken_p2" => (7429696, 11),
        b"m_jikken_p3" => (7486848, 10),
        b"m_jikken_p4" => (7544208, 11),
        _ => return None,
    })
}
const BASE_IMAGES: [[u8; 16]; 9] = [
    *b"model   kab     ",
    *b"model   kab02   ",
    *b"model   komono02",
    *b"model   komono03",
    *b"model   komono04",
    *b"model   komono06",
    *b"model   komono09",
    *b"model   komono11",
    *b"model   yuk     ",
];
fn expected(ordinal: u32) -> Option<(&'static [u8], [Option<LightRef>; 4])> {
    let slots = |a, b, an, bn| {
        [
            Some(LightRef {
                source_index: a,
                name: an,
            }),
            Some(LightRef {
                source_index: b,
                name: bn,
            }),
            None,
            None,
        ]
    };
    for (first, a, b, an, bn) in [
        (344, 119, 120, *b"mq31", *b"q031"),
        (505, 150, 151, *b"mq32", *b"q032"),
        (350, 121, 122, *b"mq33", *b"q033"),
        (356, 123, 124, *b"mq34", *b"q034"),
        (270, 67, 103, *b"mq35", *b"q035"),
        (340, 68, 118, *b"mq36", *b"q036"),
        (367, 125, 126, *b"mj60", *b"mj63"),
        (370, 127, 126, *b"mj62", *b"mj63"),
        (373, 125, 128, *b"mj60", *b"mj64"),
        (376, 129, 128, *b"mj61", *b"mj64"),
        (379, 125, 129, *b"mj60", *b"mj61"),
        (382, 125, 127, *b"mj60", *b"mj62"),
    ] {
        if (first..first + 3).contains(&ordinal) {
            return Some((
                [b"_madouki01".as_slice(), b"madouki02", b"madoukyu01"][(ordinal - first) as usize],
                slots(a, b, an, bn),
            ));
        }
    }
    match ordinal {
        512 => Some((b"mj_lvr01", slots(125, 126, *b"mj60", *b"mj63"))),
        518 => Some((b"m_jikken_p1", slots(125, 127, *b"mj60", *b"mj62"))),
        519 => Some((b"m_jikken_p2", slots(125, 129, *b"mj60", *b"mj61"))),
        520 => Some((b"m_jikken_p3", slots(125, 128, *b"mj60", *b"mj64"))),
        521 => Some((b"m_jikken_p4", slots(125, 126, *b"mj60", *b"mj63"))),
        _ => None,
    }
}

/// Canonical corner stream and complete image bank, independent of vertex
/// table reindexing. Chunked hashing bounds temporary memory to about224KiB.
pub fn visual_identity(mesh: &MeshData, surface: &MeshSurface) -> Result<[u8; 32], String> {
    if mesh.vertices.len() != surface.vertices.len()
        || !mesh.indices.len().is_multiple_of(3)
        || mesh.indices.len() > MAX_CORNERS
        || surface.images.len() > 256
    {
        return Err("invalid scene visual shape".into());
    }
    let mut framed = b"apparatus-visual-corners-v1\0".to_vec();
    framed.extend((mesh.indices.len() as u64).to_le_bytes());
    framed.push(u8::from(surface.repeat));
    for chunk in mesh.indices.chunks(4096) {
        let mut data = Vec::with_capacity(chunk.len() * 56);
        for &index in chunk {
            let i = index as usize;
            let v = mesh
                .vertices
                .get(i)
                .ok_or("scene visual index outside vertex stream")?;
            let s = surface
                .vertices
                .get(i)
                .ok_or("scene surface index outside vertex stream")?;
            if s.layer as usize >= surface.images.len() || !s.alpha_mode.valid() {
                return Err("invalid scene visual material".into());
            }
            for f in v
                .position
                .iter()
                .chain(&v.normal)
                .chain(&v.color)
                .chain(&s.uv)
                .chain([&s.alpha_cutoff])
            {
                if !f.is_finite() {
                    return Err("nonfinite scene visual corner".into());
                }
                data.extend(f.to_bits().to_le_bytes());
            }
            data.extend(s.layer.to_le_bytes());
            data.extend(s.alpha_mode.encoded().to_le_bytes());
        }
        framed.extend(sha(&data));
    }
    framed.extend((surface.images.len() as u32).to_le_bytes());
    for image in &surface.images {
        if image.width == 0
            || image.height == 0
            || u64::from(image.width) * u64::from(image.height) * 4 != image.pixels.len() as u64
        {
            return Err("invalid scene visual image".into());
        }
        framed.extend(image.width.to_le_bytes());
        framed.extend(image.height.to_le_bytes());
        framed.extend(sha(&image.pixels));
    }
    Ok(sha(&framed))
}

impl Cache {
    pub fn validate(&self) -> Result<(), String> {
        if self.scene != SCENE
            || self.source_sha256 != source_hash(crate::event_effects::OUTER_SHA)?
            || self.bump_source_sha256 != source_hash(BUMP_SHA)?
            || self.baseline_sha256 == [0; 32]
            || self.baseline_corners == 0
            || self.baseline_corners as usize > MAX_CORNERS
            || self.parts.len() != 128
            || self.images.len() != 18
        {
            return Err("invalid apparatus source envelope".into());
        }
        let mut total = 0usize;
        let mut last = 0;
        let mut placements = std::collections::BTreeSet::new();
        let mut identities = std::collections::BTreeSet::new();
        for part in &self.parts {
            let (name, lights) =
                expected(part.placement).ok_or("unexpected apparatus placement")?;
            let (record, sections) = model_identity(name).ok_or("unknown apparatus collection")?;
            if model_label(&part.model_name) != name
                || part.lights != lights
                || part.placement_record != MZB_RECORD
                || part.placement_tag != *b"h_sa"
                || part.model_sha256 == [0; 32]
                || part.model_record != record
                || part.piece != 0
                || part.section >= sections
                || part.corners.start < last
                || part.corners.start >= part.corners.end
                || part.corners.end > self.baseline_corners
                || !part.corners.start.is_multiple_of(3)
                || !part.corners.end.is_multiple_of(3)
                || !matches!(part.material_word, 0 | 0x8000)
                || part.alpha_test != (name == b"_madouki01")
                || !identities.insert((part.placement, part.piece, part.section))
            {
                return Err("invalid apparatus placement/material binding".into());
            }
            last = part.corners.end;
            placements.insert(part.placement);
            inverse_affine(Mat4::from_cols_array_2d(&part.source_placement))?;
            let n = part.mesh.vertices.len();
            total = total.checked_add(n).ok_or("apparatus vertex overflow")?;
            if total > MAX_VERTICES
                || n == 0
                || part.mesh.indices.len() != n
                || part.corners.len() != n
                || part.source_vertices.len() != n
                || part.uv.len() != n
                || part.alpha.len() != n
                || part
                    .mesh
                    .indices
                    .iter()
                    .enumerate()
                    .any(|(i, &v)| i != v as usize)
                || part.uv.iter().flatten().any(|f| !f.is_finite())
                || part
                    .base_image
                    .is_some_and(|i| self.images.get(i as usize).is_none_or(|v| v.bump))
                || part
                    .bump_image
                    .is_some_and(|i| self.images.get(i as usize).is_none_or(|v| !v.bump))
            {
                return Err("invalid apparatus corner stream".into());
            }
            let promotes = self.policy == BumpPolicy::UncompressedLevelZero
                && !matches!(name, b"m_jikken_p1" | b"m_jikken_p2" | b"m_jikken_p4");
            let blank = matches!(name, b"m_jikken_p1" | b"m_jikken_p2" | b"m_jikken_p4")
                && part.section == 6;
            if part.bump_image.is_some() != promotes
                || (!promotes && !part.tangents.is_empty())
                || part.base_image.is_none() != blank
                || blank && n != 6
            {
                return Err("incomplete apparatus collection promotion".into());
            }
            if let (Some(base), Some(bump)) = (part.base_image, part.bump_image) {
                if self.images[base as usize].name[8..] != self.images[bump as usize].name[8..] {
                    return Err("apparatus normal image suffix differs".into());
                }
            }
            let (surface, material) = self.surface_for(part)?;
            material.validate(&part.mesh, &surface)?;
        }
        if placements.len() != 41 {
            return Err("apparatus placement census differs".into());
        }
        for placement in placements {
            let (name, _) = expected(placement).ok_or("apparatus placement absent")?;
            let (_, sections) = model_identity(name).ok_or("apparatus model absent")?;
            if (0..sections).any(|section| !identities.contains(&(placement, 0, section))) {
                return Err("apparatus collection has missing sections".into());
            }
        }
        let mut image_ids = std::collections::BTreeSet::new();
        let mut bump_suffixes = std::collections::BTreeSet::new();
        for image in &self.images {
            let p = &image.pixels;
            if image.provider
                != if image.bump {
                    BUMP_SLOT
                } else {
                    crate::event_effects::OUTER_SLOT
                }
                || image.source_sha256 == [0; 32]
                || image.record == 0
                || if image.bump {
                    !BASE_IMAGES.iter().any(|name| name[8..] == image.name[8..])
                } else {
                    !BASE_IMAGES.contains(&image.name)
                }
                || p.width == 0
                || p.height == 0
                || p.width > 256
                || p.height > 256
                || !p.width.is_power_of_two()
                || !p.height.is_power_of_two()
                || p.pixels.len() as u64 != u64::from(p.width) * u64::from(p.height) * 4
                || !image_ids.insert((image.bump, image.name))
                || image.bump
                    && !bump_suffixes.insert(<[u8; 8]>::try_from(&image.name[8..]).unwrap())
            {
                return Err("invalid apparatus image binding".into());
            }
        }
        if bump_suffixes.len() != 9
            || BASE_IMAGES
                .iter()
                .any(|name| !image_ids.contains(&(false, *name)))
        {
            return Err("apparatus image census differs".into());
        }
        Ok(())
    }
    fn surface_for(&self, part: &Part) -> Result<(MeshSurface, Material), String> {
        let mut images = Vec::new();
        if let Some(index) = part.base_image {
            images.push(
                self.images
                    .get(index as usize)
                    .ok_or("apparatus base image absent")?
                    .pixels
                    .clone(),
            );
        } else {
            // GPU layout placeholder only. NullBypass never samples this image.
            images.push(RgbaImage {
                width: 1,
                height: 1,
                pixels: vec![0; 4],
            });
        }
        let stages = if let Some(index) = part.bump_image {
            images.push(
                self.images
                    .get(index as usize)
                    .ok_or("apparatus bump image absent")?
                    .pixels
                    .clone(),
            );
            TextureStages::Bump { layer: 1 }
        } else if part.base_image.is_some() {
            TextureStages::Textured
        } else {
            TextureStages::NullBypass
        };
        let surface = MeshSurface {
            repeat: true,
            images,
            vertices: part
                .uv
                .iter()
                .map(|&uv| SurfaceVertex {
                    uv,
                    layer: 0,
                    alpha_cutoff: if part.alpha_test { 96. / 255. } else { 0. },
                    alpha_mode: if part.material_word == 0x8000 {
                        AlphaMode::BLEND
                    } else {
                        AlphaMode::OPAQUE
                    },
                    opacity: 1.,
                })
                .collect(),
        };
        Ok((
            surface,
            Material {
                stages,
                alpha: part.alpha.clone(),
                tangents: part.tangents.clone(),
            },
        ))
    }
    pub fn surface(&self, index: usize) -> Result<(MeshSurface, Material), String> {
        self.surface_for(self.parts.get(index).ok_or("apparatus part absent")?)
    }
    /// Validate before changing geometry. Triangle order outside the certified
    /// replacement ranges is retained, including transparent draw ordering.
    pub fn split_visual(&self, mesh: &MeshData, surface: &MeshSurface) -> Result<MeshData, String> {
        self.validate()?;
        if mesh.indices.len() != self.baseline_corners as usize
            || visual_identity(mesh, surface)? != self.baseline_sha256
        {
            return Err("apparatus sidecar differs from actual world visual".into());
        }
        let mut indices = Vec::with_capacity(mesh.indices.len());
        let mut at = 0usize;
        for part in &self.parts {
            indices.extend_from_slice(&mesh.indices[at..part.corners.start as usize]);
            at = part.corners.end as usize;
        }
        indices.extend_from_slice(&mesh.indices[at..]);
        Ok(MeshData {
            vertices: mesh.vertices.clone(),
            indices,
        })
    }
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        codec::encode(self)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        codec::decode(bytes)
    }
}

fn read_owned(root: &Path, slot: u32, max: usize) -> Result<Vec<u8>, String> {
    let tables = formats::ftable::FileTables::open(root).map_err(|e| e.to_string())?;
    let file = tables
        .resolve(slot as usize)
        .ok_or("apparatus source slot absent")?;
    read_owned_path(root, Path::new(&file.relative_path()), max)
}
fn read_owned_path(root: &Path, relative: &Path, max: usize) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let path = root
        .join(relative)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if !path.starts_with(root) {
        return Err("apparatus input escaped owned root".into());
    }
    let mut out = Vec::new();
    std::fs::File::open(path)
        .map_err(|e| e.to_string())?
        .take(max as u64 + 1)
        .read_to_end(&mut out)
        .map_err(|e| e.to_string())?;
    if out.len() > max {
        return Err("apparatus source exceeds bound".into());
    }
    Ok(out)
}
pub fn read(path: &Path) -> Result<Cache, String> {
    use std::io::Read;
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|e| e.to_string())?
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    Cache::decode(&bytes)
}

/// Recovered wrapped3x3 construction, evaluated in f64 then truncating toward
/// zero. This preserves source-side normal bytes, not native compressed texels.
fn normal_image(payload: &[u8]) -> Result<([u8; 16], RgbaImage), String> {
    if payload.len() < 32 {
        return Err("short bump image".into());
    }
    let width = u16::from_le_bytes(payload[4..6].try_into().unwrap()) as usize;
    let height = u16::from_le_bytes(payload[6..8].try_into().unwrap()) as usize;
    if width == 0
        || height == 0
        || width > 256
        || height > 256
        || !width.is_power_of_two()
        || !height.is_power_of_two()
    {
        return Err("unsupported bump dimensions".into());
    }
    let plane = payload
        .get(32..32 + width * height)
        .ok_or("truncated bump plane")?;
    let mut pixels = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        for x in 0..width {
            let p = |dx: isize, dy: isize| {
                i32::from(
                    plane[((y as isize + dy).rem_euclid(height as isize) as usize) * width
                        + (x as isize + dx).rem_euclid(width as isize) as usize],
                )
            };
            let gx = p(-1, -1) + 2 * p(-1, 0) + p(-1, 1) - p(1, -1) - 2 * p(1, 0) - p(1, 1);
            let gy = p(-1, -1) + 2 * p(0, -1) + p(1, -1) - p(-1, 1) - 2 * p(0, 1) - p(1, 1);
            let k = 127. / f64::from(gx * gx + gy * gy + 255 * 255).sqrt();
            pixels.extend([
                (128 + (f64::from(gy) * k).trunc() as i32) as u8,
                (128 + (f64::from(gx) * k).trunc() as i32) as u8,
                (128 - (-255. * k).trunc() as i32) as u8,
                0,
            ]);
        }
    }
    Ok((
        payload[16..32].try_into().unwrap(),
        RgbaImage {
            width: width as u32,
            height: height as u32,
            pixels,
        },
    ))
}
fn tangent(a: &mmb::MmbVertex, b: &mmb::MmbVertex, c: &mmb::MmbVertex) -> Result<[f32; 3], String> {
    let q = (Vec3::from(c.position) - Vec3::from(b.position)) * (a.uv[0] - b.uv[0])
        - (Vec3::from(a.position) - Vec3::from(b.position)) * (c.uv[0] - b.uv[0]);
    let squared = q.length_squared();
    if !q.is_finite() || !squared.is_finite() {
        return Err("apparatus tangent overflow".into());
    }
    let v = if squared == 0. {
        Vec3::Z
    } else {
        q / squared.sqrt()
    };
    let t = v.cross(Vec3::from(a.normal));
    if !t.is_finite() {
        return Err("apparatus tangent nonfinite".into());
    }
    Ok(t.to_array())
}

pub fn bake(root: &Path, policy: BumpPolicy) -> Result<Cache, String> {
    let root = root.canonicalize().map_err(|e| e.to_string())?;
    let source = read_owned(&root, crate::event_effects::OUTER_SLOT, 32 * 1024 * 1024)?;
    let bump = read_owned(&root, BUMP_SLOT, 16 * 1024 * 1024)?;
    if sha(&source) != source_hash(crate::event_effects::OUTER_SHA)?
        || sha(&bump) != source_hash(BUMP_SHA)?
    {
        return Err("apparatus owned source identity differs".into());
    }
    let literal = read_owned_path(&root, Path::new("ROM/0/75.DAT"), 32 * 1024 * 1024)?;
    let encoded = read_owned_path(&root, Path::new("ROM/0/126.DAT"), 32 * 1024 * 1024)?;
    bake_bytes(&source, &bump, &literal, &encoded, policy)
}

fn bake_bytes(
    source: &[u8],
    bump: &[u8],
    literal: &[u8],
    encoded: &[u8],
    policy: BumpPolicy,
) -> Result<Cache, String> {
    let records = rom::walk_chunks(source).map_err(|e| e.to_string())?;
    let decoder = formats::mmb_encoded::Decoder::from_containers(literal, encoded)
        .map_err(|e| e.to_string())?;
    let models = decoder
        .collect(source, &records)
        .map_err(|e| e.to_string())?;
    let identities = models
        .iter()
        .map(|(offset, _, _)| {
            let record = records
                .iter()
                .find(|r| r.offset == *offset)
                .ok_or("apparatus model record absent")?;
            Ok((
                *offset as u32,
                sha(&source[record.offset..record.offset + record.region()]),
            ))
        })
        .collect::<Result<Vec<_>, String>>()?;
    let (world, sources) = landscape::assemble_with_models_and_sources(
        source,
        &records,
        models.into_iter().map(|(_, _, m)| m).collect(),
    )
    .map_err(|e| e.to_string())?;
    if world.unmatched != 0 {
        return Err("apparatus baseline has unmatched visual placements".into());
    }
    let (baseline, surface) = crate::zone::textured_placed_mesh(source, &world)?;
    let mzb = records
        .iter()
        .find(|r| r.offset == MZB_RECORD as usize)
        .ok_or("apparatus MZB absent")?;
    let table = formats::mzb::parse_point_light_source(
        &source[mzb.payload_at()..mzb.offset + mzb.region()],
    )
    .map_err(|e| e.to_string())?;
    let used = world
        .placements
        .iter()
        .zip(&sources)
        .filter(|(_, s)| {
            s.record_offset == MZB_RECORD as usize && expected(s.ordinal as u32).is_some()
        })
        .flat_map(|(p, _)| world.models[p.model].pieces.iter().flat_map(|p| &p.models))
        .map(|m| m.texture_name)
        .filter(|n| *n != [b' '; 16])
        .collect::<std::collections::BTreeSet<_>>();
    let mut images = Vec::new();
    let mut base_ids = BTreeMap::new();
    for r in &records {
        if r.declared & 127 != 0x20 {
            continue;
        }
        let payload = &source[r.payload_at()..r.offset + r.region()];
        if payload.len() < 17 {
            continue;
        }
        let name: [u8; 16] = payload[1..17].try_into().unwrap();
        if !used.contains(&name) {
            continue;
        }
        let image = formats::texture::parse(payload).map_err(|e| e.to_string())?;
        if base_ids.insert(name, images.len() as u16).is_some() {
            return Err("duplicate apparatus base image".into());
        }
        images.push(Image {
            provider: crate::event_effects::OUTER_SLOT,
            record: r.offset as u32,
            source_sha256: sha(&source[r.offset..r.offset + r.region()]),
            name,
            bump: false,
            pixels: RgbaImage {
                width: image.width,
                height: image.height,
                pixels: image.decode_rgba(),
            },
        });
    }
    if base_ids.len() != 9
        || base_ids
            .keys()
            .copied()
            .collect::<std::collections::BTreeSet<_>>()
            != used
    {
        return Err("incomplete apparatus base images".into());
    }
    let mut bump_ids = BTreeMap::new();
    for r in rom::walk_chunks(bump).map_err(|e| e.to_string())? {
        if r.declared & 127 != 0x5d {
            continue;
        }
        let payload = &bump[r.payload_at()..r.offset + r.region()];
        if payload.len() < 32 || !used.iter().any(|n| n[8..] == payload[24..32]) {
            continue;
        }
        let (name, pixels) = normal_image(payload)?;
        let suffix: [u8; 8] = name[8..].try_into().unwrap();
        if bump_ids.insert(suffix, images.len() as u16).is_some() {
            return Err("duplicate apparatus bump suffix".into());
        }
        images.push(Image {
            provider: BUMP_SLOT,
            record: r.offset as u32,
            source_sha256: sha(&bump[r.offset..r.offset + r.region()]),
            name,
            bump: true,
            pixels,
        });
    }
    if bump_ids.len() != 9 {
        return Err("incomplete apparatus bump provider".into());
    }
    let mut parts = Vec::new();
    let mut corner = 0u32;
    for (placed, identity) in world.placements.iter().zip(&sources) {
        let geometry = &world.models[placed.model];
        let selected = identity.record_offset == MZB_RECORD as usize
            && expected(identity.ordinal as u32).is_some();
        let promoted = policy == BumpPolicy::UncompressedLevelZero
            && geometry.pieces.iter().flat_map(|p| &p.models).all(|m| {
                bump_ids.contains_key(&<[u8; 8]>::try_from(&m.texture_name[8..]).unwrap())
            });
        let [rx, ry, rz] = placed.object.rotation;
        let placement = Mat4::from_translation(Vec3::from(placed.object.translation))
            * Mat4::from_rotation_z(rz)
            * Mat4::from_rotation_y(ry)
            * Mat4::from_rotation_x(rx)
            * Mat4::from_scale(Vec3::from(placed.object.scale));
        for (piece, p) in geometry.pieces.iter().enumerate() {
            for (section, m) in p.models.iter().enumerate() {
                let triangles = m.triangles();
                let start = corner;
                corner = corner
                    .checked_add(
                        u32::try_from(triangles.len() * 3)
                            .map_err(|_| "apparatus corner count overflow")?,
                    )
                    .ok_or("apparatus corner count overflow")?;
                if !selected {
                    continue;
                }
                if !matches!(m.blend, 0 | 0x8000)
                    || geometry.vertex_format != 1
                    || geometry.pieces.len() != 1
                {
                    return Err("unsupported apparatus model layout/material".into());
                }
                let indices = table
                    .placement_indices()
                    .get(identity.ordinal)
                    .ok_or("apparatus original ordinal absent")?;
                let names = table
                    .names_for_placement(identity.ordinal)
                    .ok_or("apparatus light slots absent")?;
                let lights = std::array::from_fn(|i| {
                    names[i].map(|name| LightRef {
                        source_index: indices[i] as u16,
                        name,
                    })
                });
                let mut mesh = MeshData::new();
                let mut uv = Vec::new();
                let mut alpha = Vec::new();
                let mut tangents = Vec::new();
                let mut source_vertices = Vec::new();
                for mut tri in triangles {
                    let original = tri;
                    let mirrored = placed.object.scale.into_iter().product::<f32>() < 0.;
                    if mirrored {
                        tri.swap(1, 2);
                    }
                    for i in 0..3 {
                        let source_i = if mirrored { [0, 2, 1][i] } else { i };
                        let a = &m.vertices[tri[i] as usize];
                        let b = &m.vertices[original[(source_i + 1) % 3] as usize];
                        let c = &m.vertices[original[(source_i + 2) % 3] as usize];
                        mesh.indices.push(mesh.vertices.len() as u32);
                        mesh.vertices.push(MeshVertex::new(
                            a.position,
                            a.normal,
                            [16, 8, 0].map(|n| ((a.color >> n) & 255) as f32 / 255.),
                        ));
                        alpha.push((a.color >> 24) as f32 / 255.);
                        uv.push(a.uv);
                        source_vertices.push(tri[i]);
                        if promoted {
                            tangents.push(tangent(a, b, c)?);
                        }
                    }
                }
                let (model_record, model_sha256) = identities[placed.model];
                parts.push(Part {
                    placement: identity.ordinal as u32,
                    placement_record: identity.record_offset as u32,
                    placement_tag: identity.record_tag,
                    model_name: geometry.model_name,
                    model_record,
                    model_sha256,
                    piece: piece as u16,
                    section: section as u16,
                    corners: start..corner,
                    source_vertices,
                    source_placement: placement.to_cols_array_2d(),
                    lights,
                    material_word: m.blend,
                    alpha_test: geometry.model_name[0] == b'_',
                    base_image: base_ids.get(&m.texture_name).copied(),
                    bump_image: promoted
                        .then(|| bump_ids[&<[u8; 8]>::try_from(&m.texture_name[8..]).unwrap()]),
                    mesh,
                    uv,
                    alpha,
                    tangents,
                });
            }
        }
    }
    let cache = Cache {
        scene: SCENE,
        source_sha256: sha(source),
        bump_source_sha256: sha(bump),
        policy,
        baseline_sha256: visual_identity(&baseline, &surface)?,
        baseline_corners: corner,
        parts,
        images,
    };
    cache.validate()?;
    Ok(cache)
}
