//! Original weapon presentation for the original-clip bodies.
//!
//! - Weapon meshes are the real models of the closed authored weapon
//!   bindings (`original_weapon::artifact_weapon_models`), skinned directly to
//!   the root-level free weapon bones. Those bones are posed by the same
//!   upper-body (part 1) clips as the body: the movement clips hold the
//!   stowed placement and the battle clips the drawn grip. There is no hand
//!   attachment step.
//! - Battle banks are selected by the main model's motion class (`info`
//!   byte 3): battle stance (`btl`), engaged movement upper bodies
//!   (`wlk1`/`run1`), the first swings and, per draw variant (`info`
//!   byte 4), the clips named by the `in N` (draw) and `outN` (stow)
//!   routines. The bare-handed bank (class 10) is always present.
//!
//! - Sub-hand shields (Sub `info` byte 5 = 1) skin to the shield bone. A
//!   carried shield selects the other movement part-1 file (movement + 2
//!   instead of + 1), so the sheathed idle/walk/run upper bodies come from
//!   it; the legs and the battle bank are unchanged.
//! - Ranged weapons skin to the ranged bone group (the ranged bone and its
//!   quiver/ammo siblings), posed by the same part-1 clips. Stage S3l: a
//!   ranged model's class (`info` byte 14) selects the movement file's
//!   `lc##` / `ls##` routines ([`crate::original_ranged`]); their clips
//!   scale the ranged bone up during the draw and back to zero during the
//!   release, so the weapon shows only for the shot. Their hook sounds come
//!   from the model file's `SeSep` chunks.
//! - An armed Strike rotates through the bank's swing routines (`ati0`,
//!   `ati1`, `ati2`, as many as the bank holds).
//! - Stage S3n: each bank caches its draw/stow and swing routines' op 0x05
//!   clip commands (stretch D, blend-in, blend-out; SPEC-motion-blend §2.1),
//!   which time and blend those one-shots (`original_blend`).
//! - Stage S3o: each bank caches the overlay pose clips of its part-2
//!   companion (waist bank k = 0: `dbi6`/`dfi6`/`gdi6`/`pyi6`, the engaged
//!   hit reactions), and the armory caches the body's rest, death and cast
//!   routines with their clips and the movement + 3 overlays
//!   ([`crate::original_states`]).
//!
//! No item → model join is made here; callers use the existing authored
//! bindings only.
use crate::{
    original_blend::Command,
    original_combat::{self, Kind},
    original_gear,
    original_ranged::{self, Routine, Sound},
    original_weapon, pc_geometry,
    rig_probe::{self, SourceFile},
};
use engine::surface::RgbaImage;
use formats::{
    motion::Motion,
    pc_tables::{LookRace, ModelSlot},
    skinned::CharacterMesh,
};
use std::{collections::BTreeMap, path::Path};

type Result<T> = std::result::Result<T, String>;

/// Engaged movement upper-body clips kept from each battle bank (the back
/// and side steps' where the bank has them).
pub(crate) const MOVE_TAGS: [[u8; 4]; 5] = [*b"wlk1", *b"run1", *b"mvb1", *b"mvl1", *b"mvr1"];
/// The back step's clips: part 0 from the movement file, part 1 from
/// movement + 1 (owned data: every body's movement files hold `mvb0` and
/// `mvb1`, beside the side steps `mvl` and `mvr`).
pub(crate) const BACK_TAGS: [[u8; 4]; 2] = [*b"mvb0", *b"mvb1"];
/// The side steps' clips, left then right, each part 0 from the movement
/// file and part 1 from movement + 1 (owned data, every body). The original
/// client plays `mvl`/`mvr` for a step to the left/right of a body that
/// keeps facing its target.
pub(crate) const SIDE_TAGS: [[u8; 4]; 4] = [*b"mvl0", *b"mvl1", *b"mvr0", *b"mvr1"];
/// Part-1 movement clips the bodies play that the shield file replaces
/// (sorted).
pub(crate) const SHIELD_TAGS: [[u8; 4]; 3] = [*b"idl1", *b"run1", *b"wlk1"];
/// Pinned shield movement files (movement + 2) of the original-clip bodies.
const SHIELD_MOVES: [(LookRace, SourceFile); 8] = {
    const TARU: SourceFile = SourceFile {
        path: "ROM/46/95.DAT",
        bytes: 93376,
        sha256: "5a80994c3badedde39cbf0e59d1f833871952000afdafb1a5d95dac6de25cdad",
    };
    [
        (
            LookRace::HumeMale,
            SourceFile {
                path: "ROM/27/84.DAT",
                bytes: 101200,
                sha256: "e8b2074d3281ed258aa4e9b4adbd57878ff41fb47e5246ee615458fcc24e4195",
            },
        ),
        (
            LookRace::HumeFemale,
            SourceFile {
                path: "ROM/32/60.DAT",
                bytes: 98192,
                sha256: "699562dc1c07b8a8bfdfa33c3c13c39861b458267b7a0984fa1422ad6c524e49",
            },
        ),
        (
            LookRace::ElvaanMale,
            SourceFile {
                path: "ROM/37/33.DAT",
                bytes: 112848,
                sha256: "a287c5690d084513a96eb688aa3ae8c61c6903da7394298c9b60c6ed802a54f6",
            },
        ),
        (
            LookRace::ElvaanFemale,
            SourceFile {
                path: "ROM/42/6.DAT",
                bytes: 90160,
                sha256: "ce2ec7d84470e3c3a45d259fc3895ef4c43a82410f9c903519205e766ca429f7",
            },
        ),
        (LookRace::TarutaruMale, TARU),
        (LookRace::TarutaruFemale, TARU),
        (
            LookRace::Mithra,
            SourceFile {
                path: "ROM/51/91.DAT",
                bytes: 118304,
                sha256: "91a78e3fdecde5c869d83b02a8f6ddc3bd5ece98ad88675859edca75a874009b",
            },
        ),
        (
            LookRace::Galka,
            SourceFile {
                path: "ROM/56/61.DAT",
                bytes: 135456,
                sha256: "cba8c9b681e995e86b96f7622352aa1329825a4339af340783af91fa3b3b60b9",
            },
        ),
    ]
};

/// One motion-class battle bank (part 0 and part 1 clips only).
#[derive(Clone, Debug, PartialEq)]
pub struct Bank {
    pub(crate) class: u8,
    /// Unique tags, sorted.
    pub(crate) clips: Vec<Motion>,
    /// (variant, draw family, stow family), sorted by variant.
    pub(crate) draws: Vec<(u8, [u8; 3], [u8; 3])>,
    /// Swing families in routine order (`ati0`, `ati1`, `ati2`).
    pub(crate) swings: Vec<[u8; 3]>,
    /// Stage S3n: the op 0x05 timing (D, blend-in, blend-out) of each
    /// draw variant's draw and stow routine, in `draws` order, and of each
    /// swing, in `swings` order. Empty in caches baked before S3n.
    pub(crate) draw_commands: Vec<[Command; 2]>,
    pub(crate) swing_commands: Vec<Command>,
    /// The off-hand swing families in routine order (`bti0`, `bti1`; only
    /// the hand-to-hand banks hold them) and their op 0x05 timing. Empty in
    /// caches baked before them.
    pub(crate) off_swings: Vec<[u8; 3]>,
    pub(crate) off_swing_commands: Vec<Command>,
    /// Stage S3o: the part-2 companion's overlay pose clips
    /// ([`crate::original_states::BANK_OVERLAY_TAGS`], parry when the bank
    /// has one); empty in caches baked before S3o.
    pub(crate) overlays: Vec<Motion>,
    /// A dual wielder's second step of each draw variant's draw and stow
    /// (the other hand's), in `draws` order, with their op 0x05 timing: the
    /// first step's families are in `draws`. Only the composed bank of a
    /// pair ([`crate::original_dual`]) has them; never cached.
    pub(crate) seconds: Vec<Second>,
}
/// The second step's draw and stow families and their clip commands.
pub(crate) type Second = ([u8; 3], [u8; 3], [Command; 2]);

impl Bank {
    /// The draw (`true`) or stow of a variant as its steps in order: each
    /// step's clip family and length in ticks. One step, or two for a dual
    /// wielder (one per hand).
    pub(crate) fn draw_steps(&self, variant: u8, draw: bool) -> Vec<([u8; 3], f32)> {
        let Some(index) = self.draws.iter().position(|(v, _, _)| *v == variant) else {
            return Vec::new();
        };
        let (_, d, s) = self.draws[index];
        let side = usize::from(!draw);
        let mut steps = vec![([d, s][side], self.draw_commands.get(index).map(|c| c[side]))];
        if let Some((d, s, c)) = self.seconds.get(index) {
            steps.push(([*d, *s][side], Some(c[side])));
        }
        steps
            .into_iter()
            .filter_map(|(family, command)| {
                let [lead, _] = self.parts(family)?;
                // The routine stretches the clip over its D ticks (op 0x05).
                let ticks = match command {
                    Some(c) if c.duration > 0 => f32::from(c.duration),
                    _ => crate::original_blend::cycle_ticks(lead),
                };
                Some((family, ticks))
            })
            .collect()
    }

