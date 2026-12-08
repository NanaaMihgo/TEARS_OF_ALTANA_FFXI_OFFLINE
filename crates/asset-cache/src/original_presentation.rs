//! Original-clip presentations of the four authored-calibration bodies (Hume
//! male, Hume female, Elvaan male, Elvaan female).
//!
//! These bodies keep their frozen caches, assembly identities, authored
//! calibrations and capability descriptors: admission, receipts and saves
//! never see this module. A presentation is a separate artifact over the same
//! assembly (skeleton, parts, locomotion clips and images unchanged) that adds
//! the original-clip presentation the four new bodies already use: locomotion
//! composed the original way in source ticks, the original Wave/Bow emote
//! clips, the unarmed battle bank's first swing, the right weapon-hand bone
//! for the held prop, the medium-size root scale, and the armory (real weapon
//! models on the free weapon bones with their battle banks). Its motion
//! identity is a closed [`world_core::appearance::original_presentation`]
//! definition, never the body's admission identity.
use crate::{
    character::{AnimatedCharacter, OriginalClips},
    original_armory, original_body, original_combat, original_emote,
    pc_geometry::{Body, Tables},
    rig_probe::{self, SourceFile},
};
use formats::{
    pc_tables::{self, LookRace, ModelSlot, MotionCategory},
    skeleton::BodySize,
};
use std::{fmt::Write, path::Path};
use world_core::appearance::{Appearance, BodyKey};

type Result<T> = std::result::Result<T, String>;

/// The presented bodies, by the appearance each is built on (Hume male's
/// presentation is built on its Default head; Alternate shares it).
pub const BODIES: [Appearance; 4] = [
    Appearance::Default,
    Appearance::HumeFemale,
    Appearance::ElvaanMale,
    Appearance::ElvaanFemale,
];

/// The race of a presented body.
pub fn race(body: BodyKey) -> Result<LookRace> {
    Ok(match body {
        BodyKey::HumeMale => LookRace::HumeMale,
        BodyKey::HumeFemale => LookRace::HumeFemale,
        BodyKey::ElvaanMale => LookRace::ElvaanMale,
        BodyKey::ElvaanFemale => LookRace::ElvaanFemale,
        _ => return Err("Not an authored-calibration body".into()),
    })
}

/// The appearance a body's presentation is built on.
pub fn built_on(body: BodyKey) -> Result<Appearance> {
    race(body)?;
    Ok(match body {
        BodyKey::HumeMale => Appearance::Default,
        BodyKey::HumeFemale => Appearance::HumeFemale,
        BodyKey::ElvaanMale => Appearance::ElvaanMale,
        _ => Appearance::ElvaanFemale,
    })
}

/// Pinned movement (skeleton + part 0) file of each presented race; its
/// joint-reference table places the weapons.
pub(crate) const SKELETONS: [(LookRace, SourceFile); 4] = [
    (
        LookRace::HumeMale,
        SourceFile {
            path: "ROM/27/82.DAT",
            bytes: 1686976,
            sha256: "876ac423db19a85fa2bbf8ca41f53bad09fb6a3c064f864572998cd33f91674f",
        },
    ),
    (
        LookRace::HumeFemale,
        SourceFile {
            path: "ROM/32/58.DAT",
            bytes: 1678320,
            sha256: "11bb21d2dbb52f793b30752f75cc92f78e6299c38dc6994b6081208a3bc1ec1f",
        },
    ),
    (
        LookRace::ElvaanMale,
        SourceFile {
            path: "ROM/37/31.DAT",
            bytes: 2016880,
            sha256: "ef4b0c39af5abfcc23d15fb550855c7e9fcfd04c98608037e9b026c48b2d930f",
        },
    ),
    (
        LookRace::ElvaanFemale,
        SourceFile {
            path: "ROM/42/4.DAT",
            bytes: 1841056,
            sha256: "c60619b9246babe8c72ffa683956a8b075a1e2448cdf1dd59a8bccc3dad36cca",
        },
    ),
];

