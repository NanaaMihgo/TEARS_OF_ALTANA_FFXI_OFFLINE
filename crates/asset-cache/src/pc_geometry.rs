//! PC body geometry under the owned client's rules, for all eight races.
//!
//! Read-only verification layer: it assembles the default (model 0) body
//! through the original gear tables, skins it with the client's per-influence
//! mirror and pre-weighted position rules, and evaluates the skeleton's
//! semantic point table. It does not admit bodies to gameplay or caches.
use crate::{
    character::{self, AnimatedCharacter},
    original_body,
};
use engine::{
    mesh::MeshData,
    surface::{MeshSurface, RgbaImage},
};
use formats::{
    equipment_info::{self, EquipmentInfo},
    ftable::FileTables,
    motion::Motion,
    pc_tables::{self, GearTable, LookRace, ModelSlot, MotionCategory},
    skeleton::{self, point, BodySize, SemanticTable, Skeleton},
    skinned::CharacterMesh,
};
use glam::{Mat4, Vec3};
use std::path::Path;

type Result<T> = std::result::Result<T, String>;
const FILE_LIMIT: u64 = 16 * 1024 * 1024;

/// Uniform actor-root scale for a race and body size, read from that race's
/// skeleton `info` bytes. Not yet applied by gameplay.
pub fn actor_scale(skeleton_info: &[u8; 16], size: BodySize) -> f32 {
    skeleton::uniform_scale(skeleton_info, size)
}

/// Bones that weapons bind to, per race (from all owned models). `main`
/// lists (weapon motion class, bones).
pub struct WeaponBones {
    pub main: &'static [(u8, &'static [u16])],
    pub dual_sub: &'static [u16],
    pub shield: u16,
    pub empty_dummy: u16,
    /// The ranged bone; its four following siblings carry quiver/ammo parts.
    pub ranged: u16,
}

pub fn weapon_bones(race: LookRace) -> WeaponBones {
    use LookRace::*;
    match race {
        HumeMale => WeaponBones {
            main: &[
                (0, &[5, 6]),
                (1, &[5]),
                (2, &[3]),
                (3, &[10]),
                (4, &[17]),
                (5, &[13, 15]),
                (6, &[8]),
                (7, &[11]),
                (8, &[13]),
                (10, &[68]),
            ],
            dual_sub: &[19, 20, 21, 22, 23, 24],
            shield: 87,
            empty_dummy: 85,
            ranged: 89,
        },
        HumeFemale => WeaponBones {
            main: &[
                (0, &[73]),
                (1, &[95]),
                (2, &[86]),
                (3, &[93]),
                (4, &[71, 90]),
                (5, &[77, 92]),
                (6, &[83]),
                (7, &[77]),
            ],
            dual_sub: &[75, 84, 88, 96],
            shield: 54,
            empty_dummy: 94,
            ranged: 78,
        },
        ElvaanMale => WeaponBones {
            main: &[
                (0, &[77]),
                (1, &[79, 80]),
                (2, &[79]),
                (3, &[85]),
                (4, &[91]),
                (5, &[87]),
                (6, &[82]),
                (7, &[89]),
                (8, &[87]),
                (9, &[84]),
            ],
            dual_sub: &[93, 94, 95, 96, 97],
            shield: 68,
            empty_dummy: 98,
            ranged: 72,
        },
        ElvaanFemale => WeaponBones {
            main: &[
                (0, &[33, 34, 38]),
                (1, &[31]),
                (2, &[36, 45]),
                (3, &[41]),
                (5, &[39]),
                (6, &[41, 43]),
                (7, &[36]),
            ],
            dual_sub: &[47, 48, 49, 50, 51],
            shield: 94,
            empty_dummy: 52,
            ranged: 26,
        },
        TarutaruMale | TarutaruFemale => WeaponBones {
            main: &[
                (0, &[50]),
                (1, &[52, 53, 57]),
                (2, &[55, 60, 62, 64]),
                (3, &[58]),
                (4, &[52, 53, 58]),
                (5, &[60, 62]),
            ],
            dual_sub: &[66, 67, 68, 69, 70],
            shield: 28,
            empty_dummy: 71,
            ranged: 45,
        },
        Mithra => WeaponBones {
            main: &[
                (0, &[84]),
                (1, &[104]),
                (2, &[84, 106]),
                (3, &[94]),
                (4, &[82, 94, 101]),
                (5, &[103]),
                (6, &[88]),
                (7, &[88]),
                (8, &[84, 97]),
            ],
            dual_sub: &[86, 95, 99, 107],
            shield: 65,
            empty_dummy: 105,
            ranged: 89,
        },
        Galka => WeaponBones {
            main: &[
                (0, &[80]),
                (1, &[82, 83, 87]),
                (2, &[82, 83]),
                (3, &[85, 88, 94]),
                (4, &[88]),
                (5, &[90, 92]),
                (6, &[92]),
                (7, &[90]),
                (8, &[85]),
            ],
            dual_sub: &[96, 97, 98, 99, 100],
            shield: 74,
            empty_dummy: 101,
            ranged: 102,
        },
    }
}

