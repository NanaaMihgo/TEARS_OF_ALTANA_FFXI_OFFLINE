//! Optional closed avatar artifact. Registry metadata never grants capabilities.
use crate::character::{AnimatedCharacter, BodyBinding, Gesture, HumeHead, Locomotion};
use std::{
    fs,
    io::Read,
    path::{Component, Path, PathBuf},
    sync::Arc,
};
use world_core::appearance::{
    assembly_for, motion_identity, presentation_assembly, presentation_identity, Appearance,
    AppearancePair, AvatarDescriptor, BodyKey, HeadKey, Look, PresentationCapabilities,
    LEGACY_MIN_FEATURES, REQUIRED_FEATURES,
};

/// Stage S3s: 32 MiB (8 MiB before, like the creature caches now), so an
/// original body's armory holds every routine emote's owned waves (7.8
/// MiB) and clips (each /bell note carries its own `bel?` parts).
pub const MAX_CACHE_BYTES: usize = 32 * 1024 * 1024;
const HEADER: usize = 40;
const MAX_REGISTRY_BYTES: usize = 4096;
const MAX_REGISTRY_CACHE_BYTES: usize = (7 + PRESENTATION_BODIES) * MAX_CACHE_BYTES
    + 8 * crate::original_heads::MAX_BYTES
    + 8 * crate::original_outfit::MAX_BYTES;
/// Presentation rows a version-5 registry may carry (the four calibrated bodies).
const PRESENTATION_BODIES: usize = 4;
/// Cache format version of an original-clip presentation of a calibrated
/// body (its own artifact, outside admission).
const PRESENTATION_VERSION: u32 = 5;
/// Presentation version whose armory holds the ranged routines (third
/// armory format, Stage S3l).
const RANGED_PRESENTATION_VERSION: u32 = 7;
/// Body cache version whose armory holds the ranged routines (third armory
/// format, Stage S3l). 5 and 7 stay presentation-only.
const RANGED_BODY_VERSION: u32 = 6;
/// Stage S3n: body cache and presentation versions whose armory caches the
/// clip commands (fourth armory format). 8 is a body, 9 a presentation.
const TIMED_BODY_VERSION: u32 = 8;
const TIMED_PRESENTATION_VERSION: u32 = 9;
/// Stage S3o: body cache and presentation versions whose armory caches the
/// body-state routines and overlays (fifth armory format). 10 is a body,
/// 11 a presentation.
const STAGED_BODY_VERSION: u32 = 10;
const STAGED_PRESENTATION_VERSION: u32 = 11;
/// Stage S3p: body cache and presentation versions whose armory caches the
/// standing emotes (sixth armory format). 12 is a body, 13 a presentation.
const EMOTE_BODY_VERSION: u32 = 12;
const EMOTE_PRESENTATION_VERSION: u32 = 13;
/// Stage S3q: body cache and presentation versions whose armory caches the
/// emote sounds (seventh armory format). 14 is a body, 15 a presentation.
const VOICED_BODY_VERSION: u32 = 14;
const VOICED_PRESENTATION_VERSION: u32 = 15;
/// Stage S3r: body cache and presentation versions whose armory caches the
/// routine emotes (eighth armory format). 16 is a body, 17 a presentation.
const ROUTINE_BODY_VERSION: u32 = 16;
const ROUTINE_PRESENTATION_VERSION: u32 = 17;
/// Stage S3s: body cache and presentation versions whose armory caches the
/// routine emotes' sounds and every routine kind (ninth armory format). 18
/// is a body, 19 a presentation.
const SOUNDED_BODY_VERSION: u32 = 18;
const SOUNDED_PRESENTATION_VERSION: u32 = 19;
/// Stage S3t: body cache and presentation versions whose armory holds
/// ATRAC3 emote waves decoded at bake by the external tool (tenth armory
/// format). 20 is a body, 21 a presentation.
const DECODED_BODY_VERSION: u32 = 20;
const DECODED_PRESENTATION_VERSION: u32 = 21;
/// Stage S3u: body cache and presentation versions whose armory caches the
/// job and gathering routines' effects (eleventh armory format). 22 is a
/// body, 23 a presentation.
const EFFECT_BODY_VERSION: u32 = 22;
const EFFECT_PRESENTATION_VERSION: u32 = 23;
/// Stage S3v: body cache and presentation versions whose armory runs the
/// job and gathering generators as particles (twelfth armory format). 24
/// is a body, 25 a presentation.
const PARTICLE_BODY_VERSION: u32 = 24;
const PARTICLE_PRESENTATION_VERSION: u32 = 25;
/// Stage S3w: body cache and presentation versions whose particles carry
/// morph meshes, actor-size factors and hand-offs (thirteenth armory
/// format). 26 is a body, 27 a presentation.
const MORPH_BODY_VERSION: u32 = 26;
const MORPH_PRESENTATION_VERSION: u32 = 27;
/// Body cache and presentation versions whose armory leads with the back
/// step's clips (`mvb0`/`mvb1`, `original_armory::BACK_TAGS`). 28 is a
/// body, 29 a presentation.
const BACK_BODY_VERSION: u32 = 28;
const BACK_PRESENTATION_VERSION: u32 = 29;
/// Body cache and presentation versions whose armory also holds the side
/// steps' clips (`mvl0`..`mvr1`, `original_armory::SIDE_TAGS`). 30 is a
/// body, 31 a presentation.
const SIDE_BODY_VERSION: u32 = 30;
const SIDE_PRESENTATION_VERSION: u32 = 31;
fn presentation_version(character: &AnimatedCharacter) -> u32 {
    if character.armory().is_some_and(|a| a.side_stepped()) {
        SIDE_PRESENTATION_VERSION
    } else if character.armory().is_some_and(|a| a.back_stepped()) {
        BACK_PRESENTATION_VERSION
    } else if character.armory().is_some_and(|a| a.morphed()) {
        MORPH_PRESENTATION_VERSION
    } else if character.armory().is_some_and(|a| a.particled()) {
        PARTICLE_PRESENTATION_VERSION
    } else if character.armory().is_some_and(|a| a.effected()) {
        EFFECT_PRESENTATION_VERSION
    } else if character.armory().is_some_and(|a| a.decoded()) {
        DECODED_PRESENTATION_VERSION
    } else if character.armory().is_some_and(|a| a.sounded()) {
        SOUNDED_PRESENTATION_VERSION
    } else if character.armory().is_some_and(|a| a.routed()) {
        ROUTINE_PRESENTATION_VERSION
    } else if character.armory().is_some_and(|a| a.voiced()) {
        VOICED_PRESENTATION_VERSION
    } else if character.armory().is_some_and(|a| a.emoting()) {
        EMOTE_PRESENTATION_VERSION
    } else if character.armory().is_some_and(|a| a.staged()) {
        STAGED_PRESENTATION_VERSION
    } else if character.armory().is_some_and(|a| a.timed()) {
        TIMED_PRESENTATION_VERSION
    } else if character.armory().is_some_and(|a| a.ranged_motion()) {
        RANGED_PRESENTATION_VERSION
    } else {
        PRESENTATION_VERSION
    }
}
const MAGIC: &[u8; 8] = b"FFXIAVTR";
type Result<T> = std::result::Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// Cache format version: 1 for the authored-calibration bodies (frozen), 2
/// for original-clip bodies, whose payload carries their gesture clips, and
/// 3 for original-clip bodies that also carry their armory (real weapon
/// models and battle banks), and 4 when that armory also holds ranged models
/// or shield movement clips (second armory format). Versions 2 and 3 stay
/// readable. Version 6 (Stage S3l) is version 4 plus the ranged routines
/// and their hook sounds (third armory format); version 8 (Stage S3n) adds
/// the clip commands (fourth armory format); version 10 (Stage S3o) the
/// body-state routines and overlays (fifth). Versions 5, 7, 9 and 11 are a
/// separate artifact, never a body cache: the original-clip presentation of
/// a calibrated body (`encode_presentation`).
fn cache_version(appearance: Appearance, armory: Option<&crate::original_armory::Armory>) -> u32 {
    match armory {
        _ if !appearance.requires_original_wardrobe() => 1,
        Some(a) if a.side_stepped() => SIDE_BODY_VERSION,
        Some(a) if a.back_stepped() => BACK_BODY_VERSION,
        Some(a) if a.morphed() => MORPH_BODY_VERSION,
        Some(a) if a.particled() => PARTICLE_BODY_VERSION,
        Some(a) if a.effected() => EFFECT_BODY_VERSION,
        Some(a) if a.decoded() => DECODED_BODY_VERSION,
        Some(a) if a.sounded() => SOUNDED_BODY_VERSION,
        Some(a) if a.routed() => ROUTINE_BODY_VERSION,
        Some(a) if a.voiced() => VOICED_BODY_VERSION,
        Some(a) if a.emoting() => EMOTE_BODY_VERSION,
        Some(a) if a.staged() => STAGED_BODY_VERSION,
        Some(a) if a.timed() => TIMED_BODY_VERSION,
        Some(a) if a.ranged_motion() => RANGED_BODY_VERSION,
        Some(a) if a.extended() => 4,
        Some(_) => 3,
        None => 2,
    }
}
fn accepted_version(appearance: Appearance, version: u32) -> bool {
    if appearance.requires_original_wardrobe() {
        (2..=4).contains(&version)
            || [
                RANGED_BODY_VERSION,
                TIMED_BODY_VERSION,
                STAGED_BODY_VERSION,
                EMOTE_BODY_VERSION,
                VOICED_BODY_VERSION,
                ROUTINE_BODY_VERSION,
                SOUNDED_BODY_VERSION,
                DECODED_BODY_VERSION,
                EFFECT_BODY_VERSION,
                PARTICLE_BODY_VERSION,
                MORPH_BODY_VERSION,
                BACK_BODY_VERSION,
                SIDE_BODY_VERSION,
            ]
            .contains(&version)
    } else {
        version == 1
    }
}

/// One compat line per body whose content differs from its committed key.
fn report_revised(what: &str, content: u64, key: u64) {
    eprintln!(
        "{}",
        formats::client_profile::compat_line(
            "body",
            what,
            formats::client_profile::CompatStatus::Resolved,
            &format!("content {content:016x} differs from the reference client's; kept under key {key:016x}"),
        )
    );
}

fn declared_ids(appearance: Appearance, assembly: u64, calibration: u64) -> Result<()> {
    if assembly_for(appearance) != Some(assembly)
        || calibration == 0
        || calibration != motion_identity(appearance)
    {
        return Err("Unknown declared avatar assembly/calibration".into());
    }
    Ok(())
}

fn checked_character(
    character: &AnimatedCharacter,
    appearance: Appearance,
) -> Result<AvatarDescriptor> {
    character.bind(BodyBinding::Appearance(appearance));
    let content = character.identity()?;
    let calibration = character.calibration_identity().map_err(err)?;
    if calibration != motion_identity(appearance)
        || character.is_original() != appearance.requires_original_wardrobe()
    {
        return Err("Avatar semantic calibration mismatch".into());
    }
    // An optional body carries its appearance's committed assembly: the key
    // saves and receipts name. A client that revised the body's files gives
    // other content under the same key (its integrity is the cache's own
    // checksum and canonical encoding).
    let assembly = match assembly_for(appearance) {
        None => content,
        Some(_) if character.alternate_surface.is_some() => {
            return Err("Unknown optional avatar assembly".into())
        }
        Some(key) => {
            if key != content {
                report_revised(&format!("{appearance:?}"), content, key);
            }
            key
        }
    };
    let body_states = checked_presentation(character, appearance)?;
    AvatarDescriptor::verified(
        appearance,
        assembly,
        calibration,
        if body_states {
            REQUIRED_FEATURES
        } else {
            LEGACY_MIN_FEATURES
        },
    )
}