/// Research only: the owned files the presented races need (movement file,
/// emote bank, unarmed bank, the bound weapon models and their battle banks),
/// each resolved through the client tables, with its extent and SHA256, as
/// manifest rows. Never a trust grant; the closed manifests pin the result.
pub fn source_manifest(root: &Path) -> Result<String> {
    let dll = original_body::read_client(root).map(|(dll, _)| dll)?;
    let gear = pc_tables::gear_tables(&dll).map_err(|e| e.to_string())?;
    let movement = pc_tables::motion_table(&dll, MotionCategory::Movement)
        .map_err(|e| e.to_string())?
        .bases;
    let emotes = pc_tables::motion_table(&dll, MotionCategory::Emote)
        .map_err(|e| e.to_string())?
        .bases;
    let battle = pc_tables::motion_bank(&dll, MotionCategory::Battle).map_err(|e| e.to_string())?;
    let files = formats::ftable::FileTables::open(root).map_err(|e| e.to_string())?;
    let observe = |id: u32| -> Result<(String, usize, String, Vec<u8>)> {
        let path = files
            .resolve(id as usize)
            .ok_or_else(|| format!("Unowned file id {id}"))?
            .relative_path();
        let (bytes, sha) = rig_probe::observe_source(root, &path)?;
        Ok((path, bytes.len(), sha, bytes))
    };
    let mut out = String::new();
    for race in [
        LookRace::HumeMale,
        LookRace::HumeFemale,
        LookRace::ElvaanMale,
        LookRace::ElvaanFemale,
    ] {
        let r = race as usize - 1;
        let (path, len, sha, _) = observe(u32::from(movement[r]))?;
        writeln!(out, "skeleton\t{}\t{path}\t{len}\t{sha}", race as u8).unwrap();
        for offset in 0..2 {
            let (path, len, sha, _) = observe(u32::from(emotes[r]) + offset)?;
            writeln!(out, "emote\t{}\t{offset}\t{path}\t{len}\t{sha}", race as u8).unwrap();
        }
        let (path, len, sha, _) = observe(u32::from(movement[r]) + 2)?;
        writeln!(out, "shield\t{}\t{path}\t{len}\t{sha}", race as u8).unwrap();
        let mut classes = std::collections::BTreeSet::new();
        for (slot, model) in original_armory::bound_models() {
            let id = gear[r]
                .resolve(slot, model)
                .ok_or("Unmapped bound weapon model")?;
            let (path, len, sha, bytes) = observe(id)?;
            writeln!(
                out,
                "weapon\t{}\t{}\t{model}\t{len}\t{sha}\t{path}",
                race as u8, slot as u8
            )
            .unwrap();
            if slot == ModelSlot::Main {
                if let Some(info) =
                    formats::equipment_info::collect(&bytes).map_err(|e| e.to_string())?
                {
                    if let Some((class, _)) = info.weapon_animation() {
                        classes.insert(class);
                    }
                }
            }
        }
        classes.insert(original_combat::UNARMED_ANIMATION.0);
        for class in classes {
            let ids = battle
                .resources(race, class.into())
                .map_err(|e| e.to_string())?;
            for (part, id) in ids.into_iter().enumerate() {
                let (path, len, sha, _) = observe(id.into())?;
                writeln!(
                    out,
                    "combat\t{}\t{class}\t{part}\t{len}\t{sha}\t{path}",
                    race as u8
                )
                .unwrap();
            }
        }
    }
    Ok(out)
}

/// Build the original-clip presentation of a calibrated body over `base`,
/// the body exactly as its frozen cache or world bundle holds it (Hume male:
/// its Default head only, without the Alternate surface).
pub fn load(root: &Path, body: BodyKey, base: &AnimatedCharacter) -> Result<AnimatedCharacter> {
    let race = race(body)?;
    let tables = Tables::open(root)?;
    let original = Body::load_default(root, &tables, race)?;
    if original.skeleton.bones != base.skeleton.bones {
        return Err("Semantic skeleton differs from the presented body".into());
    }
    let weapon_bone = original.semantic.right_weapon_hand().bone;
    let scale = original.scale(BodySize::Medium);
    let class = original.weapon_info[0]
        .as_ref()
        .and_then(|info| info.weapon_animation())
        .ok_or("Default main-hand piece lacks a motion class")?;
    if class != original_combat::UNARMED_ANIMATION {
        return Err("Default main-hand class differs from the unarmed bank".into());
    }
    let bones = base.skeleton.bones.len();
    let [bow, wave] = original_emote::load_race_clips(root, race, bones)?;
    let combat = original_combat::Set::load_unarmed(root, race)?;
    let swing = combat
        .stages()
        .iter()
        .find(|s| s.kind() == original_combat::Kind::Melee(0))
        .ok_or("Missing first melee swing")?;
    let strike: Vec<_> = swing.parts(0)?.into_iter().cloned().collect();
    let armory = original_armory::load(root, race, bones)?;
    AnimatedCharacter {
        binding: std::sync::OnceLock::from(crate::character::BodyBinding::Presentation(body)),
        skeleton: base.skeleton.clone(),
        parts: base.parts.clone(),
        clips: base.clips.clone(),
        images: base.images.clone(),
        alternate_surface: None,
        original: None,
    }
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
