//! Composed original armor with prepared, atomic presentation replacement.
//!
//! Closed source MODEL ordinals only. This does not join item IDs, grant gear,
//! admit gameplay bodies or change legacy player/NPC/companion rendering.
use crate::{
    character::{self, AnimatedCharacter, Locomotion},
    original_body,
    rig_probe::{self, SourceFile},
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
    skinned::CharacterMesh,
};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{Arc, Weak},
};

type Result<T> = std::result::Result<T, String>;
const SOURCES: &str = include_str!("original_gear_sources.tsv");
const ARMOR_SLOTS: [ModelSlot; 5] = [
    ModelSlot::Head,
    ModelSlot::Body,
    ModelSlot::Hands,
    ModelSlot::Legs,
    ModelSlot::Feet,
];
const CACHE_LIMIT: usize = 128 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Outfit {
    /// Original head/body/hands/legs/feet model ordinals, not item IDs.
    pub models: [u16; 5],
}
impl Outfit {
    pub const BASE: Self = Self { models: [0; 5] };
}

/// Authored visual policy for the existing 30 artifact ARMOR rewards. Original
/// models are selected by this engine; this is not a retail item/model join.
/// Weapon visual assignments are separate in `original_weapon`; neither API
/// grants gameplay admission or establishes complete action coverage.
pub fn artifact_armor_model(item: world_core::inventory::Item) -> Option<(ModelSlot, u16)> {
    use world_core::artifact_chains::{self, Chain, Piece};
    let step = artifact_chains::tables().iter().find(|s| s.item == item)?;
    let slot = match step.piece {
        Piece::Weapon => return None,
        Piece::Head => ModelSlot::Head,
        Piece::Body => ModelSlot::Body,
        Piece::Hands => ModelSlot::Hands,
        Piece::Legs => ModelSlot::Legs,
        Piece::Feet => ModelSlot::Feet,
    };
    let model = match step.chain {
        Chain::Warrior => 64,
        Chain::Monk => 66,
        Chain::WhiteMage => 68,
        Chain::BlackMage => 70,
        Chain::RedMage => 72,
        Chain::Thief => 74,
    };
    Some((slot, model))
}

pub(crate) fn source(race: LookRace, slot: &str, model: u16) -> Result<SourceFile> {
    let mut found = None;
    for line in SOURCES.lines().filter(|s| !s.starts_with('#')) {
        let fields: Vec<_> = line.split('\t').collect();
        if fields.len() != 6 {
            return Err("Invalid closed gear manifest".into());
        }
        if fields[0].parse::<u8>().ok() == Some(race as u8)
            && fields[1] == slot
            && fields[2].parse::<u16>().ok() == Some(model)
        {
            if found.is_some() {
                return Err("Duplicate closed gear mapping".into());
            }
            found = Some(SourceFile {
                path: fields[5],
                sha256: fields[4],
                bytes: fields[3]
                    .parse()
                    .map_err(|_| "Invalid gear source extent")?,
            });
        }
    }
    found.ok_or("Unverified original gear model/waist variant".into())
}

pub(crate) struct Piece {
    pub(crate) parts: Vec<CharacterMesh>,
    pub(crate) images: Vec<([u8; 16], RgbaImage)>,
    pub(crate) info: Option<EquipmentInfo>,
    decoded_bytes: usize,
}
impl Piece {
    pub(crate) fn decode(bytes: &[u8]) -> Result<Self> {
        let parts = formats::skinned::collect(bytes).map_err(|e| e.to_string())?;
        if parts.is_empty() || parts.len() > 64 {
            return Err("Invalid armor mesh extent".into());
        }
        let mut decoded_bytes = 0usize;
        for part in &parts {
            occlusion(part)?;
            for face in &part.faces {
                display_type(face)?;
                alpha_cutoff(face)?;
            }
            decoded_bytes += part.vertices.len()
                * std::mem::size_of::<formats::skinned::SkinVertex>()
                + part.faces.len() * std::mem::size_of::<formats::skinned::Face>()
                + part.bone_palette.len() * 2;
        }
        let mut images = Vec::new();
        for t in formats::texture::textures(bytes).map_err(|e| e.to_string())? {
            let size = (t.width as usize)
                .checked_mul(t.height as usize)
                .and_then(|n| n.checked_mul(4))
                .ok_or("Gear texture size overflow")?;
            decoded_bytes = decoded_bytes
                .checked_add(size)
                .ok_or("Gear size overflow")?;
            if decoded_bytes > CACHE_LIMIT {
                return Err("Gear decoded extent exceeds limit".into());
            }
            merge_image(
                &mut images,
                t.name,
                RgbaImage {
                    width: t.width,
                    height: t.height,
                    pixels: t.decode_rgba(),
                },
            )?;
        }
        Ok(Self {
            parts,
            images,
            info: equipment_info::collect(bytes).map_err(|e| e.to_string())?,
            decoded_bytes,
        })
    }
}