/// The original model tables needed to assemble any PC body.
pub struct Tables {
    gear: [GearTable; 8],
    movement: [u16; 8],
    files: FileTables,
}
impl Tables {
    pub fn open(root: &Path) -> Result<Self> {
        let dll = original_body::read_client(root).map(|(dll, _)| dll)?;
        Ok(Self {
            gear: pc_tables::gear_tables(&dll).map_err(|e| e.to_string())?,
            movement: pc_tables::motion_table(&dll, MotionCategory::Movement)
                .map_err(|e| e.to_string())?
                .bases,
            files: FileTables::open(root).map_err(|e| e.to_string())?,
        })
    }
    fn read(&self, root: &Path, id: u32) -> Result<(String, Vec<u8>)> {
        let path = self
            .files
            .resolve(id as usize)
            .ok_or_else(|| format!("Unowned original file id {id}"))?
            .relative_path();
        let full = root.join(&path);
        let len = std::fs::metadata(&full).map_err(|e| e.to_string())?.len();
        if len > FILE_LIMIT {
            return Err(format!("{path} exceeds file bound"));
        }
        Ok((path, std::fs::read(&full).map_err(|e| e.to_string())?))
    }
    /// Relative path of a race's movement file plus `offset` (0 skeleton and
    /// part 0, 1 part 1 without a shield, 2 part 1 with a shield, 3/4 waist).
    pub(crate) fn movement_path(&self, race: LookRace, offset: u32) -> Result<String> {
        if offset > 4 {
            return Err("Movement file offset outside the part files".into());
        }
        let id = u32::from(self.movement[race as usize - 1]) + offset;
        Ok(self
            .files
            .resolve(id as usize)
            .ok_or_else(|| format!("Unowned original file id {id}"))?
            .relative_path())
    }
    /// The file of one slot model under the client's lookup: its file id,
    /// relative path and bytes.
    pub fn slot_file(
        &self,
        root: &Path,
        race: LookRace,
        slot: ModelSlot,
        model: u16,
    ) -> Result<(u32, String, Vec<u8>)> {
        let id = self.gear[race as usize - 1]
            .client_resolve(slot, model)
            .ok_or_else(|| format!("{race:?} {slot:?} model {model} has no file"))?;
        let (path, bytes) = self.read(root, id)?;
        Ok((id, path, bytes))
    }
    /// The skeleton `info` record of a race's movement file.
    pub fn skeleton_info(&self, root: &Path, race: LookRace) -> Result<[u8; 16]> {
        let (_, bytes) = self.read(root, u32::from(self.movement[race as usize - 1]))?;
        Ok(equipment_info::collect(&bytes)
            .map_err(|e| e.to_string())?
            .ok_or("Skeleton file lacks info record")?
            .raw)
    }
}

/// Face-slot model of a creation face (0..7) and hair (0 = A, 1 = B): the
/// pairs 2f / 2f+1 share their mesh layout in every race, so the pair is the
/// face and its member the hair (even = A).
pub fn face_model(face: u8, hair: u8) -> u16 {
    2 * u16::from(face) + u16::from(hair)
}

/// One loaded source file of an assembled body.
#[derive(Clone, Debug)]
pub struct Source {
    pub label: &'static str,
    pub file_id: u32,
    pub path: String,
}