/// Surface, clip and posed-mesh/hand validation of a body as `appearance`
/// draws it. Returns whether the body has its rest and downed states.
fn checked_presentation(character: &AnimatedCharacter, appearance: Appearance) -> Result<bool> {
    let surface = character
        .surface_for_head(if appearance == Appearance::Alternate {
            HumeHead::Alternate
        } else {
            HumeHead::Default
        })
        .map_err(err)?;
    if surface.vertices.is_empty()
        || surface.images.is_empty()
        || surface.images.iter().any(|i| {
            i.width == 0
                || i.height == 0
                || u64::from(i.width) * u64::from(i.height) * 4 != i.pixels.len() as u64
        })
        || surface.vertices.iter().any(|v| {
            !v.uv.iter().all(|x| x.is_finite())
                || !v.alpha_cutoff.is_finite()
                || !(0. ..=1.).contains(&v.alpha_cutoff)
                || !v.alpha_mode.valid()
                || v.layer as usize >= surface.images.len()
        })
    {
        return Err("Invalid avatar surface".into());
    }
    let body_states = character.has_body_states();
    if !appearance.is_legacy() && !body_states {
        return Err("Avatar missing body states".into());
    }
    let tags = [*b"idl0", *b"idl1", *b"wlk0", *b"wlk1", *b"run0", *b"run1"];
    for tag in tags.into_iter().chain(if body_states {
        vec![*b"si10", *b"si11", *b"ded0", *b"ded1"]
    } else {
        Vec::new()
    }) {
        if character.clips.iter().filter(|m| m.tag == tag).count() != 1 {
            return Err("Avatar missing or duplicate required clip".into());
        }
    }
    for state in [
        Locomotion::Idle,
        Locomotion::Walk,
        Locomotion::Run,
        Locomotion::Rest,
        Locomotion::Downed,
    ] {
        if !body_states && matches!(state, Locomotion::Rest | Locomotion::Downed) {
            continue;
        }
        let period = character.period(state).map_err(err)?;
        for frame in [0., 0.5, period * 0.5, period] {
            for gesture in [
                None,
                Some((Gesture::Wave, 0.5)),
                Some((Gesture::Bow, 0.5)),
                Some((Gesture::Strike, 0.5)),
            ] {
                let mesh = character
                    .mesh_with_gesture(state, frame, gesture)
                    .map_err(err)?;
                let hand = character
                    .hand_attachment(state, frame, gesture)
                    .map_err(err)?;
                if !hand.is_finite()
                    || mesh.vertices.len() != surface.vertices.len()
                    || mesh.indices.is_empty()
                    || !mesh.indices.len().is_multiple_of(3)
                    || mesh
                        .indices
                        .iter()
                        .any(|i| *i as usize >= mesh.vertices.len())
                    || mesh.vertices.iter().any(|v| {
                        !v.position
                            .iter()
                            .chain(&v.normal)
                            .chain(&v.color)
                            .all(|x| x.is_finite())
                            || !(0.999..=1.001).contains(&glam::Vec3::from_array(v.normal).length())
                    })
                {
                    return Err("Invalid avatar pose/surface/hand".into());
                }
            }
        }
    }
    Ok(body_states)
}

/// Exact identities of a calibrated body's presentation: the assembly it is
/// built over and its closed original-clip definition.
fn presentation_ids(body: BodyKey, assembly: u64, calibration: u64) -> Result<()> {
    if presentation_assembly(body) != Some(assembly)
        || calibration == 0
        || calibration != presentation_identity(body)
    {
        return Err("Unknown declared avatar presentation assembly/definition".into());
    }
    Ok(())
}

fn presentation_header(bytes: &[u8], extent: usize) -> Result<(BodyKey, u64, u64)> {
    if bytes.len() < HEADER
        || !(HEADER + 8..=MAX_CACHE_BYTES).contains(&extent)
        || &bytes[..8] != MAGIC
        || bytes[36..40] != [0; 4]
        || u32::from_le_bytes(bytes[32..36].try_into().unwrap()) as usize != extent - HEADER - 8
        || ![
            PRESENTATION_VERSION,
            RANGED_PRESENTATION_VERSION,
            TIMED_PRESENTATION_VERSION,
            STAGED_PRESENTATION_VERSION,
            EMOTE_PRESENTATION_VERSION,
            VOICED_PRESENTATION_VERSION,
            ROUTINE_PRESENTATION_VERSION,
            SOUNDED_PRESENTATION_VERSION,
            DECODED_PRESENTATION_VERSION,
            EFFECT_PRESENTATION_VERSION,
            PARTICLE_PRESENTATION_VERSION,
            MORPH_PRESENTATION_VERSION,
            BACK_PRESENTATION_VERSION,
            SIDE_PRESENTATION_VERSION,
        ]
        .contains(&u32::from_le_bytes(bytes[8..12].try_into().unwrap()))
        || u16::from_le_bytes(bytes[14..16].try_into().unwrap()) != HeadKey::Default as u16
    {
        return Err("Invalid avatar presentation header".into());
    }
    let body = BodyKey::decode(u16::from_le_bytes(bytes[12..14].try_into().unwrap()))?;
    let assembly = u64::from_le_bytes(bytes[16..24].try_into().unwrap());
    let calibration = u64::from_le_bytes(bytes[24..32].try_into().unwrap());
    presentation_ids(body, assembly, calibration)?;
    Ok((body, assembly, calibration))
}

/// Encode the original-clip presentation of a calibrated body. It carries
/// the body's own assembly (Hume male: its Default-head assembly), its closed
/// presentation definition and an armory; it never yields a descriptor.
pub fn encode_presentation(body: BodyKey, character: &AnimatedCharacter) -> Result<Vec<u8>> {
    let built = crate::original_presentation::built_on(body)?;
    character.bind(BodyBinding::Presentation(body));
    let content = character.identity()?;
    let assembly = presentation_assembly(body).ok_or("Unknown presentation body")?;
    if assembly != content {
        report_revised(&format!("{body:?} presentation"), content, assembly);
    }
    let calibration = character.calibration_identity().map_err(err)?;
    presentation_ids(body, assembly, calibration)?;
    if !character.is_original()
        || character.armory().is_none()
        || character.alternate_surface.is_some()
    {
        return Err("Avatar presentation must be an armed original-clip body".into());
    }
    checked_presentation(character, built)?;
    let payload = crate::bundle::encode_original_avatar_actor(character)?;
    let mut bytes = Vec::with_capacity(HEADER + payload.len() + 8);
    bytes.extend(MAGIC);
    bytes.extend(presentation_version(character).to_le_bytes());
    bytes.extend((body as u16).to_le_bytes());
    bytes.extend((HeadKey::Default as u16).to_le_bytes());
    bytes.extend(assembly.to_le_bytes());
    bytes.extend(calibration.to_le_bytes());
    bytes.extend((payload.len() as u32).to_le_bytes());
    bytes.extend([0; 4]);
    bytes.extend(payload);
    bytes.extend(world_core::area::fingerprint(&bytes).to_le_bytes());
    Ok(bytes)
}

/// Decode and fully re-prove a presentation cache (canonical bytes only).
pub fn decode_presentation(bytes: &[u8]) -> Result<(BodyKey, AnimatedCharacter)> {
    let (body, assembly, calibration) = presentation_header(bytes, bytes.len())?;
    if world_core::area::fingerprint(&bytes[..bytes.len() - 8])
        != u64::from_le_bytes(bytes[bytes.len() - 8..].try_into().unwrap())
    {
        return Err("Avatar presentation checksum mismatch".into());
    }
    let character = crate::bundle::decode_original_avatar_actor(&bytes[HEADER..bytes.len() - 8])?;
    character.bind(BodyBinding::Presentation(body));
    let _ = assembly; // the committed key (`presentation_ids`); content is checked by the checksum
    if character.calibration_identity().map_err(err)? != calibration {
        return Err("Avatar presentation decoded identity mismatch".into());
    }
    if encode_presentation(body, &character)? != bytes {
        return Err("Noncanonical avatar presentation cache".into());
    }
    Ok((body, character))
}

/// Registry key of a calibrated body's presentation row.
pub fn presentation_key(body: BodyKey) -> Option<&'static str> {
    Some(match body {
        BodyKey::HumeMale => "original-hume-male",
        BodyKey::HumeFemale => "original-hume-female",
        BodyKey::ElvaanMale => "original-elvaan-male",
        BodyKey::ElvaanFemale => "original-elvaan-female",
        _ => return None,
    })
}

fn header(bytes: &[u8], extent: usize) -> Result<(Appearance, u64, u64)> {
    if bytes.len() < HEADER
        || !(HEADER + 8..=MAX_CACHE_BYTES).contains(&extent)
        || &bytes[..8] != MAGIC
        || bytes[36..40] != [0; 4]
        || u32::from_le_bytes(bytes[32..36].try_into().unwrap()) as usize != extent - HEADER - 8
    {
        return Err("Invalid avatar header/extent/pair".into());
    }
    let appearance = AppearancePair::decode(
        u16::from_le_bytes(bytes[12..14].try_into().unwrap()),
        u16::from_le_bytes(bytes[14..16].try_into().unwrap()),
    )?
    .appearance()?;
    let version = u32::from_le_bytes(bytes[8..12].try_into().unwrap());
    if !accepted_version(appearance, version) {
        return Err("Invalid avatar header/extent/pair".into());
    }
    let assembly = u64::from_le_bytes(bytes[16..24].try_into().unwrap());
    let calibration = u64::from_le_bytes(bytes[24..32].try_into().unwrap());
    declared_ids(appearance, assembly, calibration)?;
    Ok((appearance, assembly, calibration))
}

pub fn encode(character: &AnimatedCharacter) -> Result<Vec<u8>> {
    encode_for(Appearance::HumeFemale, character)
}

pub fn encode_for(appearance: Appearance, character: &AnimatedCharacter) -> Result<Vec<u8>> {
    if appearance.is_legacy() {
        return Err("Legacy avatars belong to their world bundle".into());
    }
    let descriptor = checked_character(character, appearance)?;
    let payload = if character.is_original() {
        crate::bundle::encode_original_avatar_actor(character)?
    } else {
        crate::bundle::encode_avatar_actor(character)?
    };
    let mut bytes = Vec::with_capacity(HEADER + payload.len() + 8);
    bytes.extend(MAGIC);
    bytes.extend(cache_version(appearance, character.armory()).to_le_bytes());
    bytes.extend((appearance.pair().body as u16).to_le_bytes());
    bytes.extend((appearance.pair().head as u16).to_le_bytes());
    bytes.extend(descriptor.assembly().to_le_bytes());
    bytes.extend(descriptor.calibration().to_le_bytes());
    bytes.extend((payload.len() as u32).to_le_bytes());
    bytes.extend([0; 4]);
    bytes.extend(payload);
    bytes.extend(world_core::area::fingerprint(&bytes).to_le_bytes());
    Ok(bytes)
}

pub fn decode(bytes: &[u8]) -> Result<AnimatedCharacter> {
    let (appearance, assembly, calibration) = header(bytes, bytes.len())?;
    if world_core::area::fingerprint(&bytes[..bytes.len() - 8])
        != u64::from_le_bytes(bytes[bytes.len() - 8..].try_into().unwrap())
    {
        return Err("Avatar checksum mismatch".into());
    }
    let payload = &bytes[HEADER..bytes.len() - 8];
    let character = if appearance.requires_original_wardrobe() {
        crate::bundle::decode_original_avatar_actor(payload)?
    } else {
        crate::bundle::decode_avatar_actor(payload)?
    };
    character.bind(BodyBinding::Appearance(appearance));
    let _ = assembly; // the committed key (`declared_ids`); content is checked by the checksum
    if character.calibration_identity().map_err(err)? != calibration {
        return Err("Avatar decoded identity mismatch".into());
    }
    if encode_for(appearance, &character)? != bytes {
        return Err("Noncanonical avatar cache".into());
    }
    Ok(character)
}

