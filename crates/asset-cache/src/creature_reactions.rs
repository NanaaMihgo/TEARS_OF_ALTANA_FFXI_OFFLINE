//! Separately baked reaction families for positively identified owned rigs.
//! The target identity is the existing canonical cache identity; no family is
//! ever selected by bone count or borrowed from another actor.
use crate::{creature::Creature, mammet::Mammet};
use formats::motion::Motion;
use std::path::Path;

pub const MAX_BYTES: usize = 4 * 1024 * 1024;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    Creature,
    Mammet,
    /// re708: a field monster's own flinch families, read from its owned
    /// model file (1300 + model) and bound to the converted identities the
    /// engine's monster model table gives that model.
    Battle,
}
/// The flinch families a `damg` op 0x21 plays (SPEC-motion-blend), in bank
/// order; the fourth character is the model's own part digit.
pub const FAMILIES: [[u8; 3]; 4] = [*b"dfi", *b"dbi", *b"dfm", *b"dbm"];
const SET_MAGIC: &[u8; 8] = b"FFXICRXS";
/// The bound of one battle reaction set file.
pub const MAX_SET_BYTES: usize = 64 * 1024 * 1024;
#[derive(Clone, Debug)]
pub struct Bank {
    pub(crate) owner: Owner,
    pub(crate) identity: u64,
    pub(crate) bones: usize,
    pub(crate) clips: Vec<Motion>,
}
impl Bank {
    /// Only the two spec-verified Yagudo body resources are admitted, and the
    /// full recreated cache identity must match the actual selected creature.
    pub fn owned_yagudo(root: &Path, source: &Path, creature: &Creature) -> Result<Self, String> {
        if ![Path::new("ROM/6/87.DAT"), Path::new("ROM/6/92.DAT")].contains(&source) {
            return Err("unsupported Yagudo reaction source".into());
        }
        let rebuilt = Creature::load_owned_candidate(root, source).map_err(|e| e.to_string())?;
        if rebuilt.identity()? != creature.identity()? {
            return Err("Yagudo reaction source does not own selected creature".into());
        }
        Self::load(
            root,
            source,
            Owner::Creature,
            creature.identity()?,
            75,
            [*b"dfi0", *b"dbi0", *b"dfm1", *b"dbm1"],
        )
    }
    /// Mammet2304 owns the reaction bank; companion/cache identity is verified
    /// by rebuilding the exact selected body+companion assembly.
    pub fn owned_mammet(root: &Path, mammet: &Mammet) -> Result<Self, String> {
        let rebuilt = Mammet::load(root, mammet.companion).map_err(|e| e.to_string())?;
        if rebuilt.identity()? != mammet.identity()? {
            return Err("Mammet reaction source does not own selected assembly".into());
        }
        Self::load(
            root,
            Path::new("ROM3/5/23.DAT"),
            Owner::Mammet,
            mammet.identity()?,
            94,
            [*b"dfi5", *b"dbi5", *b"dfm5", *b"dbm5"],
        )
    }
    /// re708: the flinch families of owned monster model `model` for the
    /// converted creature `identity` (which the caller has joined to that
    /// model through the engine's monster model table). The skeleton bounds
    /// every track; each family must be present exactly once.
    pub fn owned_battle(root: &Path, model: u16, identity: u64) -> Result<Self, String> {
        let root = root.canonicalize().map_err(|e| e.to_string())?;
        let tables = formats::ftable::FileTables::open(&root).map_err(|e| e.to_string())?;
        let relative = tables
            .resolve(formats::ftable::model_slot(model) as usize)
            .ok_or("monster model resolves to no owned file")?
            .relative_path();
        let source = root
            .join(relative)
            .canonicalize()
            .map_err(|e| e.to_string())?;
        if !source.starts_with(&root)
            || !(64..=16 * 1024 * 1024)
                .contains(&std::fs::metadata(&source).map_err(|e| e.to_string())?.len())
        {
            return Err("invalid owned reaction source".into());
        }
        let data = std::fs::read(source).map_err(|e| e.to_string())?;
        let records = formats::rom::walk_chunks(&data).map_err(|e| e.to_string())?;
        let mut skeletons = records.iter().filter(|r| r.declared & 0x7f == 0x29);
        let skeleton = skeletons.next().ok_or("monster model lacks a skeleton")?;
        if skeletons.next().is_some() {
            return Err("monster model has several skeletons".into());
        }
        let bones = formats::skeleton::parse_record(&data, skeleton)
            .map_err(|e| e.to_string())?
            .bones
            .len();
        let found = formats::motion::collect(&data).map_err(|e| e.to_string())?;
        let mut clips = Vec::new();
        for family in FAMILIES {
            let mut matching = found.iter().filter(|c| c.tag[..3] == family);
            let clip = matching.next().ok_or("missing owned flinch family")?;
            if matching.next().is_some() {
                return Err("ambiguous owned flinch family".into());
            }
            clips.push(clip.clone());
        }
        let bank = Self {
            owner: Owner::Battle,
            identity,
            bones,
            clips,
        };
        bank.validate()?;
        Ok(bank)
    }
    /// re708: a set of banks in one file (`write_set`), in order.
    pub fn read_set(path: &Path) -> Result<Vec<Self>, String> {
        use std::io::Read;
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .map_err(|e| e.to_string())?
            .take(MAX_SET_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        Self::decode_set(&bytes)
    }
    pub fn is_set(bytes: &[u8]) -> bool {
        bytes.starts_with(SET_MAGIC)
    }
    pub fn decode_set(bytes: &[u8]) -> Result<Vec<Self>, String> {
        if !(24..=MAX_SET_BYTES).contains(&bytes.len())
            || !Self::is_set(bytes)
            || bytes[8..12] != 1u32.to_le_bytes()
            || world_core::area::fingerprint(&bytes[..bytes.len() - 8])
                != u64::from_le_bytes(bytes[bytes.len() - 8..].try_into().unwrap())
        {
            return Err("invalid reaction set header or checksum".into());
        }
        let body = &bytes[12..bytes.len() - 8];
        let count = u32::from_le_bytes(
            body.get(..4)
                .ok_or("short reaction set")?
                .try_into()
                .unwrap(),
        ) as usize;
        if count > 4096 {
            return Err("excessive reaction set".into());
        }
        let mut at = 4;
        let mut banks = Vec::with_capacity(count);
        for _ in 0..count {
            let len = u32::from_le_bytes(
                body.get(at..at + 4)
                    .ok_or("short reaction set")?
                    .try_into()
                    .unwrap(),
            ) as usize;
            at += 4;
            let bank = Self::decode(body.get(at..at + len).ok_or("short reaction set")?)?;
            if bank.owner != Owner::Battle {
                return Err("reaction set holds a non-battle bank".into());
            }
            banks.push(bank);
            at += len;
        }
        if at != body.len() {
            return Err("trailing reaction set bytes".into());
        }
        Ok(banks)
    }
    pub fn encode_set(banks: &[Self]) -> Result<Vec<u8>, String> {
        let mut out = SET_MAGIC.to_vec();
        out.extend_from_slice(&1u32.to_le_bytes());
        out.extend_from_slice(&(banks.len() as u32).to_le_bytes());
        for bank in banks {
            if bank.owner != Owner::Battle {
                return Err("reaction set holds a non-battle bank".into());
            }
            let bytes = bank.encode()?;
            out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
            out.extend_from_slice(&bytes);
        }
        let checksum = world_core::area::fingerprint(&out);
        out.extend_from_slice(&checksum.to_le_bytes());
        if out.len() > MAX_SET_BYTES {
            return Err("reaction set exceeds capacity".into());
        }
        Ok(out)
    }
    pub fn write_set(banks: &[Self], path: &Path) -> Result<(), String> {
        crate::area::write_payload(path, &Self::encode_set(banks)?)
    }
    fn load(
        root: &Path,
        relative: &Path,
        owner: Owner,
        identity: u64,
        bones: usize,
        tags: [[u8; 4]; 4],
    ) -> Result<Self, String> {
        let root = root.canonicalize().map_err(|e| e.to_string())?;
        let source = root
            .join(relative)
            .canonicalize()
            .map_err(|e| e.to_string())?;
        if !source.starts_with(&root)
            || !(64..=16 * 1024 * 1024)
                .contains(&std::fs::metadata(&source).map_err(|e| e.to_string())?.len())
        {
            return Err("invalid owned reaction source".into());
        }
        let data = std::fs::read(source).map_err(|e| e.to_string())?;
        let found = formats::motion::collect(&data).map_err(|e| e.to_string())?;
        let mut clips = Vec::new();
        for tag in tags {
            let mut matching = found.iter().filter(|c| c.tag == tag);
            let clip = matching.next().ok_or("missing owned reaction family")?;
            if matching.next().is_some() {
                return Err("ambiguous owned reaction family".into());
            }
            clips.push(clip.clone());
        }
        let bank = Self {
            owner,
            identity,
            bones,
            clips,
        };
        bank.validate()?;
        Ok(bank)
    }
    pub(crate) fn validate(&self) -> Result<(), String> {
        if self.owner == Owner::Battle {
            return self.validate_battle();
        }
        if self.identity == 0
            || self.bones
                != match self.owner {
                    Owner::Creature => 75,
                    Owner::Mammet => 94,
                    Owner::Battle => 0,
                }
            || self.clips.len() != 4
        {
            return Err("invalid reaction bank ownership".into());
        }
        let tags = match self.owner {
            Owner::Creature => [*b"dfi0", *b"dbi0", *b"dfm1", *b"dbm1"],
            Owner::Mammet => [*b"dfi5", *b"dbi5", *b"dfm5", *b"dbm5"],
            Owner::Battle => unreachable!("validated above"),
        };
        for (i, clip) in self.clips.iter().enumerate() {
            if clip.tag != tags[i]
                || clip.frame_count == 0
                || !clip.timing.is_finite()
                || clip.timing <= 0.
                || clip.bones.is_empty()
                || clip
                    .bones
                    .iter()
                    .any(|b| b.bone_index as usize >= self.bones)
            {
                return Err("invalid reaction family clip".into());
            }
            if i < 2 && (clip.frame_count != 2 || clip.timing != 1.) {
                return Err("invalid ordinary reaction clock".into());
            }
            let indices: std::collections::BTreeSet<_> =
                clip.bones.iter().map(|b| b.bone_index).collect();
            if indices.len() != clip.bones.len() {
                return Err("duplicate reaction bone".into());
            }
            if self.owner == Owner::Mammet
                && i < 2
                && (indices.len() != 91 || [5, 13, 15].iter().any(|b| indices.contains(b)))
            {
                return Err("invalid Mammet ordinary reaction tracks".into());
            }
            if (self.owner == Owner::Creature || i >= 2) && indices.len() != self.bones {
                return Err("incomplete reaction tracks".into());
            }
        }
        Ok(())
    }
    /// A battle bank: its four families in order, every clip timed and
    /// bounded by the model's skeleton, no bone tracked twice.
    fn validate_battle(&self) -> Result<(), String> {
        if self.identity == 0 || !(1..=256).contains(&self.bones) || self.clips.len() != 4 {
            return Err("invalid battle reaction bank".into());
        }
        for (clip, family) in self.clips.iter().zip(FAMILIES) {
            let indices: std::collections::BTreeSet<_> =
                clip.bones.iter().map(|b| b.bone_index).collect();
            if clip.tag[..3] != family
                || clip.frame_count == 0
                || !clip.timing.is_finite()
                || clip.timing <= 0.
                || clip.bones.is_empty()
                || indices.len() != clip.bones.len()
                || indices.iter().any(|b| *b as usize >= self.bones)
            {
                return Err("invalid battle reaction family clip".into());
            }
        }
        Ok(())
    }
    pub fn clip(&self, family: [u8; 4]) -> Option<&Motion> {
        [*b"dfi?", *b"dbi?", *b"dfm?", *b"dbm?"]
            .iter()
            .position(|tag| *tag == family)
            .and_then(|i| self.clips.get(i))
    }
    pub fn matches(&self, owner: Owner, identity: u64) -> bool {
        self.owner == owner && self.identity == identity
    }
    pub fn owner(&self) -> Owner {
        self.owner
    }
    pub fn identity(&self) -> u64 {
        self.identity
    }
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        crate::bundle::encode_creature_reactions(self)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        crate::bundle::decode_creature_reactions(bytes)
    }
    pub fn read(path: &Path) -> Result<Self, String> {
        use std::io::Read;
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .map_err(|e| e.to_string())?
            .take(MAX_BYTES as u64 + 1)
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
    /// re708: a field monster's flinch bank is its own model's four
    /// families, bounded by its skeleton; a set file round-trips, holds only
    /// battle banks and refuses damage.
    #[test]
    fn owned_battle_flinch_banks_are_the_models_own_families() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let root = Path::new(&root);
        // The rarab (model 268) has dfi0/dbi0/dfm0/dbm0.
        let bank = Bank::owned_battle(root, 268, 0x1234).unwrap();
        assert!(bank.matches(Owner::Battle, 0x1234));
        assert!(!bank.matches(Owner::Creature, 0x1234));
        for (family, tag) in [*b"dfi?", *b"dbi?", *b"dfm?", *b"dbm?"]
            .into_iter()
            .zip([*b"dfi0", *b"dbi0", *b"dfm0", *b"dbm0"])
        {
            assert_eq!(bank.clip(family).unwrap().tag, tag);
        }
        let decoded = Bank::decode(&bank.encode().unwrap()).unwrap();
        assert_eq!(decoded.encode().unwrap(), bank.encode().unwrap());
        let other = Bank::owned_battle(root, 268, 0x5678).unwrap();
        let set = Bank::encode_set(&[bank.clone(), other]).unwrap();
        let back = Bank::decode_set(&set).unwrap();
        assert_eq!(back.len(), 2);
        assert!(back[1].matches(Owner::Battle, 0x5678));
        let mut damaged = set.clone();
        damaged[20] ^= 1;
        assert!(Bank::decode_set(&damaged).is_err());
        // A model whose slot holds no monster file has no bank (1490: slots
        // 2790-2798 share one oversized file); re767: model 1819 resolves
        // to its later-range file (`formats::ftable::model_slot`), a rig.
        assert!(Bank::owned_battle(root, 1490, 1).is_err());
        assert!(Bank::owned_battle(root, 1819, 1).is_ok());
        // An exact event bank never joins a battle set.
        let creature = Creature::load_owned_candidate(root, Path::new("ROM/6/87.DAT")).unwrap();
        let yagudo = Bank::owned_yagudo(root, Path::new("ROM/6/87.DAT"), &creature).unwrap();
        assert!(Bank::encode_set(&[yagudo]).is_err());
    }
    #[test]
    fn owned_non_pc_reaction_banks_are_exactly_bound_and_legacy_caches_unchanged() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let root = Path::new(&root);
        let mut identities = Vec::new();
        for path in ["ROM/6/87.DAT", "ROM/6/92.DAT"] {
            let creature = Creature::load_owned_candidate(root, Path::new(path)).unwrap();
            let before = creature.encode().unwrap();
            let bank = Bank::owned_yagudo(root, Path::new(path), &creature).unwrap();
            assert_eq!(creature.encode().unwrap(), before);
            assert!(bank.matches(Owner::Creature, creature.identity().unwrap()));
            let decoded = Bank::decode(&bank.encode().unwrap()).unwrap();
            assert_eq!(decoded.encode().unwrap(), bank.encode().unwrap());
            for family in [*b"dfi?", *b"dbi?", *b"dfm?", *b"dbm?"] {
                assert_eq!(decoded.clip(family).unwrap().bones.len(), 75);
            }
            identities.push(creature.identity().unwrap());
            let mut damaged = bank.encode().unwrap();
            let end = damaged.len() - 1;
            damaged[end] ^= 1;
            assert!(Bank::decode(&damaged).is_err());
        }
        assert_ne!(identities[0], identities[1]);
        let other = Creature::load_owned_candidate(root, Path::new("ROM/6/92.DAT")).unwrap();
        assert!(Bank::owned_yagudo(root, Path::new("ROM/6/87.DAT"), &other).is_err());
        let mammet = Mammet::load(root, 2305).unwrap();
        let before = crate::bundle::encode_mammet(&mammet).unwrap();
        let bank = Bank::owned_mammet(root, &mammet).unwrap();
        assert_eq!(crate::bundle::encode_mammet(&mammet).unwrap(), before);
        assert!(bank.matches(Owner::Mammet, mammet.identity().unwrap()));
        let decoded = Bank::decode(&bank.encode().unwrap()).unwrap();
        for family in [*b"dfi?", *b"dbi?"] {
            let clip = decoded.clip(family).unwrap();
            assert_eq!(clip.bones.len(), 91);
            assert!(clip
                .bones
                .iter()
                .all(|b| ![5, 13, 15].contains(&b.bone_index)));
        }
        for family in [*b"dfm?", *b"dbm?"] {
            assert_eq!(decoded.clip(family).unwrap().bones.len(), 94);
        }
        let bank = std::sync::Arc::new(decoded);
        let actor = std::sync::Arc::new(mammet);
        let binding = MammetBinding::new(actor.clone(), bank.clone()).unwrap();
        let mut state = crate::mammet::State::default();
        state.request_state(1).unwrap();
        state.advance(270);
        let base = binding
            .bone_frames(&state, crate::mammet::Motion::Battle, 0., &[], 0.)
            .unwrap();
        let tag = bank.clip(*b"dfi?").unwrap().tag;
        let reacted = binding
            .bone_frames(
                &state,
                crate::mammet::Motion::Battle,
                0.,
                &[Layer {
                    tag,
                    frame: 0.5,
                    weight: 1.,
                }],
                1.,
            )
            .unwrap();
        for index in [5usize, 13, 15] {
            let parent = usize::from(actor.actor.skeleton.bones[index].parent);
            let original = base[parent].inverse() * base[index];
            let after = reacted[parent].inverse() * reacted[index];
            assert!(
                original
                    .to_cols_array()
                    .iter()
                    .zip(after.to_cols_array())
                    .all(|(a, b)| (a - b).abs() < 0.0005),
                "weapon attachment local track {index}"
            );
        }
        assert_eq!(
            binding
                .mesh(&state, crate::mammet::Motion::Battle, 0., &[], 0.)
                .unwrap(),
            actor
                .mesh_for(&state, crate::mammet::Motion::Battle, 0.)
                .unwrap()
        );
    }
}

