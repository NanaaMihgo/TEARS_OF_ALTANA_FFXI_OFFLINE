//! The sixteen creation heads of one race (8 faces × hair A/B), stored apart
//! from the bodies so every body, clip set and armory is shared.
//!
//! Source: the race's face-slot group under the client's model lookup. The
//! face-slot model of a creation choice is 2 × face + hair; in every race the
//! pair 2f / 2f+1 has the same parts, vertex and triangle counts (the face),
//! and the members differ in texture (the hair). Which member is A is not
//! settled by the reader spec; the even member is taken as A (LIKELY), as
//! [`world_core::appearance::Look::face_model`] records.
//!
//! A head replaces the parts of the head a body was built with. The body's
//! own head must be exactly the cache's head for that body's implied look, so
//! a swap can never remove anything but that head.
//!
//! ## Cache
//! `<race>.heads`: magic `FFXIHEAD`, version 1, body key (u16), head count
//! (u16, 16), the race's S/M/L size percents (3 bytes) and a zero byte, then
//! per head its face-slot file id (u32), payload length (u32) and payload
//! (parts and images in the shared bundle encoding), then an FNV checksum of
//! everything before it. Decoding is canonical (re-encode must match).
use crate::character::{AnimatedCharacter, CharacterError};
use engine::surface::RgbaImage;
use formats::{
    pc_tables::{LookRace, ModelSlot},
    skinned::CharacterMesh,
};
use std::path::Path;
use world_core::appearance::{BodyKey, Look, Size};

type Result<T> = std::result::Result<T, String>;

const MAGIC: &[u8; 8] = b"FFXIHEAD";
const VERSION: u32 = 1;
pub const HEADS: usize = 16;
pub const MAX_BYTES: usize = 16 * 1024 * 1024;
/// Digest of the selection rule a head registry row declares.
pub fn rules_identity() -> u64 {
    world_core::area::fingerprint(
        b"ffxi-creation-heads-v1:face-slot-model=2*face+hair:even=hair-A:16-models:\
          pairs-share-parts-vertices-triangles:replaces-the-body's-implied-head",
    )
}

/// One creation head: the face-slot file's skinned parts and images.
#[derive(Clone, Debug, PartialEq)]
pub struct Head {
    file_id: u32,
    parts: Vec<CharacterMesh>,
    images: Vec<([u8; 16], RgbaImage)>,
}
impl Head {
    pub fn file_id(&self) -> u32 {
        self.file_id
    }
    pub fn parts(&self) -> &[CharacterMesh] {
        &self.parts
    }
    pub fn vertex_count(&self) -> usize {
        self.parts.iter().map(|p| p.vertices.len()).sum()
    }
}

/// The sixteen heads of one body, indexed by face-slot model.
#[derive(Clone, Debug, PartialEq)]
pub struct HeadSet {
    body: BodyKey,
    sizes: [u8; 3],
    heads: Vec<Head>,
}

fn race(body: BodyKey) -> LookRace {
    LookRace::ALL[body as usize - 1]
}

/// Same skinned geometry and materials; source record offsets are ignored.
pub(crate) fn same_part(a: &CharacterMesh, b: &CharacterMesh) -> bool {
    a.tag == b.tag
        && a.header_words == b.header_words
        && a.bone_palette == b.bone_palette
        && a.vertices == b.vertices
        && a.faces == b.faces
}

fn pair_shape(a: &Head, b: &Head) -> bool {
    a.parts.len() == b.parts.len()
        && a.parts.iter().zip(&b.parts).all(|(x, y)| {
            x.tag == y.tag && x.vertices.len() == y.vertices.len() && x.faces.len() == y.faces.len()
        })
}