/// Reject symlinks in every component, including ancestors of an absolute path.
fn ordinary_path(path: &Path) -> Result<PathBuf> {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().map_err(err)?.join(path)
    };
    let mut walked = PathBuf::new();
    for part in absolute.components() {
        match crate::local_path::part(&part) {
            crate::local_path::Part::Refuse => return Err("Unsafe avatar path".into()),
            crate::local_path::Part::Drive => {
                walked.push(part);
                continue;
            }
            crate::local_path::Part::Inspect => {}
        }
        walked.push(part);
        if fs::symlink_metadata(&walked)
            .map_err(err)?
            .file_type()
            .is_symlink()
        {
            return Err("Avatar symlink path refused".into());
        }
    }
    let canonical = absolute.canonicalize().map_err(err)?;
    if !fs::metadata(&canonical).map_err(err)?.is_file() {
        return Err("Avatar path is not a regular file".into());
    }
    Ok(canonical)
}

fn open_ordinary(path: &Path, limit: usize) -> Result<(fs::File, usize)> {
    let path = ordinary_path(path)?;
    let before = fs::metadata(&path).map_err(err)?;
    if before.len() > limit as u64 {
        return Err("Avatar file exceeds bound".into());
    }
    let file = fs::File::open(&path).map_err(err)?;
    let after = file.metadata().map_err(err)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if (before.dev(), before.ino()) != (after.dev(), after.ino()) {
            return Err("Avatar file changed during open".into());
        }
    }
    #[cfg(target_os = "linux")]
    {
        use std::os::fd::AsRawFd;
        if fs::read_link(format!("/proc/self/fd/{}", file.as_raw_fd())).map_err(err)? != path {
            return Err("Avatar descriptor path changed".into());
        }
    }
    if !after.is_file() || after.len() != before.len() || ordinary_path(&path)? != path {
        return Err("Avatar file changed during open".into());
    }
    Ok((file, after.len() as usize))
}

fn read_small(path: &Path, limit: usize) -> Result<Vec<u8>> {
    let (file, len) = open_ordinary(path, limit)?;
    let before = file.metadata().map_err(err)?;
    let mut bytes = Vec::with_capacity(len + 1);
    (&file)
        .take(len as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(err)?;
    let after = file.metadata().map_err(err)?;
    if bytes.len() != len
        || before.len() != after.len()
        || before.modified().map_err(err)? != after.modified().map_err(err)?
    {
        return Err("Avatar file changed extent/content".into());
    }
    let current = ordinary_path(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let current = fs::metadata(current).map_err(err)?;
        if (current.dev(), current.ino()) != (after.dev(), after.ino()) {
            return Err("Avatar path changed during read".into());
        }
    }
    #[cfg(not(unix))]
    let _ = current;
    Ok(bytes)
}

struct Entry {
    appearance: Appearance,
    path: PathBuf,
    extent: usize,
    assembly: u64,
    calibration: u64,
}
/// A version-4 head row: one race's sixteen creation heads.
struct HeadEntry {
    body: BodyKey,
    path: PathBuf,
    extent: usize,
    identity: u64,
}
/// A version-5 presentation row: one calibrated body's original-clip
/// presentation.
struct PresentationEntry {
    body: BodyKey,
    path: PathBuf,
    extent: usize,
    assembly: u64,
    calibration: u64,
}
/// A version-6 wardrobe row (Gate S4a): one body's item-table models.
struct WardrobeEntry {
    body: BodyKey,
    path: PathBuf,
    extent: usize,
    identity: u64,
}
struct Entries {
    version: u8,
    rows: Vec<Entry>,
    heads: Vec<HeadEntry>,
    wardrobes: Vec<WardrobeEntry>,
    presentations: Vec<PresentationEntry>,
    manifest_identity: u64,
}
/// Registry key of a body's wardrobe row (version 6, Gate S4a).
pub fn wardrobe_key(body: BodyKey) -> &'static str {
    match body {
        BodyKey::HumeMale => "wardrobe-hume-male",
        BodyKey::HumeFemale => "wardrobe-hume-female",
        BodyKey::ElvaanMale => "wardrobe-elvaan-male",
        BodyKey::ElvaanFemale => "wardrobe-elvaan-female",
        BodyKey::TarutaruMale => "wardrobe-tarutaru-male",
        BodyKey::TarutaruFemale => "wardrobe-tarutaru-female",
        BodyKey::Mithra => "wardrobe-mithra",
        BodyKey::Galka => "wardrobe-galka",
    }
}
/// Registry key of a body's head row.
pub fn heads_key(body: BodyKey) -> &'static str {
    match body {
        BodyKey::HumeMale => "heads-hume-male",
        BodyKey::HumeFemale => "heads-hume-female",
        BodyKey::ElvaanMale => "heads-elvaan-male",
        BodyKey::ElvaanFemale => "heads-elvaan-female",
        BodyKey::TarutaruMale => "heads-tarutaru-male",
        BodyKey::TarutaruFemale => "heads-tarutaru-female",
        BodyKey::Mithra => "heads-mithra",
        BodyKey::Galka => "heads-galka",
    }
}

fn registry_entries(path: &Path) -> Result<Entries> {
    registry_entries_with(path, false)
}

/// `skip_wardrobes`: a version-6 registry's wardrobe rows are passed over
/// unchecked (rebaking wardrobes bound to an earlier item table).
fn registry_entries_with(path: &Path, skip_wardrobes: bool) -> Result<Entries> {
    let path = ordinary_path(path)?;
    let bytes = read_small(&path, MAX_REGISTRY_BYTES)?;
    if !bytes.is_ascii() {
        return Err("Avatar registry must be ASCII".into());
    }
    let text = std::str::from_utf8(&bytes).map_err(err)?;
    let (version, rest) = if let Some(rest) = text.strip_prefix("FFXI_AVATARS_V1\n") {
        (1, rest)
    } else if let Some(rest) = text.strip_prefix("FFXI_AVATARS_V2\n") {
        (2, rest)
    } else if let Some(rest) = text.strip_prefix("FFXI_AVATARS_V3\n") {
        (3, rest)
    } else if let Some(rest) = text.strip_prefix("FFXI_AVATARS_V4\n") {
        (4, rest)
    } else if let Some(rest) = text.strip_prefix("FFXI_AVATARS_V5\n") {
        (5, rest)
    } else if let Some(rest) = text.strip_prefix("FFXI_AVATARS_V6\n") {
        (6, rest)
    } else {
        return Err("Unknown avatar registry".into());
    };
    let rows = rest
        .strip_suffix('\n')
        .ok_or("Noncanonical avatar registry")?;
    let bound = match version {
        1 => 1,
        2 => 3,
        3 => 7,
        4 => 7 + BodyKey::ALL.len(),
        5 => 7 + PRESENTATION_BODIES + BodyKey::ALL.len(),
        _ => 7 + PRESENTATION_BODIES + 2 * BodyKey::ALL.len(),
    };
    if rows.is_empty() || rows.split('\n').count() > bound {
        return Err("Avatar registry has an unsupported row count".into());
    }
    let parent = path.parent().ok_or("Missing avatar registry directory")?;
    let mut entries: Vec<Entry> = Vec::new();
    let mut heads: Vec<HeadEntry> = Vec::new();
    let mut presentations: Vec<PresentationEntry> = Vec::new();
    let mut wardrobes: Vec<WardrobeEntry> = Vec::new();
    let mut total = 0usize;
    let mut paths: Vec<PathBuf> = Vec::new();
    for row in rows.split('\n') {
        let cells: Vec<_> = row.split('\t').collect();
        if cells.len() != 4 || row.contains('\r') {
            return Err("Noncanonical avatar registry row".into());
        }
        let wardrobe_body = (version >= 6)
            .then(|| {
                BodyKey::ALL
                    .into_iter()
                    .find(|b| wardrobe_key(*b) == cells[0])
            })
            .flatten();
        if skip_wardrobes && wardrobe_body.is_some() {
            continue;
        }
        if let Some(body) = wardrobe_body {
            if wardrobes
                .last()
                .is_some_and(|w| w.body as u16 >= body as u16)
            {
                return Err("Unsorted or duplicate avatar wardrobe key".into());
            }
        } else if !wardrobes.is_empty() {
            return Err("Avatar registry wardrobe rows follow the heads".into());
        }
        let head_body = (version >= 4)
            .then(|| BodyKey::ALL.into_iter().find(|b| heads_key(*b) == cells[0]))
            .flatten();
        let presented = (version >= 5)
            .then(|| {
                BodyKey::ALL
                    .into_iter()
                    .find(|b| presentation_key(*b) == Some(cells[0]))
            })
            .flatten();
        if head_body.is_none() && wardrobe_body.is_none() && !heads.is_empty() {
            return Err("Avatar registry head rows follow the bodies".into());
        }
        if head_body.is_none()
            && presented.is_none()
            && wardrobe_body.is_none()
            && !presentations.is_empty()
        {
            return Err("Avatar registry presentation rows follow the bodies".into());
        }
        if let Some(body) = presented {
            if presentations
                .last()
                .is_some_and(|p| p.body as u16 >= body as u16)
            {
                return Err("Unsorted or duplicate avatar presentation key".into());
            }
        }
        let appearance = match cells[0] {
            _ if head_body.is_some() || presented.is_some() || wardrobe_body.is_some() => {
                Appearance::Default
            }
            "hume-female" => Appearance::HumeFemale,
            "elvaan-male" if version >= 2 => Appearance::ElvaanMale,
            "elvaan-female" if version >= 2 => Appearance::ElvaanFemale,
            "tarutaru-male" if version >= 3 => Appearance::TarutaruMale,
            "tarutaru-female" if version >= 3 => Appearance::TarutaruFemale,
            "mithra" if version >= 3 => Appearance::Mithra,
            "galka" if version >= 3 => Appearance::Galka,
            _ => return Err("Unknown closed avatar registry key".into()),
        };
        if head_body.is_none()
            && presented.is_none()
            && wardrobe_body.is_none()
            && entries.last().is_some_and(|e| e.appearance >= appearance)
        {
            return Err("Unsorted or duplicate avatar registry key".into());
        }
        if let Some(body) = head_body {
            if heads.last().is_some_and(|h| h.body as u16 >= body as u16) {
                return Err("Unsorted or duplicate avatar head key".into());
            }
        }
        let relative = Path::new(cells[1]);
        if cells[1].is_empty()
            || cells[1].bytes().any(|b| b.is_ascii_control() || b == b'\\')
            || cells[1]
                .split('/')
                .any(|s| s.is_empty() || s == "." || s == "..")
            || relative.is_absolute()
            || relative
                .components()
                .any(|c| !matches!(c, Component::Normal(_)))
        {
            return Err("Unsafe avatar registry reference".into());
        }
        let number = |s: &str| -> Result<u64> {
            if s.len() != 16
                || !s
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            {
                return Err("Noncanonical avatar registry identity".into());
            }
            u64::from_str_radix(s, 16).map_err(err)
        };
        let assembly = number(cells[2])?;
        let calibration = number(cells[3])?;
        if wardrobe_body.is_some() {
            if calibration != crate::original_outfit::rules_identity() || assembly == 0 {
                return Err("Unknown declared avatar wardrobe rules/identity".into());
            }
        } else if head_body.is_some() {
            if calibration != crate::original_heads::rules_identity() || assembly == 0 {
                return Err("Unknown declared avatar head rules/identity".into());
            }
        } else if let Some(body) = presented {
            presentation_ids(body, assembly, calibration)?;
        } else {
            declared_ids(appearance, assembly, calibration)?;
        }
        let cache = ordinary_path(&parent.join(relative))?;
        if !cache.starts_with(parent) {
            return Err("Avatar reference escaped registry directory".into());
        }
        if paths.contains(&cache) {
            return Err("Duplicate avatar registry cache path".into());
        }
        paths.push(cache.clone());
        let limit = if wardrobe_body.is_some() {
            crate::original_outfit::MAX_BYTES
        } else if head_body.is_some() {
            crate::original_heads::MAX_BYTES
        } else {
            MAX_CACHE_BYTES
        };
        let (_, extent) = open_ordinary(&cache, limit)?;
        total = total
            .checked_add(extent)
            .ok_or("Avatar registry aggregate overflow")?;
        if total > MAX_REGISTRY_CACHE_BYTES {
            return Err("Avatar registry aggregate exceeds bound".into());
        }
        if let Some(body) = wardrobe_body {
            wardrobes.push(WardrobeEntry {
                body,
                path: cache,
                extent,
                identity: assembly,
            });
            continue;
        }
        if let Some(body) = head_body {
            heads.push(HeadEntry {
                body,
                path: cache,
                extent,
                identity: assembly,
            });
            continue;
        }
        if let Some(body) = presented {
            presentations.push(PresentationEntry {
                body,
                path: cache,
                extent,
                assembly,
                calibration,
            });
            continue;
        }
        entries.push(Entry {
            appearance,
            path: cache,
            extent,
            assembly,
            calibration,
        });
    }
    if entries.is_empty() {
        return Err("Avatar registry has no body rows".into());
    }
    // A calibrated optional body's presentation needs that body's row.
    for p in &presentations {
        if p.body != BodyKey::HumeMale
            && !entries
                .iter()
                .any(|e| e.appearance.body() == p.body && !e.appearance.is_legacy())
        {
            return Err("Avatar presentation without its registered body".into());
        }
    }
    // A wardrobe needs its body's original-clip row or presentation.
    for w in &wardrobes {
        let original = entries
            .iter()
            .any(|e| e.appearance.body() == w.body && !e.appearance.is_legacy());
        if !original && !presentations.iter().any(|p| p.body == w.body) {
            return Err("Avatar wardrobe without its registered body".into());
        }
    }
    Ok(Entries {
        version,
        rows: entries,
        heads,
        wardrobes,
        presentations,
        manifest_identity: world_core::area::fingerprint(&bytes),
    })
}

