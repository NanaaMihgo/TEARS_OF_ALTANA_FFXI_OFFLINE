//! Additive owned base/variant assembly with raw, provisional clip selectors.
//! No clip-name interpretation, Hume gesture, legacy creature alias or grants.
use crate::{
    automaton_sources as sources,
    character::{self, AnimatedCharacter},
    rig_probe,
};
use engine::{mesh::MeshData, surface::MeshSurface};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    path::Path,
};
use world_core::puppetmaster::{self as pup, Frame, Head};

pub const MAX_CACHE_BYTES: usize = 32 * 1024 * 1024;
const MAGIC: &[u8; 8] = b"FFXIAUTO";
const HEADER: usize = 32;
const DOMAIN: &[u8] = b"owned-automaton-raw-v2:original-motion-bind:no-grips:opaque-nonzero-alpha";
const SURFACE_ALPHA_CUTOFF: f32 = 1. / 255.;
const COMMON: [[u8; 4]; 11] = [
    *b"idl0", *b"btl0", *b"wlk0", *b"run0", *b"at00", *b"at10", *b"at20", *b"ma00", *b"ma10",
    *b"ma20", *b"ded0",
];
const SHARP: [[u8; 4]; 14] = [
    *b"idl0", *b"btl0", *b"wlk0", *b"run0", *b"at00", *b"at10", *b"at20", *b"ma00", *b"ma10",
    *b"ma20", *b"ded0", *b"wz00", *b"wz10", *b"wz20",
];
fn selected(frame: Frame) -> &'static [[u8; 4]] {
    if frame == Frame::Sharpshot {
        &SHARP
    } else {
        &COMMON
    }
}