pub(crate) fn merge_image(
    images: &mut Vec<([u8; 16], RgbaImage)>,
    id: [u8; 16],
    image: RgbaImage,
) -> Result<()> {
    if let Some((_, existing)) = images.iter().find(|(name, _)| *name == id) {
        if *existing != image {
            return Err("Conflicting composed texture identifier".into());
        }
    } else {
        images.push((id, image));
    }
    Ok(())
}

pub(crate) fn occlusion(part: &CharacterMesh) -> Result<u8> {
    let value = (part.header_words[1] >> 8) as u8;
    if !matches!(value, 0..=6 | 0x11 | 0x12 | 0x21 | 0x22 | 0x31 | 0x32) {
        return Err(format!("Unverified original occlusion class {value:#04x}"));
    }
    Ok(value)
}
pub(crate) fn display_type(face: &formats::skinned::Face) -> Result<u8> {
    let value = face.material.map_or(0, |m| m[13]);
    if value > 7 {
        return Err("Unverified original display class".into());
    }
    Ok(value)
}

/// re829: how the client draws one skinned-mesh material block (opcode
/// 0x8010), per docs/research/equipment-material-classes.md. The value at
/// +40 is a switch, not a level: the client only tests it against zero, so
/// the owned classes 1-4 all select the same highlight path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Material {
    /// Value 0 (or no material block): the texture alpha is coverage.
    Plain,
    /// Any other value: the texture alpha is the highlight mask, the face
    /// is drawn solid; `strength` is the block's +36 value (the client
    /// writes half of it, truncated, into the texture-factor alpha).
    Highlight { class: f32, strength: f32 },
}

pub fn material(face: &formats::skinned::Face) -> Result<Material> {
    let Some(material) = face.material else {
        return Ok(Material::Plain);
    };
    let strength = f32::from_le_bytes(material[36..40].try_into().unwrap());
    let class = f32::from_le_bytes(material[40..44].try_into().unwrap());
    // The client takes a not-a-number class as non-zero and reads the
    // strength only through a truncating conversion; the engine keeps
    // refusing such blocks (none in the owned data) rather than guess.
    if !strength.is_finite() || strength < 0. || !class.is_finite() {
        return Err(format!(
            "Unsupported original equipment material (power {strength}, specular {class})"
        ));
    }
    Ok(if class == 0. {
        Material::Plain
    } else {
        Material::Highlight { class, strength }
    })
}

/// The least texel alpha a plain face draws. The client doubles the texel
/// alpha and keeps what is greater than 0x60, so 0x30 is cut and the next
/// step of the block-compressed pictures (0x33) is drawn: the shaft of main
/// hand model 438 is painted with it.
const PLAIN_ALPHA_CUTOFF: f32 = 49. / 255.;

pub(crate) fn alpha_cutoff(face: &formats::skinned::Face) -> Result<f32> {
    // Owned Warrior metal panels carry alpha 34/51 with specular=1, the
    // Armor 2 pieces (e.g. `ROM/315/75.DAT` hh_g) the same with 4. On the
    // highlight path the client adds the highlight image's alpha (about
    // one half) to the texel alpha, so these faces never fail its alpha
    // test: their painted RGB is solid, not a cutout. The moving highlight
    // itself (`ROM/0/0.DAT` "cubemap spec") is not drawn by the engine.
    Ok(match material(face)? {
        Material::Plain => PLAIN_ALPHA_CUTOFF,
        Material::Highlight { .. } => 0.,
    })
}
pub(crate) fn hidden(display: u8, occluders: &[bool; 256]) -> bool {
    // Classes observed on the original head, glove, leg and foot pieces.
    // These are categorical values, not an OR-able visibility bitfield.
    match display {
        1 => (2..=6).any(|c| occluders[c]),
        2 | 3 => (4..=6).any(|c| occluders[c]),
        4 => occluders[5],
        5 => occluders[0x12],
        6 => occluders[0x32],
        7 => occluders[0x22],
        _ => false,
    }
}