/// Header/path/declared-ID checks only: no payload, rig, font or capability decode.
pub fn check_metadata(path: &Path) -> Result<()> {
    let entries = registry_entries(path)?;
    for entry in entries.rows {
        let (mut file, extent) = open_ordinary(&entry.path, MAX_CACHE_BYTES)?;
        let mut bytes = [0u8; HEADER];
        file.read_exact(&mut bytes).map_err(err)?;
        if extent != entry.extent
            || header(&bytes, extent)? != (entry.appearance, entry.assembly, entry.calibration)
        {
            return Err("Avatar registry/cache header identity mismatch".into());
        }
    }
    for entry in entries.presentations {
        let (mut file, extent) = open_ordinary(&entry.path, MAX_CACHE_BYTES)?;
        let mut bytes = [0u8; HEADER];
        file.read_exact(&mut bytes).map_err(err)?;
        if extent != entry.extent
            || presentation_header(&bytes, extent)?
                != (entry.body, entry.assembly, entry.calibration)
        {
            return Err("Avatar registry/presentation header identity mismatch".into());
        }
    }
    for entry in entries.wardrobes {
        let (mut file, extent) = open_ordinary(&entry.path, crate::original_outfit::MAX_BYTES)?;
        let mut bytes = [0u8; 32];
        file.read_exact(&mut bytes).map_err(err)?;
        if extent != entry.extent || crate::original_outfit::Wardrobe::header(&bytes)? != entry.body
        {
            return Err("Avatar registry/wardrobe cache header mismatch".into());
        }
    }
    for entry in entries.heads {
        let (mut file, extent) = open_ordinary(&entry.path, crate::original_heads::MAX_BYTES)?;
        let mut bytes = [0u8; 24];
        file.read_exact(&mut bytes).map_err(err)?;
        if extent != entry.extent || crate::original_heads::HeadSet::header(&bytes)? != entry.body {
            return Err("Avatar registry/head cache header mismatch".into());
        }
    }
    Ok(())
}

struct ProvenEntry {
    character: Arc<AnimatedCharacter>,
    descriptor: AvatarDescriptor,
    bytes: Vec<u8>,
}
#[derive(Default)]
pub struct Registry {
    entries: Vec<ProvenEntry>,
    heads: Vec<Arc<crate::original_heads::HeadSet>>,
    /// Original-clip presentations of calibrated bodies, with their bytes.
    presentations: Vec<(BodyKey, Arc<AnimatedCharacter>, Vec<u8>)>,
    /// Gate S4a: the bodies' item-table wardrobes (version 6).
    wardrobes: Vec<Arc<crate::original_outfit::Wardrobe>>,
    identity: u64,
    /// re689: the face clips beside the registry, if any.
    faces: Option<Arc<crate::original_face::FaceBank>>,
}