/// A skinned part with the slot that supplied it.
#[derive(Clone, Debug)]
pub struct SlotPart {
    pub slot: ModelSlot,
    pub mesh: CharacterMesh,
}

pub struct Body {
    pub race: LookRace,
    pub skeleton: Skeleton,
    pub semantic: SemanticTable,
    pub skeleton_info: [u8; 16],
    pub parts: Vec<SlotPart>,
    pub weapon_info: [Option<EquipmentInfo>; 3],
    pub waist_variant: u8,
    pub clips: Vec<Motion>,
    images: Vec<([u8; 16], RgbaImage)>,
    pub sources: Vec<Source>,
}

const ARMOR: [(ModelSlot, &str); 6] = [
    (ModelSlot::Face, "face"),
    (ModelSlot::Head, "head"),
    (ModelSlot::Body, "body"),
    (ModelSlot::Hands, "hands"),
    (ModelSlot::Legs, "legs"),
    (ModelSlot::Feet, "feet"),
];
const WEAPONS: [(ModelSlot, &str); 3] = [
    (ModelSlot::Main, "main"),
    (ModelSlot::Sub, "sub"),
    (ModelSlot::Ranged, "ranged"),
];

fn merge_image(images: &mut Vec<([u8; 16], RgbaImage)>, id: [u8; 16], image: RgbaImage) {
    // The first file to supply a name wins, as in a shared texture registry.
    if !images.iter().any(|(name, _)| *name == id) {
        images.push((id, image));
    }
}

impl Body {
    /// Assemble the default body (face 0 hair A, every other slot model 0)
    /// with the client's model lookup.
    pub fn load_default(root: &Path, tables: &Tables, race: LookRace) -> Result<Self> {
        let r = race as usize - 1;
        let table = &tables.gear[r];
        let movement = u32::from(tables.movement[r]);
        let mut sources = Vec::new();
        let (path, skel_bytes) = tables.read(root, movement)?;
        sources.push(Source {
            label: "skeleton+part0",
            file_id: movement,
            path,
        });
        let records = formats::rom::walk_chunks(&skel_bytes).map_err(|e| e.to_string())?;
        let skel_records: Vec<_> = records
            .iter()
            .filter(|c| c.declared & 0x7f == 0x29)
            .collect();
        if skel_records.len() != 1 {
            return Err("Movement file lacks exactly one skeleton".into());
        }
        let skeleton =
            skeleton::parse_record(&skel_bytes, skel_records[0]).map_err(|e| e.to_string())?;
        let semantic = skeleton::parse_semantic_table(&skel_bytes, skel_records[0])
            .map_err(|e| e.to_string())?;
        let skeleton_info = equipment_info::collect(&skel_bytes)
            .map_err(|e| e.to_string())?
            .ok_or("Skeleton file lacks info record")?
            .raw;
        let mut clips = formats::motion::collect(&skel_bytes).map_err(|e| e.to_string())?;
        // Part-1 movement clips without a shield.
        let (path, bytes) = tables.read(root, movement + 1)?;
        sources.push(Source {
            label: "part1",
            file_id: movement + 1,
            path,
        });
        clips.extend(formats::motion::collect(&bytes).map_err(|e| e.to_string())?);

        let mut parts = Vec::new();
        let mut images = Vec::new();
        let mut infos = Vec::new();
        for (slot, label) in ARMOR.into_iter().chain(WEAPONS) {
            let id = table
                .client_resolve(slot, 0)
                .ok_or_else(|| format!("{label} model 0 has no file"))?;
            let (path, bytes) = tables.read(root, id)?;
            let meshes = formats::skinned::collect(&bytes)
                .map_err(|e| format!("{race:?} {label} {path}: {e}"))?;
            sources.push(Source {
                label,
                file_id: id,
                path,
            });
            for mesh in meshes {
                parts.push(SlotPart { slot, mesh });
            }
            for t in formats::texture::textures(&bytes).map_err(|e| e.to_string())? {
                merge_image(
                    &mut images,
                    t.name,
                    RgbaImage {
                        width: t.width,
                        height: t.height,
                        pixels: t.decode_rgba(),
                    },
                );
            }
            infos.push(equipment_info::collect(&bytes).map_err(|e| e.to_string())?);
        }
        let waist_variant = match &infos[2] {
            Some(info) => info.waist_variant().map_err(|e| e.to_string())?,
            None => 0,
        };
        if waist_variant != 0 {
            let id = movement + 2 + u32::from(waist_variant);
            let (path, bytes) = tables.read(root, id)?;
            sources.push(Source {
                label: "part2",
                file_id: id,
                path,
            });
            clips.extend(formats::motion::collect(&bytes).map_err(|e| e.to_string())?);
        }
        if clips
            .iter()
            .flat_map(|c| &c.bones)
            .any(|b| b.bone_index as usize >= skeleton.bones.len())
        {
            return Err("Motion track outside race skeleton".into());
        }
        Ok(Self {
            race,
            skeleton,
            semantic,
            skeleton_info,
            parts,
            weapon_info: [infos[6].clone(), infos[7].clone(), infos[8].clone()],
            waist_variant,
            clips,
            images,
            sources,
        })
    }