/// A slot5 layer sampled by the caller's actor-owned motion stack.
#[derive(Clone, Copy, Debug)]
pub struct Layer {
    pub tag: [u8; 4],
    pub frame: f32,
    pub weight: f32,
}
fn overlay(
    bank: &Bank,
    skeleton: &formats::skeleton::Skeleton,
    local: crate::character::LocalPose,
    layers: &[Layer],
    amplitude: f32,
) -> Result<crate::character::LocalPose, crate::character::CharacterError> {
    let mut composed = local.clone();
    for layer in layers {
        let clip = bank.clips.iter().find(|c| c.tag == layer.tag).ok_or(
            crate::character::CharacterError::Invalid("reaction clip not in bound bank"),
        )?;
        if !layer.frame.is_finite() || layer.frame < 0. || !layer.weight.is_finite() {
            return Err(crate::character::CharacterError::Invalid(
                "invalid reaction layer",
            ));
        }
        let target = crate::character::AnimatedCharacter::over(
            skeleton,
            &composed,
            &[(clip, layer.frame * 2. / clip.timing, false)],
        )?;
        composed = composed.mix_original(&target, layer.weight)?;
    }
    local.mix_original(&composed, amplitude)
}
/// Identity-checked immutable actor + owned reaction association.
#[derive(Clone)]
pub struct CreatureBinding {
    actor: std::sync::Arc<Creature>,
    bank: std::sync::Arc<Bank>,
}
impl CreatureBinding {
    pub fn new(
        actor: std::sync::Arc<Creature>,
        bank: std::sync::Arc<Bank>,
    ) -> Result<Self, String> {
        let identity = actor.identity()?;
        if !bank.matches(Owner::Creature, identity) && !bank.matches(Owner::Battle, identity) {
            return Err("reaction bank/creature identity mismatch".into());
        }
        if bank.owner == Owner::Battle && bank.bones != actor.bone_count() {
            return Err("battle reaction bank/creature skeleton mismatch".into());
        }
        Ok(Self { actor, bank })
    }
    pub fn bank(&self) -> &std::sync::Arc<Bank> {
        &self.bank
    }
    pub fn bone_frames(
        &self,
        motion: crate::creature::Motion,
        frame: f32,
        layers: &[Layer],
        amplitude: f32,
    ) -> Result<Vec<glam::Mat4>, crate::character::CharacterError> {
        let skeleton = &self.actor.character.skeleton;
        let local = crate::character::sample_creature_locals(
            skeleton,
            &[self.actor.clip(motion)?],
            frame,
            motion.looping(),
        )?;
        let local = overlay(&self.bank, skeleton, local, layers, amplitude)?;
        crate::character::original_global_pose(skeleton, &local, &[])
    }
    pub fn mesh(
        &self,
        motion: crate::creature::Motion,
        frame: f32,
        layers: &[Layer],
        amplitude: f32,
    ) -> Result<engine::mesh::MeshData, crate::character::CharacterError> {
        let pose = self.bone_frames(motion, frame, layers, amplitude)?;
        let mut mesh = crate::character::pose_mesh(&self.actor.character.parts, &pose)?;
        for v in &mut mesh.vertices {
            v.color = [1.; 3];
        }
        Ok(mesh)
    }
    /// The strict event composition (ordinary clip, then the event body
    /// controllers) with an event-started slot5 reaction overlaid last.
    #[allow(clippy::too_many_arguments)] // Base family joins the event composition.
    pub fn event_bone_frames(
        &self,
        motion: crate::creature::Motion,
        frame: f32,
        base: Option<&formats::motion::Motion>,
        controllers: &crate::original_emote::event_motion::BodyControllers,
        layers: &[Layer],
        amplitude: f32,
    ) -> Result<Vec<glam::Mat4>, crate::character::CharacterError> {
        let skeleton = &self.actor.character.skeleton;
        let local = self.actor.event_locals(motion, frame, base, controllers)?;
        let local = overlay(&self.bank, skeleton, local, layers, amplitude)?;
        crate::character::original_global_pose(skeleton, &local, &[])
    }
    #[allow(clippy::too_many_arguments)] // Base family joins the event composition.
    pub fn event_mesh(
        &self,
        motion: crate::creature::Motion,
        frame: f32,
        base: Option<&formats::motion::Motion>,
        controllers: &crate::original_emote::event_motion::BodyControllers,
        layers: &[Layer],
        amplitude: f32,
    ) -> Result<engine::mesh::MeshData, crate::character::CharacterError> {
        let pose = self.event_bone_frames(motion, frame, base, controllers, layers, amplitude)?;
        let mut mesh = crate::character::pose_mesh(&self.actor.character.parts, &pose)?;
        for v in &mut mesh.vertices {
            v.color = [1.; 3];
        }
        Ok(mesh)
    }
}
#[derive(Clone)]
pub struct MammetBinding {
    actor: std::sync::Arc<Mammet>,
    bank: std::sync::Arc<Bank>,
}
impl MammetBinding {
    pub fn new(actor: std::sync::Arc<Mammet>, bank: std::sync::Arc<Bank>) -> Result<Self, String> {
        if !bank.matches(Owner::Mammet, actor.identity()?) {
            return Err("reaction bank/Mammet identity mismatch".into());
        }
        Ok(Self { actor, bank })
    }
    pub fn bank(&self) -> &std::sync::Arc<Bank> {
        &self.bank
    }
    pub fn bone_frames(
        &self,
        state: &crate::mammet::State,
        motion: crate::mammet::Motion,
        frame: f32,
        layers: &[Layer],
        amplitude: f32,
    ) -> Result<Vec<glam::Mat4>, crate::character::CharacterError> {
        let skeleton = &self.actor.actor.skeleton;
        let local = self.actor.local_pose(state, motion, frame)?;
        let local = overlay(&self.bank, skeleton, local, layers, amplitude)?;
        crate::character::original_global_pose(skeleton, &local, &[])
    }
    pub fn mesh(
        &self,
        state: &crate::mammet::State,
        motion: crate::mammet::Motion,
        frame: f32,
        layers: &[Layer],
        amplitude: f32,
    ) -> Result<engine::mesh::MeshData, crate::character::CharacterError> {
        let pose = self.bone_frames(state, motion, frame, layers, amplitude)?;
        self.actor.mesh_from_pose(state, &pose)
    }
}