/// Read-only, shareable decoded assets and composed presentations. Own one at
/// the world collection level; no NPC/companion or gameplay references here.
pub struct Cache {
    root: PathBuf,
    tables: [GearTable; 8],
    files: FileTables,
    movement: [u16; 8],
    rigs: BTreeMap<u8, Arc<AnimatedCharacter>>,
    pieces: BTreeMap<(&'static str, &'static str), Arc<Piece>>,
    waists: BTreeMap<(&'static str, &'static str), Arc<Vec<Motion>>>,
    prepared: BTreeMap<(u8, Outfit), Weak<Prepared>>,
    decoded_bytes: usize,
}
impl Cache {
    pub fn open(root: &Path) -> Result<Self> {
        let dll = original_body::read_client(root).map(|(dll, _)| dll)?;
        Ok(Self {
            root: root.to_path_buf(),
            tables: pc_tables::gear_tables(&dll).map_err(|e| e.to_string())?,
            files: FileTables::open(root).map_err(|e| e.to_string())?,
            movement: pc_tables::motion_table(&dll, MotionCategory::Movement)
                .map_err(|e| e.to_string())?
                .bases,
            rigs: BTreeMap::new(),
            pieces: BTreeMap::new(),
            waists: BTreeMap::new(),
            prepared: BTreeMap::new(),
            decoded_bytes: 0,
        })
    }
    fn check_file(&self, id: u32, source: SourceFile) -> Result<()> {
        if self
            .files
            .resolve(id as usize)
            .is_none_or(|f| f.relative_path() != source.path)
        {
            return Err("Original gear table/source mismatch".into());
        }
        Ok(())
    }
    fn piece(&mut self, source: SourceFile) -> Result<Arc<Piece>> {
        let key = (source.path, source.sha256);
        if let Some(piece) = self.pieces.get(&key) {
            return Ok(Arc::clone(piece));
        }
        let piece = Arc::new(Piece::decode(&rig_probe::read_source(&self.root, source)?)?);
        if self.pieces.len() >= 1024 || self.decoded_bytes + piece.decoded_bytes > CACHE_LIMIT {
            return Err("Original gear cache exceeds bound".into());
        }
        self.decoded_bytes += piece.decoded_bytes;
        self.pieces.insert(key, Arc::clone(&piece));
        Ok(piece)
    }
    pub fn decoded_piece_count(&self) -> usize {
        self.pieces.len()
    }
    pub(crate) fn root(&self) -> &Path {
        &self.root
    }
    pub(crate) fn verified_piece(
        &mut self,
        race: LookRace,
        slot: ModelSlot,
        model: u16,
        source: SourceFile,
    ) -> Result<Arc<Piece>> {
        let id = self.tables[race as usize - 1]
            .resolve(slot, model)
            .ok_or("Unmapped original weapon model")?;
        self.check_file(id, source)?;
        self.piece(source)
    }
    pub fn prepare(&mut self, race: LookRace, outfit: Outfit) -> Result<Arc<Prepared>> {
        let candidate = original_body::CANDIDATES
            .iter()
            .find(|(r, _)| *r == race)
            .map(|(_, c)| *c)
            .ok_or("Body is outside closed gear scope")?;
        let key = (race as u8, outfit);
        if let Some(p) = self.prepared.get(&key).and_then(Weak::upgrade) {
            return Ok(p);
        }
        let mut sources = Vec::new();
        // Resolve every slot before loading any new decoded asset.
        for (slot, model) in ARMOR_SLOTS.into_iter().zip(outfit.models) {
            let s = source(race, &(slot as u8).to_string(), model)?;
            let id = self.tables[race as usize - 1]
                .resolve(slot, model)
                .ok_or("Reserved/absent gear model")?;
            self.check_file(id, s)?;
            sources.push(s);
        }
        let rig = match self.rigs.get(&(race as u8)) {
            Some(r) => Arc::clone(r),
            None => {
                let r = Arc::new(rig_probe::load_owned(&self.root, candidate)?);
                self.rigs.insert(race as u8, Arc::clone(&r));
                r
            }
        };
        let face_source = rig_probe::files(candidate)[2];
        let mut pieces = vec![self.piece(face_source)?];
        for s in &sources {
            pieces.push(self.piece(*s)?);
        }
        let waist = pieces[2]
            .info
            .as_ref()
            .ok_or("Body armor missing original info")?
            .waist_variant()
            .map_err(|e| e.to_string())?;
        let waist_clips = if waist == 0 {
            None
        } else {
            let s = source(race, "waist", waist.into())?;
            self.check_file(
                u32::from(self.movement[race as usize - 1]) + 2 + u32::from(waist),
                s,
            )?;
            sources.push(s);
            let k = (s.path, s.sha256);
            if let Some(c) = self.waists.get(&k) {
                Some(Arc::clone(c))
            } else {
                let c = Arc::new(
                    formats::motion::collect(&rig_probe::read_source(&self.root, s)?)
                        .map_err(|e| e.to_string())?,
                );
                if c.is_empty()
                    || c.iter().any(|m| {
                        m.bones
                            .iter()
                            .any(|b| b.bone_index as usize >= rig.skeleton.bones.len())
                    })
                {
                    return Err("Invalid original waist tracks".into());
                }
                self.waists.insert(k, Arc::clone(&c));
                Some(c)
            }
        };
        sources.insert(0, face_source);
        let prepared = Arc::new(assemble(
            race,
            outfit,
            rig,
            &pieces,
            waist_clips,
            sources,
            waist,
        )?);
        self.prepared.retain(|_, p| p.strong_count() != 0);
        self.prepared.insert(key, Arc::downgrade(&prepared));
        Ok(prepared)
    }
}