    pub fn scale(&self, size: BodySize) -> f32 {
        actor_scale(&self.skeleton_info, size)
    }

    /// Unanimated skeleton under the original pose convention.
    pub fn bind_pose(&self) -> Result<Vec<Mat4>> {
        let local = character::sample_original_locals(&self.skeleton, &[], 0.)
            .map_err(|e| e.to_string())?;
        character::original_global_pose(&self.skeleton, &local, &[]).map_err(|e| e.to_string())
    }

    /// One frame of a motion family, composing parts 0, 1 and (when the body
    /// has a lower-garment bank) 2.
    pub fn family_pose(&self, family: [u8; 3], frame: f32) -> Result<Vec<Mat4>> {
        let mut clips = Vec::new();
        for part in 0..if self.waist_variant == 0 { 2 } else { 3 } {
            let tag = [family[0], family[1], family[2], b'0' + part];
            let clip = self
                .clips
                .iter()
                .find(|c| c.tag == tag)
                .ok_or_else(|| format!("Missing clip {}", String::from_utf8_lossy(&tag)))?;
            clips.push(clip);
        }
        character::sample_original_pose_clamped(&self.skeleton, &clips, frame)
            .map_err(|e| e.to_string())
    }

    pub fn idle_pose(&self) -> Result<Vec<Mat4>> {
        self.family_pose(*b"idl", 0.)
    }

    /// Point world position in source coordinates. PC points carry no
    /// rotation, so the bone transform applied to the offset is the position.
    pub fn point(&self, pose: &[Mat4], index: usize) -> Result<Vec3> {
        let p = self.semantic.get(index);
        if p.rotation != [0.; 3] {
            return Err("Rotated semantic point".into());
        }
        let bone = pose
            .get(usize::from(p.bone))
            .ok_or("Semantic point bone outside pose")?;
        Ok(bone.transform_point3(Vec3::from_array(p.offset)))
    }

    fn character(&self, include: impl Fn(&SlotPart) -> bool) -> AnimatedCharacter {
        AnimatedCharacter {
            binding: Default::default(),
            skeleton: self.skeleton.clone(),
            parts: self
                .parts
                .iter()
                .filter(|p| include(p))
                .map(|p| p.mesh.clone())
                .collect(),
            clips: Vec::new(),
            images: self.images.clone(),
            alternate_surface: None,
            original: None,
        }
    }

    /// Rendered mesh (engine presentation) and its matching surface.
    pub fn render(&self, pose: &[Mat4]) -> Result<(MeshData, MeshSurface)> {
        let character = self.character(|_| true);
        let mesh = character::pose_mesh(&character.parts, pose).map_err(|e| e.to_string())?;
        let mut surface = character.surface().map_err(|e| e.to_string())?;
        let mut at = 0;
        for part in &character.parts {
            for mirrored in [false, true] {
                if mirrored && part.header_words[2] & 1 == 0 {
                    continue;
                }
                for face in &part.faces {
                    let cutoff = crate::original_gear::alpha_cutoff(face)?;
                    for v in &mut surface.vertices[at..at + 3] {
                        v.alpha_cutoff = cutoff;
                    }
                    at += 3;
                }
            }
        }
        if at != surface.vertices.len() || mesh.vertices.len() != at {
            return Err("Surface/mesh topology mismatch".into());
        }
        Ok((mesh, surface))
    }
}