    /// An engaged reaction's overlay pose clip.
    pub(crate) fn overlay(&self, tag: [u8; 4]) -> Option<&Motion> {
        self.overlays.iter().find(|c| c.tag == tag)
    }
    /// Stage S3o: the part-2 companion's overlay pose clips.
    pub fn overlays(&self) -> &[Motion] {
        &self.overlays
    }
    /// The draw (`true`) or stow routine's clip command of a variant.
    pub(crate) fn draw_command(&self, variant: u8, draw: bool) -> Option<Command> {
        let index = self.draws.iter().position(|(v, _, _)| *v == variant)?;
        let side = usize::from(!draw);
        let first = self.draw_commands.get(index).map(|c| c[side])?;
        // Two steps blend in as the first and out as the second.
        Some(match self.seconds.get(index) {
            Some((_, _, second)) => Command {
                duration: first.duration.saturating_add(second[side].duration),
                blend_in: first.blend_in,
                blend_out: second[side].blend_out,
            },
            None => first,
        })
    }
    /// The clip command of a dual wielder's second draw or stow step.
    pub(crate) fn second_command(&self, variant: u8, draw: bool) -> Option<Command> {
        let index = self.draws.iter().position(|(v, _, _)| *v == variant)?;
        self.seconds
            .get(index)
            .map(|(_, _, c)| c[usize::from(!draw)])
    }
    /// The clip command of the swing an armed Strike plays for `swing`.
    pub(crate) fn swing_command(&self, swing: u8) -> Option<Command> {
        let (index, _) = self.swing(swing)?;
        match index.checked_sub(self.swings.len()) {
            Some(off) => self.off_swing_commands.get(off).copied(),
            None => self.swing_commands.get(index).copied(),
        }
    }
    /// Whether the clip commands are cached.
    pub(crate) fn timed(&self) -> bool {
        !self.draw_commands.is_empty() || !self.swing_commands.is_empty()
    }
    pub(crate) fn clip(&self, tag: [u8; 4]) -> Option<&Motion> {
        self.clips.iter().find(|c| c.tag == tag)
    }
    /// Part 0 and part 1 of a clip family.
    pub(crate) fn parts(&self, family: [u8; 3]) -> Option<[&Motion; 2]> {
        let tag = |p| [family[0], family[1], family[2], p];
        Some([self.clip(tag(b'0'))?, self.clip(tag(b'1'))?])
    }
    pub fn class(&self) -> u8 {
        self.class
    }
    /// Swing families in routine order (`ati0`, `ati1`, `ati2`).
    pub fn swings(&self) -> &[[u8; 3]] {
        &self.swings
    }
    /// Off-hand swing families in routine order (`bti0`, `bti1`); empty
    /// for a bank without them.
    pub fn off_swings(&self) -> &[[u8; 3]] {
        &self.off_swings
    }
    /// The swing family an armed Strike plays for swing index `swing`, with
    /// its index: `0..swings` for the main-hand swings, and past them for
    /// the off-hand swings, which a swing index with
    /// [`Armament::OFF_HAND`] selects (the main-hand swings when the bank
    /// has none).
    pub(crate) fn swing(&self, swing: u8) -> Option<(usize, [u8; 3])> {
        let n = swing & !Armament::OFF_HAND;
        if swing & Armament::OFF_HAND != 0 && !self.off_swings.is_empty() {
            let k = usize::from(n) % self.off_swings.len();
            return Some((self.swings.len() + k, self.off_swings[k]));
        }
        let index = usize::from(n) % self.swings.len().max(1);
        self.swings.get(index).map(|s| (index, *s))
    }
    /// (variant, draw family, stow family) per available draw variant.
    pub fn draws(&self) -> &[(u8, [u8; 3], [u8; 3])] {
        &self.draws
    }
}

/// One real weapon model on this body's skeleton.
#[derive(Clone, Debug, PartialEq)]
pub struct Weapon {
    pub(crate) slot: u8,
    pub(crate) model: u16,
    pub(crate) info: [u8; 16],
    pub(crate) parts: Vec<CharacterMesh>,
    pub(crate) images: Vec<([u8; 16], RgbaImage)>,
}
/// Candidate-only description of one selected cached resource. These
/// fingerprints establish content consistency, not authenticated origin or
/// a persistent actor-life identity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectedWeapon {
    pub slot: u8,
    pub model: u16,
    pub resource: u64,
    pub tags: Vec<[u8; 4]>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectedAssembly {
    pub rig: u64,
    pub identity: u64,
    pub weapons: Vec<SelectedWeapon>,
}
impl Weapon {
    /// Tags in concrete cached mesh order. A caller still needs a verified
    /// resource/assembly identity before using these as visibility targets.
    pub fn mesh_tags(&self) -> impl ExactSizeIterator<Item = (usize, [u8; 4])> + '_ {
        self.parts.iter().enumerate().map(|(i, part)| (i, part.tag))
    }
    fn candidate_identity(&self) -> Result<u64> {
        const MAX_RESOURCE: usize = 32 * 1024 * 1024;
        if self.parts.is_empty() || self.parts.len() > 256 || self.images.len() > 64 {
            return Err("weapon assembly resource count exceeds bound".into());
        }
        let mut estimate = 1024usize;
        for part in &self.parts {
            estimate = estimate
                .checked_add(
                    part.vertices
                        .len()
                        .checked_mul(128)
                        .ok_or("weapon vertex size overflow")?,
                )
                .and_then(|n| n.checked_add(part.faces.len().checked_mul(80)?))
                .and_then(|n| n.checked_add(part.bone_palette.len().checked_mul(2)?))
                .and_then(|n| n.checked_add(128))
                .ok_or("weapon resource size overflow")?;
        }
        for (_, image) in &self.images {
            estimate = estimate
                .checked_add(image.pixels.len())
                .and_then(|n| n.checked_add(32))
                .ok_or("weapon image size overflow")?;
        }
        if estimate > MAX_RESOURCE {
            return Err("weapon assembly resource exceeds bound".into());
        }
        let mut bytes = b"owned-selected-weapon-v1".to_vec();
        bytes.push(self.slot);
        bytes.extend(self.model.to_le_bytes());
        bytes.extend(self.info);
        bytes.extend(crate::bundle::encode_head(&self.parts, &self.images));
        if bytes.len() > MAX_RESOURCE {
            return Err("weapon assembly resource exceeds bound".into());
        }
        let identity = world_core::area::fingerprint(&bytes);
        if identity == 0 {
            return Err("invalid weapon resource identity".into());
        }
        Ok(identity)
    }
    pub fn slot(&self) -> u8 {
        self.slot
    }
    pub fn model(&self) -> u16 {
        self.model
    }
    /// Main motion class and draw variant (`info` bytes 3 and 4).
    pub fn motion_class(&self) -> Option<(u8, u8)> {
        (self.info[3] != 255 && self.info[4] != 255).then_some((self.info[3], self.info[4]))
    }
    pub fn slot_kind(&self) -> Option<ModelSlot> {
        match self.slot {
            6 => Some(ModelSlot::Main),
            7 => Some(ModelSlot::Sub),
            8 => Some(ModelSlot::Ranged),
            _ => None,
        }
    }
    /// A sub-hand shield (`info` byte 5 = 1).
    pub fn is_shield(&self) -> bool {
        self.slot == ModelSlot::Sub as u8 && self.info[5] == 1
    }
    /// Ranged class (`info` byte 14) of a ranged model.
    pub fn ranged_class(&self) -> Option<u8> {
        (self.slot == ModelSlot::Ranged as u8 && self.info[14] != 255).then_some(self.info[14])
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Armory {
    /// Sorted by class; always contains the bare-handed class.
    pub(crate) banks: Vec<Bank>,
    /// Sorted by (slot, model).
    pub(crate) weapons: Vec<Weapon>,
    /// Shield movement part-1 clips ([`SHIELD_TAGS`], sorted); present
    /// exactly when a weapon is a shield.
    pub(crate) shield_moves: Vec<Motion>,
    /// Ranged routines of the ranged models' classes (sorted by class).
    pub(crate) ranged: Vec<Routine>,
    /// Hook sounds of the ranged models (sorted by model and name).
    pub(crate) sounds: Vec<Sound>,
    /// Stage S3o: rest, death and cast routines and the reactions (fifth
    /// cache format); `None` in caches baked before S3o.
    pub(crate) states: Option<crate::original_states::States>,
    /// Stage S3p: the standing emotes beyond Wave and Bow (sixth cache
    /// format); `None` in caches baked before S3p. Shared: every dressed
    /// body of a race holds the same emotes, sounds and particles.
    pub(crate) emotes: Option<std::sync::Arc<crate::original_emote::Emotes>>,
    /// The back step's clips ([`BACK_TAGS`], in order) or none: caches
    /// baked before the back step have none.
    pub(crate) back_moves: Vec<Motion>,
    /// The side steps' clips ([`SIDE_TAGS`], in order) or none: caches
    /// baked before the side steps have none.
    pub(crate) side_moves: Vec<Motion>,
    /// The dual wielder's pair whose composed bank ([`Armament::DUAL`])
    /// this armory holds. Set by dressing only ([`Armory::with_pair`]);
    /// never cached.
    pub(crate) pair: Option<Pair>,
}
/// A Main and a Sub weapon worn together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Pair {
    pub main: u16,
    pub sub: u16,
    /// Each hand's grip while drawn, right then left: the weapon's grip
    /// joint and the hand's weapon joint whose frame it takes.
    pub grips: [(u16, u16); 2],
}