pub struct Prepared {
    race: LookRace,
    outfit: Outfit,
    rig: Arc<AnimatedCharacter>,
    parts: Vec<CharacterMesh>,
    waist_clips: Option<Arc<Vec<Motion>>>,
    surface: MeshSurface,
    pub hidden_faces: usize,
    pub waist_variant: u8,
    pub sources: Vec<SourceFile>,
}
impl Prepared {
    pub fn race(&self) -> LookRace {
        self.race
    }
    pub fn outfit(&self) -> Outfit {
        self.outfit
    }
    pub fn surface(&self) -> &MeshSurface {
        &self.surface
    }
    pub fn mesh(&self, state: Locomotion, fraction: f32) -> Result<MeshData> {
        self.mesh_local(&self.locomotion_local(state, fraction)?)
    }
    pub(crate) fn skeleton(&self) -> &formats::skeleton::Skeleton {
        &self.rig.skeleton
    }
    pub(crate) fn locomotion_local(
        &self,
        state: Locomotion,
        fraction: f32,
    ) -> Result<character::LocalPose> {
        let family = match state {
            Locomotion::Idle => *b"idl",
            Locomotion::Walk => *b"wlk",
            Locomotion::Run => *b"run",
            Locomotion::Rest => *b"si1",
            Locomotion::Downed => *b"ded",
            Locomotion::Back => *b"mvb",
            Locomotion::Left => *b"mvl",
            Locomotion::Right => *b"mvr",
        };
        self.local_family(family, fraction, false)
    }
    fn local_family(
        &self,
        family: [u8; 3],
        fraction: f32,
        source_clock: bool,
    ) -> Result<character::LocalPose> {
        if !fraction.is_finite() || !(0. ..=1.).contains(&fraction) {
            return Err("Invalid original pose phase".into());
        }
        let mut clips = Vec::new();
        for part in 0..if self.waist_variant == 0 { 2 } else { 3 } {
            let tag = [family[0], family[1], family[2], b'0' + part];
            let source = if part == 2 {
                self.waist_clips
                    .as_deref()
                    .map(Vec::as_slice)
                    .ok_or("Missing original waist bank")?
            } else {
                &self.rig.clips
            };
            let matches: Vec<_> = source.iter().filter(|m| m.tag == tag).collect();
            if matches.len() != 1 {
                return Err(format!(
                    "Missing/duplicate original clip {}",
                    String::from_utf8_lossy(&tag)
                ));
            }
            clips.push(matches[0]);
        }
        if source_clock {
            return source_stage_local(&self.rig.skeleton, &clips, fraction);
        }
        validate_clip_parts(&clips, self.rig.skeleton.bones.len())?;
        let frame = fraction * f32::from(clips[0].frame_count - 1);
        character::sample_original_locals(&self.rig.skeleton, &clips, frame)
            .map_err(|e| e.to_string())
    }
    /// Stage S3n (SPEC-motion-blend §3): one request's parts on one shared
    /// clock of `ticks` (60 Hz): `xxx0`, `xxx1` and, only when body info
    /// byte 9 ≠ 0, the garment's `xxx2` from MOVE + 3 + k; a jump plays
    /// `run1` at 0.4 × rate. Proof API: no admission or item join.
    pub fn request_local(
        &self,
        family: [u8; 3],
        ticks: f32,
        looping: bool,
    ) -> Result<character::LocalPose> {
        if !ticks.is_finite() || ticks < 0. {
            return Err("Invalid original request time".into());
        }
        let mut layers = Vec::new();
        for (index, (tag, rate)) in
            crate::original_blend::part2::request(family, self.waist_variant)
                .into_iter()
                .enumerate()
        {
            let source = if index == 2 {
                self.waist_clips
                    .as_deref()
                    .map(Vec::as_slice)
                    .ok_or("Missing original waist bank")?
            } else {
                &self.rig.clips
            };
            let mut matches = source.iter().filter(|m| m.tag == tag);
            let (Some(clip), None) = (matches.next(), matches.next()) else {
                return Err(format!(
                    "Missing/duplicate original clip {}",
                    String::from_utf8_lossy(&tag)
                ));
            };
            layers.push((clip, ticks * rate, looping));
        }
        let clips: Vec<_> = layers.iter().map(|l| l.0).collect();
        validate_tracks(&clips, self.rig.skeleton.bones.len(), false)?;
        character::sample_original_underlaid(&self.rig.skeleton, &[], &layers)
            .map_err(|e| e.to_string())
    }
    pub(crate) fn mesh_local(&self, local: &character::LocalPose) -> Result<MeshData> {
        let pose = character::original_global_pose(&self.rig.skeleton, local, &[])
            .map_err(|e| e.to_string())?;
        character::pose_mesh(&self.parts, &pose).map_err(|e| e.to_string())
    }
    pub(crate) fn action_local(
        &self,
        stage: &crate::original_action::Stage,
        fraction: f32,
    ) -> Result<character::LocalPose> {
        if stage.race() != self.race {
            return Err("Original action belongs to another body".into());
        }
        self.local_family(stage.clip(), fraction, true)
    }
    pub(crate) fn combat_local(
        &self,
        stage: &crate::original_combat::Stage,
        fraction: f32,
    ) -> Result<character::LocalPose> {
        if stage.race() != self.race || !fraction.is_finite() || !(0. ..=1.).contains(&fraction) {
            return Err("Invalid combat body/phase".into());
        }
        let clips = stage.parts(self.waist_variant)?;
        source_stage_local(&self.rig.skeleton, &clips, fraction)
    }
    /// Render a stage whose body/routine/reference was verified against the
    /// closed original source. No weapon attachment or effect dispatch implied.
    pub fn mesh_action(
        &self,
        stage: &crate::original_action::Stage,
        fraction: f32,
    ) -> Result<MeshData> {
        self.mesh_local(&self.action_local(stage, fraction)?)
    }
    /// Blend local joints before evaluating the hierarchy. Scheduling, including
    /// the caller's choice of blend window, remains outside this proof API.
    pub fn mesh_action_transition(
        &self,
        from: (&crate::original_action::Stage, f32),
        to: (&crate::original_action::Stage, f32),
        amount: f32,
    ) -> Result<MeshData> {
        let pose = self
            .action_local(from.0, from.1)?
            .blend(&self.action_local(to.0, to.1)?, amount)
            .map_err(|e| e.to_string())?;
        self.mesh_local(&pose)
    }
}