/// Resolved bone of one influence for the normal or mirrored copy.
fn influence_bone(part: &CharacterMesh, raw: u16, mirrored: bool) -> Result<usize> {
    character::binding(part, raw, mirrored)
        .map(|(bone, _)| bone)
        .map_err(|e| e.to_string())
}

/// Skin one vertex in source coordinates: sum of R*p + w*T over influences,
/// with p and n reflected per influence for the mirrored copy.
pub fn skin_vertex(
    part: &CharacterMesh,
    vertex: &formats::skinned::SkinVertex,
    pose: &[Mat4],
    mirrored: bool,
) -> Result<(Vec3, Vec3)> {
    let mut position = Vec3::ZERO;
    let mut normal = Vec3::ZERO;
    for i in 0..usize::from(vertex.influence_count) {
        let (bone, axis) =
            character::binding(part, vertex.bindings[i], mirrored).map_err(|e| e.to_string())?;
        let m = pose.get(bone).ok_or("Influence outside pose")?;
        let mut p = Vec3::from_array(vertex.positions[i]);
        let mut n = Vec3::from_array(vertex.normals[i]);
        if let Some(axis) = axis {
            p[axis] = -p[axis];
            n[axis] = -n[axis];
        }
        position += m.transform_vector3(p) + m.w_axis.truncate() * vertex.weights[i];
        normal += m.transform_vector3(n);
    }
    Ok((position, normal))
}

fn copies(part: &CharacterMesh) -> &'static [bool] {
    if part.header_words[2] & 1 == 0 {
        &[false]
    } else {
        &[false, true]
    }
}

/// Source-space vertex centroid of one copy of the given parts.
fn centroid<'a>(
    parts: impl Iterator<Item = &'a CharacterMesh>,
    pose: &[Mat4],
    mirrored: bool,
) -> Result<Option<Vec3>> {
    let mut sum = Vec3::ZERO;
    let mut n = 0;
    for part in parts {
        if mirrored && part.header_words[2] & 1 == 0 {
            continue;
        }
        for v in &part.vertices {
            sum += skin_vertex(part, v, pose, mirrored)?.0;
            n += 1;
        }
    }
    Ok((n != 0).then(|| sum / n as f32))
}

/// Measurements and verdicts for one race. Heights are source units above
/// the lowest posed vertex (source Y points down).
#[derive(Debug, Clone)]
pub struct Report {
    pub race: LookRace,
    pub bones: usize,
    pub parts: usize,
    pub vertices: usize,
    pub influences: usize,
    pub kind_counts: [usize; 4],
    /// Parts with identity-reflection (kind 0) influences, by slot and tag.
    pub kind_zero_parts: Vec<(ModelSlot, [u8; 4])>,
    pub mirrored_parts: usize,
    pub symmetry_error: f32,
    pub height: f32,
    pub scales: [f32; 3],
    pub hand_error: [f32; 2],
    pub weapon_hand_error: [f32; 2],
    pub foot_height: [f32; 2],
    pub focus_height: f32,
    pub head_height: f32,
    pub hit_height: [f32; 2],
    pub overhead_height: f32,
    pub collision_radius: f32,
    pub free_bones: Vec<usize>,
    /// True when the shield bone is in the root-level block, not the arm.
    pub shield_root_level: bool,
    pub weapon_model_bones: [Vec<usize>; 3],
    pub weapon_class: Option<u8>,
    pub failures: Vec<String>,
}

/// Bones whose unanimated world position is the actor origin: the root
/// level weapon block that motions place in actor space.
fn origin_bones(pose: &[Mat4]) -> Vec<usize> {
    pose.iter()
        .enumerate()
        .skip(1)
        .filter(|(_, m)| m.w_axis.truncate().length() < 1e-3)
        .map(|(i, _)| i)
        .collect()
}