impl Registry {
    pub fn read(path: &Path) -> Result<Self> {
        Self::read_with(path, false)
    }
    /// Gate S4c rebake only: a registry with its bodies, presentations and
    /// heads fully proven but its wardrobe rows (bound to an earlier item
    /// table) passed over. Never used to present a registry in play.
    pub fn read_without_wardrobes(path: &Path) -> Result<Self> {
        Self::read_with(path, true)
    }
    fn read_with(path: &Path, skip_wardrobes: bool) -> Result<Self> {
        let entries = registry_entries_with(path, skip_wardrobes)?;
        let mut identity = match entries.version {
            1 => b"own-validated-avatar-registry-v1".to_vec(),
            2 => b"own-validated-avatar-registry-v2".to_vec(),
            3 => b"own-validated-avatar-registry-v3".to_vec(),
            4 => b"own-validated-avatar-registry-v4".to_vec(),
            5 => b"own-validated-avatar-registry-v5".to_vec(),
            _ => b"own-validated-avatar-registry-v6".to_vec(),
        };
        identity.extend(entries.manifest_identity.to_le_bytes());
        let mut proven = Vec::new();
        for entry in &entries.rows {
            let bytes = read_small(&entry.path, MAX_CACHE_BYTES)?;
            if bytes.len() != entry.extent
                || header(&bytes, bytes.len())?
                    != (entry.appearance, entry.assembly, entry.calibration)
            {
                return Err("Avatar registry/cache identity mismatch".into());
            }
            let character = decode(&bytes)?;
            // decode performed the complete canonical encode/pose/surface/hand
            // gate. Retain its closed proof without posing the same actor again.
            let descriptor = AvatarDescriptor::verified(
                entry.appearance,
                entry.assembly,
                entry.calibration,
                REQUIRED_FEATURES,
            )?;
            identity.extend(&bytes);
            proven.push(ProvenEntry {
                character: Arc::new(character),
                descriptor,
                bytes,
            });
        }
        let mut presentations = Vec::new();
        for entry in &entries.presentations {
            let bytes = read_small(&entry.path, MAX_CACHE_BYTES)?;
            if bytes.len() != entry.extent
                || presentation_header(&bytes, bytes.len())?
                    != (entry.body, entry.assembly, entry.calibration)
            {
                return Err("Avatar registry/presentation identity mismatch".into());
            }
            let (body, character) = decode_presentation(&bytes)?;
            // The same assembly as the frozen cache it presents (identity
            // binds skeleton, parts, clips and images).
            if let Some(proven) = proven
                .iter()
                .find(|p| p.descriptor.appearance().body() == body)
            {
                if proven.character.identity()? != character.identity()? {
                    return Err("Avatar presentation differs from its body".into());
                }
            }
            identity.extend(&bytes);
            presentations.push((body, Arc::new(character), bytes));
        }
        let mut heads = Vec::new();
        for entry in &entries.heads {
            let bytes = read_small(&entry.path, crate::original_heads::MAX_BYTES)?;
            if bytes.len() != entry.extent
                || world_core::area::fingerprint(&bytes) != entry.identity
            {
                return Err("Avatar registry/head cache identity mismatch".into());
            }
            let set = crate::original_heads::HeadSet::decode(&bytes)?;
            if set.body() != entry.body {
                return Err("Avatar head cache body mismatch".into());
            }
            // Every registered body of this race must carry the head its
            // implied look names, so a swap only ever replaces that head.
            for proven in &proven {
                let appearance = proven.descriptor.appearance();
                if appearance.body() == entry.body {
                    set.present(
                        &proven.character,
                        appearance.implied_look(),
                        appearance.implied_look(),
                    )
                    .map_err(err)?;
                }
            }
            for (body, character, _) in &presentations {
                if *body == entry.body {
                    let built = crate::original_presentation::built_on(*body)?;
                    set.present(character, built.implied_look(), built.implied_look())
                        .map_err(err)?;
                }
            }
            identity.extend(&bytes);
            heads.push(Arc::new(set));
        }
        let mut wardrobes = Vec::new();
        for entry in &entries.wardrobes {
            let bytes = read_small(&entry.path, crate::original_outfit::MAX_BYTES)?;
            if bytes.len() != entry.extent
                || world_core::area::fingerprint(&bytes) != entry.identity
            {
                return Err("Avatar registry/wardrobe cache identity mismatch".into());
            }
            let character = proven
                .iter()
                .find(|p| {
                    let a = p.descriptor.appearance();
                    a.body() == entry.body && !a.is_legacy() && p.character.is_original()
                })
                .map(|p| Arc::clone(&p.character))
                .or_else(|| {
                    presentations
                        .iter()
                        .find(|(b, _, _)| *b == entry.body)
                        .map(|(_, c, _)| Arc::clone(c))
                })
                .ok_or("Avatar wardrobe without its original-clip body")?;
            let wardrobe =
                crate::original_outfit::Wardrobe::decode(&bytes, character.skeleton.bones.len())?;
            if wardrobe.body() != entry.body {
                return Err("Avatar wardrobe cache body mismatch".into());
            }
            identity.extend(&bytes);
            wardrobes.push(Arc::new(wardrobe));
        }
        // re689: the face clips beside the registry (not a row: the
        // registry's identity and rows are unchanged by them).
        let faces = crate::original_face::FaceBank::beside(&ordinary_path(path)?)?.map(Arc::new);
        // No partially decoded registry/capabilities escapes on any row failure.
        Ok(Self {
            entries: proven,
            heads,
            presentations,
            wardrobes,
            identity: world_core::area::fingerprint(&identity),
            faces,
        })
    }
    /// re689: every race's face clips, when the registry's directory
    /// carries [`crate::original_face::FILE_NAME`].
    pub fn faces(&self) -> Option<&crate::original_face::FaceBank> {
        self.faces.as_deref()
    }
    /// re689: this registry with other face clips (`None` drops them).
    pub fn with_faces(mut self, faces: Option<crate::original_face::FaceBank>) -> Self {
        self.faces = faces.map(Arc::new);
        self
    }
    /// re689: every registered body (its cache, then its presentation),
    /// with whether its skeleton is its race's face skeleton in `faces`.
    pub fn face_bindings(&self, faces: &crate::original_face::FaceBank) -> Vec<(BodyKey, bool)> {
        let bound = |body: BodyKey, character: &AnimatedCharacter| {
            (
                body,
                faces
                    .race(crate::original_face::FaceBank::body_race(body))
                    .is_some_and(|face| character.has_skeleton(&face.skeleton)),
            )
        };
        self.entries
            .iter()
            .map(|e| bound(e.descriptor.appearance().body(), &e.character))
            .chain(self.presentations.iter().map(|(b, c, _)| bound(*b, c)))
            .collect()
    }
    /// The creation heads of a body, when the registry carries them.
    pub fn heads(&self, body: BodyKey) -> Option<&crate::original_heads::HeadSet> {
        self.heads
            .iter()
            .find(|h| h.body() == body)
            .map(|h| h.as_ref())
    }
    /// Bodies whose sixteen creation heads are available.
    pub fn head_bodies(&self) -> Vec<BodyKey> {
        self.heads.iter().map(|h| h.body()).collect()
    }
    /// Whether a look can be presented on this appearance's body: its own
    /// head always, any other head when the race's heads are registered.
    pub fn supports_look(&self, appearance: Appearance, look: Look) -> bool {
        look.same_head(appearance.implied_look()) || self.heads(appearance.body()).is_some()
    }
    /// `base` (this appearance's body as loaded) wearing the look's head.
    /// The frozen Hume male body is built on the Default head; its Alternate
    /// head is a surface of that body, never a part swap.
    pub fn present(
        &self,
        base: &AnimatedCharacter,
        appearance: Appearance,
        look: Look,
    ) -> Result<AnimatedCharacter> {
        let built = if appearance.is_legacy() {
            Appearance::Default
        } else {
            appearance
        };
        self.heads(appearance.body())
            .ok_or("This character's face is unavailable in this bundle.")?
            .present(base, built.implied_look(), look)
            .map_err(err)
    }
    pub fn identity(&self) -> u64 {
        self.identity
    }
    /// Gate S4a: a body's item-table wardrobe, when this registry carries one.
    pub fn wardrobe(&self, body: BodyKey) -> Option<Arc<crate::original_outfit::Wardrobe>> {
        self.wardrobes
            .iter()
            .find(|w| w.body() == body)
            .map(Arc::clone)
    }
    /// Bodies with a registered wardrobe.
    pub fn wardrobe_bodies(&self) -> Vec<BodyKey> {
        self.wardrobes.iter().map(|w| w.body()).collect()
    }
    /// The original-clip presentation of a calibrated body, when this
    /// registry carries one. It changes only how the admitted body is drawn;
    /// descriptors and capabilities are those of the frozen body.
    pub fn presentation(&self, body: BodyKey) -> Option<Arc<AnimatedCharacter>> {
        self.presentations
            .iter()
            .find(|(b, _, _)| *b == body)
            .map(|(_, c, _)| Arc::clone(c))
    }
    /// Immutable validated presentation bytes, for byte-exact copying.
    pub fn presentation_bytes(&self, body: BodyKey) -> Option<&[u8]> {
        self.presentations
            .iter()
            .find(|(b, _, _)| *b == body)
            .map(|(_, _, bytes)| bytes.as_slice())
    }
    /// Bodies with a registered presentation.
    pub fn presentation_bodies(&self) -> Vec<BodyKey> {
        self.presentations.iter().map(|(b, _, _)| *b).collect()
    }
    fn entry(&self, appearance: Appearance) -> Result<&ProvenEntry> {
        if appearance.is_legacy() {
            return Err("Legacy avatars belong to their world bundle".into());
        }
        self.entries
            .iter()
            .find(|e| e.descriptor.appearance() == appearance)
            .ok_or("Avatar body unavailable".into())
    }
    /// Immutable validated bytes, retained for byte-exact exclusive artifact copying.
    pub fn cache_bytes(&self, appearance: Appearance) -> Result<&[u8]> {
        Ok(&self.entry(appearance)?.bytes)
    }
    pub fn character(&self, appearance: Appearance) -> Result<Arc<AnimatedCharacter>> {
        Ok(Arc::clone(&self.entry(appearance)?.character))
    }
    pub fn descriptors(&self, legacy: &AnimatedCharacter) -> Result<Vec<AvatarDescriptor>> {
        let mut descriptors = vec![checked_character(legacy, Appearance::Default)?];
        if legacy.supports_head(HumeHead::Alternate) {
            descriptors.push(checked_character(legacy, Appearance::Alternate)?);
        }
        // Optional descriptors were proved against the immutable Arc and bytes at
        // read time. Reusing them avoids reposing the same three actors per area.
        descriptors.extend(self.entries.iter().map(|e| e.descriptor));
        Ok(descriptors)
    }
    pub fn capabilities(
        &self,
        scene: u64,
        legacy: &AnimatedCharacter,
    ) -> Result<PresentationCapabilities> {
        PresentationCapabilities::new(scene, self.descriptors(legacy)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use world_core::appearance::{calibration_identity, HUME_FEMALE_ASSEMBLY};
    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Self {
            static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            // Canonicalize the OS temp base: on macOS /var is a symlink, which
            // the symlink-refusing source checks under test would reject.
            let path = std::env::temp_dir().canonicalize().unwrap().join(format!(
                "ffxi-avatar-{}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos(),
                NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn declared_cache() -> Vec<u8> {
        declared_cache_for(Appearance::HumeFemale)
    }
    #[test]
    fn v64_original_identities_cannot_use_legacy_avatar_cache_headers() {
        for a in crate::original_avatar::BODIES {
            // A version-1 (authored calibration) header never admits them.
            let mut legacy = declared_cache_for(a);
            legacy[8..12].copy_from_slice(&1u32.to_le_bytes());
            assert!(header(&legacy, legacy.len()).is_err());
            assert!(decode(&legacy).is_err());
            let mut zero = declared_cache_for(a);
            zero[24..32].copy_from_slice(&calibration_identity(a).to_le_bytes());
            assert!(header(&zero, zero.len()).is_err());
            assert!(declared_ids(a, assembly_for(a).unwrap(), 0).is_err());
            // The version-2 header with the exact original definition parses,
            // but its declaration alone proves nothing.
            let valid = declared_cache_for(a);
            assert_eq!(
                header(&valid, valid.len()).unwrap(),
                (a, assembly_for(a).unwrap(), motion_identity(a))
            );
            assert!(decode(&valid).is_err());
            // Versions 3, 4, 6, 8, 10, 12, 14, 16 and 18 (with armory) parse the
            // same way; the presentation versions 5, 7, ..., 19 never do.
            let mut armed = declared_cache_for(a);
            for version in [3u32, 4, 6, 8, 10, 12, 14, 16, 18] {
                armed[8..12].copy_from_slice(&version.to_le_bytes());
                assert!(header(&armed, armed.len()).is_ok());
                assert!(decode(&armed).is_err());
            }
            for version in [5u32, 7, 9, 11, 13, 15, 17, 19] {
                armed[8..12].copy_from_slice(&version.to_le_bytes());
                assert!(header(&armed, armed.len()).is_err());
            }
        }
        for a in OPTIONAL {
            for version in [2u32, 3, 4, 6, 8, 10, 12, 14, 16, 18] {
                let mut bad = declared_cache_for(a);
                bad[8..12].copy_from_slice(&version.to_le_bytes());
                assert!(header(&bad, bad.len()).is_err());
            }
        }
    }
    fn declared_cache_for(appearance: Appearance) -> Vec<u8> {
        let mut bytes = MAGIC.to_vec();
        bytes.extend(cache_version(appearance, None).to_le_bytes());
        bytes.extend((appearance.pair().body as u16).to_le_bytes());
        bytes.extend((appearance.pair().head as u16).to_le_bytes());
        bytes.extend(assembly_for(appearance).unwrap().to_le_bytes());
        bytes.extend(motion_identity(appearance).to_le_bytes());
        bytes.extend([0; 8]);
        bytes.extend([0; 8]);
        bytes
    }
    fn key(appearance: Appearance) -> &'static str {
        match appearance {
            Appearance::HumeFemale => "hume-female",
            Appearance::ElvaanMale => "elvaan-male",
            Appearance::ElvaanFemale => "elvaan-female",
            Appearance::TarutaruMale => "tarutaru-male",
            Appearance::TarutaruFemale => "tarutaru-female",
            Appearance::Mithra => "mithra",
            Appearance::Galka => "galka",
            _ => unreachable!(),
        }
    }
    fn v3(rows: &[Appearance]) -> String {
        let mut text = "FFXI_AVATARS_V3\n".to_owned();
        for a in rows {
            text.push_str(&format!(
                "{}\t{}.avatar\t{:016x}\t{:016x}\n",
                key(*a),
                key(*a),
                assembly_for(*a).unwrap(),
                motion_identity(*a)
            ));
        }
        text
    }
    #[test]
    fn avatar_v3_registry_admits_seven_closed_rows_and_keeps_v2_closed() {
        let temp = Temp::new();
        let path = temp.0.join("avatars.registry");
        let all: Vec<_> = OPTIONAL
            .into_iter()
            .chain(crate::original_avatar::BODIES)
            .collect();
        for a in &all {
            fs::write(
                temp.0.join(format!("{}.avatar", key(*a))),
                declared_cache_for(*a),
            )
            .unwrap();
        }
        fs::write(&path, v3(&all)).unwrap();
        check_metadata(&path).unwrap();
        assert!(
            Registry::read(&path).is_err(),
            "metadata is not a payload proof"
        );
        fs::write(&path, v3(&all[3..])).unwrap();
        check_metadata(&path).unwrap();
        for bad in [
            v3(&all).replacen("FFXI_AVATARS_V3", "FFXI_AVATARS_V2", 1),
            v3(&[all[4], all[3]]),
            v3(&[all[3], all[3]]),
            format!(
                "{}{}",
                v3(&all),
                v3(&all[..1]).replacen("FFXI_AVATARS_V3\n", "", 1)
            ),
            v3(&all).replace("mithra\t", "mithra-x\t"),
        ] {
            fs::write(&path, bad).unwrap();
            assert!(check_metadata(&path).is_err());
        }
    }
    fn declared_presentation(body: BodyKey) -> Vec<u8> {
        let mut bytes = MAGIC.to_vec();
        bytes.extend(PRESENTATION_VERSION.to_le_bytes());
        bytes.extend((body as u16).to_le_bytes());
        bytes.extend((HeadKey::Default as u16).to_le_bytes());
        bytes.extend(presentation_assembly(body).unwrap().to_le_bytes());
        bytes.extend(presentation_identity(body).to_le_bytes());
        bytes.extend([0; 8]);
        bytes.extend([0; 8]);
        bytes
    }
    const PRESENTED: [BodyKey; 4] = [
        BodyKey::HumeMale,
        BodyKey::HumeFemale,
        BodyKey::ElvaanMale,
        BodyKey::ElvaanFemale,
    ];
    fn v5(rows: &[Appearance], presented: &[BodyKey]) -> String {
        let mut text = v3(rows).replacen("FFXI_AVATARS_V3", "FFXI_AVATARS_V5", 1);
        for body in presented {
            let key = presentation_key(*body).unwrap();
            text.push_str(&format!(
                "{key}\t{key}.avatar\t{:016x}\t{:016x}\n",
                presentation_assembly(*body).unwrap(),
                presentation_identity(*body)
            ));
        }
        text
    }
    #[test]
    fn presentation_caches_and_v5_rows_are_closed_and_never_admit() {
        for body in PRESENTED {
            let bytes = declared_presentation(body);
            assert_eq!(
                presentation_header(&bytes, bytes.len()).unwrap(),
                (
                    body,
                    presentation_assembly(body).unwrap(),
                    presentation_identity(body)
                )
            );
            // Declaration alone proves nothing; it is never a body cache.
            assert!(decode_presentation(&bytes).is_err());
            assert!(header(&bytes, bytes.len()).is_err());
            assert!(decode(&bytes).is_err());
            for version in [1u32, 4, 6, 8, 10, 12, 14, 16, 18, 20, 22, 24, 26] {
                let mut bad = bytes.clone();
                bad[8..12].copy_from_slice(&version.to_le_bytes());
                assert!(presentation_header(&bad, bad.len()).is_err());
            }
            // The ranged presentation version parses the same way.
            let mut ranged = bytes.clone();
            ranged[8..12].copy_from_slice(&RANGED_PRESENTATION_VERSION.to_le_bytes());
            assert!(presentation_header(&ranged, ranged.len()).is_ok());
            assert!(decode_presentation(&ranged).is_err());
            ranged[8..12].copy_from_slice(&TIMED_PRESENTATION_VERSION.to_le_bytes());
            assert!(presentation_header(&ranged, ranged.len()).is_ok());
            ranged[8..12].copy_from_slice(&STAGED_PRESENTATION_VERSION.to_le_bytes());
            assert!(presentation_header(&ranged, ranged.len()).is_ok());
            ranged[8..12].copy_from_slice(&EMOTE_PRESENTATION_VERSION.to_le_bytes());
            assert!(presentation_header(&ranged, ranged.len()).is_ok());
            ranged[8..12].copy_from_slice(&VOICED_PRESENTATION_VERSION.to_le_bytes());
            assert!(presentation_header(&ranged, ranged.len()).is_ok());
            ranged[8..12].copy_from_slice(&ROUTINE_PRESENTATION_VERSION.to_le_bytes());
            assert!(presentation_header(&ranged, ranged.len()).is_ok());
            ranged[8..12].copy_from_slice(&SOUNDED_PRESENTATION_VERSION.to_le_bytes());
            assert!(presentation_header(&ranged, ranged.len()).is_ok());
            ranged[8..12].copy_from_slice(&DECODED_PRESENTATION_VERSION.to_le_bytes());
            assert!(presentation_header(&ranged, ranged.len()).is_ok());
            ranged[8..12].copy_from_slice(&EFFECT_PRESENTATION_VERSION.to_le_bytes());
            assert!(presentation_header(&ranged, ranged.len()).is_ok());
            ranged[8..12].copy_from_slice(&PARTICLE_PRESENTATION_VERSION.to_le_bytes());
            assert!(presentation_header(&ranged, ranged.len()).is_ok());
            ranged[8..12].copy_from_slice(&MORPH_PRESENTATION_VERSION.to_le_bytes());
            assert!(presentation_header(&ranged, ranged.len()).is_ok());
            ranged[8..12].copy_from_slice(&BACK_PRESENTATION_VERSION.to_le_bytes());
            assert!(presentation_header(&ranged, ranged.len()).is_ok());
            ranged[8..12].copy_from_slice(&SIDE_PRESENTATION_VERSION.to_le_bytes());
            assert!(presentation_header(&ranged, ranged.len()).is_ok());
            let mut bad = bytes.clone();
            bad[14..16].copy_from_slice(&(HeadKey::Alternate as u16).to_le_bytes());
            assert!(presentation_header(&bad, bad.len()).is_err());
            let mut bad = bytes.clone();
            let built = crate::original_presentation::built_on(body).unwrap();
            bad[24..32].copy_from_slice(&motion_identity(built).to_le_bytes());
            assert!(presentation_header(&bad, bad.len()).is_err());
        }
        for body in [BodyKey::Mithra, BodyKey::Galka] {
            assert!(presentation_key(body).is_none());
            assert!(presentation_ids(body, 1, 1).is_err());
        }
        // A frozen body's own (version 1) cache never reads as a presentation.
        let frozen = declared_cache_for(Appearance::HumeFemale);
        assert!(presentation_header(&frozen, frozen.len()).is_err());

        let temp = Temp::new();
        let path = temp.0.join("avatars.registry");
        let all: Vec<_> = OPTIONAL
            .into_iter()
            .chain(crate::original_avatar::BODIES)
            .collect();
        for a in &all {
            fs::write(
                temp.0.join(format!("{}.avatar", key(*a))),
                declared_cache_for(*a),
            )
            .unwrap();
        }
        for body in PRESENTED {
            fs::write(
                temp.0
                    .join(format!("{}.avatar", presentation_key(body).unwrap())),
                declared_presentation(body),
            )
            .unwrap();
        }
        fs::write(&path, v5(&all, &PRESENTED)).unwrap();
        check_metadata(&path).unwrap();
        assert!(
            Registry::read(&path).is_err(),
            "metadata is not a payload proof"
        );
        // Hume male needs no optional row; Hume female needs hers.
        fs::write(&path, v5(&all[3..], &PRESENTED[..1])).unwrap();
        check_metadata(&path).unwrap();
        for bad in [
            v5(&all[1..], &PRESENTED[..2]),
            v5(&all, &[BodyKey::ElvaanMale, BodyKey::HumeFemale]),
            v5(&all, &[BodyKey::HumeMale, BodyKey::HumeMale]),
            v5(&all, &PRESENTED).replacen("FFXI_AVATARS_V5", "FFXI_AVATARS_V4", 1),
            v5(&all, &PRESENTED).replace("original-hume-male\t", "original-hume-x\t"),
            format!(
                "{}{}",
                v5(&all[..1], &PRESENTED[..1]),
                v3(&all[1..2]).replacen("FFXI_AVATARS_V3\n", "", 1)
            ),
        ] {
            fs::write(&path, bad).unwrap();
            assert!(check_metadata(&path).is_err());
        }
    }
    #[test]
    fn owned_hume_male_presentation_roundtrips_exact_over_its_frozen_body() {
        let Ok(root) = owned_tests::reference_var() else {
            return;
        };
        let root = Path::new(&root);
        let frozen = AnimatedCharacter::load_hume(root).unwrap();
        let both = AnimatedCharacter::load_hume_appearances(root).unwrap();
        let presented =
            crate::original_presentation::load(root, BodyKey::HumeMale, &frozen).unwrap();
        assert_eq!(
            presented.identity().unwrap(),
            world_core::appearance::HUME_MALE_PRESENTATION_ASSEMBLY
        );
        assert_eq!(frozen.identity().unwrap(), presented.identity().unwrap());
        assert!(presented.presents_body_of(&both));
        assert!(presented.armory().is_some());
        let bytes = encode_presentation(BodyKey::HumeMale, &presented).unwrap();
        let (body, cached) = decode_presentation(&bytes).unwrap();
        assert_eq!(body, BodyKey::HumeMale);
        for gesture in [
            None,
            Some((Gesture::Wave, 0.4)),
            Some((Gesture::Strike, 0.6)),
        ] {
            assert_eq!(
                cached
                    .mesh_with_gesture(Locomotion::Run, 7., gesture)
                    .unwrap(),
                presented
                    .mesh_with_gesture(Locomotion::Run, 7., gesture)
                    .unwrap()
            );
        }
        // Never a body cache, and the frozen body is not a presentation.
        assert!(encode_for(Appearance::Default, &presented).is_err());
        assert!(encode_presentation(BodyKey::HumeMale, &frozen).is_err());
        assert!(encode_presentation(BodyKey::HumeFemale, &presented).is_err());
        // The authored strike differs from the original swing.
        assert_ne!(
            frozen
                .mesh_with_gesture(Locomotion::Idle, 0., Some((Gesture::Strike, 0.5)))
                .unwrap(),
            presented
                .mesh_with_gesture(Locomotion::Idle, 0., Some((Gesture::Strike, 0.5)))
                .unwrap()
        );
    }
    #[test]
    fn owned_shield_proofs_switch_the_movement_file_and_cache_as_version_four() {
        use crate::original_armory::{Armament, Stance};
        use formats::pc_tables::ModelSlot;
        let Ok(root) = owned_tests::reference_var() else {
            return;
        };
        for a in crate::original_avatar::BODIES {
            let source = crate::original_avatar::load(Path::new(&root), a).unwrap();
            // Bound bodies carry the authored ranged model, no shield.
            let armory = source.armory().unwrap();
            assert_eq!(armory.weapon(8, 33).unwrap().ranged_class(), Some(6));
            assert!(armory.shield_moves.is_empty());
            let bytes = encode_for(a, &source).unwrap();
            // Stage S3l: the bow routine takes the third armory format;
            // Stage S3n caches the clip commands (fourth format); the
            // later stages' armory contents bump it (S3s: version 18;
            // S3t: 20 when the bake decoded the ATRAC3 emote waves; S3u:
            // 22 with the routine effects; S3v: 24 with the particle
            // generators; S3w: 26 with morph meshes and hand-offs; 28 with
            // the back step's clips; 30 with the side steps'). The owned
            // bodies carry the newest armory, so this expects the newest body
            // format.
            assert!(armory.ranged_motion() && armory.timed() && armory.sounded());
            assert!(armory.effected() && armory.particled() && armory.morphed());
            assert!(armory.back_stepped() && armory.side_stepped());
            assert_eq!(
                u32::from_le_bytes(bytes[8..12].try_into().unwrap()),
                SIDE_BODY_VERSION
            );
            assert_eq!(armory.decoded(), crate::external_decode::ffmpeg().is_some());
            // An owned shield (proof scope only) selects the shield file.
            let proof = crate::original_avatar::with_proof_models(
                Path::new(&root),
                a,
                &source,
                &[(ModelSlot::Sub, 32)],
            )
            .unwrap();
            let armory = proof.armory().unwrap();
            assert!(armory.weapon(7, 32).unwrap().is_shield());
            assert_eq!(armory.shield_moves.len(), 3);
            let shielded = armory.armament(&[(7, 32)]).unwrap();
            assert!(shielded.shield);
            let frame = proof.period(Locomotion::Run).unwrap() * 0.4;
            let with = proof
                .sample_armed(Locomotion::Run, frame, shielded, Stance::Sheathed, 0.)
                .unwrap();
            let without = proof
                .sample_armed(
                    Locomotion::Run,
                    frame,
                    Armament::UNARMED,
                    Stance::Sheathed,
                    0.,
                )
                .unwrap();
            assert_ne!(with, without, "{a:?}");
            // Rest keeps the body's own clips.
            assert_eq!(
                proof
                    .sample_armed(Locomotion::Rest, 3., shielded, Stance::Sheathed, 0.)
                    .unwrap(),
                proof.sample_locomotion(Locomotion::Rest, 3.).unwrap()
            );
            let bytes = encode_for(a, &proof).unwrap();
            // The decoded armory presents the shield exactly (the cache keeps
            // no source track references).
            let cached = decode(&bytes).unwrap();
            assert_eq!(encode_for(a, &cached).unwrap(), bytes);
            for armament in [shielded, Armament::UNARMED] {
                let local = |c: &AnimatedCharacter| {
                    c.sample_armed(Locomotion::Run, frame, armament, Stance::Sheathed, 0.)
                        .unwrap()
                };
                assert_eq!(local(&cached), local(&proof));
                assert_eq!(
                    cached
                        .armed_weapons(&local(&cached), None, armament, &[(7, 32)])
                        .unwrap(),
                    proof
                        .armed_weapons(&local(&proof), None, armament, &[(7, 32)])
                        .unwrap()
                );
            }
        }
    }
    /// Contract: a client that revised a body (here one bind value nudged)
    /// keeps the body's committed key and calibration, so saves and
    /// receipts still name it, and it still gestures and holds a prop.
    #[test]
    fn avatar_owned_revised_bodies_keep_their_keys_and_calibration() {
        let Some(root) = owned_tests::install() else {
            return;
        };
        let root = Path::new(&root);
        // An authored calibration (Hume female) and an original-clip body.
        let hume = crate::body_probe::load_candidate(root).unwrap();
        let galka = crate::original_avatar::load(root, Appearance::Galka).unwrap();
        for (a, mut body) in [(Appearance::HumeFemale, hume), (Appearance::Galka, galka)] {
            let last = body.skeleton.bones.len() - 1;
            body.skeleton.bones[last].translation[0] += 0.001;
            assert_ne!(body.identity().unwrap(), assembly_for(a).unwrap());
            // Unbound, the revised skeleton is not one a calibration knows.
            assert!(body.calibration_identity().is_err(), "{a:?}");
            let bytes = encode_for(a, &body).unwrap();
            assert_eq!(bytes[16..24], assembly_for(a).unwrap().to_le_bytes());
            let cached = decode(&bytes).unwrap();
            assert_eq!(cached.identity().unwrap(), body.identity().unwrap());
            assert_eq!(cached.calibration_identity().unwrap(), motion_identity(a));
            assert_eq!(encode_for(a, &cached).unwrap(), bytes);
            cached
                .mesh_with_gesture(Locomotion::Idle, 0., Some((Gesture::Wave, 0.4)))
                .unwrap();
            cached.hand_attachment(Locomotion::Idle, 0., None).unwrap();
        }
    }
    #[test]
    fn avatar_owned_original_bodies_roundtrip_exact_and_admit() {
        let Ok(root) = owned_tests::reference_var() else {
            return;
        };
        let temp = Temp::new();
        for a in crate::original_avatar::BODIES {
            let source = crate::original_avatar::load(Path::new(&root), a).unwrap();
            assert_eq!(source.identity().unwrap(), assembly_for(a).unwrap());
            assert_eq!(source.calibration_identity().unwrap(), motion_identity(a));
            let bytes = encode_for(a, &source).unwrap();
            let cached = decode(&bytes).unwrap();
            assert_eq!(encode_for(a, &cached).unwrap(), bytes);
            assert_eq!(source.surface().unwrap(), cached.surface().unwrap());
            for state in [Locomotion::Idle, Locomotion::Walk, Locomotion::Downed] {
                let period = source.period(state).unwrap();
                for gesture in [
                    None,
                    Some((Gesture::Wave, 0.4)),
                    Some((Gesture::Strike, 0.5)),
                ] {
                    assert_eq!(
                        source
                            .mesh_with_gesture(state, period * 0.3, gesture)
                            .unwrap(),
                        cached
                            .mesh_with_gesture(state, period * 0.3, gesture)
                            .unwrap()
                    );
                    assert_eq!(
                        source
                            .hand_attachment(state, period * 0.3, gesture)
                            .unwrap(),
                        cached
                            .hand_attachment(state, period * 0.3, gesture)
                            .unwrap()
                    );
                }
            }
            // The original gesture really moves the body, unlike the legacy
            // calibration it replaces.
            assert_ne!(
                source.mesh(Locomotion::Idle, 0.).unwrap(),
                source
                    .mesh_with_gesture(Locomotion::Idle, 0., Some((Gesture::Bow, 0.5)))
                    .unwrap()
            );
            assert!(encode_for(Appearance::HumeFemale, &source).is_err());
            for other in crate::original_avatar::BODIES
                .into_iter()
                .filter(|o| *o != a)
            {
                assert!(encode_for(other, &source).is_err());
            }
            let mut stripped = decode(&bytes).unwrap();
            stripped.original = None;
            assert!(encode_for(a, &stripped).is_err());
            let mut changed = decode(&bytes).unwrap();
            changed.original.as_mut().unwrap().gestures[0].pop();
            assert!(encode_for(a, &changed).is_err());
            // Structural bytes: the actor start, the original-clip marker
            // (the payload midpoint can land in clip sample data, whose
            // single-bit changes are canonical) and the last payload byte.
            let marker = bytes.windows(8).position(|w| w == b"ORIGCLP1").unwrap();
            // With ranged sounds the payload ends in owned wave samples
            // (canonical), so the fourth-format armory marker stands in.
            let last = bytes
                .windows(8)
                .position(|w| {
                    w == b"ARMORY09"
                        || w == b"ARMORY08"
                        || w == b"ARMORY07"
                        || w == b"ARMORY06"
                        || w == b"ARMORY05"
                        || w == b"ARMORY04"
                })
                .unwrap_or(bytes.len() - 9);
            for at in [HEADER, marker, last] {
                let mut corrupt = bytes.clone();
                corrupt[at] ^= 1;
                let n = corrupt.len();
                let checksum = world_core::area::fingerprint(&corrupt[..n - 8]);
                corrupt[n - 8..].copy_from_slice(&checksum.to_le_bytes());
                assert!(decode(&corrupt).is_err(), "payload mutation {at}");
            }
            fs::write(temp.0.join(format!("{}.avatar", key(a))), &bytes).unwrap();
        }
        let path = temp.0.join("avatars.registry");
        fs::write(&path, v3(&crate::original_avatar::BODIES)).unwrap();
        let registry = Registry::read(&path).unwrap();
        let legacy = AnimatedCharacter::load_hume_appearances(Path::new(&root)).unwrap();
        let caps = registry.capabilities(5, &legacy).unwrap();
        for a in crate::original_avatar::BODIES {
            assert!(caps.supports(a));
            assert!(registry.character(a).unwrap().is_original());
        }
        assert!(!caps.supports(Appearance::HumeFemale));
    }
    const OPTIONAL: [Appearance; 3] = [
        Appearance::HumeFemale,
        Appearance::ElvaanMale,
        Appearance::ElvaanFemale,
    ];
    fn row(appearance: Appearance, path: &str) -> String {
        let key = key(appearance);
        format!(
            "{key}\t{path}\t{:016x}\t{:016x}\n",
            assembly_for(appearance).unwrap(),
            calibration_identity(appearance)
        )
    }
    fn v2(rows: &[(Appearance, &str)]) -> String {
        let mut result = "FFXI_AVATARS_V2\n".to_owned();
        for (appearance, path) in rows {
            result.push_str(&row(*appearance, path));
        }
        result
    }
    fn manifest(filename: &str) -> String {
        format!(
            "FFXI_AVATARS_V1\nhume-female\t{filename}\t{HUME_FEMALE_ASSEMBLY:016x}\t{:016x}\n",
            calibration_identity(Appearance::HumeFemale)
        )
    }
    #[test]
    fn avatar_header_rejects_unknown_pair_policy_reserved_and_extent() {
        let valid = declared_cache();
        assert!(header(&valid, valid.len()).is_ok());
        for at in [0, 8, 12, 14, 16, 24, 32, 36] {
            let mut bytes = valid.clone();
            bytes[at] ^= 1;
            assert!(header(&bytes, bytes.len()).is_err(), "mutation{at}");
        }
        for n in [0, 39, 40, 47] {
            assert!(decode(&valid[..n]).is_err());
        }
        assert!(header(&valid, MAX_CACHE_BYTES + 1).is_err());
        let mut bytes = valid;
        let n = bytes.len();
        let checksum = world_core::area::fingerprint(&bytes[..n - 8]);
        bytes[n - 8..].copy_from_slice(&checksum.to_le_bytes());
        assert!(
            decode(&bytes).is_err(),
            "valid checksum cannot replace actor payload"
        );
    }
    #[test]
    fn avatar_v1_hf_header_and_registry_text_remain_literal_exact() {
        let expected_header: [u8; 40] = [
            70, 70, 88, 73, 65, 86, 84, 82, 1, 0, 0, 0, 2, 0, 1, 0, 139, 207, 12, 58, 4, 160, 112,
            125, 211, 144, 170, 164, 85, 90, 115, 159, 0, 0, 0, 0, 0, 0, 0, 0,
        ];
        assert_eq!(&declared_cache()[..40], &expected_header);
        assert_eq!(
            manifest("body.avatar"),
            "FFXI_AVATARS_V1\nhume-female\tbody.avatar\t7d70a0043a0ccf8b\t9f735a55a4aa90d3\n"
        );
    }
    #[test]
    fn avatar_v2_closed_headers_reject_cross_pair_and_checksums() {
        for appearance in OPTIONAL {
            let valid = declared_cache_for(appearance);
            assert_eq!(
                header(&valid, valid.len()).unwrap(),
                (
                    appearance,
                    assembly_for(appearance).unwrap(),
                    calibration_identity(appearance)
                )
            );
            for other in OPTIONAL.into_iter().filter(|a| *a != appearance) {
                let mut bad = valid.clone();
                bad[12..14].copy_from_slice(&(other.pair().body as u16).to_le_bytes());
                assert!(header(&bad, bad.len()).is_err());
            }
            for at in [8, 14, 16, 24, 32, 36] {
                let mut bad = valid.clone();
                bad[at] ^= 1;
                let end = bad.len() - 8;
                let hash = world_core::area::fingerprint(&bad[..end]);
                bad[end..].copy_from_slice(&hash.to_le_bytes());
                assert!(
                    decode(&bad).is_err(),
                    "checksummed {appearance:?} header mutation {at}"
                );
            }
        }
    }
    #[test]
    fn avatar_v2_metadata_rows_are_bounded_closed_ordered_and_not_capabilities() {
        let temp = Temp::new();
        let path = temp.0.join("avatars.registry");
        let rows = [
            (Appearance::HumeFemale, "hf.avatar"),
            (Appearance::ElvaanMale, "em.avatar"),
            (Appearance::ElvaanFemale, "ef.avatar"),
        ];
        for (appearance, file) in rows {
            fs::write(temp.0.join(file), declared_cache_for(appearance)).unwrap();
        }
        for count in 1..=3 {
            fs::write(&path, v2(&rows[..count])).unwrap();
            check_metadata(&path).unwrap();
            assert!(
                Registry::read(&path).is_err(),
                "metadata must not prove invalid actor payload"
            );
        }
        for rows in [vec![rows[1]], vec![rows[2]], vec![rows[0], rows[2]]] {
            fs::write(&path, v2(&rows)).unwrap();
            check_metadata(&path).unwrap();
        }
        for bad in [
            "FFXI_AVATARS_V2\n".to_owned(),
            v2(&[rows[1], rows[0]]),
            v2(&[rows[0], rows[0]]),
            v2(&[rows[0], rows[1], rows[2], rows[2]]),
            v2(&rows).replace("elvaan-male", "unknown-body"),
            v2(&rows).replace("em.avatar", "hf.avatar"),
            v2(&rows).replace("em.avatar", "../em.avatar"),
            v2(&rows).replace("ef.avatar", "./ef.avatar"),
            v2(&rows).replace("f80e7f9392567fa6", "F80e7f9392567fa6"),
            v2(&rows).replace("elvaan-female", "elvaan-female\r"),
            v2(&rows).trim_end().to_owned(),
            v2(&rows).replacen("FFXI_AVATARS_V2", "FFXI_AVATARS_V1", 1),
        ] {
            fs::write(&path, bad).unwrap();
            assert!(check_metadata(&path).is_err());
        }
        fs::write(&path, v2(&rows)).unwrap();
        fs::write(
            temp.0.join("ef.avatar"),
            declared_cache_for(Appearance::ElvaanMale),
        )
        .unwrap();
        assert!(check_metadata(&path).unwrap_err().contains("mismatch"));
        #[cfg(unix)]
        {
            fs::remove_file(temp.0.join("ef.avatar")).unwrap();
            std::os::unix::fs::symlink(temp.0.join("em.avatar"), temp.0.join("ef.avatar")).unwrap();
            assert!(check_metadata(&path).unwrap_err().contains("symlink"));
        }
    }
    #[test]
    fn avatar_metadata_header_only_is_not_full_decode_or_capability() {
        let temp = Temp::new();
        let path = temp.0.join("avatars.registry");
        fs::write(temp.0.join("body.avatar"), declared_cache()).unwrap();
        fs::write(&path, manifest("body.avatar")).unwrap();
        check_metadata(&path).unwrap();
        assert!(Registry::read(&path).is_err());
        assert!(Registry::default()
            .character(Appearance::HumeFemale)
            .is_err());
        assert!(Registry::default().character(Appearance::Default).is_err());
        assert_eq!(Registry::default().identity(), 0);
    }
    #[test]
    fn avatar_registry_rejects_noncanonical_rows_paths_and_bounds() {
        let temp = Temp::new();
        let path = temp.0.join("avatars.registry");
        fs::write(temp.0.join("body.avatar"), declared_cache()).unwrap();
        for filename in [
            "../body.avatar",
            "/body.avatar",
            "./body.avatar",
            "a/../body.avatar",
            "a//body.avatar",
            "a/./body.avatar",
            "a\\body.avatar",
        ] {
            fs::write(&path, manifest(filename)).unwrap();
            assert!(check_metadata(&path).is_err());
        }
        for text in [
            format!("{}{}", manifest("body.avatar"), manifest("body.avatar")),
            "FFXI_AVATARS_V1\n".to_owned(),
            "\u{e9}".to_owned(),
            "x".repeat(MAX_REGISTRY_BYTES + 1),
        ] {
            fs::write(&path, text).unwrap();
            assert!(check_metadata(&path).is_err());
        }
        fs::write(&path, manifest("body.avatar")).unwrap();
        let file = fs::OpenOptions::new()
            .write(true)
            .open(temp.0.join("body.avatar"))
            .unwrap();
        file.set_len(MAX_CACHE_BYTES as u64 + 1).unwrap();
        assert!(check_metadata(&path).unwrap_err().contains("bound"));
    }
    #[cfg(unix)]
    #[test]
    fn avatar_registry_rejects_cache_registry_and_parent_symlinks() {
        use std::os::unix::fs::symlink;
        let temp = Temp::new();
        let outside = Temp::new();
        fs::write(outside.0.join("body.avatar"), declared_cache()).unwrap();
        symlink(outside.0.join("body.avatar"), temp.0.join("body.avatar")).unwrap();
        let path = temp.0.join("avatars.registry");
        fs::write(&path, manifest("body.avatar")).unwrap();
        assert!(check_metadata(&path).unwrap_err().contains("symlink"));
        symlink(&path, temp.0.join("alias.registry")).unwrap();
        assert!(check_metadata(&temp.0.join("alias.registry"))
            .unwrap_err()
            .contains("symlink"));
        symlink(&temp.0, outside.0.join("alias-dir")).unwrap();
        assert!(
            check_metadata(&outside.0.join("alias-dir/avatars.registry"))
                .unwrap_err()
                .contains("symlink")
        );
    }
    #[test]
    fn avatar_owned_roundtrip_preserves_pose_surface_and_hand() {
        let Ok(root) = owned_tests::reference_var() else {
            return;
        };
        let source = crate::body_probe::load_candidate(Path::new(&root)).unwrap();
        let bytes = encode(&source).unwrap();
        let cached = decode(&bytes).unwrap();
        assert_eq!(encode(&cached).unwrap(), bytes);
        assert_eq!(source.identity().unwrap(), cached.identity().unwrap());
        assert_eq!(source.surface().unwrap(), cached.surface().unwrap());
        for state in [
            Locomotion::Idle,
            Locomotion::Walk,
            Locomotion::Run,
            Locomotion::Rest,
            Locomotion::Downed,
        ] {
            let period = source.period(state).unwrap();
            for frame in [0., 0.5, period * 0.5, period] {
                for gesture in [
                    None,
                    Some((Gesture::Wave, 0.5)),
                    Some((Gesture::Bow, 0.5)),
                    Some((Gesture::Strike, 0.5)),
                ] {
                    assert_eq!(
                        source.mesh_with_gesture(state, frame, gesture).unwrap(),
                        cached.mesh_with_gesture(state, frame, gesture).unwrap()
                    );
                    assert_eq!(
                        source.hand_attachment(state, frame, gesture).unwrap(),
                        cached.hand_attachment(state, frame, gesture).unwrap()
                    );
                }
            }
        }
        for at in [0, 8, 12, 14, 16, 24, 32, 36, 40, bytes.len() - 1] {
            let mut corrupt = bytes.clone();
            corrupt[at] ^= 1;
            assert!(decode(&corrupt).is_err());
        }
        for at in [HEADER, HEADER + 5, bytes.len() - 9] {
            let mut corrupt = bytes.clone();
            corrupt[at] ^= 1;
            let n = corrupt.len();
            let checksum = world_core::area::fingerprint(&corrupt[..n - 8]);
            corrupt[n - 8..].copy_from_slice(&checksum.to_le_bytes());
            // A re-checksummed change of content is what a client that
            // revised the body gives: refused if it no longer decodes or
            // calibrates, else other content under the same key.
            let original = decode(&bytes).unwrap().identity().unwrap();
            assert!(
                decode(&corrupt).map_or(true, |c| c.identity().unwrap() != original),
                "checksummed payload mutation {at}"
            );
        }
        let temp = Temp::new();
        fs::write(temp.0.join("body.avatar"), &bytes).unwrap();
        let path = temp.0.join("avatars.registry");
        fs::write(&path, manifest("body.avatar")).unwrap();
        check_metadata(&path).unwrap();
        let registry = Registry::read(&path).unwrap();
        assert_ne!(registry.identity(), 0);
        assert_eq!(registry.cache_bytes(Appearance::HumeFemale).unwrap(), bytes);
        let mut old_identity = b"own-validated-avatar-registry-v1".to_vec();
        old_identity.extend(
            world_core::area::fingerprint(manifest("body.avatar").as_bytes()).to_le_bytes(),
        );
        old_identity.extend(&bytes);
        assert_eq!(
            registry.identity(),
            world_core::area::fingerprint(&old_identity)
        );
        assert_eq!(
            registry
                .character(Appearance::HumeFemale)
                .unwrap()
                .identity()
                .unwrap(),
            HUME_FEMALE_ASSEMBLY
        );
        let legacy = AnimatedCharacter::load_hume_appearances(Path::new(&root)).unwrap();
        let caps = registry.capabilities(123, &legacy).unwrap();
        for appearance in [
            Appearance::Default,
            Appearance::Alternate,
            Appearance::HumeFemale,
        ] {
            assert!(caps.supports(appearance));
        }
        assert!(!caps.supports(Appearance::ElvaanMale));
        assert!(!caps.supports(Appearance::ElvaanFemale));
    }
    #[test]
    fn avatar_owned_elvaan_canonical_cache_parity_and_atomic_multirow_validation() {
        let Ok(root) = owned_tests::reference_var() else {
            return;
        };
        let temp = Temp::new();
        let mut rows = Vec::new();
        for (candidate, appearance, file) in [
            (
                crate::rig_probe::Candidate::Em99,
                Appearance::ElvaanMale,
                "em.avatar",
            ),
            (
                crate::rig_probe::Candidate::Ef99,
                Appearance::ElvaanFemale,
                "ef.avatar",
            ),
        ] {
            let source = crate::rig_probe::load_owned(Path::new(&root), candidate).unwrap();
            crate::rig_semantics::audit(candidate, &source).unwrap();
            let bytes = encode_for(appearance, &source).unwrap();
            assert!(encode(&source).is_err(), "old encode remains Hf-only");
            let cached = decode(&bytes).unwrap();
            assert_eq!(cached.clips.len(), 10);
            assert_eq!(encode_for(appearance, &cached).unwrap(), bytes);
            assert_eq!(source.identity().unwrap(), cached.identity().unwrap());
            assert_eq!(
                source.calibration_identity().unwrap(),
                cached.calibration_identity().unwrap()
            );
            assert_eq!(source.surface().unwrap(), cached.surface().unwrap());
            for state in [
                Locomotion::Idle,
                Locomotion::Walk,
                Locomotion::Run,
                Locomotion::Rest,
                Locomotion::Downed,
            ] {
                let period = source.period(state).unwrap();
                assert_eq!(period, cached.period(state).unwrap());
                for fraction in [0., 0.18, 0.37, 0.82] {
                    for gesture in [
                        None,
                        Some((Gesture::Wave, 0.5)),
                        Some((Gesture::Bow, 0.5)),
                        Some((Gesture::Strike, 0.5)),
                    ] {
                        let frame = period * fraction;
                        assert_eq!(
                            source.mesh_with_gesture(state, frame, gesture).unwrap(),
                            cached.mesh_with_gesture(state, frame, gesture).unwrap()
                        );
                        assert_eq!(
                            source.hand_attachment(state, frame, gesture).unwrap(),
                            cached.hand_attachment(state, frame, gesture).unwrap()
                        );
                    }
                }
            }
            let mut incomplete = decode(&bytes).unwrap();
            incomplete.clips.pop();
            assert!(encode_for(appearance, &incomplete).is_err());
            let mut duplicate = decode(&bytes).unwrap();
            duplicate.clips.push(duplicate.clips[0].clone());
            assert!(encode_for(appearance, &duplicate).is_err());
            let mut wrong_frame = decode(&bytes).unwrap();
            wrong_frame.skeleton.bones[0].translation[0] += 0.01;
            // A revised skeleton keeps the appearance's committed key.
            let revised = encode_for(appearance, &wrong_frame).unwrap();
            assert_eq!(revised[16..24], bytes[16..24]);
            let mut nonfinite = decode(&bytes).unwrap();
            nonfinite.images[0].1.width = 0;
            assert!(encode_for(appearance, &nonfinite).is_err());
            fs::write(temp.0.join(file), &bytes).unwrap();
            rows.push((appearance, file));
        }
        let path = temp.0.join("avatars.registry");
        fs::write(&path, v2(&rows)).unwrap();
        let registry = Registry::read(&path).unwrap();
        for (appearance, file) in &rows {
            assert_eq!(
                registry.cache_bytes(*appearance).unwrap(),
                fs::read(temp.0.join(file)).unwrap()
            );
            let mut actor = registry.character(*appearance).unwrap();
            assert!(
                Arc::get_mut(&mut actor).is_none(),
                "registry keeps proven actor immutable"
            );
        }
        let good_ef = fs::read(temp.0.join("ef.avatar")).unwrap();
        fs::write(
            temp.0.join("ef.avatar"),
            declared_cache_for(Appearance::ElvaanFemale),
        )
        .unwrap();
        check_metadata(&path).unwrap();
        assert!(
            Registry::read(&path).is_err(),
            "valid first row cannot admit malformed second row"
        );
        fs::write(temp.0.join("ef.avatar"), &good_ef).unwrap();
        assert_eq!(
            Registry::read(&path).unwrap().identity(),
            registry.identity()
        );
        let mut v2_identity = b"own-validated-avatar-registry-v2".to_vec();
        v2_identity.extend(world_core::area::fingerprint(v2(&rows).as_bytes()).to_le_bytes());
        for (appearance, _) in &rows {
            v2_identity.extend(registry.cache_bytes(*appearance).unwrap());
        }
        assert_eq!(
            registry.identity(),
            world_core::area::fingerprint(&v2_identity)
        );
    }
}