pub struct Automaton {
    head: Head,
    frame: Frame,
    character: AnimatedCharacter,
}
impl Automaton {
    /// Exactly28 strict pinned reads, deduplicated before all24 compositions.
    pub fn load_owned_all(root: &Path) -> Result<Vec<Self>, String> {
        sources::validate()?;
        let mut bytes = BTreeMap::new();
        for pin in sources::all() {
            if bytes
                .insert(pin.path, rig_probe::read_source(root, pin.source())?)
                .is_some()
            {
                return Err("Duplicate source read".into());
            }
        }
        let mut result = Vec::with_capacity(24);
        for head in Head::ALL {
            for frame in Frame::ALL {
                let (base, variant) = sources::pair(head, frame)?;
                result.push(Self::assemble(
                    head,
                    frame,
                    &bytes[base.path],
                    &bytes[variant.path],
                )?);
            }
        }
        Ok(result)
    }
    pub fn load_owned_pair(root: &Path, head: Head, frame: Frame) -> Result<Self, String> {
        sources::validate()?;
        let (base, variant) = sources::pair(head, frame)?;
        let base = rig_probe::read_source(root, base.source())?;
        let variant = rig_probe::read_source(root, variant.source())?;
        Self::assemble(head, frame, &base, &variant)
    }
    fn assemble(head: Head, frame: Frame, base: &[u8], variant: &[u8]) -> Result<Self, String> {
        let mut skeletons = formats::skeleton::collect(base).map_err(|e| e.to_string())?;
        if skeletons.len() != 1
            || !formats::skinned::collect(base)
                .map_err(|e| e.to_string())?
                .is_empty()
            || !formats::skeleton::collect(variant)
                .map_err(|e| e.to_string())?
                .is_empty()
            || !formats::motion::collect(variant)
                .map_err(|e| e.to_string())?
                .is_empty()
        {
            return Err("Pinned base/variant structural roles disagree".into());
        }
        let parts = formats::skinned::collect(variant).map_err(|e| e.to_string())?;
        let raw = formats::motion::collect(base).map_err(|e| e.to_string())?;
        let mut clips = Vec::new();
        for &tag in selected(frame) {
            let found = raw
                .iter()
                .filter(|clip| clip.tag == tag)
                .collect::<Vec<_>>();
            if found.len() != 1 {
                return Err(format!("Missing/ambiguous selected raw tag {tag:?}"));
            }
            clips.push(found[0].clone());
        }
        // Unrelated raw tags, including repeated rx10, are not selected.
        let mut images = Vec::new();
        for bytes in [base, variant] {
            for texture in formats::texture::textures(bytes).map_err(|e| e.to_string())? {
                let image = engine::surface::RgbaImage {
                    width: texture.width,
                    height: texture.height,
                    pixels: texture.decode_rgba(),
                };
                if let Some((_, existing)) = images.iter().find(|(name, _)| *name == texture.name) {
                    if existing != &image {
                        return Err("Conflicting base/variant texture identifier".into());
                    }
                } else {
                    images.push((texture.name, image));
                }
            }
        }
        let result = Self {
            head,
            frame,
            character: AnimatedCharacter {
                binding: Default::default(),
                skeleton: skeletons.remove(0),
                parts,
                clips,
                images,
                alternate_surface: None,
                original: None,
            },
        };
        result.validate()?;
        Ok(result)
    }
    pub fn head(&self) -> Head {
        self.head
    }
    pub fn frame(&self) -> Frame {
        self.frame
    }
    pub fn profile(&self) -> u16 {
        pup::profile(self.head, self.frame)
    }
    pub fn tags(&self) -> Vec<[u8; 4]> {
        selected(self.frame).to_vec()
    }
    fn clip(&self, tag: [u8; 4]) -> Result<&formats::motion::Motion, String> {
        self.character
            .clips
            .iter()
            .find(|clip| clip.tag == tag)
            .ok_or_else(|| format!("Unavailable raw automaton tag {tag:?}"))
    }
    pub fn period(&self, tag: [u8; 4]) -> Result<f32, String> {
        Ok(f32::from(
            self.clip(tag)?.frame_count.saturating_sub(1).max(1),
        ))
    }
    /// Stored positive native rate, not a claim about scheduler FPS.
    pub fn rate(&self, tag: [u8; 4]) -> Result<f32, String> {
        Ok(self.clip(tag)?.timing)
    }
    pub fn mesh(&self, tag: [u8; 4], source_frame: f32) -> Result<MeshData, String> {
        let clip = self.clip(tag)?;
        let local =
            character::sample_original_locals(&self.character.skeleton, &[clip], source_frame)
                .map_err(|e| e.to_string())?;
        let pose = character::original_global_pose(&self.character.skeleton, &local, &[])
            .map_err(|e| e.to_string())?;
        let mut mesh =
            character::pose_mesh(&self.character.parts, &pose).map_err(|e| e.to_string())?;
        for vertex in &mut mesh.vertices {
            vertex.color = [1.; 3];
        }
        Ok(mesh)
    }
    pub fn surface(&self) -> Result<MeshSurface, String> {
        let mut surface = self.character.surface().map_err(|e| e.to_string())?;
        // Owned automaton images contain visible119/136 alpha texels. This
        // explicit PUP policy preserves every nonzero texel and discards zero.
        surface.repeat = false;
        for vertex in &mut surface.vertices {
            vertex.alpha_cutoff = SURFACE_ALPHA_CUTOFF;
            vertex.alpha_mode = engine::surface::AlphaMode::OPAQUE;
        }
        Ok(surface)
    }
    fn validate_shape(&self) -> Result<(), String> {
        let actor = &self.character;
        if actor.skeleton.bones.len() != 67
            || actor.parts.len() != if self.frame == Frame::Sharpshot { 4 } else { 3 }
            || actor.alternate_surface.is_some()
            || actor.clips.len() != selected(self.frame).len()
            || actor.images.is_empty()
            || actor.images.len() > 256
        {
            return Err("Invalid bounded automaton actor structure".into());
        }
        for (index, bone) in actor.skeleton.bones.iter().enumerate() {
            let norm = bone.rotation.iter().map(|v| v * v).sum::<f32>();
            if (index == 0 && bone.parent != 0)
                || (index > 0 && usize::from(bone.parent) >= index)
                || bone
                    .rotation
                    .iter()
                    .chain(&bone.translation)
                    .any(|v| !v.is_finite())
                || !norm.is_finite()
                || (norm - 1.).abs() > 0.001
            {
                return Err("Invalid automaton bone hierarchy/transform".into());
            }
        }
        let mut names = BTreeSet::new();
        for (name, image) in &actor.images {
            if !names.insert(*name)
                || image.width == 0
                || image.height == 0
                || u64::from(image.width) * u64::from(image.height) > 16 * 1024 * 1024
                || u64::from(image.width) * u64::from(image.height) * 4 != image.pixels.len() as u64
            {
                return Err("Invalid automaton image identity/extent".into());
            }
        }
        for part in &actor.parts {
            if part.vertices.is_empty()
                || part.vertices.len() > 65536
                || part.faces.is_empty()
                || part.faces.len() > 1_000_000
                || part.header_words[2] > 1
                || part
                    .bone_palette
                    .iter()
                    .any(|bone| usize::from(*bone) >= actor.skeleton.bones.len())
            {
                return Err("Invalid automaton mesh/palette".into());
            }
            for vertex in &part.vertices {
                if !(1..=2).contains(&vertex.influence_count)
                    || vertex
                        .positions
                        .iter()
                        .chain(&vertex.normals)
                        .flatten()
                        .any(|v| !v.is_finite())
                    || vertex
                        .weights
                        .iter()
                        .any(|v| !v.is_finite() || !(0. ..=1.).contains(v))
                    || (vertex.weights.iter().sum::<f32>() - 1.).abs() > 0.0001
                {
                    return Err("Invalid automaton skin weights/values".into());
                }
                for mirrored in [false, true] {
                    if mirrored && part.header_words[2] == 0 {
                        continue;
                    }
                    for &raw in vertex
                        .bindings
                        .iter()
                        .take(usize::from(vertex.influence_count))
                    {
                        let (bone, _) =
                            character::binding(part, raw, mirrored).map_err(|e| e.to_string())?;
                        if bone >= actor.skeleton.bones.len() {
                            return Err("Automaton binding outside skeleton".into());
                        }
                    }
                }
            }
            for face in &part.faces {
                if face
                    .indices
                    .iter()
                    .any(|index| usize::from(*index) >= part.vertices.len())
                    || face.texture.is_none_or(|id| !names.contains(&id))
                    || face
                        .uv
                        .is_none_or(|uv| uv.iter().flatten().any(|v| !v.is_finite()))
                {
                    return Err("Incomplete automaton face geometry/image/UV".into());
                }
            }
        }
        for (clip, tag) in actor.clips.iter().zip(selected(self.frame)) {
            if clip.tag != *tag
                || clip.frame_count == 0
                || clip.frame_count > 4096
                || !clip.timing.is_finite()
                || clip.timing <= 0.
                || clip.bones.is_empty()
                || clip.bones.len() > 67
            {
                return Err("Invalid automaton selected clips".into());
            }
            let mut bones = BTreeSet::new();
            for bone in &clip.bones {
                if bone.bone_index >= 67 || !bones.insert(bone.bone_index) {
                    return Err("Invalid selected clip bone coverage".into());
                }
                for track in bone
                    .rotation
                    .iter()
                    .chain(&bone.translation)
                    .chain(&bone.scale)
                {
                    if !track.constant.is_finite()
                        || track.samples.iter().any(|v| !v.is_finite())
                        || (!track.samples.is_empty()
                            && track.samples.len() != usize::from(clip.frame_count))
                        || (matches!(track.reference, 0 | 0x80000000) && !track.samples.is_empty())
                        || (!matches!(track.reference, 0 | 0x80000000) && track.samples.is_empty())
                    {
                        return Err("Invalid automaton track values/extent".into());
                    }
                }
            }
        }
        Ok(())
    }
    fn validate(&self) -> Result<(), String> {
        self.validate_shape()?;
        let surface = self.surface()?;
        for clip in &self.character.clips {
            for frame in 0..clip.frame_count {
                let mesh = self.mesh(clip.tag, f32::from(frame))?;
                if mesh.is_empty()
                    || mesh.vertices.len() != surface.vertices.len()
                    || mesh.bounds().is_none()
                    || mesh
                        .vertices
                        .iter()
                        .any(|v| v.position.iter().chain(&v.normal).any(|x| !x.is_finite()))
                {
                    return Err("Invalid posed automaton geometry".into());
                }
            }
        }
        Ok(())
    }
    fn payload(&self) -> Result<Vec<u8>, String> {
        self.validate_shape()?;
        crate::bundle::encode_puppetmaster_actor(&self.character, selected(self.frame))
    }
    fn payload_identity(&self, payload: &[u8]) -> u64 {
        let mut bytes = DOMAIN.to_vec();
        bytes.extend([self.head as u8, self.frame as u8]);
        bytes.extend(self.profile().to_le_bytes());
        bytes.extend(SURFACE_ALPHA_CUTOFF.to_bits().to_le_bytes());
        bytes.extend(engine::surface::AlphaMode::OPAQUE.encoded().to_le_bytes());
        bytes.push(0); // repeat=false is part of the selected surface policy.
        bytes.extend(payload);
        world_core::area::fingerprint(&bytes)
    }
    pub fn identity(&self) -> Result<u64, String> {
        let result = self.payload_identity(&self.payload()?);
        if result == 0 {
            return Err("Reserved automaton identity".into());
        }
        Ok(result)
    }
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        let payload = self.payload()?;
        let identity = self.payload_identity(&payload);
        if identity == 0 || payload.len() > MAX_CACHE_BYTES - HEADER - 8 {
            return Err("Oversized/reserved automaton cache".into());
        }
        let mut bytes = Vec::with_capacity(HEADER + payload.len() + 8);
        bytes.extend(MAGIC);
        bytes.extend(1u32.to_le_bytes());
        bytes.extend(identity.to_le_bytes());
        bytes.extend([self.head as u8, self.frame as u8]);
        bytes.extend(self.profile().to_le_bytes());
        bytes.extend((payload.len() as u32).to_le_bytes());
        bytes.extend([0; 4]);
        bytes.extend(payload);
        bytes.extend(world_core::area::fingerprint(&bytes).to_le_bytes());
        Ok(bytes)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if !(HEADER + 8..=MAX_CACHE_BYTES).contains(&bytes.len())
            || &bytes[..8] != MAGIC
            || bytes[8..12] != 1u32.to_le_bytes()
            || bytes[28..32] != [0; 4]
            || world_core::area::fingerprint(&bytes[..bytes.len() - 8])
                != u64::from_le_bytes(bytes[bytes.len() - 8..].try_into().unwrap())
        {
            return Err("Invalid automaton cache header/extent/checksum".into());
        }
        let length = u32::from_le_bytes(bytes[24..28].try_into().unwrap()) as usize;
        if length != bytes.len() - HEADER - 8 {
            return Err("Automaton payload extent mismatch".into());
        }
        let result = Self {
            head: Head::decode(bytes[20])?,
            frame: Frame::decode(bytes[21])?,
            character: crate::bundle::decode_puppetmaster_actor(&bytes[HEADER..HEADER + length])?,
        };
        if result.profile() != u16::from_le_bytes(bytes[22..24].try_into().unwrap()) {
            return Err("Automaton head/frame/profile mismatch".into());
        }
        result.validate()?;
        if result.identity()? != u64::from_le_bytes(bytes[12..20].try_into().unwrap())
            || result.encode()? != bytes
        {
            return Err("Noncanonical automaton cache/identity".into());
        }
        Ok(result)
    }
    pub fn read(path: &Path) -> Result<Self, String> {
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .map_err(|e| e.to_string())?
            .take(MAX_CACHE_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        Self::decode(&bytes)
    }
    pub fn write(&self, path: &Path) -> Result<(), String> {
        crate::area::write_payload(path, &self.encode()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use formats::{
        motion::{BoneTracks, Motion, Track},
        skeleton::{Bone, Skeleton},
        skinned::{CharacterMesh, Face, SkinVertex},
    };
    fn constant(value: f32) -> Track {
        Track {
            reference: 0x80000000,
            constant: value,
            samples: Vec::new(),
        }
    }
    fn tracks(index: u32) -> BoneTracks {
        BoneTracks {
            bone_index: index,
            rotation: [constant(0.), constant(0.), constant(0.), constant(1.)],
            translation: std::array::from_fn(|_| constant(0.)),
            scale: std::array::from_fn(|_| constant(1.)),
        }
    }
    // Pure invented rig, never described as an owned model/native pose. It
    // specifically preserves a sparse idle's bone17 bind translation.
    fn fixture(head: Head, frame: Frame) -> Automaton {
        let bones = (0..67)
            .map(|i| Bone {
                parent: 0,
                flags: 0,
                rotation: [0., 0., 0., 1.],
                translation: if i == 17 { [2., 0., 0.] } else { [0.; 3] },
            })
            .collect();
        let skeleton = Skeleton {
            tag: *b"test",
            record_offset: 0,
            header_word: 0,
            bones,
            opaque_tail_len: 0,
        };
        let mut clips = Vec::new();
        for &tag in selected(frame) {
            let mut bones = (0..67)
                .filter(|index| tag != *b"idl0" || ![17, 41, 42].contains(index))
                .map(tracks)
                .collect::<Vec<_>>();
            if tag == *b"at00" {
                bones[17].translation[0] = Track {
                    reference: 1,
                    constant: 0.,
                    samples: vec![0., 3.],
                };
            }
            clips.push(Motion {
                tag,
                record_offset: 0,
                header_word: 0,
                frame_count: 2,
                timing: 0.5,
                bones: bones.into(),
            });
        }
        let name = *b"fixture-image000";
        let vertices = [[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]]
            .into_iter()
            .map(|position| SkinVertex {
                bindings: [0x4011, 0],
                positions: [position, [0.; 3]],
                normals: [[0., 0., 1.], [0.; 3]],
                weights: [1., 0.],
                influence_count: 1,
            })
            .collect();
        let part = CharacterMesh {
            tag: *b"part",
            record_offset: 0,
            header_words: [0; 3],
            bone_palette: Vec::new(),
            vertices,
            faces: vec![Face {
                indices: [0, 1, 2],
                uv: Some([[0., 0.], [1., 0.], [0., 1.]]),
                texture: Some(name),
                material: None,
                color: None,
            }],
            trailing_bytes: 0,
        };
        Automaton {
            head,
            frame,
            character: AnimatedCharacter {
                binding: Default::default(),
                skeleton,
                parts: vec![part; if frame == Frame::Sharpshot { 4 } else { 3 }],
                clips,
                images: vec![(
                    name,
                    engine::surface::RgbaImage {
                        width: 2,
                        height: 2,
                        pixels: vec![255; 16],
                    },
                )],
                alternate_surface: None,
                original: None,
            },
        }
    }
    fn seal(bytes: &mut [u8]) {
        let end = bytes.len() - 8;
        let hash = world_core::area::fingerprint(&bytes[..end]);
        bytes[end..].copy_from_slice(&hash.to_le_bytes());
    }
    #[test]
    fn puppetmaster_automaton_raw_codec_and_sparse_original_bind_are_preserved() {
        let rig = fixture(Head::Harlequin, Frame::Harlequin);
        rig.validate().unwrap();
        let idle = rig.mesh(*b"idl0", 0.).unwrap();
        assert!(idle
            .vertices
            .iter()
            .all(|v| v.position[2] >= 2. && v.color == [1.; 3]));
        assert_eq!(idle, rig.mesh(*b"idl0", 100.).unwrap());
        let strike = rig.mesh(*b"at00", 1.).unwrap();
        assert_eq!(
            strike.vertices[0].position[2] - idle.vertices[0].position[2],
            3.
        );
        let bytes = rig.encode().unwrap();
        let read = Automaton::decode(&bytes).unwrap();
        assert_eq!(read.encode().unwrap(), bytes);
        assert_eq!(read.identity().unwrap(), rig.identity().unwrap());
        assert_eq!(
            (read.head(), read.frame(), read.profile()),
            (Head::Harlequin, Frame::Harlequin, 38)
        );
        assert_eq!(read.tags(), COMMON);
        assert_eq!(
            (read.period(*b"at00").unwrap(), read.rate(*b"at00").unwrap()),
            (1., 0.5)
        );
        assert_eq!(read.mesh(*b"at00", 1.).unwrap(), strike);
        assert_eq!(read.surface().unwrap(), rig.surface().unwrap());
        assert!(rig.mesh(*b"rx10", 0.).is_err());
        assert!(rig.mesh(*b"idl0", f32::NAN).is_err());
    }
    #[test]
    fn puppetmaster_automaton_identity_binds_profile_every_selected_clip_and_texture() {
        let a = fixture(Head::Harlequin, Frame::Harlequin);
        let b = fixture(Head::Valoredge, Frame::Harlequin);
        assert_ne!(a.identity().unwrap(), b.identity().unwrap());
        let mut changed = fixture(Head::Harlequin, Frame::Harlequin);
        changed.character.clips[10].timing = 0.75;
        assert_ne!(a.identity().unwrap(), changed.identity().unwrap());
        changed = fixture(Head::Harlequin, Frame::Harlequin);
        changed.character.images[0].1.pixels[0] = 1;
        assert_ne!(a.identity().unwrap(), changed.identity().unwrap());
        let sharp = fixture(Head::Sharpshot, Frame::Sharpshot);
        assert_eq!(
            Automaton::decode(&sharp.encode().unwrap()).unwrap().tags(),
            SHARP
        );
        assert!(crate::creature::Creature::decode(&a.encode().unwrap()).is_err());
    }
    #[test]
    fn puppetmaster_automaton_alpha_mask_preserves119_136_and_only_discards_zero() {
        let mut rig = fixture(Head::Harlequin, Frame::Harlequin);
        // Synthetic2x2 image reproduces the observed PUP alpha categories,
        // with distinct RGB values so surface preparation cannot rewrite it.
        let pixels = vec![
            11, 22, 33, 0, 44, 55, 66, 119, 77, 88, 99, 136, 111, 122, 133, 255,
        ];
        rig.character.images[0].1.pixels = pixels.clone();
        let mesh = rig.mesh(*b"at00", 1.).unwrap();
        let surface = rig.surface().unwrap();
        assert!(!surface.repeat);
        assert_eq!(surface.images[1].pixels, pixels);
        assert!(surface.vertices.iter().all(|vertex| vertex.layer == 1
            && vertex.alpha_cutoff == SURFACE_ALPHA_CUTOFF
            && vertex.alpha_mode == engine::surface::AlphaMode::OPAQUE));
        // Apply the actual selected surface threshold to its actual image;
        // the former0.5 policy would incorrectly reject the119-alpha quadrant.
        let cutoff = surface.vertices[0].alpha_cutoff;
        let mask = surface.images[1]
            .pixels
            .as_chunks::<4>()
            .0
            .iter()
            .map(|rgba| f32::from(rgba[3]) / 255. >= cutoff)
            .collect::<Vec<_>>();
        assert_eq!(mask, [false, true, true, true]);
        assert!(0. < cutoff);
        assert!((1u8..=255).all(|alpha| f32::from(alpha) / 255. >= cutoff));
        assert!(f32::from(surface.images[1].pixels[7]) / 255. < 0.5);
        let payload = rig.payload().unwrap();
        let mut old = b"owned-automaton-raw-v1:original-motion-bind:no-grips:opaque0.5".to_vec();
        old.extend([rig.head as u8, rig.frame as u8]);
        old.extend(rig.profile().to_le_bytes());
        old.extend(&payload);
        let rejected_identity = world_core::area::fingerprint(&old);
        assert_ne!(rig.identity().unwrap(), rejected_identity);
        let bytes = rig.encode().unwrap();
        let restored = Automaton::decode(&bytes).unwrap();
        assert_eq!(restored.surface().unwrap(), surface);
        assert_eq!(restored.mesh(*b"at00", 1.).unwrap(), mesh);
        let mut rejected = bytes;
        rejected[12..20].copy_from_slice(&rejected_identity.to_le_bytes());
        seal(&mut rejected);
        assert!(
            Automaton::decode(&rejected).is_err(),
            "rejected unpublishedr1 surface identity cannot be relabelled"
        );
    }
    #[test]
    fn puppetmaster_automaton_structural_corruption_rejected_with_valid_outer_checksum() {
        let bytes = fixture(Head::Harlequin, Frame::Harlequin).encode().unwrap();
        for index in [20, 21, 22, 24, 28] {
            let mut altered = bytes.clone();
            altered[index] ^= 1;
            seal(&mut altered);
            assert!(Automaton::decode(&altered).is_err(), "outer field {index}");
        }
        let mut altered = bytes.clone();
        altered.push(0);
        assert!(Automaton::decode(&altered).is_err());
        let mut rig = fixture(Head::Harlequin, Frame::Harlequin);
        rig.character.parts[0].vertices[0].bindings[0] = 0x407f;
        assert!(rig.encode().is_err());
        let mut rig = fixture(Head::Harlequin, Frame::Harlequin);
        rig.character.parts[0].faces[0].texture = None;
        assert!(rig.encode().is_err());
        let mut rig = fixture(Head::Harlequin, Frame::Harlequin);
        rig.character.clips[0].bones.push(tracks(0));
        assert!(rig.encode().is_err());
        let mut rig = fixture(Head::Harlequin, Frame::Harlequin);
        rig.character.clips[1].timing = f32::INFINITY;
        assert!(rig.encode().is_err());
    }
}
