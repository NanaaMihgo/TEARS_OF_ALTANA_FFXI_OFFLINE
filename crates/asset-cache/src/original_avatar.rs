//! Original-clip player bodies for the four races without an authored gesture
//! calibration (Tarutaru male/female, Mithra, Galka).
//!
//! The assembly is the closed pinned source body (skeleton, movement clips,
//! face and the model-0 outfit), unchanged, so its assembly identity is the
//! one already recorded for its profile. Presentation comes from the owned
//! client data instead of authored calibration:
//! - locomotion composes the movement clips as the client does and advances
//!   in source ticks at each clip's own rate;
//! - Wave and Bow play the original emote clips (bank + 0 `em00` / bank + 1
//!   `em02`);
//! - Strike plays the first melee swing (`ati0`) of the battle bank selected
//!   by the default main-hand piece's motion class (model 0: bare hands);
//! - the held prop follows the right weapon-hand bone (semantic point 127);
//! - the medium body size applies one uniform root scale;
//! - the armory (`original_armory`) adds the real models of the authored
//!   weapon bindings, skinned to the free weapon bones and posed by the same
//!   clips, and the battle banks their motion classes select (stance, draw,
//!   stow, swings). It is outside the assembly and motion identities.
use crate::{
    character::{AnimatedCharacter, OriginalClips},
    original_armory, original_body, original_combat, original_emote,
    pc_geometry::{Body, Tables},
    rig_probe,
};
use formats::{pc_tables::LookRace, skeleton::BodySize};
use std::path::Path;
use world_core::appearance::Appearance;

type Result<T> = std::result::Result<T, String>;

pub const BODIES: [Appearance; 4] = [
    Appearance::TarutaruMale,
    Appearance::TarutaruFemale,
    Appearance::Mithra,
    Appearance::Galka,
];

fn race(appearance: Appearance) -> Result<LookRace> {
    Ok(match appearance {
        Appearance::TarutaruMale => LookRace::TarutaruMale,
        Appearance::TarutaruFemale => LookRace::TarutaruFemale,
        Appearance::Mithra => LookRace::Mithra,
        Appearance::Galka => LookRace::Galka,
        _ => return Err("Not an original-clip body".into()),
    })
}

/// Load one original-clip body from the owned install.
pub fn load(root: &Path, appearance: Appearance) -> Result<AnimatedCharacter> {
    let race = race(appearance)?;
    let candidate = original_body::CANDIDATES
        .iter()
        .find(|(r, _)| *r == race)
        .map(|(_, c)| *c)
        .ok_or("No closed source body")?;
    let character = rig_probe::load_owned(root, candidate)?;
    let tables = Tables::open(root)?;
    let body = Body::load_default(root, &tables, race)?;
    if body.skeleton.bones != character.skeleton.bones {
        return Err("Semantic skeleton differs from the pinned source body".into());
    }
    let weapon_bone = body.semantic.right_weapon_hand().bone;
    let scale = body.scale(BodySize::Medium);
    let class = body.weapon_info[0]
        .as_ref()
        .and_then(|info| info.weapon_animation())
        .ok_or("Default main-hand piece lacks a motion class")?;
    if class != original_combat::UNARMED_ANIMATION {
        return Err("Default main-hand class differs from the unarmed bank".into());
    }
    if body.waist_variant != 0 {
        return Err("Lower-garment motion parts are not supported yet".into());
    }
    let bones = character.skeleton.bones.len();
    let [bow, wave] = original_emote::load_clips(root, candidate, bones)?;
    let combat = original_combat::Set::load_unarmed(root, race)?;
    let swing = combat
        .stages()
        .iter()
        .find(|s| s.kind() == original_combat::Kind::Melee(0))
        .ok_or("Missing first melee swing")?;
    let strike: Vec<_> = swing.parts(0)?.into_iter().cloned().collect();
    let armory = original_armory::load(root, race, bones)?;
    character
        .with_original(OriginalClips {
            scale,
            weapon_bone,
            strike_animation: class.0,
            gestures: [wave.to_vec(), bow.to_vec(), strike],
            armory: None,
        })
        .and_then(|c| c.with_armory(armory))
        .map_err(|e| e.to_string())
}

/// A copy of a loaded original-clip body whose armory holds its bound models
/// plus `extra` models of the closed source proof scope (offscreen proofs of
/// models no item binds; never an item join or a cache).
pub fn with_proof_models(
    root: &Path,
    appearance: Appearance,
    character: &AnimatedCharacter,
    extra: &[(formats::pc_tables::ModelSlot, u16)],
) -> Result<AnimatedCharacter> {
    let race = race(appearance)?;
    let bones = character.skeleton.bones.len();
    let mut models: Vec<_> = character
        .armory()
        .ok_or("Body lacks an armory")?
        .weapons()
        .iter()
        .map(|w| w.slot_kind().map(|s| (s, w.model())))
        .collect::<Option<Vec<_>>>()
        .ok_or("Armory weapon outside the weapon slots")?;
    models.extend_from_slice(extra);
    let armory = original_armory::load_models(root, race, bones, &models)?;
    AnimatedCharacter {
        binding: character.binding.clone(),
        skeleton: character.skeleton.clone(),
        parts: character.parts.clone(),
        clips: character.clips.clone(),
        images: character.images.clone(),
        alternate_surface: character.alternate_surface.clone(),
        original: character.original.clone(),
    }
    .with_armory(armory)
    .map_err(|e| e.to_string())
}