pub fn audit(body: &Body) -> Result<Report> {
    let mut failures = Vec::new();
    let bones = body.skeleton.bones.len();
    let bind = body.bind_pose()?;
    let idle = body.idle_pose()?;

    // Bindings: every influence of both copies resolves to a real bone, and
    // weights of every vertex sum to one.
    let mut vertices = 0;
    let mut influences = 0;
    let mut kind_counts = [0usize; 4];
    let mut mirrored_parts = 0;
    let mut kind_zero = Vec::new();
    for p in &body.parts {
        let m = &p.mesh;
        if m.header_words[2] & 1 != 0 {
            mirrored_parts += 1;
        }
        for v in &m.vertices {
            vertices += 1;
            let n = usize::from(v.influence_count);
            if !(1..=2).contains(&n) {
                failures.push(format!("{:?} influence count {n}", p.slot));
                continue;
            }
            let sum: f32 = v.weights[..n].iter().sum();
            if (sum - 1.).abs() > 1e-4 || v.weights[..n].iter().any(|w| !(0. ..=1.).contains(w)) {
                failures.push(format!("{:?} weights sum {sum}", p.slot));
            }
            for &raw in &v.bindings[..n] {
                influences += 1;
                kind_counts[usize::from(raw >> 14)] += 1;
                if raw >> 14 == 0 && !kind_zero.contains(&(p.slot, m.tag)) {
                    kind_zero.push((p.slot, m.tag));
                }
                for &mirrored in copies(m) {
                    match influence_bone(m, raw, mirrored) {
                        Ok(b) if b < bones => {}
                        Ok(b) => failures.push(format!("{:?} bone {b} outside {bones}", p.slot)),
                        Err(e) => failures.push(format!("{:?} binding: {e}", p.slot)),
                    }
                }
            }
        }
    }
    if !failures.is_empty() {
        return Ok(Report::failed(body, failures));
    }

    // Rendered geometry: finite, and consistent with the per-vertex skin.
    let (mesh, _) = body.render(&idle)?;
    if mesh
        .vertices
        .iter()
        .any(|v| v.position.iter().chain(&v.normal).any(|x| !x.is_finite()))
    {
        failures.push("nonfinite posed vertex".into());
    }

    // Mirror symmetry in the unanimated pose about the lateral plane z = 0.
    let mut symmetry_error = 0f32;
    for p in body
        .parts
        .iter()
        .filter(|p| p.mesh.header_words[2] & 1 != 0)
    {
        for v in &p.mesh.vertices {
            let a = skin_vertex(&p.mesh, v, &bind, false)?.0;
            let b = skin_vertex(&p.mesh, v, &bind, true)?.0;
            symmetry_error = symmetry_error.max(b.distance(Vec3::new(a.x, a.y, -a.z)));
        }
    }

    // Idle extents in source coordinates (Y down): ground is the largest y.
    let mut ground = f32::MIN;
    let mut top = f32::MAX;
    for p in &body.parts {
        for &mirrored in copies(&p.mesh) {
            for v in &p.mesh.vertices {
                let y = skin_vertex(&p.mesh, v, &idle, mirrored)?.0.y;
                ground = ground.max(y);
                top = top.min(y);
            }
        }
    }
    let height = ground - top;
    let up = |v: Vec3| ground - v.y;

    let point = |i| body.point(&idle, i);
    let hands_mesh = || {
        body.parts
            .iter()
            .filter(|p| p.slot == ModelSlot::Hands)
            .map(|p| &p.mesh)
    };
    let right = point(point::RIGHT_HAND)?;
    let left = point(point::LEFT_HAND)?;
    let mut hand_error = [f32::NAN; 2];
    if let (Some(a), Some(b)) = (
        centroid(hands_mesh(), &idle, false)?,
        centroid(hands_mesh(), &idle, true)?,
    ) {
        // The two hand copies, matched to the nearer point pairing.
        let direct = [right.distance(a), left.distance(b)];
        let swapped = [right.distance(b), left.distance(a)];
        hand_error = if direct[0] + direct[1] <= swapped[0] + swapped[1] {
            direct
        } else {
            swapped
        };
    } else {
        failures.push("no hand part".into());
    }
    let limit = 0.1 * height;
    if hand_error.iter().any(|e| e.is_nan() || *e > limit) {
        failures.push(format!("hand points {hand_error:?} exceed {limit}"));
    }
    if right.z >= 0. || left.z <= 0. {
        failures.push("hand points not on -Z (right) / +Z (left)".into());
    }
    let pos = |i: usize| -> Vec3 {
        idle[usize::from(body.semantic.get(i).bone)]
            .w_axis
            .truncate()
    };
    let weapon_hand_error = [
        pos(point::RIGHT_WEAPON_HAND).distance(right),
        pos(point::LEFT_WEAPON_HAND).distance(left),
    ];
    if weapon_hand_error.iter().any(|e| e.is_nan() || *e > limit) {
        failures.push(format!(
            "weapon-hand bones {weapon_hand_error:?} exceed {limit}"
        ));
    }

    let feet = [up(point(point::RIGHT_FOOT)?), up(point(point::LEFT_FOOT)?)];
    if feet.iter().any(|h| h.is_nan() || *h > 0.06 * height) {
        failures.push(format!("foot points {feet:?} not at the ground"));
    }
    let focus_height = 0.91 * up(point(point::CAMERA_FOCUS)?);
    let head_height = up(point(point::HEAD_SEATED)?);
    // The camera height lies in the head; the seated head point lies inside
    // the head too (Tarutaru heads are a large share of the body).
    if !(0.75 * height..=1.05 * height).contains(&focus_height)
        || !(0.6 * height..=1.0 * height).contains(&head_height)
    {
        failures.push(format!(
            "camera focus {focus_height} not near head {head_height} (height {height})"
        ));
    }
    let mut hit = [f32::MAX, f32::MIN];
    for i in point::HIT_FIRST..point::HIT_FIRST + point::HIT_COUNT {
        let h = up(point(i)?);
        hit = [hit[0].min(h), hit[1].max(h)];
    }
    if hit[0] < 0.3 * height || hit[1] > 0.8 * height {
        failures.push(format!("hit points {hit:?} outside chest band"));
    }
    let overhead_height = up(point(point::OVERHEAD)?);
    if overhead_height < 0.95 * height {
        failures.push(format!(
            "overhead {overhead_height} below head top {height}"
        ));
    }
    let collision_radius = 0.8 * body.semantic.collision_extent();

    // Weapon bones: the spec's table exists in this skeleton. The ranged bone
    // is root-level (at the origin unanimated); its four followers and the
    // main-class bones belong to that free block (directly or as children),
    // except bones that are the hand bones themselves. Whether the shield
    // bone rides the forearm or the free block is reported, not assumed.
    let wb = weapon_bones(body.race);
    let free_bones = origin_bones(&bind);
    let mut shield_root_level = false;
    let in_free_block = |mut b: usize| -> bool {
        loop {
            if free_bones.contains(&b) {
                return true;
            }
            if b == 0 || b >= bones {
                return false;
            }
            b = usize::from(body.skeleton.bones[b].parent);
        }
    };
    let mut listed: Vec<u16> = wb
        .main
        .iter()
        .flat_map(|(_, b)| b.iter().copied())
        .collect();
    listed.extend(wb.dual_sub);
    listed.extend([wb.shield, wb.empty_dummy]);
    listed.extend(wb.ranged..wb.ranged + 5);
    if let Some(b) = listed.iter().find(|b| usize::from(**b) >= bones) {
        failures.push(format!("weapon bone {b} outside skeleton"));
    } else {
        if !free_bones.contains(&usize::from(wb.ranged)) {
            failures.push(format!("ranged bone {} is not root-level", wb.ranged));
        }
        for b in wb.ranged + 1..wb.ranged + 5 {
            if !in_free_block(usize::from(b)) {
                failures.push(format!("ranged follower {b} outside the free block"));
            }
        }
        shield_root_level = in_free_block(usize::from(wb.shield));
        let hand = [
            body.semantic.left_weapon_hand().bone,
            body.semantic.right_weapon_hand().bone,
        ];
        for (class, list) in wb.main {
            for b in *list {
                if !hand.contains(b) && !in_free_block(usize::from(*b)) {
                    failures.push(format!("main class {class} bone {b} not in the free block"));
                }
            }
        }
    }
    let mut weapon_model_bones: [Vec<usize>; 3] = Default::default();
    for (i, (slot, _)) in WEAPONS.iter().enumerate() {
        let mut set = std::collections::BTreeSet::new();
        for p in body.parts.iter().filter(|p| p.slot == *slot) {
            for v in &p.mesh.vertices {
                for &raw in &v.bindings[..usize::from(v.influence_count)] {
                    for &mirrored in copies(&p.mesh) {
                        set.insert(influence_bone(&p.mesh, raw, mirrored)?);
                    }
                }
            }
        }
        weapon_model_bones[i] = set.into_iter().collect();
    }
    let weapon_class = body.weapon_info[0]
        .as_ref()
        .and_then(|i| i.weapon_animation())
        .map(|(class, _)| class);
    // Bare-hand (fist) models bind to the weapon-hand bones themselves.
    let allowed: Vec<usize> = listed
        .iter()
        .map(|b| usize::from(*b))
        .chain([
            0,
            usize::from(body.semantic.left_weapon_hand().bone),
            usize::from(body.semantic.right_weapon_hand().bone),
        ])
        .collect();
    for (i, set) in weapon_model_bones.iter().enumerate() {
        if let Some(b) = set.iter().find(|b| !allowed.contains(b)) {
            failures.push(format!(
                "{} model 0 binds bone {b} outside the weapon table",
                WEAPONS[i].1
            ));
        }
    }

    Ok(Report {
        race: body.race,
        bones,
        parts: body.parts.len(),
        vertices,
        influences,
        kind_counts,
        kind_zero_parts: kind_zero,
        mirrored_parts,
        symmetry_error,
        height,
        scales: BodySize::ALL.map(|s| body.scale(s)),
        hand_error,
        weapon_hand_error,
        foot_height: feet,
        focus_height,
        head_height,
        hit_height: hit,
        overhead_height,
        collision_radius,
        free_bones,
        shield_root_level,
        weapon_model_bones,
        weapon_class,
        failures,
    })
}