impl HeadSet {
    /// Read the sixteen heads of a race from the owned install and check the
    /// face pairs and the size table against the data.
    pub fn load(root: &Path, body: BodyKey) -> Result<Self> {
        let tables = crate::pc_geometry::Tables::open(root)?;
        let race = race(body);
        let info = tables.skeleton_info(root, race)?;
        let sizes = [info[10], info[11], info[12]];
        if sizes != body.size_percent() {
            return Err(format!(
                "{body:?} size table differs from its skeleton info"
            ));
        }
        let mut heads = Vec::with_capacity(HEADS);
        for model in 0..HEADS as u16 {
            let (file_id, path, bytes) = tables.slot_file(root, race, ModelSlot::Face, model)?;
            let parts = formats::skinned::collect(&bytes).map_err(|e| format!("{path}: {e}"))?;
            let mut images: Vec<([u8; 16], RgbaImage)> = Vec::new();
            for t in formats::texture::textures(&bytes).map_err(|e| e.to_string())? {
                let image = RgbaImage {
                    width: t.width,
                    height: t.height,
                    pixels: t.decode_rgba(),
                };
                match images.iter().find(|(n, _)| *n == t.name) {
                    Some((_, existing)) if *existing != image => {
                        return Err(format!("{path}: conflicting texture name"))
                    }
                    Some(_) => {}
                    None => images.push((t.name, image)),
                }
            }
            let head = Head {
                file_id,
                parts: parts
                    .into_iter()
                    .map(|mut p| {
                        p.record_offset = 0;
                        p.trailing_bytes = 0;
                        p
                    })
                    .collect(),
                images,
            };
            heads.push(head);
        }
        let set = Self { body, sizes, heads };
        set.validate()?;
        Ok(set)
    }
    fn validate(&self) -> Result<()> {
        if self.heads.len() != HEADS || self.sizes != self.body.size_percent() {
            return Err("Head set must hold sixteen heads and the race's size table".into());
        }
        for (model, head) in self.heads.iter().enumerate() {
            if head.parts.is_empty()
                || head.parts.len() > 4
                || head.images.is_empty()
                || head.parts.iter().any(|p| {
                    p.vertices.is_empty()
                        || p.faces.is_empty()
                        || p.faces.iter().any(|f| {
                            f.indices
                                .iter()
                                .any(|i| usize::from(*i) >= p.vertices.len())
                                || f.texture.is_some_and(|t| {
                                    !head.images.iter().any(|(name, _)| *name == t)
                                })
                        })
                })
            {
                return Err(format!("{:?} head {model} is incomplete", self.body));
            }
        }
        for face in 0..8 {
            if !pair_shape(&self.heads[2 * face], &self.heads[2 * face + 1]) {
                return Err(format!(
                    "{:?} face {} hair pair differs in shape",
                    self.body,
                    face + 1
                ));
            }
        }
        Ok(())
    }
    pub fn body(&self) -> BodyKey {
        self.body
    }
    pub fn heads(&self) -> &[Head] {
        &self.heads
    }
    pub fn head(&self, look: Look) -> &Head {
        &self.heads[usize::from(look.face_model())]
    }
    /// The S/M/L root scales recorded from the skeleton.
    pub fn size_scale(&self, size: Size) -> f32 {
        f32::from(self.sizes[size as usize]) / 100.
    }
    pub fn encode(&self) -> Result<Vec<u8>> {
        self.validate()?;
        let mut bytes = MAGIC.to_vec();
        bytes.extend(VERSION.to_le_bytes());
        bytes.extend((self.body as u16).to_le_bytes());
        bytes.extend((HEADS as u16).to_le_bytes());
        bytes.extend(self.sizes);
        bytes.push(0);
        for head in &self.heads {
            let payload = crate::bundle::encode_head(&head.parts, &head.images);
            bytes.extend(head.file_id.to_le_bytes());
            bytes.extend((payload.len() as u32).to_le_bytes());
            bytes.extend(payload);
        }
        bytes.extend(world_core::area::fingerprint(&bytes).to_le_bytes());
        if bytes.len() > MAX_BYTES {
            return Err("Head cache exceeds bound".into());
        }
        Ok(bytes)
    }
    /// The body a head cache declares, from its header alone.
    pub fn header(bytes: &[u8]) -> Result<BodyKey> {
        if bytes.len() < 24
            || &bytes[..8] != MAGIC
            || bytes[8..12] != VERSION.to_le_bytes()
            || bytes[14..16] != (HEADS as u16).to_le_bytes()
            || bytes[19] != 0
        {
            return Err("Invalid head cache header".into());
        }
        BodyKey::decode(u16::from_le_bytes(bytes[12..14].try_into().unwrap()))
    }
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        if bytes.len() > MAX_BYTES || bytes.len() < 28 {
            return Err("Invalid head cache extent".into());
        }
        let body = Self::header(bytes)?;
        let end = bytes.len() - 8;
        if world_core::area::fingerprint(&bytes[..end])
            != u64::from_le_bytes(bytes[end..].try_into().unwrap())
        {
            return Err("Head cache checksum mismatch".into());
        }
        let sizes = [bytes[16], bytes[17], bytes[18]];
        let mut at = 20;
        let mut heads = Vec::with_capacity(HEADS);
        for _ in 0..HEADS {
            let field = |at: usize| -> Result<u32> {
                bytes
                    .get(at..at + 4)
                    .filter(|_| at + 4 <= end)
                    .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
                    .ok_or_else(|| "Truncated head cache".into())
            };
            let file_id = field(at)?;
            let len = field(at + 4)? as usize;
            at += 8;
            let payload = bytes
                .get(at..at.checked_add(len).ok_or("Head cache overflow")?)
                .filter(|_| at + len <= end)
                .ok_or("Truncated head cache")?;
            let (parts, images, used) = crate::bundle::decode_head(payload)?;
            if used != len {
                return Err("Noncanonical head payload".into());
            }
            heads.push(Head {
                file_id,
                parts,
                images,
            });
            at += len;
        }
        if at != end {
            return Err("Trailing head cache bytes".into());
        }
        let set = Self { body, sizes, heads };
        if set.encode()? != bytes {
            return Err("Noncanonical head cache".into());
        }
        Ok(set)
    }

    /// The body with `to`'s head in place of the head it was built with
    /// (`from`, its implied look). The rest of the body, its clips, original
    /// presentation and armory are unchanged; only the head parts and the
    /// images they use differ.
    pub fn present(
        &self,
        base: &AnimatedCharacter,
        from: Look,
        to: Look,
    ) -> std::result::Result<AnimatedCharacter, CharacterError> {
        let old = self.head(from);
        let new = self.head(to);
        let n = old.parts.len();
        if base.parts.len() <= n
            || !base.parts[..n]
                .iter()
                .zip(&old.parts)
                .all(|(a, b)| same_part(a, b))
        {
            return Err(CharacterError::Invalid(
                "body head differs from its implied creation head",
            ));
        }
        let mut parts = new.parts.clone();
        parts.extend(base.parts[n..].iter().cloned());
        let used = |name: &[u8; 16]| {
            parts[new.parts.len()..]
                .iter()
                .flat_map(|p| &p.faces)
                .any(|f| f.texture == Some(*name))
        };
        let mut images: Vec<_> = base
            .images
            .iter()
            .filter(|(name, _)| used(name))
            .cloned()
            .collect();
        for (name, image) in &new.images {
            match images.iter().find(|(n, _)| n == name) {
                Some((_, existing)) if existing != image => {
                    return Err(CharacterError::Invalid("conflicting head texture"))
                }
                Some(_) => {}
                None => images.push((*name, image.clone())),
            }
        }
        let character = AnimatedCharacter {
            binding: base.binding.clone(),
            skeleton: base.skeleton.clone(),
            parts,
            clips: base.clips.clone(),
            images,
            alternate_surface: None,
            original: base.original.clone(),
        };
        let surface = character.surface()?;
        let mesh = character.mesh(crate::character::Locomotion::Idle, 0.)?;
        if surface.vertices.len() != mesh.vertices.len() {
            return Err(CharacterError::Invalid("head surface/mesh mismatch"));
        }
        Ok(character)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use world_core::appearance::{Appearance, Hair};

    #[test]
    fn owned_head_sets_pair_faces_and_round_trip() {
        let Ok(root) = owned_tests::reference_var() else {
            return;
        };
        let root = Path::new(&root);
        for body in BodyKey::ALL {
            let set = HeadSet::load(root, body).unwrap();
            let bytes = set.encode().unwrap();
            assert_eq!(HeadSet::header(&bytes).unwrap(), body);
            assert_eq!(HeadSet::decode(&bytes).unwrap(), set);
            for at in [0, 8, 12, 16, 19, 24, bytes.len() / 2, bytes.len() - 1] {
                let mut bad = bytes.clone();
                bad[at] ^= 1;
                assert!(HeadSet::decode(&bad).is_err(), "{body:?} byte {at}");
            }
            for size in Size::ALL {
                assert_eq!(set.size_scale(size), body.size_scale(size));
            }
        }
    }

    #[test]
    fn owned_hume_male_frozen_heads_are_face_seven_hair_b_and_a() {
        let Ok(root) = owned_tests::reference_var() else {
            return;
        };
        let root = Path::new(&root);
        let set = HeadSet::load(root, BodyKey::HumeMale).unwrap();
        let base = AnimatedCharacter::load_hume(root).unwrap();
        let alternate =
            AnimatedCharacter::load_hume_with_head(root, crate::character::HumeHead::Alternate)
                .unwrap();
        for (character, appearance) in [
            (&base, Appearance::Default),
            (&alternate, Appearance::Alternate),
        ] {
            let look = appearance.implied_look();
            let head = set.head(look);
            assert!(character.parts[..head.parts.len()]
                .iter()
                .zip(&head.parts)
                .all(|(a, b)| same_part(a, b)));
            // Its own head in place of itself changes nothing visible.
            let same = set.present(character, look, look).unwrap();
            assert_eq!(same.parts.len(), character.parts.len());
            assert_eq!(
                same.mesh(crate::character::Locomotion::Walk, 3.).unwrap(),
                character
                    .mesh(crate::character::Locomotion::Walk, 3.)
                    .unwrap()
            );
        }
        // Every face and hair swaps onto the shared body.
        for face in 0..8 {
            for hair in [Hair::A, Hair::B] {
                let to = Look::new(face, hair, Size::Medium).unwrap();
                let presented = set
                    .present(&base, Appearance::Default.implied_look(), to)
                    .unwrap();
                assert_eq!(
                    &presented.parts[..set.head(to).parts.len()],
                    set.head(to).parts()
                );
                // The swapped body can no longer be swapped from the old head.
                if !to.same_head(Appearance::Default.implied_look()) {
                    assert!(set
                        .present(&presented, Appearance::Default.implied_look(), to)
                        .is_err());
                }
            }
        }
    }
}