/// A selected motion class and draw variant, whether a shield is carried and
/// which swing an armed Strike plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Armament {
    pub class: u8,
    pub variant: u8,
    /// A shield is carried: movement upper bodies come from the shield file.
    pub shield: bool,
    /// Swing index for an armed Strike; wraps over the bank's swings.
    /// With [`Self::OFF_HAND`] set it picks an off-hand swing.
    pub swing: u8,
}
impl Armament {
    /// The swing-index bit that selects the bank's off-hand swings
    /// ([`Bank::off_swings`]; the main-hand swings when it has none).
    pub const OFF_HAND: u8 = 0x80;
    /// The class of a dual wielder's composed bank
    /// ([`crate::original_dual`]); no battle ordinal reaches it.
    pub const DUAL: u8 = 0x80;
    pub const UNARMED: Self = Self {
        class: original_combat::UNARMED_ANIMATION.0,
        variant: original_combat::UNARMED_ANIMATION.1,
        shield: false,
        swing: 0,
    };
    pub fn with_swing(self, swing: u8) -> Self {
        Self { swing, ..self }
    }
}

/// Engagement presentation state; times are source ticks since the stage began.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stance {
    Sheathed,
    Drawing(f32),
    Engaged,
    Stowing(f32),
}

impl Armory {
    /// Candidate-only identity for the exact ordered selected models and rig.
    /// Every raw mesh tag is retained; slots do not determine tags. Duplicate
    /// models, missing resources and unbounded resources fail closed.
    pub fn selected_assembly(&self, rig: u64, models: &[(u8, u16)]) -> Result<SelectedAssembly> {
        if rig == 0 || models.len() > 16 {
            return Err("invalid weapon assembly rig or count".into());
        }
        let mut seen = std::collections::BTreeSet::new();
        let mut selected = Vec::with_capacity(models.len());
        let mut mesh_count = 0usize;
        let mut bytes = b"owned-weapon-assembly-v1".to_vec();
        bytes.extend(rig.to_le_bytes());
        bytes.extend((models.len() as u32).to_le_bytes());
        for &(slot, model) in models {
            if !(6..=8).contains(&slot) || !seen.insert((slot, model)) {
                return Err("invalid or duplicate selected weapon model".into());
            }
            let weapon = self
                .weapon(slot, model)
                .ok_or("selected weapon resource missing")?;
            let tags: Vec<_> = weapon.mesh_tags().map(|(_, tag)| tag).collect();
            mesh_count = mesh_count
                .checked_add(tags.len())
                .ok_or("weapon mesh count overflow")?;
            if mesh_count > 256 {
                return Err("selected weapon mesh count exceeds bound".into());
            }
            let resource = weapon.candidate_identity()?;
            bytes.push(slot);
            bytes.extend(model.to_le_bytes());
            bytes.extend(resource.to_le_bytes());
            selected.push(SelectedWeapon {
                slot,
                model,
                resource,
                tags,
            });
        }
        let identity = world_core::area::fingerprint(&bytes);
        if identity == 0 {
            return Err("invalid weapon assembly identity".into());
        }
        Ok(SelectedAssembly {
            rig,
            identity,
            weapons: selected,
        })
    }
    pub fn bank(&self, class: u8) -> Option<&Bank> {
        self.banks.iter().find(|b| b.class == class)
    }
    pub fn weapon(&self, slot: u8, model: u16) -> Option<&Weapon> {
        self.weapons
            .iter()
            .find(|w| w.slot == slot && w.model == model)
    }
    pub fn weapons(&self) -> &[Weapon] {
        &self.weapons
    }
    pub fn banks(&self) -> &[Bank] {
        &self.banks
    }
    /// Armament of a set of real models: the main model's class and variant
    /// (bare-handed without a main model) and whether a shield is carried.
    /// `None` for no models, when any model is absent or the main has no
    /// available bank.
    pub fn armament(&self, models: &[(u8, u16)]) -> Option<Armament> {
        let mut result = Armament::UNARMED;
        for &(slot, model) in models {
            let weapon = self.weapon(slot, model)?;
            if slot == ModelSlot::Main as u8 {
                (result.class, result.variant) = weapon.motion_class()?;
            }
            result.shield |= weapon.is_shield();
        }
        if self
            .pair
            .is_some_and(|p| models.contains(&(6, p.main)) && models.contains(&(7, p.sub)))
        {
            result.class = Armament::DUAL;
        }
        (!models.is_empty() && self.bank(result.class).is_some()).then_some(result)
    }
    /// The ordinary battle class of an armament: a dual wielder's is its Main
    /// weapon's.
    pub fn main_class(&self, armament: Armament) -> u8 {
        self.pair
            .filter(|_| armament.class == Armament::DUAL)
            .and_then(|p| self.weapon(ModelSlot::Main as u8, p.main))
            .and_then(Weapon::motion_class)
            .map_or(armament.class, |(class, _)| class)
    }
    /// ENGINE-AUTHORED: whether a one-handed Sub weapon among `models` has no
    /// placement while `armament` is drawn. Only the two-weapon banks
    /// ([`crate::original_dual`]) pose it in the hand; a wardrobe baked before
    /// them, or a Main weapon that does not pair with it, leaves the ordinary
    /// battle clips, which would show it at the hip or under the feet.
    pub fn off_hand_unposed(&self, armament: Armament, models: &[(u8, u16)]) -> bool {
        armament.class != Armament::DUAL && self.off_hand(models)
    }
    /// The upper body a dual wielder's own bank gives a job ability's clip.
    pub fn dual_clip(&self, tag: [u8; 4]) -> Option<&Motion> {
        crate::original_dual::ABILITY_TAGS
            .contains(&tag)
            .then(|| self.bank(Armament::DUAL)?.clip(tag))
            .flatten()
    }
    /// Whether `models` hold a one-handed weapon in Sub: neither a shield
    /// nor the second of a hand-to-hand pair, whose models name no battle
    /// class.
    pub fn off_hand(&self, models: &[(u8, u16)]) -> bool {
        models.iter().any(|&(slot, model)| {
            slot == ModelSlot::Sub as u8
                && self
                    .weapon(slot, model)
                    .is_some_and(|w| w.motion_class().is_some())
        })
    }
    /// This armory with the composed battle bank of a Main and Sub weapon.
    pub(crate) fn with_pair(mut self, pair: Pair, bank: Bank, bones: usize) -> Result<Self> {
        self.banks.retain(|b| b.class != Armament::DUAL);
        self.banks.push(bank);
        self.pair = Some(pair);
        self.validate(bones)?;
        Ok(self)
    }
    /// A shield movement part-1 clip.
    pub(crate) fn shield_clip(&self, tag: [u8; 4]) -> Option<&Motion> {
        self.shield_moves.iter().find(|c| c.tag == tag)
    }
    /// The ranged routine of a ranged class.
    pub fn routine(&self, class: u8) -> Option<&Routine> {
        self.ranged.iter().find(|r| r.class == class)
    }
    pub fn routines(&self) -> &[Routine] {
        &self.ranged
    }
    /// The ranged routine of a set of models: the class of its ranged model.
    pub fn shot_routine(&self, models: &[(u8, u16)]) -> Option<&Routine> {
        models
            .iter()
            .find_map(|&(slot, model)| self.weapon(slot, model)?.ranged_class())
            .and_then(|class| self.routine(class))
    }
    /// A hook sound of a model.
    pub fn sound(&self, model: (u8, u16), name: [u8; 4]) -> Option<&Sound> {
        self.sounds
            .iter()
            .find(|s| s.model() == model && s.name == name)
    }
    pub fn sounds(&self) -> &[Sound] {
        &self.sounds
    }
    /// Contents of the fourth cache format (Stage S3n): every bank's clip
    /// commands and the ranged routines' op 0x75 visibility.
    pub fn timed(&self) -> bool {
        self.banks.iter().any(Bank::timed)
    }
    /// Contents of the fifth cache format (Stage S3o): the body-state
    /// routines and every bank's overlay pose clips.
    pub fn staged(&self) -> bool {
        self.states.is_some()
    }
    pub fn states(&self) -> Option<&crate::original_states::States> {
        self.states.as_ref()
    }
    /// Contents of the sixth cache format (Stage S3p): the standing emotes.
    pub fn emoting(&self) -> bool {
        self.emotes.is_some()
    }
    pub fn emotes(&self) -> Option<&crate::original_emote::Emotes> {
        self.emotes.as_deref()
    }
    /// Contents of the seventh cache format (Stage S3q): the emote sounds.
    pub fn voiced(&self) -> bool {
        self.emotes.as_ref().is_some_and(|e| e.voiced())
    }
    /// Contents of the ninth cache format (Stage S3s): the routine emotes'
    /// sounds, hooks and lengths, and every routine kind.
    pub fn sounded(&self) -> bool {
        self.emotes.as_ref().is_some_and(|e| e.sounded())
    }
    /// Contents of the eleventh cache format (Stage S3u): the job and
    /// gathering routines carry their played effects.
    pub fn effected(&self) -> bool {
        self.emotes.as_ref().is_some_and(|e| e.effected())
    }
    /// Contents of the twelfth cache format (Stage S3v): the job and
    /// gathering routines run their generators as particles.
    pub fn particled(&self) -> bool {
        self.emotes.as_ref().is_some_and(|e| e.particled())
    }
    /// Contents of the thirteenth cache format (Stage S3w): morph meshes,
    /// actor-size factors and particle hand-offs.
    pub fn morphed(&self) -> bool {
        self.emotes.as_ref().is_some_and(|e| e.morphed())
    }
    /// Contents of the tenth cache format (Stage S3t): some emote wave was
    /// decoded at bake by the external tool.
    pub fn decoded(&self) -> bool {
        self.emotes.as_ref().is_some_and(|e| e.decoded())
    }
    /// Contents of the eighth cache format (Stage S3r): the routine emotes.
    pub fn routed(&self) -> bool {
        self.emotes.as_ref().is_some_and(|e| e.routed())
    }
    /// Contents of the third cache format: ranged routines (and their
    /// sounds).
    pub(crate) fn ranged_motion(&self) -> bool {
        !self.ranged.is_empty()
    }
    /// Contents beyond the first cache format: ranged models or shield
    /// movement clips.
    pub(crate) fn extended(&self) -> bool {
        !self.shield_moves.is_empty()
            || self
                .weapons
                .iter()
                .any(|w| w.slot == ModelSlot::Ranged as u8)
    }
    /// Contents of the back-step section (`bundle::ARMORY_BACK_MARKER`):
    /// the back step's clips.
    pub fn back_stepped(&self) -> bool {
        !self.back_moves.is_empty()
    }
    /// Contents of the side-step section (`bundle::ARMORY_SIDE_MARKER`):
    /// the side steps' clips.
    pub fn side_stepped(&self) -> bool {
        !self.side_moves.is_empty()
    }
    /// The back or side step's clip of `tag`, when cached.
    pub(crate) fn back_clip(&self, tag: [u8; 4]) -> Option<&Motion> {
        self.back_moves
            .iter()
            .chain(&self.side_moves)
            .find(|c| c.tag == tag)
    }
    pub(crate) fn validate(&self, bones: usize) -> Result<()> {
        if !self.back_moves.is_empty() && self.back_moves.iter().map(|c| c.tag).ne(BACK_TAGS) {
            return Err("Invalid original back step clips".into());
        }
        if !self.side_moves.is_empty() && self.side_moves.iter().map(|c| c.tag).ne(SIDE_TAGS) {
            return Err("Invalid original side step clips".into());
        }
        for clip in self.back_moves.iter().chain(&self.side_moves) {
            valid_clip(clip, bones)?;
        }
        if self.bank(Armament::UNARMED.class).is_none()
            || self.banks.windows(2).any(|p| p[0].class >= p[1].class)
            || self
                .weapons
                .windows(2)
                .any(|p| (p[0].slot, p[0].model) >= (p[1].slot, p[1].model))
        {
            return Err("Invalid original armory order".into());
        }
        if self.banks.iter().any(|b| b.class >= Armament::DUAL) != self.pair.is_some()
            || self.pair.is_some_and(|p| {
                p.grips.iter().any(|(anchor, hand)| {
                    *anchor == 0 || usize::from(*anchor.max(hand)) >= bones || anchor == hand
                })
            })
            || self.banks.iter().any(|b| {
                b.class > Armament::DUAL || (b.class != Armament::DUAL && !b.seconds.is_empty())
            })
        {
            return Err("Invalid dual wield bank".into());
        }
        for bank in &self.banks {
            if bank.clips.windows(2).any(|p| p[0].tag >= p[1].tag)
                || bank.draws.windows(2).any(|p| p[0].0 >= p[1].0)
                || bank.parts(*b"btl").is_none()
                || bank.swings.is_empty()
                || bank.swings.iter().any(|s| bank.parts(*s).is_none())
                || bank
                    .draws
                    .iter()
                    .any(|(_, d, s)| bank.parts(*d).is_none() || bank.parts(*s).is_none())
                || bank.timed() != self.timed()
                || (bank.timed()
                    && (bank.draw_commands.len() != bank.draws.len()
                        || bank.swing_commands.len() != bank.swings.len()))
                || (!bank.seconds.is_empty() && bank.seconds.len() != bank.draws.len())
                || bank
                    .seconds
                    .iter()
                    .any(|(d, s, _)| bank.parts(*d).is_none() || bank.parts(*s).is_none())
                || bank.off_swing_commands.len() != bank.off_swings.len()
                || bank
                    .off_swings
                    .iter()
                    .enumerate()
                    .any(|(i, s)| bank.parts(*s).is_none() || bank.off_swings[..i].contains(s))
                || (self.staged() && !self.timed())
                || !crate::original_states::bank_overlays_valid(
                    &bank.overlays.iter().map(|c| c.tag).collect::<Vec<_>>(),
                    self.staged(),
                )
            {
                return Err("Invalid original battle bank".into());
            }
            for clip in bank.clips.iter().chain(&bank.overlays) {
                valid_clip(clip, bones)?;
            }
        }
        if let Some(states) = &self.states {
            states.validate(bones)?;
        }
        if let Some(emotes) = &self.emotes {
            if !self.staged() {
                return Err("Original emotes require the fifth armory format".into());
            }
            emotes.validate(bones)?;
        }
        let shield = self.weapons.iter().any(Weapon::is_shield);
        let tags: Vec<_> = self.shield_moves.iter().map(|c| c.tag).collect();
        // Every tag the shield file holds, sorted; the walk and run always
        // (the Elvaan female movement files hold no `idl1`: the idle upper
        // body stays the movement file's).
        let valid = if shield {
            tags.windows(2).all(|p| p[0] < p[1])
                && tags.iter().all(|t| SHIELD_TAGS.contains(t))
                && tags.contains(b"run1")
                && tags.contains(b"wlk1")
        } else {
            tags.is_empty()
        };
        if !valid {
            return Err("Invalid original shield movement".into());
        }
        for clip in &self.shield_moves {
            valid_clip(clip, bones)?;
        }
        let classes: Vec<_> = self
            .weapons
            .iter()
            .filter_map(Weapon::ranged_class)
            .collect();
        if self.ranged.windows(2).any(|p| p[0].class >= p[1].class)
            || self.ranged.iter().any(|r| !classes.contains(&r.class))
            || self
                .sounds
                .windows(2)
                .any(|p| (p[0].model(), p[0].name) >= (p[1].model(), p[1].name))
            || self.sounds.iter().any(|s| {
                !self
                    .weapon(s.slot, s.model)
                    .and_then(Weapon::ranged_class)
                    .and_then(|c| self.routine(c))
                    .is_some_and(|r| {
                        r.aim_hooks
                            .iter()
                            .chain(&r.release_hooks)
                            .any(|(_, n)| *n == s.name)
                    })
                    || s.bytes.len() > original_ranged::MAX_SOUND_BYTES
                    || formats::sewave::parse_header(&s.bytes)
                        .map_or(true, |h| h.wave_id != s.wave || h.channels != 1)
            })
        {
            return Err("Invalid original ranged routines".into());
        }
        for routine in &self.ranged {
            routine.validate(bones)?;
        }
        for weapon in &self.weapons {
            if !matches!(weapon.slot, 6..=8)
                || weapon.parts.is_empty()
                || (weapon.slot == ModelSlot::Main as u8 && weapon.motion_class().is_none())
                || (weapon.slot == ModelSlot::Ranged as u8 && weapon.ranged_class().is_none())
            {
                return Err("Invalid original armory weapon".into());
            }
            for part in &weapon.parts {
                if part.header_words[2] > 1 {
                    return Err("Unsupported weapon symmetry".into());
                }
                for mirrored in [false, part.header_words[2] == 1] {
                    for vertex in &part.vertices {
                        for raw in vertex
                            .bindings
                            .iter()
                            .take(usize::from(vertex.influence_count.min(2)))
                        {
                            let (bone, _) = crate::character::binding(part, *raw, mirrored)
                                .map_err(|e| e.to_string())?;
                            if bone >= bones {
                                return Err("Weapon influence outside body skeleton".into());
                            }
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

pub(crate) fn valid_clip(clip: &Motion, bones: usize) -> Result<()> {
    if clip.frame_count < 2
        || !clip.timing.is_finite()
        || clip.timing <= 0.
        || clip.bones.iter().any(|b| b.bone_index as usize >= bones)
    {
        return Err("Invalid original battle clip".into());
    }
    Ok(())
}

/// Cached clips and parts keep no source offsets (as the cache decodes them).
pub(crate) fn insert(bank: &mut BTreeMap<[u8; 4], Motion>, clip: &Motion) -> Result<()> {
    let clip = &Motion {
        record_offset: 0,
        header_word: 0,
        ..clip.clone()
    };
    match bank.get(&clip.tag) {
        Some(existing) if existing != clip => Err("Conflicting original battle clip".into()),
        Some(_) => Ok(()),
        None => {
            bank.insert(clip.tag, clip.clone());
            Ok(())
        }
    }
}

/// Every model the closed authored weapon bindings name: the artifact
/// weapons (with their paired sub-hand model) and the authored ranged
/// weapon. No shield has an authored or verified binding.
pub(crate) fn bound_models() -> Vec<(ModelSlot, u16)> {
    use world_core::artifact_chains::{self, Piece};
    let mut models = Vec::new();
    for step in artifact_chains::tables() {
        if step.piece != Piece::Weapon {
            continue;
        }
        if let Some(m) = original_weapon::artifact_weapon_models(step.item) {
            models.push((ModelSlot::Main, m.main));
            if let Some(paired) = m.paired {
                models.push((ModelSlot::Sub, paired));
            }
        }
    }
    for row in world_core::equipment_mods::tables() {
        if let Some(model) = original_weapon::authored_ranged_model(row.item) {
            models.push((ModelSlot::Ranged, model));
        }
    }
    models.sort_by_key(|(s, m)| (*s as u8, *m));
    models.dedup();
    models
}

/// The shield movement part-1 clips of a body, from its pinned file.
fn shield_moves(root: &Path, race: LookRace, bones: usize) -> Result<Vec<Motion>> {
    let source = SHIELD_MOVES
        .iter()
        .find(|(r, _)| *r == race)
        .map(|(_, s)| *s)
        .ok_or("No shield movement file for this body")?;
    if pc_geometry::Tables::open(root)?.movement_path(race, 2)? != source.path {
        return Err("Shield movement table/source mismatch".into());
    }
    let bytes = rig_probe::read_source(root, source)?;
    let clips = formats::motion::collect(&bytes).map_err(|e| e.to_string())?;
    let mut result = Vec::new();
    for tag in SHIELD_TAGS {
        let mut found = clips.iter().filter(|c| c.tag == tag);
        let clip = match (found.next(), found.next()) {
            (Some(clip), None) => clip,
            (None, _) if tag == *b"idl1" => continue,
            _ => return Err("Missing/duplicate shield movement clip".into()),
        };
        let clip = Motion {
            record_offset: 0,
            header_word: 0,
            ..clip.clone()
        };
        valid_clip(&clip, bones)?;
        result.push(clip);
    }
    Ok(result)
}

/// The back step's clips of a body ([`BACK_TAGS`]) from its movement
/// files, as the client's movement table names them.
fn back_moves(root: &Path, race: LookRace, bones: usize) -> Result<Vec<Motion>> {
    step_moves(root, race, bones, &BACK_TAGS)
}

/// The side steps' clips of a body ([`SIDE_TAGS`]) from its movement files.
fn side_moves(root: &Path, race: LookRace, bones: usize) -> Result<Vec<Motion>> {
    step_moves(root, race, bones, &SIDE_TAGS)
}

/// Movement clips `tags` of a body, each from movement + its part number
/// (part 0 from the movement file, part 1 from movement + 1).
fn step_moves(root: &Path, race: LookRace, bones: usize, tags: &[[u8; 4]]) -> Result<Vec<Motion>> {
    let tables = pc_geometry::Tables::open(root)?;
    let mut result = Vec::new();
    for &tag in tags {
        let offset = u32::from(
            tag[3]
                .checked_sub(b'0')
                .filter(|p| *p <= 1)
                .ok_or("Invalid step clip part")?,
        );
        let path = tables.movement_path(race, offset)?;
        let full = root.join(&path);
        if std::fs::metadata(&full).map_err(|e| e.to_string())?.len() > 32 << 20 {
            return Err(format!("{path} exceeds the movement file bound"));
        }
        let bytes = std::fs::read(&full).map_err(|e| e.to_string())?;
        let clips = formats::motion::collect(&bytes).map_err(|e| format!("{path}: {e}"))?;
        let mut found = clips.iter().filter(|c| c.tag == tag);
        let clip = match (found.next(), found.next()) {
            (Some(clip), None) => clip,
            _ => return Err(format!("{path}: missing or duplicate step clip")),
        };
        let clip = Motion {
            record_offset: 0,
            header_word: 0,
            ..clip.clone()
        };
        valid_clip(&clip, bones)?;
        result.push(clip);
    }
    Ok(result)
}

/// Load the bound weapon models and the banks their classes select.
pub fn load(root: &Path, race: LookRace, bones: usize) -> Result<Armory> {
    load_models(root, race, bones, &bound_models())
}

/// An armory over explicit models of the closed source proof scope (for
/// offscreen proofs of models no item binds). Never an item join.
pub fn load_models(
    root: &Path,
    race: LookRace,
    bones: usize,
    models: &[(ModelSlot, u16)],
) -> Result<Armory> {
    let mut armory = load_weapons(root, race, bones, models)?;
    armory.states = Some(crate::original_states::load(root, race, bones)?);
    armory.emotes = Some(crate::original_emote::load_extra(root, race, bones)?.into());
    armory.back_moves = back_moves(root, race, bones)?;
    armory.side_moves = side_moves(root, race, bones)?;
    armory.validate(bones)?;
    Ok(armory)
}

/// The weapon part of [`load_models`]: the models, the banks their classes
/// select (with the bare-handed bank), shield movement, ranged routines and
/// sounds, without the body-state routines and emotes (not validated).
pub(crate) fn load_weapons(
    root: &Path,
    race: LookRace,
    bones: usize,
    models: &[(ModelSlot, u16)],
) -> Result<Armory> {
    let mut models = models.to_vec();
    models.sort_by_key(|(s, m)| (*s as u8, *m));
    models.dedup();
    let mut cache = original_gear::Cache::open(root)?;
    let mut weapons = Vec::new();
    for (slot, model) in models {
        let source = original_weapon::source(race, slot, model)?;
        let piece = cache.verified_piece(race, slot, model, source)?;
        let info = piece
            .info
            .as_ref()
            .ok_or("Bound weapon lacks original info")?
            .raw;
        weapons.push(Weapon {
            slot: slot as u8,
            model,
            info,
            parts: piece
                .parts
                .iter()
                .map(|p| CharacterMesh {
                    record_offset: 0,
                    trailing_bytes: 0,
                    ..p.clone()
                })
                .collect(),
            images: piece.images.clone(),
        });
    }
    let sounds = |model: u16, hooks: &[[u8; 4]]| original_ranged::sounds(root, race, model, hooks);
    assemble_weapons(root, race, bones, weapons, &sounds)
}

/// The hook sounds of one ranged model.
pub(crate) type HookSounds<'a> = &'a dyn Fn(u16, &[[u8; 4]]) -> Result<Vec<Sound>>;

/// [`load_weapons`] over weapons already read (sorted by slot and model):
/// their banks, shield movement, ranged routines and `sounds`.
pub(crate) fn assemble_weapons(
    root: &Path,
    race: LookRace,
    bones: usize,
    weapons: Vec<Weapon>,
    sounds_of: HookSounds<'_>,
) -> Result<Armory> {
    let mut classes: BTreeMap<u8, Vec<u8>> = BTreeMap::new();
    classes.insert(Armament::UNARMED.class, vec![Armament::UNARMED.variant]);
    for weapon in weapons.iter().filter(|w| w.slot == ModelSlot::Main as u8) {
        if let Some((class, variant)) = weapon.motion_class() {
            let variants = classes.entry(class).or_default();
            if !variants.contains(&variant) {
                variants.push(variant);
            }
        }
    }
    let mut banks = Vec::new();
    for (class, mut variants) in classes {
        variants.sort_unstable();
        let mut clips = BTreeMap::new();
        let mut draws = Vec::new();
        let mut swings = Vec::new();
        let mut draw_commands = Vec::new();
        let mut swing_commands = Vec::new();
        let mut off_swings = Vec::new();
        let mut off_swing_commands = Vec::new();
        let mut overlays = BTreeMap::new();
        for variant in variants {
            let set = if class == Armament::UNARMED.class {
                original_combat::Set::load_unarmed(root, race)?
            } else {
                original_combat::Set::load(root, race, (class, variant))?
            };
            let mut draw = None;
            let mut stow = None;
            let command = |stage: &original_combat::Stage| {
                stage
                    .command()
                    .map(|(_, _, data)| Command::from_data(&data))
                    .ok_or("Missing original battle clip command")
            };
            for stage in set.stages() {
                // Waist part 2 is not used: the bodies' outfits have none.
                let Ok(parts) = stage.parts(0) else {
                    if matches!(stage.kind(), Kind::Stance | Kind::Melee(0)) {
                        return Err("Missing original battle stance/swing".into());
                    }
                    continue;
                };
                for clip in parts {
                    insert(&mut clips, clip)?;
                }
                match stage.kind() {
                    Kind::Draw => draw = Some((stage.clip(), command(stage)?)),
                    Kind::Sheathe => stow = Some((stage.clip(), command(stage)?)),
                    Kind::Melee(_) if !swings.contains(&stage.clip()) => {
                        swings.push(stage.clip());
                        swing_commands.push(command(stage)?);
                    }
                    _ => (),
                }
            }
            for stage in set.off_hands() {
                if off_swings.contains(&stage.clip()) {
                    continue;
                }
                for clip in stage.parts(0)? {
                    insert(&mut clips, clip)?;
                }
                off_swings.push(stage.clip());
                off_swing_commands.push(command(stage)?);
            }
            for tag in MOVE_TAGS {
                if let Some(clip) = set.clip(tag) {
                    insert(&mut clips, clip)?;
                }
            }
            // Stage S3o: the part-2 companion's (k = 0) overlay poses; the
            // Tarutaru banks hold no parry pose (owned data).
            for tag in crate::original_states::BANK_OVERLAY_TAGS {
                match set.waist_clip(1, tag) {
                    Some(clip) => insert(&mut overlays, clip)?,
                    None if tag == *b"pyi6" => (),
                    None => return Err("Missing original battle overlay clip".into()),
                }
            }
            if let (Some((d, dc)), Some((s, sc))) = (draw, stow) {
                draws.push((variant, d, s));
                draw_commands.push([dc, sc]);
            }
        }
        // ENGINE-AUTHORED: bare hands have no off-hand swing of their own
        // (owned data: the bare-handed bank holds `ati0` and `ati1`, both
        // swung by the same arm), so they borrow the body's hand-to-hand
        // bank's (`bti0`, `bti1`) for the second fist of a two-hand round.
        if class == Armament::UNARMED.class && off_swings.is_empty() {
            if let Some(set) = original_combat::Set::load_hand_to_hand(root, race)? {
                for stage in set.off_hands() {
                    for clip in stage.parts(0)? {
                        insert(&mut clips, clip)?;
                    }
                    off_swings.push(stage.clip());
                    off_swing_commands.push(
                        stage
                            .command()
                            .map(|(_, _, data)| Command::from_data(&data))
                            .ok_or("Missing original battle clip command")?,
                    );
                }
            }
        }
        banks.push(Bank {
            class,
            clips: clips.into_values().collect(),
            draws,
            swings,
            draw_commands,
            swing_commands,
            off_swings,
            off_swing_commands,
            overlays: overlays.into_values().collect(),
            seconds: Vec::new(),
        });
    }
    let shield_moves = if weapons.iter().any(Weapon::is_shield) {
        shield_moves(root, race, bones)?
    } else {
        Vec::new()
    };
    let classes: Vec<_> = weapons.iter().filter_map(Weapon::ranged_class).collect();
    let ranged = original_ranged::load(root, race, bones, &classes)?;
    let mut sounds = Vec::new();
    for weapon in weapons.iter().filter(|w| w.slot == ModelSlot::Ranged as u8) {
        let Some(routine) = weapon
            .ranged_class()
            .and_then(|c| ranged.iter().find(|r| r.class == c))
        else {
            continue;
        };
        let hooks: Vec<_> = routine
            .aim_hooks
            .iter()
            .chain(&routine.release_hooks)
            .map(|(_, n)| *n)
            .collect();
        sounds.extend(sounds_of(weapon.model, &hooks)?);
    }
    Ok(Armory {
        banks,
        weapons,
        shield_moves,
        ranged,
        sounds,
        states: None,
        emotes: None,
        back_moves: Vec::new(),
        side_moves: Vec::new(),
        pair: None,
    })
}

impl Armory {
    /// Gate S4a: this armory with `weapons` added and the banks, shield
    /// movement, ranged routines and sounds they need taken from `extra`
    /// (a wardrobe fragment). Existing banks and weapons are kept as they
    /// are; shield movement, routines and sounds are exactly those the
    /// resulting weapons need. Validated.
    pub(crate) fn with_weapons(
        &self,
        weapons: Vec<Weapon>,
        extra: &crate::original_outfit::Fragment,
        bones: usize,
    ) -> Result<Armory> {
        let mut result = self.clone();
        for weapon in weapons {
            if result.weapon(weapon.slot, weapon.model).is_none() {
                result.weapons.push(weapon);
            }
        }
        result.weapons.sort_by_key(|w| (w.slot, w.model));
        for weapon in &result.weapons {
            if let (6, Some((class, _))) = (weapon.slot, weapon.motion_class()) {
                if result.bank(class).is_none() {
                    let bank = extra
                        .banks
                        .iter()
                        .find(|b| b.class == class)
                        .ok_or("Wardrobe lacks the weapon's battle bank")?;
                    result.banks.push(bank.clone());
                    result.banks.sort_by_key(|b| b.class);
                }
            }
        }
        let shield = result.weapons.iter().any(Weapon::is_shield);
        if shield && result.shield_moves.is_empty() {
            result.shield_moves = extra.shield_moves.clone();
        } else if !shield {
            result.shield_moves.clear();
        }
        let classes: Vec<u8> = result
            .weapons
            .iter()
            .filter_map(Weapon::ranged_class)
            .collect();
        for class in &classes {
            if result.routine(*class).is_none() {
                if let Some(routine) = extra.ranged.iter().find(|r| r.class == *class) {
                    result.ranged.push(routine.clone());
                }
            }
        }
        result.ranged.retain(|r| classes.contains(&r.class));
        result.ranged.sort_by_key(|r| r.class);
        for sound in &extra.sounds {
            if result.weapon(sound.slot, sound.model).is_some()
                && !result
                    .sounds
                    .iter()
                    .any(|s| s.model() == sound.model() && s.name == sound.name)
            {
                result.sounds.push(sound.clone());
            }
        }
        let keep: Vec<_> = result
            .sounds
            .iter()
            .map(|s| {
                result
                    .weapon(s.slot, s.model)
                    .and_then(Weapon::ranged_class)
                    .and_then(|c| result.routine(c))
                    .is_some_and(|r| {
                        r.aim_hooks
                            .iter()
                            .chain(&r.release_hooks)
                            .any(|(_, n)| *n == s.name)
                    })
            })
            .collect();
        let mut keep = keep.into_iter();
        result.sounds.retain(|_| keep.next().unwrap_or(false));
        result.sounds.sort_by_key(|s| (s.model(), s.name));
        result.validate(bones)?;
        Ok(result)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    #[test]
    fn owned_banks_cache_their_routine_clip_commands() {
        // Stage S3n (SPEC-motion-blend §1.6): draw/stow `in N`/`outN` over
        // 60-80 ticks (72 for HumeM) blending 8-10 in and 8-20 out; swings
        // `ati0..2` 10-12 in, 20 out, over 80-120 ticks.
        let Some(root) = owned_tests::reference() else {
            return;
        };
        for appearance in crate::original_avatar::BODIES {
            let body = crate::original_avatar::load(Path::new(&root), appearance).unwrap();
            let armory = body.armory().unwrap();
            assert!(armory.timed());
            for bank in armory.banks() {
                assert_eq!(bank.draw_commands.len(), bank.draws.len());
                for pair in &bank.draw_commands {
                    for c in pair {
                        assert!((60..=80).contains(&c.duration), "{c:?}");
                        assert!([8, 10].contains(&c.blend_in), "{c:?}");
                        assert!([8, 10, 20].contains(&c.blend_out), "{c:?}");
                    }
                }
                assert_eq!(bank.swing_commands.len(), bank.swings.len());
                for c in &bank.swing_commands {
                    assert!((80..=120).contains(&c.duration), "{c:?}");
                    assert!([10, 12].contains(&c.blend_in), "{c:?}");
                    assert_eq!(c.blend_out, 20);
                }
            }
        }
    }
    use super::*;
    use formats::{
        motion::{BoneTracks, Track},
        skinned::{Face, SkinVertex},
    };
    #[test]
    fn selected_weapon_assembly_preserves_raw_tags_and_exact_resource_identity() {
        let mut a = extended_sample();
        a.weapons[0].parts[0].tag = *b"wep0";
        a.weapons[1].parts[0].tag = *b"wep3";
        a.weapons[2].parts[0].tag = *b"wep2";
        let selection = [(6, 79), (7, 32), (8, 33)];
        let first = a.selected_assembly(123, &selection).unwrap();
        assert_eq!(first.weapons[1].tags, vec![*b"wep3"]);
        assert_eq!(first, a.selected_assembly(123, &selection).unwrap());
        assert_ne!(
            first.identity,
            a.selected_assembly(124, &selection).unwrap().identity
        );
        let mut changed = a.clone();
        changed.weapons[1].parts[0].tag = *b"wep1";
        assert_ne!(
            first.identity,
            changed.selected_assembly(123, &selection).unwrap().identity
        );
        changed = a.clone();
        changed.weapons[0].parts[0].vertices[0].positions[0][0] += 1.;
        assert_ne!(
            first.identity,
            changed.selected_assembly(123, &selection).unwrap().identity
        );
        assert_ne!(
            first.identity,
            a.selected_assembly(123, &[(7, 32), (6, 79), (8, 33)])
                .unwrap()
                .identity
        );
        assert!(a.selected_assembly(123, &[(6, 79), (6, 79)]).is_err());
        assert!(a.selected_assembly(123, &[(6, 999)]).is_err());
        assert!(a.selected_assembly(0, &selection).is_err());
        assert!(a.selected_assembly(123, &[(6, 79); 17]).is_err());
    }
    #[test]
    fn owned_taru_shield_manifest_retains_wep3_without_slot_guessing() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let a = load_weapons(
            Path::new(&root),
            LookRace::TarutaruMale,
            256,
            &[(ModelSlot::Sub, 32)],
        )
        .unwrap();
        let manifest = a.selected_assembly(123, &[(7, 32)]).unwrap();
        assert!(manifest.weapons[0].tags.contains(b"wep3"));
        assert_eq!(manifest, a.selected_assembly(123, &[(7, 32)]).unwrap());
    }
    /// Contract: every body's movement files hold the back step, both
    /// parts, on its own skeleton.
    #[test]
    fn owned_bodies_have_the_back_step() {
        let Some(root) = owned_tests::install() else {
            return;
        };
        for race in LookRace::ALL {
            let clips = back_moves(Path::new(&root), race, 256).unwrap();
            assert_eq!(clips.iter().map(|c| c.tag).collect::<Vec<_>>(), BACK_TAGS);
        }
    }
    /// Contract: every body's movement files hold both side steps, both
    /// parts, on its own skeleton, with frames to play.
    #[test]
    fn owned_bodies_have_the_side_steps() {
        let Some(root) = owned_tests::install() else {
            return;
        };
        for race in LookRace::ALL {
            let clips = side_moves(Path::new(&root), race, 256).unwrap();
            assert_eq!(clips.iter().map(|c| c.tag).collect::<Vec<_>>(), SIDE_TAGS);
            assert!(clips.iter().all(|c| c.frame_count > 1), "{race:?}");
        }
    }
    pub(crate) fn clip(tag: &[u8; 4]) -> Motion {
        let track = |v: f32| Track {
            reference: 0,
            constant: v,
            samples: Vec::new(),
        };
        Motion {
            tag: *tag,
            record_offset: 0,
            header_word: 0,
            frame_count: 3,
            timing: 0.5,
            bones: vec![BoneTracks {
                bone_index: 1,
                rotation: [track(0.), track(0.), track(0.), track(1.)],
                translation: [track(0.), track(0.), track(0.)],
                scale: [track(1.), track(1.), track(1.)],
            }]
            .into(),
        }
    }
    fn bank(class: u8, draws: bool) -> Bank {
        let mut tags = vec![*b"at00", *b"at01", *b"btl0", *b"btl1"];
        if draws {
            tags.extend([*b"ina0", *b"ina1", *b"ota0", *b"ota1"]);
        }
        tags.sort();
        Bank {
            class,
            clips: tags.iter().map(clip).collect(),
            draws: if draws {
                vec![(1, *b"ina", *b"ota")]
            } else {
                Vec::new()
            },
            swings: vec![*b"at0"],
            draw_commands: Vec::new(),
            swing_commands: Vec::new(),
            off_swings: Vec::new(),
            off_swing_commands: Vec::new(),
            overlays: Vec::new(),
            seconds: Vec::new(),
        }
    }
    pub(crate) fn sample() -> Armory {
        let vertex = SkinVertex {
            bindings: [2, 0],
            positions: [[0., 0., 0.]; 2],
            normals: [[0., 1., 0.]; 2],
            weights: [1., 0.],
            influence_count: 1,
        };
        let mut info = [255; 16];
        info[3] = 4;
        info[4] = 1;
        Armory {
            banks: vec![bank(4, true), bank(10, false)],
            weapons: vec![Weapon {
                slot: 6,
                model: 79,
                info,
                parts: vec![CharacterMesh {
                    tag: *b"wp_a",
                    record_offset: 0,
                    header_words: [0, 0, 0],
                    bone_palette: Vec::new(),
                    vertices: vec![vertex; 3],
                    faces: vec![Face {
                        indices: [0, 1, 2],
                        uv: None,
                        texture: None,
                        material: None,
                        color: None,
                    }],
                    trailing_bytes: 0,
                }],
                images: Vec::new(),
            }],
            shield_moves: Vec::new(),
            ranged: Vec::new(),
            sounds: Vec::new(),
            states: None,
            emotes: None,
            back_moves: Vec::new(),
            side_moves: Vec::new(),
            pair: None,
        }
    }
    /// The sample plus a shield (with its movement clips) and a ranged model.
    pub(crate) fn extended_sample() -> Armory {
        let mut armory = sample();
        let mut shield = armory.weapons[0].clone();
        shield.slot = 7;
        shield.model = 32;
        shield.info = [255; 16];
        shield.info[5] = 1;
        let mut ranged = shield.clone();
        ranged.slot = 8;
        ranged.model = 33;
        ranged.info = [255; 16];
        ranged.info[14] = 6;
        armory.weapons.extend([shield, ranged]);
        armory.shield_moves = SHIELD_TAGS.iter().map(clip).collect();
        armory.banks[0]
            .clips
            .extend([*b"at10", *b"at11"].iter().map(clip));
        armory.banks[0].clips.sort_by_key(|c| c.tag);
        armory.banks[0].swings.push(*b"at1");
        armory
    }
    /// The extended sample with two off-hand swings on its weapon bank.
    pub(crate) fn off_hand_sample() -> Armory {
        let mut armory = extended_sample();
        let bank = &mut armory.banks[0];
        bank.clips
            .extend([*b"at20", *b"at21", *b"at40", *b"at41"].iter().map(clip));
        bank.clips.sort_by_key(|c| c.tag);
        bank.off_swings = vec![*b"at2", *b"at4"];
        bank.off_swing_commands = vec![Command::new(70, 8, 16), Command::new(90, 8, 16)];
        armory
    }
    /// A minimal mono 4-bit SeWave of one block.
    fn wave(id: u32) -> Vec<u8> {
        let mut b = vec![0u8; 0x30];
        b[..8].copy_from_slice(b"SeWave\0\0");
        for (at, v) in [
            (0x08, 0x39u32),
            (0x10, id),
            (0x14, 1),
            (0x18, u32::MAX),
            (0x1C, 48000),
            (0x24, 0x30),
        ] {
            b[at..at + 4].copy_from_slice(&v.to_le_bytes());
        }
        b[0x2A..0x2D].copy_from_slice(&[1, 16, 16]);
        b.extend([0x0C; 9]);
        b
    }
    /// The extended sample plus the ranged model's bow routine and a sound.
    pub(crate) fn ranged_sample() -> Armory {
        let mut armory = extended_sample();
        armory.ranged = vec![crate::original_ranged::tests::sample()];
        armory.sounds = vec![Sound {
            slot: 8,
            model: 33,
            name: *b"kalg",
            wave: 6097,
            bytes: wave(6097),
        }];
        armory
    }
    /// The ranged sample with every bank's clip commands and overlays and
    /// the body-state routines (fifth cache format, Stage S3o).
    pub(crate) fn staged_sample() -> Armory {
        let mut armory = ranged_sample();
        for bank in &mut armory.banks {
            bank.draw_commands = bank
                .draws
                .iter()
                .map(|_| [Command::new(72, 8, 8), Command::new(72, 8, 20)])
                .collect();
            bank.swing_commands = bank
                .swings
                .iter()
                .map(|_| Command::new(88, 12, 20))
                .collect();
            bank.overlays = crate::original_states::BANK_OVERLAY_TAGS
                .iter()
                .map(|t| crate::original_states::tests::clip(*t, 2, 1.))
                .collect();
        }
        armory.states = Some(crate::original_states::tests::sample());
        armory
    }
    #[test]
    fn back_step_clips_are_both_parts_in_order_or_none() {
        let mut armory = sample();
        armory.validate(4).unwrap();
        armory.back_moves = BACK_TAGS.iter().map(clip).collect();
        armory.validate(4).unwrap();
        assert_eq!(armory.back_clip(*b"mvb1").unwrap().tag, *b"mvb1");
        armory.back_moves.reverse();
        assert!(armory.validate(4).is_err());
        armory.back_moves.truncate(1);
        assert!(armory.validate(4).is_err());
        armory.back_moves.clear();
        armory.side_moves = SIDE_TAGS.iter().map(clip).collect();
        armory.validate(4).unwrap();
        assert_eq!(armory.back_clip(*b"mvr0").unwrap().tag, *b"mvr0");
        assert!(armory.side_stepped() && !armory.back_stepped());
        armory.side_moves.swap(0, 2);
        assert!(armory.validate(4).is_err());
        armory.side_moves.truncate(2);
        assert!(armory.validate(4).is_err());
    }
    #[test]
    fn staged_armories_need_every_bank_overlay_and_the_clip_commands() {
        let armory = staged_sample();
        armory.validate(4).unwrap();
        assert!(armory.staged() && armory.timed());
        assert!(armory.bank(4).unwrap().overlay(*b"pyi6").is_some());
        // A bank may lack the parry pose (Tarutaru), never another.
        let mut parryless = staged_sample();
        parryless.banks[0].overlays.pop();
        parryless.validate(4).unwrap();
        let mut broken = staged_sample();
        broken.banks[0].overlays.remove(0);
        assert!(broken.validate(4).is_err());
        let mut broken = staged_sample();
        broken.states = None;
        assert!(broken.validate(4).is_err());
        let mut broken = staged_sample();
        for bank in &mut broken.banks {
            bank.draw_commands.clear();
            bank.swing_commands.clear();
        }
        assert!(broken.validate(4).is_err());
    }
    #[test]
    fn ranged_routines_follow_the_ranged_class_and_own_their_sounds() {
        let armory = ranged_sample();
        armory.validate(4).unwrap();
        assert!(armory.ranged_motion() && !extended_sample().ranged_motion());
        assert_eq!(armory.shot_routine(&[(8, 33)]).unwrap().class(), 6);
        assert!(armory.shot_routine(&[(6, 79)]).is_none());
        assert!(armory.sound((8, 33), *b"kalg").is_some());
        assert!(armory.sound((8, 33), *b"lgin").is_none());
        // A routine no ranged model selects, or a sound of an unknown hook
        // or model, is rejected.
        let mut broken = ranged_sample();
        broken.weapons[2].info[14] = 3;
        assert!(broken.validate(4).is_err());
        let mut broken = ranged_sample();
        broken.sounds[0].name = *b"selg";
        assert!(broken.validate(4).is_err());
        let mut broken = ranged_sample();
        broken.sounds[0].model = 34;
        assert!(broken.validate(4).is_err());
        let mut broken = ranged_sample();
        broken.sounds[0].bytes.clear();
        assert!(broken.validate(4).is_err());
        let mut broken = ranged_sample();
        broken.sounds[0].wave = 6096;
        assert!(broken.validate(4).is_err());
    }
    #[test]
    fn armament_follows_the_main_model_class_and_rejects_unknown_models() {
        let armory = sample();
        armory.validate(4).unwrap();
        assert_eq!(
            armory.armament(&[(6, 79)]),
            Some(Armament {
                class: 4,
                variant: 1,
                shield: false,
                swing: 0,
            })
        );
        assert_eq!(armory.armament(&[(6, 80)]), None);
        assert_eq!(armory.armament(&[]), None);
        let steps = |v, draw| armory.bank(4).unwrap().draw_steps(v, draw);
        assert_eq!(
            steps(1, true).iter().map(|s| s.0).collect::<Vec<_>>(),
            [*b"ina"]
        );
        assert_eq!(
            steps(1, false).iter().map(|s| s.0).collect::<Vec<_>>(),
            [*b"ota"]
        );
        assert!(steps(0, true).is_empty());
        // Influences outside the body, a missing bare-handed bank, or a draw
        // routine without its clips are rejected.
        assert!(armory.validate(2).is_err());
        let mut broken = sample();
        broken.banks.pop();
        assert!(broken.validate(4).is_err());
        let mut broken = sample();
        broken.banks[0].clips.retain(|c| c.tag != *b"ota1");
        assert!(broken.validate(4).is_err());
        let mut broken = sample();
        broken.weapons[0].info[3] = 255;
        assert!(broken.validate(4).is_err());
        assert!(!armory.extended());
    }
    #[test]
    fn shields_select_the_shield_movement_and_ranged_models_need_their_class() {
        let armory = extended_sample();
        armory.validate(4).unwrap();
        assert!(armory.extended());
        assert!(armory.weapon(7, 32).unwrap().is_shield());
        assert!(!armory.weapon(6, 79).unwrap().is_shield());
        assert_eq!(armory.weapon(8, 33).unwrap().ranged_class(), Some(6));
        let armed = armory.armament(&[(6, 79), (7, 32), (8, 33)]).unwrap();
        assert_eq!((armed.class, armed.variant, armed.shield), (4, 1, true));
        // Without a main model the bare-handed bank plays, still shielded.
        let shielded = armory.armament(&[(7, 32)]).unwrap();
        assert_eq!(
            shielded,
            Armament {
                shield: true,
                ..Armament::UNARMED
            }
        );
        assert_eq!(armory.armament(&[(8, 33)]), Some(Armament::UNARMED));
        assert_eq!(armory.armament(&[(7, 33)]), None);
        assert!(armory.shield_clip(*b"idl1").is_some());
        assert!(armory.shield_clip(*b"si11").is_none());
        // Shield clips exist exactly when a shield does; ranged models carry
        // their class.
        let mut broken = extended_sample();
        broken.shield_moves.pop();
        assert!(broken.validate(4).is_err());
        // Gate S4a: a shield file without `idl1` (Elvaan female) keeps the
        // movement file's idle upper body.
        let mut idle_less = extended_sample();
        idle_less.shield_moves.remove(0);
        assert!(idle_less.validate(4).is_ok());
        assert!(idle_less.shield_clip(*b"idl1").is_none());
        let mut broken = sample();
        broken.shield_moves = SHIELD_TAGS.iter().map(clip).collect();
        assert!(broken.validate(4).is_err());
        let mut broken = extended_sample();
        broken.weapons[2].info[14] = 255;
        assert!(broken.validate(4).is_err());
        let mut broken = extended_sample();
        broken.weapons[2].slot = 9;
        assert!(broken.validate(4).is_err());
    }
    /// Owned data: a hand-to-hand weapon (the engine table's Cesti model,
    /// main and paired sub) brings its bank's off-hand swings into every
    /// body's armory, with their clip commands; the bare-handed bank carries
    /// the same off-hand swings.
    #[test]
    fn owned_hand_to_hand_banks_cache_their_off_hand_swings() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        for race in LookRace::ALL {
            let models = [(ModelSlot::Main, 126), (ModelSlot::Sub, 126)];
            let armory = load_models(Path::new(&root), race, 256, &models).unwrap();
            let class = armory.weapon(6, 126).unwrap().motion_class().unwrap().0;
            let bank = armory.bank(class).unwrap();
            assert_eq!(bank.off_swings().len(), 2, "{race:?}");
            assert_eq!(bank.off_swing_commands.len(), 2, "{race:?}");
            assert!(bank.off_swings().iter().all(|s| !bank.swings().contains(s)));
            // Bare hands borrow the hand-to-hand bank's off-hand swings.
            let unarmed = armory.bank(Armament::UNARMED.class).unwrap();
            assert_eq!(unarmed.off_swings(), bank.off_swings(), "{race:?}");
            assert!(unarmed
                .off_swings()
                .iter()
                .all(|s| !unarmed.swings().contains(s)));
        }
    }
    /// A swing index with the off-hand bit plays the bank's off-hand swings
    /// (`bti0`, `bti1`) with their own clip commands; a bank without them
    /// keeps its main-hand swings.
    #[test]
    fn the_off_hand_bit_picks_the_off_hand_swings() {
        let armory = off_hand_sample();
        armory.validate(4).unwrap();
        let bank = armory.bank(4).unwrap();
        let off = Armament::OFF_HAND;
        assert_eq!(bank.swing(off), Some((2, *b"at2")));
        assert_eq!(bank.swing(off | 1), Some((3, *b"at4")));
        assert_eq!(bank.swing(off | 2), Some((2, *b"at2")));
        assert_eq!(bank.swing(1), Some((1, *b"at1")));
        assert_eq!(bank.swing_command(off | 1), Some(Command::new(90, 8, 16)));
        assert_eq!(bank.swing_command(off), Some(Command::new(70, 8, 16)));
        // No off-hand swings: the main-hand swing of the same number.
        let unarmed = armory.bank(10).unwrap();
        assert!(unarmed.off_swings().is_empty());
        assert_eq!(unarmed.swing(off | 1), unarmed.swing(1));
        // An off-hand swing needs its clips, its command and no repeat.
        for broken in [
            |b: &mut Bank| b.off_swings[1] = *b"at7",
            |b: &mut Bank| {
                b.off_swing_commands.pop();
            },
            |b: &mut Bank| b.off_swings[1] = *b"at2",
        ] {
            let mut armory = off_hand_sample();
            broken(&mut armory.banks[0]);
            assert!(armory.validate(4).is_err());
        }
    }
    #[test]
    fn swings_rotate_over_the_bank_routines() {
        let armory = extended_sample();
        let bank = armory.bank(4).unwrap();
        assert_eq!(bank.swings(), &[*b"at0", *b"at1"]);
        let order: Vec<_> = (0..5).map(|n| bank.swing(n).unwrap()).collect();
        assert_eq!(
            order,
            [
                (0, *b"at0"),
                (1, *b"at1"),
                (0, *b"at0"),
                (1, *b"at1"),
                (0, *b"at0")
            ]
        );
        assert_eq!(armory.bank(10).unwrap().swing(2), Some((0, *b"at0")));
        assert_eq!(
            Armament::UNARMED.with_swing(2),
            Armament {
                swing: 2,
                ..Armament::UNARMED
            }
        );
    }
}