/// Probe phase spans the primary clip's natural source duration. Other parts
/// use that same elapsed time, never independently normalized endpoints. Full
/// routine duration, loop state and transitions remain outside this API.
fn source_stage_local(
    skeleton: &formats::skeleton::Skeleton,
    clips: &[&Motion],
    fraction: f32,
) -> Result<character::LocalPose> {
    validate_tracks(clips, skeleton.bones.len(), false)?;
    let first = clips[0];
    // Ticks at 60 Hz: one cycle = 2 × frames / timing (SPEC-motion-blend
    // §0.1); the doubling is exact, so every fraction samples as before.
    let time = 2. * (fraction * f32::from(first.frame_count - 1) / first.timing);
    character::sample_original_timed_locals(skeleton, clips, time).map_err(|e| e.to_string())
}

fn validate_clip_parts(clips: &[&Motion], bones: usize) -> Result<()> {
    validate_tracks(clips, bones, true)
}
fn validate_tracks(clips: &[&Motion], bones: usize, matching: bool) -> Result<()> {
    let first = clips.first().ok_or("Missing original clip parts")?;
    let mut used = vec![false; bones];
    for clip in clips {
        if clip.frame_count == 0
            || (matching
                && (clip.frame_count != first.frame_count
                    || clip.timing.to_bits() != first.timing.to_bits()))
            || !clip.timing.is_finite()
            || clip.timing <= 0.
        {
            return Err("Original armor clip timing mismatch".into());
        }
        for bone in &clip.bones {
            let flag = used
                .get_mut(bone.bone_index as usize)
                .ok_or("Armor motion outside skeleton")?;
            if *flag {
                return Err("Overlapping original armor clip parts".into());
            }
            *flag = true;
        }
    }
    Ok(())
}