impl Report {
    fn failed(body: &Body, failures: Vec<String>) -> Self {
        Self {
            race: body.race,
            bones: body.skeleton.bones.len(),
            parts: body.parts.len(),
            vertices: 0,
            influences: 0,
            kind_counts: [0; 4],
            kind_zero_parts: Vec::new(),
            mirrored_parts: 0,
            symmetry_error: f32::NAN,
            height: f32::NAN,
            scales: BodySize::ALL.map(|s| body.scale(s)),
            hand_error: [f32::NAN; 2],
            weapon_hand_error: [f32::NAN; 2],
            foot_height: [f32::NAN; 2],
            focus_height: f32::NAN,
            head_height: f32::NAN,
            hit_height: [f32::NAN; 2],
            overhead_height: f32::NAN,
            collision_radius: f32::NAN,
            free_bones: Vec::new(),
            shield_root_level: false,
            weapon_model_bones: Default::default(),
            weapon_class: None,
            failures,
        }
    }
    pub fn passed(&self) -> bool {
        self.failures.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weapon_tables_cover_every_race_with_distinct_ranged_blocks() {
        for race in LookRace::ALL {
            let wb = weapon_bones(race);
            assert!(!wb.main.is_empty() && !wb.dual_sub.is_empty());
            assert!(!wb.dual_sub.contains(&wb.shield));
            assert!(!(wb.ranged..wb.ranged + 5).contains(&wb.shield));
        }
    }

    #[test]
    fn owned_default_bodies_pass_geometry_rules_for_all_races() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = Path::new(&root);
        let tables = Tables::open(root).unwrap();
        let expected = [
            [0.95, 1., 1.05],
            [0.95, 1., 1.05],
            [0.95, 1., 1.05],
            [0.95, 1., 1.05],
            [0.82, 0.87, 0.92],
            [0.82, 0.87, 0.92],
            [0.89, 0.93, 0.97],
            [0.92, 0.96, 1.],
        ];
        for (race, scales) in LookRace::ALL.into_iter().zip(expected) {
            let body = Body::load_default(root, &tables, race).unwrap();
            let report = audit(&body).unwrap();
            assert!(report.passed(), "{race:?}: {:?}", report.failures);
            assert_eq!(report.scales, scales, "{race:?}");
        }
    }
}