fn assemble(
    race: LookRace,
    outfit: Outfit,
    rig: Arc<AnimatedCharacter>,
    pieces: &[Arc<Piece>],
    waist: Option<Arc<Vec<Motion>>>,
    sources: Vec<SourceFile>,
    variant: u8,
) -> Result<Prepared> {
    let mut occluders = [false; 256];
    for p in pieces {
        for mesh in &p.parts {
            occluders[occlusion(mesh)? as usize] = true;
        }
    }
    let mut parts = Vec::new();
    let mut images = Vec::new();
    let mut hidden_faces = 0;
    for p in pieces {
        for part in &p.parts {
            let mut visible = part.clone();
            visible.faces.clear();
            for face in &part.faces {
                if hidden(display_type(face)?, &occluders) {
                    hidden_faces += 1;
                } else {
                    visible.faces.push(face.clone());
                }
            }
            if !visible.faces.is_empty() {
                parts.push(visible);
            }
        }
        for (id, image) in &p.images {
            merge_image(&mut images, *id, image.clone())?;
        }
    }
    let character = AnimatedCharacter {
        binding: Default::default(),
        skeleton: rig.skeleton.clone(),
        parts,
        images,
        clips: Vec::new(),
        alternate_surface: None,
        original: None,
    };
    let mut surface = character.surface().map_err(|e| e.to_string())?;
    let mut at = 0;
    for part in &character.parts {
        for mirrored in [false, true] {
            if mirrored && part.header_words[2] == 0 {
                continue;
            }
            for face in &part.faces {
                for vertex in &mut surface.vertices[at..at + 3] {
                    vertex.alpha_cutoff = alpha_cutoff(face)?;
                }
                at += 3;
            }
        }
    }
    if at != surface.vertices.len() {
        return Err("Composed material topology mismatch".into());
    }
    let result = Prepared {
        race,
        outfit,
        rig,
        parts: character.parts,
        waist_clips: waist,
        surface,
        hidden_faces,
        waist_variant: variant,
        sources,
    };
    // Validate every required state and its full geometry/surface before a
    // caller can commit this presentation. Gameplay state is not an input.
    for state in [
        Locomotion::Idle,
        Locomotion::Walk,
        Locomotion::Run,
        Locomotion::Rest,
        Locomotion::Downed,
    ] {
        for phase in [0., 0.5, 1.] {
            let mesh = result.mesh(state, phase)?;
            if mesh.vertices.is_empty()
                || mesh.vertices.len() != result.surface.vertices.len()
                || mesh
                    .vertices
                    .iter()
                    .any(|v| v.position.iter().chain(&v.normal).any(|n| !n.is_finite()))
            {
                return Err("Invalid composed armor presentation".into());
            }
        }
    }
    Ok(result)
}

/// Immutable snapshots let a renderer finish preparing GPU resources before
/// replacing the visible presentation. Err leaves the previous Arc untouched.
pub struct Presentation<T> {
    current: Arc<Prepared>,
    render: T,
}
impl<T> Presentation<T> {
    pub fn new(prepared: Arc<Prepared>, render: T) -> Self {
        Self {
            current: prepared,
            render,
        }
    }
    pub fn current(&self) -> &Arc<Prepared> {
        &self.current
    }
    pub fn render(&self) -> &T {
        &self.render
    }
    pub fn render_mut(&mut self) -> &mut T {
        &mut self.render
    }
    pub fn replace(
        &mut self,
        cache: &mut Cache,
        outfit: Outfit,
        upload: impl FnOnce(&Prepared) -> Result<T>,
    ) -> Result<()> {
        let next = cache.prepare(self.current.race, outfit)?;
        let render = upload(&next)?;
        self.current = next;
        self.render = render;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn specular_panels_are_opaque_while_hair_keeps_cutout_alpha() {
        let mut f = formats::skinned::Face {
            indices: [0, 1, 2],
            uv: None,
            texture: None,
            material: None,
            color: None,
        };
        assert_eq!(alpha_cutoff(&f).unwrap(), PLAIN_ALPHA_CUTOFF);
        let mut m = [0; 44];
        m[36..40].copy_from_slice(&40f32.to_le_bytes());
        m[40..44].copy_from_slice(&1f32.to_le_bytes());
        f.material = Some(m);
        assert_eq!(alpha_cutoff(&f).unwrap(), 0.);
        m[40..44].copy_from_slice(&0f32.to_le_bytes());
        f.material = Some(m);
        assert_eq!(alpha_cutoff(&f).unwrap(), PLAIN_ALPHA_CUTOFF);
        // re829: classes 2-4 select the same highlight path as 1.
        for class in [2f32, 3., 4.] {
            m[40..44].copy_from_slice(&class.to_le_bytes());
            f.material = Some(m);
            assert_eq!(alpha_cutoff(&f).unwrap(), 0.);
            assert_eq!(
                material(&f).unwrap(),
                Material::Highlight {
                    class,
                    strength: 40.
                }
            );
        }
        m[40..44].copy_from_slice(&f32::NAN.to_le_bytes());
        f.material = Some(m);
        assert!(alpha_cutoff(&f).is_err());
        m[40..44].copy_from_slice(&f32::INFINITY.to_le_bytes());
        f.material = Some(m);
        assert!(alpha_cutoff(&f).is_err());
        m[40..44].copy_from_slice(&4f32.to_le_bytes());
        m[36..40].copy_from_slice(&(-1f32).to_le_bytes());
        f.material = Some(m);
        assert!(alpha_cutoff(&f).is_err());
    }

    /// re829: the owned Armor 2 block (`ROM/315/75.DAT` hh_g: grey colour
    /// 80 80 80 00, display 5, strength 42, class 4) reads as a
    /// solid highlight face, while a zero class with the same strength is
    /// plain cutout.
    #[test]
    fn armor2_class_four_block_is_a_solid_highlight_face() {
        let raw: [u8; 44] = [
            0x80, 0x80, 0x80, 0x00, 0x00, 0x00, 0x80, 0x45, 0x00, 0x00, 0x80, 0x3f, 0x00, 0x05,
            0x00, 0x00, 0x00, 0x00, 0x80, 0x3f, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x80, 0x45, 0x00, 0x00, 0x00, 0x00, 0x28, 0x42, 0x00, 0x00,
            0x80, 0x40,
        ];
        let mut f = formats::skinned::Face {
            indices: [0, 1, 2],
            uv: None,
            texture: None,
            material: Some(raw),
            color: None,
        };
        assert_eq!(display_type(&f).unwrap(), 5);
        assert_eq!(
            material(&f).unwrap(),
            Material::Highlight {
                class: 4.,
                strength: 42.
            }
        );
        assert_eq!(alpha_cutoff(&f).unwrap(), 0.);
        let mut plain = raw;
        plain[40..44].copy_from_slice(&0f32.to_le_bytes());
        f.material = Some(plain);
        assert_eq!(material(&f).unwrap(), Material::Plain);
        assert_eq!(alpha_cutoff(&f).unwrap(), PLAIN_ALPHA_CUTOFF);
    }
    #[test]
    fn original_parts_require_matching_timing_and_disjoint_joints() {
        use formats::motion::{BoneTracks, Track};
        let t = Track {
            reference: 0,
            constant: 0.,
            samples: vec![],
        };
        let mut a = Motion {
            tag: *b"idl0",
            record_offset: 0,
            header_word: 0,
            frame_count: 16,
            timing: 0.25,
            bones: vec![BoneTracks {
                bone_index: 0,
                rotation: std::array::from_fn(|_| t.clone()),
                translation: std::array::from_fn(|_| t.clone()),
                scale: std::array::from_fn(|_| t.clone()),
            }]
            .into(),
        };
        let mut b = a.clone();
        b.tag = *b"idl2";
        b.bones[0].bone_index = 1;
        validate_clip_parts(&[&a, &b], 2).unwrap();
        b.bones[0].bone_index = 0;
        assert!(validate_clip_parts(&[&a, &b], 2).is_err());
        b.bones[0].bone_index = 2;
        assert!(validate_clip_parts(&[&a, &b], 2).is_err());
        b.bones[0].bone_index = 1;
        b.timing = 0.5;
        assert!(validate_clip_parts(&[&a, &b], 2).is_err());
        b.timing = a.timing;
        b.frame_count = 17;
        assert!(validate_clip_parts(&[&a, &b], 2).is_err());
        a.frame_count = 0;
        assert!(validate_clip_parts(&[&a], 2).is_err());
    }
    #[test]
    fn authored_artifact_armor_policy_covers_thirty_rewards_without_weapon_guesses() {
        use world_core::artifact_chains::{self, Piece};
        let mut covered = 0;
        for step in artifact_chains::tables() {
            let mapping = artifact_armor_model(step.item);
            assert_eq!(mapping.is_none(), step.piece == Piece::Weapon);
            if let Some((slot, model)) = mapping {
                covered += 1;
                for (race, _) in original_body::CANDIDATES {
                    assert!(source(race, &(slot as u8).to_string(), model).is_ok());
                }
            }
        }
        assert_eq!(covered, 30);
        assert!(artifact_armor_model(world_core::inventory::Item::LauanShield).is_none());
    }
    #[test]
    fn owned_lower_garment_plays_part_two_with_the_shared_request_and_blend() {
        // Stage S3n (SPEC-motion-blend §3): proof-only, over verified body
        // models whose info byte 9 ≠ 0 (no item join).
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = Path::new(&root);
        let mut cache = Cache::open(root).unwrap();
        let mut checked = Vec::new();
        for (race, _) in original_body::CANDIDATES {
            let models: Vec<u16> = SOURCES
                .lines()
                .filter(|l| !l.starts_with('#'))
                .map(|l| l.split('\t').collect::<Vec<_>>())
                .filter(|f| f[0].parse::<u8>().ok() == Some(race as u8) && f[1] == "2")
                .filter_map(|f| f[2].parse().ok())
                .collect();
            let Some(prepared) = models.into_iter().find_map(|m| {
                let outfit = Outfit {
                    models: [0, m, 0, 0, 0],
                };
                let p = cache.prepare(race, outfit).ok()?;
                (p.waist_variant != 0).then_some(p)
            }) else {
                continue;
            };
            let waist = prepared.waist_clips.as_deref().unwrap();
            for family in [*b"idl", *b"wlk", *b"run"] {
                // Part 2 shares the request's frames and timing (§3.1).
                let lead = prepared
                    .rig
                    .clips
                    .iter()
                    .find(|c| c.tag == [family[0], family[1], family[2], b'0'])
                    .unwrap();
                let garment = waist
                    .iter()
                    .find(|c| c.tag == [family[0], family[1], family[2], b'2'])
                    .unwrap();
                assert_eq!(garment.frame_count, lead.frame_count);
                assert_eq!(garment.timing.to_bits(), lead.timing.to_bits());
                assert!(!garment.bones.is_empty());
                let cycle = crate::original_blend::cycle_ticks(lead);
                let a = prepared.request_local(family, 0., true).unwrap();
                let b = prepared.request_local(family, cycle / 2., true).unwrap();
                assert_ne!(a, b);
            }
            // One request, one blend: idle → run crossfades all three parts
            // with the same weight (§3.1, §1.1).
            let mut stack = crate::original_blend::Stack::new(*b"idl");
            stack.start(*b"run", crate::original_blend::LOCOMOTION_BLEND);
            stack.advance(8.);
            let poses: Vec<_> = stack
                .active()
                .into_iter()
                .map(|(f, w)| (prepared.request_local(*f, 8., true).unwrap(), w))
                .collect();
            assert_eq!(poses[1].1, 0.5);
            let mixed = crate::original_blend::compose(poses.clone()).unwrap();
            assert_eq!(mixed, poses[0].0.mix_original(&poses[1].0, 0.5).unwrap());
            assert!(prepared.mesh_local(&mixed).is_ok());
            // The battle bank's part 2 (battle companion k + class).
            let set = crate::original_combat::Set::load_unarmed(root, race).unwrap();
            let stance = set
                .stages()
                .iter()
                .find(|s| s.kind() == crate::original_combat::Kind::Stance)
                .unwrap();
            let parts = stance.parts(prepared.waist_variant).unwrap();
            assert_eq!(parts.len(), 3);
            assert_eq!(parts[2].tag, *b"btl2");
            assert_eq!(parts[2].frame_count, parts[0].frame_count);
            checked.push((race, prepared.outfit().models[1], prepared.waist_variant));
        }
        assert!(!checked.is_empty(), "no verified outfit with byte 9 ≠ 0");
        eprintln!("part-2 proof outfits (race, body model, byte 9): {checked:?}");
    }
    #[test]
    fn closed_sources_are_complete_for_each_body_and_reject_unknown_models() {
        for (r, _) in original_body::CANDIDATES {
            for slot in 1..=5 {
                for model in [0, 1, 2, 3, 16] {
                    let s = source(r, &slot.to_string(), model).unwrap();
                    assert_eq!(s.sha256.len(), 64);
                    assert!(s.bytes > 0);
                }
            }
            for variant in [1, 2] {
                assert!(source(r, "waist", variant).is_ok());
            }
            assert!(source(r, "1", 65535).is_err());
        }
        assert!(source(LookRace::HumeMale, "1", 0).is_err());
    }
    #[test]
    fn categories_do_not_behave_as_bit_masks_or_hide_unrelated_sections() {
        for (class, expected) in [
            (4, vec![1, 2, 3]),
            (5, vec![1, 2, 3, 4]),
            (2, vec![1]),
            (0x12, vec![5]),
            (0x32, vec![6]),
            (0x22, vec![7]),
            (0x11, vec![]),
        ] {
            let mut c = [false; 256];
            c[class] = true;
            assert_eq!(
                (0..=7).filter(|d| hidden(*d, &c)).collect::<Vec<_>>(),
                expected
            );
        }
    }
    #[test]
    fn texture_conflicts_fail_instead_of_changing_previous_pixels() {
        let id = *b"original_texture";
        let image = RgbaImage {
            width: 1,
            height: 1,
            pixels: vec![255; 4],
        };
        let mut list = vec![(id, image.clone())];
        merge_image(&mut list, id, image.clone()).unwrap();
        assert_eq!(list.len(), 1);
        assert!(merge_image(
            &mut list,
            id,
            RgbaImage {
                pixels: vec![0; 4],
                ..image.clone()
            }
        )
        .is_err());
        assert_eq!(list[0].1, image);
    }
}
