//! Owned action-effect schedules and particle resources. Resource dispatch is
//! specified from the owned client; gameplay-id -> result-animation-id joins
//! remain explicit engine policy. Raw DATs are read only by the baker.
use crate::original_emote_particle::{Particles, Schedule};
use formats::pc_tables::LookRace;
use std::{path::Path, sync::Arc};
const MAX_WAVES: usize = 8192;
use world_core::area::fingerprint;
pub mod battle;
pub mod casts;
pub mod color;
#[cfg(test)]
mod event_mmb_tests;
pub mod holds;
pub mod item_use;
pub mod knockback;
#[cfg(test)]
mod named_actor_tests;
pub mod proxy;
pub mod reactions;
pub mod scheduler;
pub mod semantic;
pub mod synthesis;
pub mod trail;
pub mod trust_cast;
pub mod weapon_visibility;

const MAGIC: &[u8; 8] = b"FFXIAEFX";
// re711: 384 MiB (was 256): re708's weapon skills and spells (247 MB) plus
// the job-ability banks (68 MB) in one cache.
// re748: 512 MiB (was 384): the body-bank abilities (Mug alone holds 109
// generators per race) and the beastman moves.
// re784: 1 GiB (was 512): every retail weapon skill of the level-75 era
// (160 banks per race) on its own bank.
// re793: 1.5 GiB (was 1 GiB): re788's 23 job-ability rows and re791's 28
// weapon skills at skill 290-357 (8 races each) baked over v108's cache in
// one file (1.13 GB).
// 3 GiB (was 1.5 GiB): the file had grown to 1,583,110,023 bytes, and the next
// 17 job abilities took it past the bound. The bake then failed, and a build
// left every spell, weapon skill and synthesis effect out. The layout holds no
// offset a larger file could overflow (entry and bank lengths are u32 each).
// `ROOM` warns while there is still time.
const MAX_BYTES: usize = 3 * 1024 * 1024 * 1024;
/// A written cache larger than this is close to [`MAX_BYTES`]: `write` says so.
const ROOM: usize = MAX_BYTES / 4 * 3;
// A sanity bound on the entry count, not a layout limit: the count field is
// a u32, nothing indexes a fixed table by entry, and `MAX_BYTES` bounds the
// memory. 16384 (was 4096): a from-scratch `creatures pcs` battle cache holds
// 5,237 entries (every model of the grown monster model table and every
// main-hand model per body); every cache written under 4096 still reads.
pub const MAX_ENTRIES: usize = 16384;
pub const WINDOW: u16 = 1800;
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Key {
    pub category: u8,
    pub action: u16,
    pub race: u8,
}
/// Magic: a key's `action` is the spell's effect number
/// (`world_core::spell_groups::animation`), not its id.
pub const SPELL_CATEGORY: u8 = 4;
/// Presentation-only cache namespace, never a host action category.
pub const CAST_CATEGORY: u8 = 128;
/// Presentation-only namespace for event-started actor-owned programs (for
/// example a creature's `damg`): `action` is the owned monster model id and
/// the program set's roots carry the program names. Never a host category.
pub const ACTOR_CATEGORY: u8 = 129;
/// Presentation-only namespace for one event-started routine resolved in an
/// event motion bank or area file: `action` is that file id and `race` the
/// skeleton whose semantic points it was resolved with. Never a host category.
pub const EVENT_BANK_CATEGORY: u8 = 130;
/// Presentation-only namespace for one owner's melee battle routine (re704,
/// `battle`): `action` packs the owner and routine, `race` the PC body (Hume
/// male for creatures). Never a host category.
pub const BATTLE_CATEGORY: u8 = 131;
/// Presentation-only namespace for a synthesis's crystal effect
/// (`synthesis`): `action` packs the crystal effect and the scheduler,
/// `race` the PC body. Never a host category.
pub const SYNTHESIS_CATEGORY: u8 = 132;
/// Presentation-only namespace for a Trust call's own cast effects
/// (`trust_cast`): `action` is the routine, `race` the PC body. Never a
/// host category.
pub const TRUST_CAST_CATEGORY: u8 = 133;
/// Presentation-only namespace for a used scroll's effect (`item_use`):
/// `action` is the item animation number, `race` the PC body. Never a host
/// category.
pub const ITEM_USE_CATEGORY: u8 = 134;
/// The refusal `bake_event_bank` gives a routine whose program set presents
/// nothing (`ProgramSet::presents_effects`); a cache never holds such an
/// event-bank entry.
pub const NO_PRESENTATION: &str = "Event routine presents no actor effects";
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CastHooks {
    pub stop: u16,
    pub release: u16,
}
/// Engine-authored family join, shared with original_cast's spell-kind table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u16)]
pub enum CastFamily {
    White = 0,
    Black = 1,
    Summoning = 2,
    Ninjutsu = 3,
    Blue = 4,
    Song = 5,
}
impl CastFamily {
    pub const ALL: [Self; 6] = [
        Self::White,
        Self::Black,
        Self::Summoning,
        Self::Ninjutsu,
        Self::Blue,
        Self::Song,
    ];
    pub fn decode(id: u16) -> Option<Self> {
        Self::ALL.get(id as usize).copied()
    }
    pub fn spell(spell: u16) -> Option<Self> {
        use crate::original_cast::{self, Family, Instrument, Kind};
        Some(match original_cast::kind(spell) {
            Kind::Family(Family::White) => Self::White,
            Kind::Family(Family::Black) => Self::Black,
            Kind::Family(Family::Summoning) => Self::Summoning,
            Kind::Family(Family::Ninjutsu) => Self::Ninjutsu,
            Kind::Family(Family::Blue) => Self::Blue,
            Kind::Instrument(Instrument::Song) => Self::Song,
            _ => return None,
        })
    }
    pub fn routines(self) -> [[u8; 4]; 3] {
        match self {
            Self::White => [*b"cawh", *b"stwh", *b"shwh"],
            Self::Black => [*b"cabk", *b"stbk", *b"shbk"],
            Self::Summoning => [*b"casm", *b"stsm", *b"shsm"],
            Self::Ninjutsu => [*b"canj", *b"stnj", *b"shnj"],
            Self::Blue => [*b"cabl", *b"stbl", *b"shbl"],
            Self::Song => [*b"caso", *b"stso", *b"shso"],
        }
    }
}
/// The legitimate actor-side resources included in this cast profile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActorResources {
    pub empty_ranged_class: i8,
    pub empty_ranged_slot: u32,
    pub empty_ranged_source: u64,
    /// Face model0..15 -> owned logical file,source fingerprint. Local program
    /// resource3+model preserves selected-head identity independently of name.
    pub heads: Vec<(u32, u64)>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RangedEquipment {
    #[default]
    Unknown,
    Empty,
    Class(i8),
}
/// The most weapon trails one routine's file may give.
const MAX_TRAILS: usize = 64;
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    /// Version-7 bake provenance; absent from older caches. This is an
    /// integrity record for a selected local cache, not authentication.
    pub fire_provenance: Option<FireProvenance>,
    pub actor_resources: Option<ActorResources>,
    pub cast: Option<CastHooks>,
    /// v3 owned PCM, decoded only at bake; old cache versions remain silent.
    pub sounds: Vec<Sound>,
    pub key: Key,
    pub animation: u16,
    pub slot: u32,
    pub source: u64,
    pub window: u16,
    /// Bit0 swaps source/target; bit1 repeats the31..32 block for every target.
    pub tracks: Vec<(u8, Schedule)>,
    /// v2 retains structured branches. v1 caches retain their legacy tracks.
    pub program: Option<scheduler::ProgramSet>,
    pub particles: Particles,
    /// Source-race semantic table, retained for attachment remapping when the
    /// target has a different body. Creature-only bodies use explicit root fallback.
    pub points: Vec<crate::original_emote_particle::Point>,
    /// v9: the weapon trails its op 0x2C steps name, by name.
    pub trails: Vec<trail::Trail>,
}
impl Entry {
    /// The trail a step names; the request's last character matches any.
    pub fn trail(&self, tag: [u8; 4]) -> Option<&trail::Trail> {
        self.trails.iter().find(|t| t.name[..3] == tag[..3])
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FireProvenance {
    pub generator_sha256: [u8; 32],
    pub mesh_sha256: [u8; 32],
    pub converted_sha256: [u8; 32],
}
const FIRE_GENERATOR_SHA256: [u8; 32] = [
    0x17, 0x34, 0x01, 0xed, 0xc0, 0x19, 0x9d, 0x53, 0xaf, 0x69, 0xa8, 0x2c, 0xf7, 0xea, 0x72, 0x74,
    0xc9, 0x8f, 0xca, 0x2d, 0x87, 0x39, 0x57, 0x67, 0x61, 0xe4, 0x62, 0x73, 0x49, 0x3f, 0xa6, 0x72,
];
const FIRE_MESH_SHA256: [u8; 32] = [
    0x56, 0xa1, 0xc6, 0x08, 0xf1, 0x78, 0x04, 0x2f, 0xd9, 0x72, 0xb3, 0x4e, 0xb5, 0x2c, 0x98, 0x96,
    0x72, 0xb8, 0xf2, 0x09, 0x07, 0x44, 0x78, 0xfc, 0x5c, 0xdb, 0xbb, 0xa2, 0x0d, 0x81, 0x29, 0xb8,
];
#[derive(Clone, Debug, PartialEq)]
pub struct Sound {
    pub wave: u32,
    pub source: u64,
    pub external_decode: bool,
    /// Read from its cache file when first played.
    pub pcm: crate::held::Held<formats::bgw::Music>,
}
impl Sound {
    fn validate(&self) -> Result<(), String> {
        // Checked as its file was read.
        if self.pcm.in_file() {
            return Ok(());
        }
        self.pcm.validate().map_err(|e| e.to_string())?;
        if self.pcm.loop_start.is_some()
            || self.source == 0
            || !(1..=2).contains(&self.pcm.channels)
            || self.pcm.samples.len() > 8 * 1024 * 1024
        {
            return Err("Invalid action PCM".into());
        }
        Ok(())
    }
}
/// re804: one decoded PCM per owned wave in the process. Each effect cache
/// (actions, its extra cache, the five battle caches, the event actors')
/// carries its own PCM bank, and about 110 MB of their waves repeat one an
/// earlier cache holds. A wave with the same id, source fingerprint and
/// samples as one still held shares it; only weak handles are kept.
fn intern_pcm(wave: u32, source: u64, pcm: formats::bgw::Music) -> Arc<formats::bgw::Music> {
    use std::sync::{Mutex, Weak};
    type Table = std::collections::HashMap<(u32, u64), Weak<formats::bgw::Music>>;
    static TABLE: Mutex<Option<Table>> = Mutex::new(None);
    let mut table = TABLE.lock().unwrap_or_else(|e| e.into_inner());
    let table = table.get_or_insert_with(Default::default);
    if let Some(shared) = table.get(&(wave, source)).and_then(Weak::upgrade) {
        if *shared == pcm {
            return shared;
        }
        return Arc::new(pcm);
    }
    let pcm = Arc::new(pcm);
    table.insert((wave, source), Arc::downgrade(&pcm));
    if table.len() > 16_384 {
        table.retain(|_, w| w.strong_count() > 0);
    }
    pcm
}
pub(crate) fn bake_sound(root: &Path, wave: u32) -> Result<Sound, String> {
    use std::io::Read;
    let path = root
        .join(formats::sewave::wave_path(wave))
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if !path.starts_with(root) {
        return Err("Action wave escaped owned install".into());
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|e| e.to_string())?
        .take(16 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > 16 * 1024 * 1024 {
        return Err("Action wave exceeds16MiB".into());
    }
    let source = fingerprint(&bytes);
    let header = formats::sewave::parse_header(&bytes).map_err(|e| e.to_string())?;
    if header.wave_id != wave {
        return Err("Action wave identity mismatch".into());
    }
    let external_decode = header.encoding == formats::sewave::Encoding::Atrac3;
    if external_decode {
        bytes = crate::external_decode::decode_atrac3(
            crate::external_decode::ffmpeg().as_deref(),
            &bytes,
        )?
        .ok_or("Action wave ATRAC3 decoder unavailable")?;
    }
    let mut pcm = formats::sewave::decode(&bytes).map_err(|e| e.to_string())?;
    // Sequence loop/keep-resident metadata is unresolved: these are finite one-shots.
    pcm.loop_start = None;
    Ok(Sound {
        wave,
        source,
        external_decode,
        pcm: crate::held::Held::new(pcm),
    })
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cache {
    pub entries: Vec<Entry>,
}

/// Whether an action's effects are the same for every race, so that a cache
/// may keep race 1's entry for all: spells, monster TP moves and job abilities
/// (one file each), and the dances, wards and effusions, whose per-race files differ
/// in the body clips and weapon trails (and, for an effusion, in a few
/// timings) and hold the same particles and sounds.
pub fn shared_by_races(category: u8) -> bool {
    use world_core::ability_effects as abilities;
    matches!(
        category,
        SPELL_CATEGORY
            | world_core::monster_skills::CATEGORY
            | abilities::CATEGORY
            | abilities::DANCE_CATEGORY
            | abilities::WARD_CATEGORY
    )
}
impl Entry {
    /// The file whose body clips `race` plays for this entry: its own, or for
    /// an entry kept once for every race ([`shared_by_races`]) that race's.
    pub fn motion_file(&self, race: u8) -> u32 {
        use world_core::ability_effects::{DANCE_CATEGORY, WARD_CATEGORY};
        LookRace::ALL
            .into_iter()
            .find(|r| *r as u8 == race && race != self.key.race)
            .filter(|_| matches!(self.key.category, DANCE_CATEGORY | WARD_CATEGORY))
            .and_then(|r| resource_slot(self.key.category, self.animation, r, true).ok())
            .unwrap_or(self.slot)
    }
}

/// The client dispatch receives a result animation independently of gameplay
/// identity. Skeleton WS uses actor banks; it must never fall through to3400.
pub fn resource_slot(
    category: u8,
    animation: u16,
    race: LookRace,
    skeleton: bool,
) -> Result<u32, String> {
    let id = u32::from(animation);
    // An event-bank entry names its owned file id directly.
    if category == EVENT_BANK_CATEGORY || category == BATTLE_CATEGORY {
        return Ok(id);
    }
    if id > 4095 {
        return Err("Action animation exceeds12bits".into());
    }
    let value = match category {
        CAST_CATEGORY | TRUST_CAST_CATEGORY
            if (category == CAST_CATEGORY && CastFamily::decode(animation).is_some())
                || (category == TRUST_CAST_CATEGORY && trust_cast::known(animation)) =>
        {
            match race {
                LookRace::HumeMale => 7072,
                LookRace::HumeFemale => 10248,
                LookRace::ElvaanMale => 13424,
                LookRace::ElvaanFemale => 16600,
                LookRace::TarutaruMale | LookRace::TarutaruFemale => 19776,
                LookRace::Mithra => 23176,
                LookRace::Galka => 26352,
            }
        }
        4 | 8 => 2800 + id,
        5 | 9 => {
            if id < 100 {
                4912 + id
            } else {
                56485 + id
            }
        }
        6 | 10 => 4412 + id,
        7 | 11 => match id {
            0..=511 => 3900 + id,
            512..=1535 => 49647 + id,
            1536..=2047 => 59193 + id,
            _ => 84743 + id,
        },
        13 => 49391 + id,
        ACTOR_CATEGORY => 1300 + id,
        ITEM_USE_CATEGORY => item_use::file(animation).ok_or("Unknown item use effect action")?,
        SYNTHESIS_CATEGORY => {
            synthesis::file(animation).ok_or("Unknown synthesis effect action")?
        }
        3 if skeleton => {
            let index = match race {
                LookRace::HumeMale => 0,
                LookRace::HumeFemale => 1,
                LookRace::ElvaanMale => 2,
                LookRace::ElvaanFemale => 3,
                LookRace::TarutaruMale | LookRace::TarutaruFemale => 4,
                LookRace::Mithra => 5,
                LookRace::Galka => 6,
            };
            if id < 256 {
                [33227, 33995, 34763, 35531, 36299, 37067, 37835][index] + id
            } else {
                [61451, 61499, 61547, 61595, 61643, 61691, 61739][index] + id - 256
            }
        }
        // Dances and the Rune Fencer's wards and effusions: the client's
        // own dispatch reads a per-race run of files for each.
        14 | 15 if skeleton => {
            let index = match race {
                LookRace::HumeMale => 0,
                LookRace::HumeFemale => 1,
                LookRace::ElvaanMale => 2,
                LookRace::ElvaanFemale => 3,
                LookRace::TarutaruMale | LookRace::TarutaruFemale => 4,
                LookRace::Mithra => 5,
                LookRace::Galka => 6,
            };
            let base = if category == 14 {
                [58041, 58425, 58809, 59193, 59577, 59961, 60345]
            } else {
                [88035, 89571, 91107, 92643, 94179, 95715, 97251]
            };
            base[index] + id
        }
        3 | 14 | 15 if !skeleton => 3400 + id,
        _ => return Err("Action category requires an actor-specific routine dispatcher".into()),
    };
    Ok(value)
}

/// The owned literal/encoded MMB calibration (ROM/0/75.DAT and 126.DAT), as
/// the weather baker builds it, for event MMB scenery models
/// (SPEC-event-area-mmb-scenery). Only bakes have install access.
pub(crate) fn owned_mmb_calibration(
    root: &Path,
) -> Result<std::rc::Rc<formats::mmb_encoded::Decoder>, String> {
    let literal = std::fs::read(root.join("ROM/0/75.DAT")).map_err(|e| e.to_string())?;
    let encoded = std::fs::read(root.join("ROM/0/126.DAT")).map_err(|e| e.to_string())?;
    formats::mmb_encoded::Decoder::from_containers(&literal, &encoded)
        .map(std::rc::Rc::new)
        .map_err(|e| e.to_string())
}

/// Bake an event actor's own named programs from its owned monster model and
/// the resident system bank: scheduler set, particles, the model's semantic
/// points and every referenced TYPE3D wave's PCM. One entry per model; its
/// roots (at most three) are selected by name when an event starts one.
pub fn bake_actor(
    root: &Path,
    model: u16,
    names: &[[u8; 4]],
) -> Result<(Entry, Vec<crate::original_emote_effect::Skipped>), String> {
    let root = root.canonicalize().map_err(|e| e.to_string())?;
    let tables = formats::ftable::FileTables::open(&root).map_err(|e| e.to_string())?;
    let slot = resource_slot(ACTOR_CATEGORY, model, LookRace::HumeMale, true)?;
    let load = |id: u32| -> Result<Vec<u8>, String> {
        use std::io::Read;
        let relative = tables
            .resolve(id as usize)
            .ok_or("Missing owned actor resource")?
            .relative_path();
        let path = root
            .join(relative)
            .canonicalize()
            .map_err(|e| e.to_string())?;
        if !path.starts_with(&root) {
            return Err("Actor source escaped owned install".into());
        }
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .map_err(|e| e.to_string())?
            .take(16 * 1024 * 1024 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        if bytes.len() > 16 * 1024 * 1024 {
            return Err("Actor source exceeds16MiB".into());
        }
        Ok(bytes)
    };
    let bytes = load(slot)?;
    let (program, particles, mut skipped, _) =
        crate::original_emote::resolve_event_action_program_roots(
            &bytes,
            Some(load(0)?),
            &bytes,
            names,
            owned_mmb_calibration(&root)?,
        )?;
    let records = formats::rom::walk_chunks_raw_tags(&bytes).map_err(|e| e.to_string())?;
    let skeleton = records
        .iter()
        .find(|r| r.declared & 0x7f == 0x29)
        .ok_or("Actor model lacks skeleton")?;
    let semantics =
        formats::skeleton::parse_semantic_table(&bytes, skeleton).map_err(|e| e.to_string())?;
    let points = semantics
        .points
        .into_iter()
        .enumerate()
        .map(|(index, p)| crate::original_emote_particle::Point {
            index: index as u8,
            bone: p.bone,
            offset: p.offset,
            rotation: p.rotation,
        })
        .collect();
    let waves: std::collections::BTreeSet<_> = particles
        .generators()
        .iter()
        .filter_map(|g| g.wave())
        .chain(
            program
                .programs
                .iter()
                .flat_map(|p| p.commands.iter())
                .filter(|i| matches!(i.opcode, 0x0a | 0x0b | 0x53 | 0x60))
                .filter_map(|i| i.link),
        )
        .collect();
    let mut sounds = Vec::new();
    for wave in waves {
        match bake_sound(&root, wave) {
            Ok(sound) => sounds.push(sound),
            Err(error) => skipped.push(crate::original_emote_effect::Skipped {
                at: 0,
                name: *b"snd?",
                reason: format!("wave{wave} PCM unavailable: {error}"),
            }),
        }
    }
    let entry = Entry {
        fire_provenance: None,
        trails: Vec::new(),
        actor_resources: None,
        cast: None,
        sounds,
        key: Key {
            category: ACTOR_CATEGORY,
            action: model,
            race: LookRace::HumeMale as u8,
        },
        animation: model,
        slot,
        source: fingerprint(&bytes),
        window: 3600,
        tracks: Vec::new(),
        program: Some(program),
        particles,
        points,
    };
    entry.validate()?;
    Ok((entry, skipped))
}
/// Bake one event-started routine `name` resolved in owned file `file` (a PC
/// event motion bank or an area file) with the resident system bank, using
/// `skeleton`'s semantic points (the actor's race MOVE file, or an area
/// caster's skeleton source), plus every referenced TYPE3D wave's PCM. The
/// program set equals the one the strict host resolves for that start.
pub fn bake_event_bank(
    root: &Path,
    file: u16,
    race: LookRace,
    skeleton: u32,
    name: [u8; 4],
) -> Result<(Entry, Vec<crate::original_emote_effect::Skipped>), String> {
    let root = root.canonicalize().map_err(|e| e.to_string())?;
    let tables = formats::ftable::FileTables::open(&root).map_err(|e| e.to_string())?;
    let load = |id: u32| -> Result<Vec<u8>, String> {
        use std::io::Read;
        let relative = tables
            .resolve(id as usize)
            .ok_or("Missing owned event resource")?
            .relative_path();
        let path = root
            .join(relative)
            .canonicalize()
            .map_err(|e| e.to_string())?;
        if !path.starts_with(&root) {
            return Err("Event source escaped owned install".into());
        }
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .map_err(|e| e.to_string())?
            .take(32 * 1024 * 1024 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        if bytes.len() > 32 * 1024 * 1024 {
            return Err("Event source exceeds32MiB".into());
        }
        Ok(bytes)
    };
    let bytes = load(u32::from(file))?;
    let movement = load(skeleton)?;
    let (program, particles, mut skipped) =
        crate::original_emote::resolve_event_action_program_baked(
            &bytes,
            Some(load(0)?),
            &movement,
            name,
            owned_mmb_calibration(&root)?,
        )?;
    // A routine that can present nothing needs no entry: the event runtime
    // counts its start as a no-op from the same program-set test.
    if !program.presents_effects() {
        return Err(format!(
            "{NO_PRESENTATION}: {} in file {file}",
            String::from_utf8_lossy(&name)
        ));
    }
    let records = formats::rom::walk_chunks(&movement).map_err(|e| e.to_string())?;
    let record = records
        .iter()
        .find(|r| r.declared & 0x7f == 0x29)
        .ok_or("Event skeleton source lacks a skeleton")?;
    let semantics =
        formats::skeleton::parse_semantic_table(&movement, record).map_err(|e| e.to_string())?;
    let points = semantics
        .points
        .into_iter()
        .enumerate()
        .map(|(index, p)| crate::original_emote_particle::Point {
            index: index as u8,
            bone: p.bone,
            offset: p.offset,
            rotation: p.rotation,
        })
        .collect();
    let waves: std::collections::BTreeSet<_> = particles
        .generators()
        .iter()
        .filter_map(|g| g.wave())
        .chain(
            program
                .programs
                .iter()
                .flat_map(|p| p.commands.iter())
                // Op 2 with a numeric name starts a sound, as in `bake`.
                .filter(|i| {
                    matches!(i.opcode, 0x0a | 0x0b | 0x53 | 0x60)
                        || i.opcode == 2
                            && i.args
                                .first()
                                .is_some_and(|v| v.to_le_bytes().iter().all(u8::is_ascii_digit))
                })
                .filter_map(|i| i.link),
        )
        .collect();
    let mut sounds = Vec::new();
    for wave in waves {
        match bake_sound(&root, wave) {
            Ok(sound) => sounds.push(sound),
            Err(error) => skipped.push(crate::original_emote_effect::Skipped {
                at: 0,
                name: *b"snd?",
                reason: format!("wave{wave} PCM unavailable: {error}"),
            }),
        }
    }
    let entry = Entry {
        fire_provenance: None,
        trails: Vec::new(),
        actor_resources: None,
        cast: None,
        sounds,
        key: Key {
            category: EVENT_BANK_CATEGORY,
            action: file,
            race: race as u8,
        },
        animation: file,
        slot: u32::from(file),
        source: fingerprint(&bytes),
        window: 3600,
        tracks: Vec::new(),
        program: Some(program),
        particles,
        points,
    };
    entry.validate()?;
    Ok((entry, skipped))
}
/// The type-0x54 records of `bytes` that the program's op 0x2C steps name.
fn weapon_trails(
    bytes: &[u8],
    program: &scheduler::ProgramSet,
    skipped: &mut Vec<crate::original_emote_effect::Skipped>,
) -> Result<Vec<trail::Trail>, String> {
    let named: std::collections::BTreeSet<[u8; 4]> = program
        .programs
        .iter()
        .flat_map(|p| &p.commands)
        .filter(|i| i.opcode == 0x2c && i.args.len() >= trail::WORDS)
        .map(|i| i.args[0].to_le_bytes())
        .collect();
    if named.is_empty() {
        return Ok(Vec::new());
    }
    let records = formats::rom::walk_chunks_raw_tags(bytes).map_err(|e| e.to_string())?;
    let mut trails = std::collections::BTreeMap::new();
    for tag in named {
        let found = records
            .iter()
            .find(|r| r.declared & 0x7f == 0x54 && r.tag[..3] == tag[..3]);
        let read = found
            .ok_or("no such weapon trail".to_string())
            .and_then(|r| {
                let end = r.offset + r.region();
                let payload = bytes.get(r.payload_at()..end).ok_or("truncated trail")?;
                trail::Trail::decode(r.tag, payload)
            });
        match read {
            Ok(t) => drop(trails.insert(t.name, t)),
            Err(reason) => skipped.push(crate::original_emote_effect::Skipped {
                at: 0,
                name: tag,
                reason,
            }),
        }
    }
    Ok(trails.into_values().collect())
}
pub fn bake(
    root: &Path,
    race: LookRace,
    category: u8,
    action: u16,
    animation: u16,
) -> Result<(Entry, Vec<crate::original_emote_effect::Skipped>), String> {
    let root = root.canonicalize().map_err(|e| e.to_string())?;
    let tables = formats::ftable::FileTables::open(&root).map_err(|e| e.to_string())?;
    let slot = resource_slot(category, animation, race, true)?;
    let load = |id: u32| -> Result<Vec<u8>, String> {
        use std::io::Read;
        let relative = tables
            .resolve(id as usize)
            .ok_or("Missing owned action resource")?
            .relative_path();
        let path = root
            .join(relative)
            .canonicalize()
            .map_err(|e| e.to_string())?;
        if !path.starts_with(&root) {
            return Err("Action source escaped owned install".into());
        }
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .map_err(|e| e.to_string())?
            .take(16 * 1024 * 1024 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        if bytes.len() > 16 * 1024 * 1024 {
            return Err("Action source exceeds16MiB".into());
        }
        Ok(bytes)
    };
    let bytes = load(slot)?;
    let system = load(0)?;
    let movement =
        crate::rig_probe::read_source(&root, crate::original_ranged::movement_source(race)?)?;
    let mut heads = Vec::new();
    let mut actor_resources = None;
    if category == CAST_CATEGORY && CastFamily::decode(animation) == Some(CastFamily::Song) {
        let tables = crate::pc_geometry::Tables::open(&root)?;
        let (empty_ranged_slot, _, empty) =
            tables.slot_file(&root, race, formats::pc_tables::ModelSlot::Ranged, 0)?;
        let info = formats::equipment_info::collect(&empty)
            .map_err(|e| e.to_string())?
            .ok_or("Owned empty ranged model lacks info")?;
        let mut resources = ActorResources {
            empty_ranged_class: info.raw[14] as i8,
            empty_ranged_slot,
            empty_ranged_source: fingerprint(&empty),
            heads: Vec::new(),
        };
        for model in 0..16 {
            let (slot, _, bytes) =
                tables.slot_file(&root, race, formats::pc_tables::ModelSlot::Face, model)?;
            resources.heads.push((slot, fingerprint(&bytes)));
            heads.push(bytes);
        }
        actor_resources = Some(resources);
    }
    let (program, particles, mut skipped, cast) = if category == CAST_CATEGORY {
        if action != animation {
            return Err("Invalid cast family binding".into());
        }
        let family = CastFamily::decode(animation).ok_or("Unknown cast family")?;
        let (p, particles, skipped, roots) =
            crate::original_emote::resolve_action_program_with_heads(
                &bytes,
                Some(system),
                &movement,
                &family.routines(),
                &heads,
            )?;
        (
            p,
            particles,
            skipped,
            Some(CastHooks {
                stop: roots[1],
                release: roots[2],
            }),
        )
    } else {
        let (p, particles, skipped) = crate::original_emote::resolve_action_program(
            &bytes,
            Some(system),
            &movement,
            *b"main",
        )?;
        (p, particles, skipped, None)
    };
    let records = formats::rom::walk_chunks(&movement).map_err(|e| e.to_string())?;
    let skeleton = records
        .iter()
        .find(|r| r.declared & 0x7f == 0x29)
        .ok_or("Action movement lacks skeleton")?;
    let semantics =
        formats::skeleton::parse_semantic_table(&movement, skeleton).map_err(|e| e.to_string())?;
    let points = semantics
        .points
        .into_iter()
        .enumerate()
        .map(|(index, p)| crate::original_emote_particle::Point {
            index: index as u8,
            bone: p.bone,
            offset: p.offset,
            rotation: p.rotation,
        })
        .collect();
    let ids: std::collections::BTreeSet<_> = particles
        .generators()
        .iter()
        .filter_map(|g| g.wave())
        .chain(
            program
                .programs
                .iter()
                .flat_map(|p| p.commands.iter())
                .filter(|i| {
                    matches!(i.opcode, 0x0a | 0x0b | 0x53 | 0x60)
                        || i.opcode == 2
                            && i.args
                                .first()
                                .is_some_and(|v| v.to_le_bytes().iter().all(u8::is_ascii_digit))
                })
                .filter_map(|i| i.link),
        )
        .collect();
    let mut sounds = Vec::new();
    for wave in ids {
        match bake_sound(&root, wave) {
            Ok(sound) => sounds.push(sound),
            Err(error) => skipped.push(crate::original_emote_effect::Skipped {
                at: 0,
                name: *b"snd?",
                reason: format!("wave{wave} PCM unavailable: {error}"),
            }),
        }
    }
    let mut source = fingerprint(&bytes);
    if let Some(actor) = &actor_resources {
        let mut provenance = source.to_le_bytes().to_vec();
        provenance.extend(actor.empty_ranged_source.to_le_bytes());
        for (_, hash) in &actor.heads {
            provenance.extend(hash.to_le_bytes());
        }
        source = fingerprint(&provenance);
    }
    let mut entry = Entry {
        fire_provenance: None,
        trails: weapon_trails(&bytes, &program, &mut skipped)?,
        actor_resources,
        cast,
        sounds,
        key: Key {
            category,
            action,
            race: race as u8,
        },
        animation,
        slot,
        source,
        window: if cast.is_some() { 3600 } else { WINDOW },
        tracks: Vec::new(),
        program: Some(program),
        particles,
        points,
    };
    if category == 4
        && action == 144
        && animation == 144
        && slot == 2944
        && entry
            .particles
            .generators()
            .iter()
            .any(|g| g.is_fire_mesh32())
    {
        // This constructor is reached only after the exact generator and
        // resident mesh chunks were checked by the source loader.
        entry.fire_provenance = Some(FireProvenance {
            generator_sha256: FIRE_GENERATOR_SHA256,
            mesh_sha256: FIRE_MESH_SHA256,
            converted_sha256: entry.converted_particle_sha256()?,
        });
    }
    entry.validate()?;
    Ok((entry, skipped))
}

fn put_sound(b: &mut Vec<u8>, sound: &Sound) -> Result<(), String> {
    let extent = 23usize
        .checked_add(
            sound
                .pcm
                .samples
                .len()
                .checked_mul(2)
                .ok_or("PCM size overflow")?,
        )
        .ok_or("PCM extent overflow")?;
    if b.len().checked_add(extent).is_none_or(|n| n > MAX_BYTES) {
        return Err("Action PCM bank exceeds 3 GiB".into());
    }
    b.extend(sound.wave.to_le_bytes());
    b.extend(sound.source.to_le_bytes());
    b.push(u8::from(sound.external_decode));
    b.extend(sound.pcm.rate.to_le_bytes());
    b.extend(sound.pcm.channels.to_le_bytes());
    b.extend((sound.pcm.samples.len() as u32).to_le_bytes());
    for sample in &sound.pcm.samples {
        b.extend(sample.to_le_bytes());
    }
    Ok(())
}
impl Entry {
    fn converted_particle_sha256(&self) -> Result<[u8; 32], String> {
        let schedules: Vec<_> = self.tracks.iter().map(|(_, s)| s.clone()).collect();
        Ok(crate::external_decode::sha256(
            &crate::bundle::encode_action_particles(&self.particles, &schedules)?,
        ))
    }

    /// Checked local-cache binding, not a guarantee against intentional forgery.
    pub fn has_fire_provenance(&self) -> bool {
        self.fire_provenance.is_some()
    }

    fn validate(&self) -> Result<(), String> {
        // re723: a battle key keeps its routine's fifth bit in the race
        // byte (`battle::key`); the race is its low nibble. re778: a wide
        // creature key keeps its model band in the top three bits; it must
        // decode as a creature.
        let race_code = if self.key.category == BATTLE_CATEGORY {
            if battle::wide(self.key)
                && !matches!(
                    battle::decode(self.key),
                    Some((battle::Owner::Creature(_), _))
                )
            {
                return Err("Invalid wide battle key".into());
            }
            self.key.race & !(0x10 | battle::WIDE_MASK)
        } else {
            self.key.race
        };
        let race = LookRace::ALL
            .into_iter()
            .find(|r| *r as u8 == race_code)
            .ok_or("Invalid action race")?;
        if self.slot != resource_slot(self.key.category, self.animation, race, true)?
            || self.source == 0
            || !(1..=3600).contains(&self.window)
            || self.tracks.len() > 4
            || self.tracks.iter().any(|(flags, _)| *flags > 3)
            || self.tracks.windows(2).any(|p| p[0].0 >= p[1].0)
        {
            return Err("Invalid action effect binding".into());
        }
        if self.key.category == EVENT_BANK_CATEGORY
            && !self.program.as_ref().is_some_and(|p| p.presents_effects())
        {
            return Err(format!("{NO_PRESENTATION}; it holds no event-bank entry"));
        }
        if self.points.len() > 128
            || self.points.iter().enumerate().any(|(i, p)| {
                p.index() != i as u8
                    || p.bone() >= 256
                    || p.offset
                        .iter()
                        .chain(&p.rotation)
                        .any(|v| !v.is_finite() || v.abs() > 32.)
            })
        {
            return Err("Invalid action semantic table".into());
        }
        if self.sounds.len() > 256 || self.sounds.windows(2).any(|s| s[0].wave >= s[1].wave) {
            return Err("Duplicate/excessive action PCM bank".into());
        }
        for sound in &self.sounds {
            sound.validate()?;
        }
        if let Some(actor) = &self.actor_resources {
            if self.key.category != CAST_CATEGORY
                || self.key.action != CastFamily::Song as u16
                || actor.heads.len() != 16
                || actor.empty_ranged_slot == 0
                || actor.empty_ranged_source == 0
                || actor
                    .heads
                    .iter()
                    .any(|(slot, source)| *slot == 0 || *source == 0)
            {
                return Err("Invalid actor invocation resources".into());
            }
        }
        if let Some(hooks) = self.cast {
            let program = self
                .program
                .as_ref()
                .ok_or("Cast hooks need structured program")?;
            let family = CastFamily::decode(self.key.action).ok_or("Invalid cast family")?;
            if self.key.category != CAST_CATEGORY
                || self.animation != self.key.action
                || self.window != 3600
                || program
                    .programs
                    .get(hooks.stop as usize)
                    .is_none_or(|p| p.name != family.routines()[1])
                || program
                    .programs
                    .get(hooks.release as usize)
                    .is_none_or(|p| p.name != family.routines()[2])
                || program
                    .programs
                    .get(program.entry as usize)
                    .is_none_or(|p| p.name != family.routines()[0])
            {
                return Err("Invalid cast hooks".into());
            }
        } else if self.key.category == CAST_CATEGORY {
            return Err("Cast binding missing hooks".into());
        }
        self.particles.validate(256)?;
        if let Some(proof) = &self.fire_provenance {
            let mut candidates = self
                .particles
                .generators()
                .iter()
                .filter(|g| g.is_fire_mesh32());
            let g = candidates
                .next()
                .ok_or("Fire provenance missing generator")?;
            let visual = g
                .visual()
                .and_then(|i| self.particles.visuals().get(i))
                .ok_or("Fire provenance missing visual")?;
            let layer = visual.layer();
            if self.key.category != 4
                || self.key.action != 144
                || self.animation != 144
                || self.slot != 2944
                || proof.generator_sha256 != FIRE_GENERATOR_SHA256
                || proof.mesh_sha256 != FIRE_MESH_SHA256
                || proof.converted_sha256 != self.converted_particle_sha256()?
                || candidates.next().is_some()
                || visual.name() != *b"hi17"
                || visual.kind() != crate::original_emote_particle::VisualKind::Mesh
                || visual.frame_count() != 1
                || layer.mesh.vertices.len() != 144
                || layer.mesh.indices.len() != 144
                || layer.opacity.iter().filter(|v| **v == 0.).count() != 72
                || layer.opacity.iter().filter(|v| **v == 1.).count() != 72
            {
                return Err("Fire provenance/resource mismatch".into());
            }
        }
        if let Some(program) = &self.program {
            program.validate(self.particles.generators().len())?;
        }
        if self.trails.len() > MAX_TRAILS || self.trails.windows(2).any(|p| p[0].name >= p[1].name)
        {
            return Err("Duplicate or excessive weapon trails".into());
        }
        for (_, s) in &self.tracks {
            s.validate(self.particles.generators().len(), self.window)?;
        }
        Ok(())
    }
}
impl Cache {
    pub fn entry(&self, key: Key) -> Option<&Entry> {
        self.entries
            .binary_search_by_key(&key, |e| e.key)
            .ok()
            .map(|i| &self.entries[i])
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.entries.len() > MAX_ENTRIES || self.entries.windows(2).any(|p| p[0].key >= p[1].key)
        {
            return Err("Duplicate or excessive action effect bindings".into());
        }
        let mut bank = std::collections::BTreeMap::new();
        for e in &self.entries {
            e.validate()?;
            for sound in &e.sounds {
                if let Some(existing) = bank.insert((sound.wave, sound.source), sound) {
                    if existing != sound {
                        return Err("Conflicting shared action PCM identity".into());
                    }
                }
            }
        }
        if bank.len() > MAX_WAVES {
            return Err("Excessive shared action PCM resources".into());
        }
        Ok(())
    }
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        let mut b = Vec::new();
        b.extend(MAGIC);
        // re778: version 8 only for a cache holding a wide battle key (a
        // creature model from 2047); every other cache keeps its 6 or 7
        // bytes. Version 8 carries version 7's provenance byte.
        // Version 9 only for a cache holding weapon trails; it carries what
        // version 8 does.
        let version = if self.entries.iter().any(|e| !e.trails.is_empty()) {
            9u32
        } else if self.entries.iter().any(|e| battle::wide(e.key)) {
            8u32
        } else if self.entries.iter().any(|e| e.fire_provenance.is_some()) {
            7u32
        } else {
            6u32
        };
        b.extend(version.to_le_bytes());
        b.extend((self.entries.len() as u32).to_le_bytes());
        let mut unique = std::collections::BTreeMap::new();
        for e in &self.entries {
            for sound in &e.sounds {
                unique.insert((sound.wave, sound.source), sound);
            }
        }
        let bank: Vec<_> = unique.into_values().collect();
        b.extend((bank.len() as u32).to_le_bytes());
        for sound in &bank {
            put_sound(&mut b, sound)?;
        }
        let indices: std::collections::BTreeMap<_, _> = bank
            .iter()
            .enumerate()
            .map(|(n, s)| ((s.wave, s.source), n as u32))
            .collect();
        for e in &self.entries {
            b.push(e.key.category);
            b.extend(e.key.action.to_le_bytes());
            b.push(e.key.race);
            b.extend(e.animation.to_le_bytes());
            b.extend(e.window.to_le_bytes());
            b.extend(e.slot.to_le_bytes());
            b.extend(e.source.to_le_bytes());
            b.push(e.points.len() as u8);
            for p in &e.points {
                b.push(p.index);
                b.extend(p.bone.to_le_bytes());
                for v in p.offset.into_iter().chain(p.rotation) {
                    b.extend(v.to_le_bytes());
                }
            }
            b.push(e.tracks.len() as u8);
            for (target, _) in &e.tracks {
                b.push(*target);
            }
            let schedules: Vec<_> = e.tracks.iter().map(|(_, s)| s.clone()).collect();
            let data = crate::bundle::encode_action_particles(&e.particles, &schedules)?;
            b.extend((data.len() as u32).to_le_bytes());
            b.extend(data);
            let program = self.program_bytes(e)?;
            b.extend((program.len() as u32).to_le_bytes());
            b.extend(program);
            b.extend((e.sounds.len() as u16).to_le_bytes());
            for sound in &e.sounds {
                b.extend(indices[&(sound.wave, sound.source)].to_le_bytes());
            }
            if let Some(hooks) = e.cast {
                b.push(1);
                b.extend(hooks.stop.to_le_bytes());
                b.extend(hooks.release.to_le_bytes());
            } else {
                b.push(0);
            }
            if let Some(actor) = &e.actor_resources {
                b.push(1);
                b.push(actor.empty_ranged_class as u8);
                b.extend(actor.empty_ranged_slot.to_le_bytes());
                b.extend(actor.empty_ranged_source.to_le_bytes());
                for (slot, source) in &actor.heads {
                    b.extend(slot.to_le_bytes());
                    b.extend(source.to_le_bytes());
                }
            } else {
                b.push(0);
            }
            if version >= 7 {
                if let Some(proof) = &e.fire_provenance {
                    b.push(1);
                    b.extend(proof.generator_sha256);
                    b.extend(proof.mesh_sha256);
                    b.extend(proof.converted_sha256);
                } else {
                    b.push(0);
                }
            }
            if version >= 9 {
                b.push(e.trails.len() as u8);
                for t in &e.trails {
                    b.extend(t.name);
                    b.extend((t.payload().len() as u16).to_le_bytes());
                    b.extend(t.payload());
                }
            }
            if b.len() > MAX_BYTES - 8 {
                return Err("Action effects cache exceeds 3 GiB".into());
            }
        }
        b.extend(fingerprint(&b).to_le_bytes());
        Ok(b)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < 24
            || bytes.len() > MAX_BYTES
            || &bytes[..8] != MAGIC
            || !matches!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 1..=9)
            || fingerprint(&bytes[..bytes.len() - 8])
                != u64::from_le_bytes(bytes[bytes.len() - 8..].try_into().unwrap())
        {
            return Err("Invalid action effects cache framing".into());
        }
        let version = u32::from_le_bytes(bytes[8..12].try_into().unwrap());
        struct Read<'a> {
            b: &'a [u8],
            at: usize,
        }
        impl<'a> Read<'a> {
            fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
                let end = self
                    .at
                    .checked_add(n)
                    .ok_or("Action cache offset overflow")?;
                let v = self.b.get(self.at..end).ok_or("Truncated action cache")?;
                self.at = end;
                Ok(v)
            }
            fn u8(&mut self) -> Result<u8, String> {
                Ok(self.take(1)?[0])
            }
            fn u16(&mut self) -> Result<u16, String> {
                Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
            }
            fn u32(&mut self) -> Result<u32, String> {
                Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
            }
        }
        fn pcm(rate: u32, channels: u16, bytes: &[u8]) -> Result<formats::bgw::Music, String> {
            let pcm = formats::bgw::Music {
                rate,
                channels,
                loop_start: None,
                samples: bytes
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|b| i16::from_le_bytes(*b))
                    .collect(),
            };
            pcm.validate().map_err(|e| e.to_string())?;
            Ok(pcm)
        }
        fn sound(r: &mut Read<'_>) -> Result<Sound, String> {
            let start = r.at;
            let wave = r.u32()?;
            let source = u64::from_le_bytes(r.take(8)?.try_into().unwrap());
            let external_decode = match r.u8()? {
                0 => false,
                1 => true,
                _ => return Err("Invalid action PCM provenance".into()),
            };
            let rate = r.u32()?;
            let channels = r.u16()?;
            let count = r.u32()? as usize;
            if count > 8 * 1024 * 1024 {
                return Err("Action PCM length exceeded".into());
            }
            let bytes = r.take(count * 2)?;
            let mut sound = Sound {
                wave,
                source,
                external_decode,
                pcm: crate::held::Held::from_bytes(
                    &r.b[start..r.at],
                    intern_pcm(wave, source, pcm(rate, channels, bytes)?),
                    |b| {
                        let wave = u32::from_le_bytes(b[..4].try_into().unwrap());
                        let source = u64::from_le_bytes(b[4..12].try_into().unwrap());
                        let rate = u32::from_le_bytes(b[13..17].try_into().unwrap());
                        let channels = u16::from_le_bytes(b[17..19].try_into().unwrap());
                        Ok(intern_pcm(wave, source, pcm(rate, channels, &b[23..])?))
                    },
                ),
            };
            sound.validate()?;
            sound.pcm.let_go();
            Ok(sound)
        }
        let mut r = Read {
            b: &bytes[..bytes.len() - 8],
            at: 12,
        };
        let count = r.u32()? as usize;
        if count > MAX_ENTRIES {
            return Err("Action cache count exceeded".into());
        }
        let mut bank = Vec::new();
        if version >= 6 {
            let count = r.u32()? as usize;
            if count > MAX_WAVES {
                return Err("Shared action PCM count exceeded".into());
            }
            for _ in 0..count {
                bank.push(sound(&mut r)?);
            }
            if bank
                .windows(2)
                .any(|p| (p[0].wave, p[0].source) >= (p[1].wave, p[1].source))
            {
                return Err("Noncanonical shared action PCM bank".into());
            }
        }
        let mut used = std::collections::BTreeSet::new();
        let mut entries = Vec::with_capacity(count);
        for _ in 0..count {
            let key = Key {
                category: r.u8()?,
                action: r.u16()?,
                race: r.u8()?,
            };
            // re778: wide creature keys exist from version 8 on.
            if version < 8 && battle::wide(key) {
                return Err("Wide battle key in an action cache before version 8".into());
            }
            let animation = r.u16()?;
            let window = r.u16()?;
            let slot = r.u32()?;
            let source = u64::from_le_bytes(r.take(8)?.try_into().unwrap());
            let point_count = r.u8()?;
            if point_count > 128 {
                return Err("Action semantic count exceeded".into());
            }
            let mut points = Vec::new();
            for _ in 0..point_count {
                let index = r.u8()?;
                let bone = r.u16()?;
                let mut f = || -> Result<[f32; 3], String> {
                    let mut out = [0.; 3];
                    for v in &mut out {
                        *v = f32::from_le_bytes(r.take(4)?.try_into().unwrap());
                        if !v.is_finite() {
                            return Err("Nonfinite action semantic point".into());
                        }
                    }
                    Ok(out)
                };
                let offset = f()?;
                let rotation = f()?;
                points.push(crate::original_emote_particle::Point {
                    index,
                    bone,
                    offset,
                    rotation,
                });
            }
            let n = r.u8()?;
            if n > 4 {
                return Err("Action target role count exceeded".into());
            }
            let mut roles = Vec::new();
            for _ in 0..n {
                let flags = r.u8()?;
                if flags > 3 {
                    return Err("Invalid action target role".into());
                }
                roles.push(flags);
            }
            let length = r.u32()? as usize;
            let (particles, schedules) = crate::bundle::decode_action_particles(r.take(length)?)?;
            if schedules.len() != roles.len() {
                return Err("Action roles disagree with schedule count".into());
            }
            let program = if version >= 2 {
                let n = r.u32()? as usize;
                if n == 0 {
                    None
                } else {
                    Some(scheduler::ProgramSet::decode(r.take(n)?)?)
                }
            } else {
                None
            };
            let mut sounds = Vec::new();
            if version >= 3 {
                let count = r.u16()?;
                if count > 256 {
                    return Err("Action PCM count exceeded".into());
                }
                for _ in 0..count {
                    if version >= 6 {
                        let index = r.u32()? as usize;
                        used.insert(index);
                        sounds.push(
                            bank.get(index)
                                .ok_or("Action PCM reference outside bank")?
                                .clone(),
                        );
                    } else {
                        sounds.push(sound(&mut r)?);
                    }
                }
            }
            let cast = if version >= 4 {
                match r.u8()? {
                    0 => None,
                    1 => Some(CastHooks {
                        stop: r.u16()?,
                        release: r.u16()?,
                    }),
                    _ => return Err("Invalid cast hooks flag".into()),
                }
            } else {
                None
            };
            let actor_resources = if version >= 5 {
                match r.u8()? {
                    0 => None,
                    1 => {
                        let empty_ranged_class = r.u8()? as i8;
                        let empty_ranged_slot = r.u32()?;
                        let empty_ranged_source =
                            u64::from_le_bytes(r.take(8)?.try_into().unwrap());
                        let mut heads = Vec::new();
                        for _ in 0..16 {
                            heads.push((
                                r.u32()?,
                                u64::from_le_bytes(r.take(8)?.try_into().unwrap()),
                            ));
                        }
                        Some(ActorResources {
                            empty_ranged_class,
                            empty_ranged_slot,
                            empty_ranged_source,
                            heads,
                        })
                    }
                    _ => return Err("Invalid actor resource flag".into()),
                }
            } else {
                None
            };
            let fire_provenance = if version >= 7 {
                match r.u8()? {
                    0 => None,
                    1 => Some(FireProvenance {
                        generator_sha256: r.take(32)?.try_into().unwrap(),
                        mesh_sha256: r.take(32)?.try_into().unwrap(),
                        converted_sha256: r.take(32)?.try_into().unwrap(),
                    }),
                    _ => return Err("Invalid Fire provenance marker".into()),
                }
            } else {
                None
            };
            let mut trails = Vec::new();
            if version >= 9 {
                for _ in 0..r.u8()? {
                    let name = r.take(4)?.try_into().unwrap();
                    let length = usize::from(r.u16()?);
                    trails.push(trail::Trail::decode(name, r.take(length)?)?);
                }
            }
            let mut entry = Entry {
                fire_provenance,
                trails,
                actor_resources,
                cast,
                sounds,
                key,
                animation,
                window,
                slot,
                source,
                particles,
                tracks: roles.into_iter().zip(schedules).collect(),
                points,
                program,
            };
            entry.validate()?;
            // Checked: what a file holds goes back to it until it is used.
            for visual in &mut entry.particles.visuals {
                visual.layer.let_go();
            }
            entries.push(entry);
        }
        if version == 8 && !entries.iter().any(|e| battle::wide(e.key)) {
            return Err("Noncanonical action cache version 8 without a wide key".into());
        }
        if version == 9 && entries.iter().all(|e| e.trails.is_empty()) {
            return Err("Noncanonical action cache version 9 without a weapon trail".into());
        }
        if version >= 6 && used.len() != bank.len() {
            return Err("Unreferenced shared action PCM resource".into());
        }
        if r.at != r.b.len() {
            return Err("Trailing action cache data".into());
        }
        let result = Self { entries };
        result.validate()?;
        Ok(result)
    }
    pub fn read(path: &Path) -> Result<Self, String> {
        use std::io::Read;
        let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
        // re804: one allocation of the file's size (a growing read doubled
        // the buffer past 2 GiB for the 1.1 GB cache).
        let size = file
            .metadata()
            .map_or(0, |m| m.len())
            .min(MAX_BYTES as u64 + 1);
        let mut bytes = Vec::with_capacity(size as usize + 1);
        (&file)
            .take(MAX_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        crate::held::reading(file, &bytes, || Self::decode(&bytes))
    }
    fn program_bytes(&self, entry: &Entry) -> Result<Vec<u8>, String> {
        entry
            .program
            .as_ref()
            .map_or_else(|| Ok(Vec::new()), scheduler::ProgramSet::encode)
    }
    pub fn write(&self, path: &Path) -> Result<(), String> {
        use std::io::Write;
        let bytes = self.encode()?;
        if bytes.len() > ROOM {
            eprintln!(
                "warning: {} holds {} bytes of the {MAX_BYTES} an action effects cache may; \
                 raise MAX_BYTES before it grows further",
                path.display(),
                bytes.len()
            );
        }
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|e| e.to_string())?
            .write_all(&bytes)
            .map_err(|e| e.to_string())
    }
}

/// re784: the weapon family of category-3 bank block `n` (15 banks each).
#[cfg(test)]
fn melee_skills_family(block: u16) -> Option<world_core::melee_skills::Skill> {
    use world_core::melee_skills::Skill::*;
    [
        Sword,
        HandToHand,
        Dagger,
        Axe,
        Scythe,
        Club,
        GreatAxe,
        GreatSword,
        Polearm,
        Staff,
        Katana,
        GreatKatana,
    ]
    .get(usize::from(block))
    .copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bound_holds_the_combined_job_and_level_99_cache() {
        // re793: v108's cache (813,937,712 B) with re788's `abilities` rows
        // (+163,084,601 B) and re791's `weaponskills99` rows (+156,683,638 B)
        // is 1,133,705,951 B.
        const COMBINED: usize = 813_937_712 + 163_084_601 + 156_683_638;
        // The whole `ui/actions.effects` of a game, before the last 17 job
        // abilities joined it: there must be room for far more than it.
        const SHIPPED: usize = 1_583_110_023;
        const { assert!(MAX_BYTES == 3 * 1024 * 1024 * 1024 && ROOM < MAX_BYTES) };
        const { assert!(COMBINED < SHIPPED && SHIPPED < ROOM / 4 * 3) };
        // Short framing and a missing file are still refused.
        let mut header = Vec::from(&MAGIC[..]);
        header.extend(7u32.to_le_bytes());
        assert!(Cache::decode(&header).is_err());
        assert!(Cache::read(Path::new("/nonexistent/actions.effects")).is_err());
    }
    /// re784: every retail weapon skill's bank is its own `animation`, and
    /// each owned bank up to 180 carries the group tag of its family and index
    /// (bank n: family (n - 1) / 15, index (n - 1) % 15 + 1, tag "FFi1"), the
    /// family order LandSandBoat's animations follow (sword, hand-to-hand,
    /// dagger, axe, scythe, club, great axe, great sword, polearm, staff,
    /// katana, great katana). A row's bank is in its own family's block.
    #[test]
    fn owned_weapon_skill_banks_are_laid_out_by_family() {
        let family_of = melee_skills_family;
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let tag = |bank: u16| {
            let slot = resource_slot(3, bank, LookRace::HumeMale, true).unwrap();
            let bytes = std::fs::read(formats::ftable::FileTables::path_for(
                root,
                &tables.resolve(slot as usize).unwrap(),
            ))
            .unwrap();
            formats::rom::walk_chunks_raw_tags(&bytes)
                .unwrap()
                .into_iter()
                .filter(|c| c.declared & 0x7f == 1)
                .map(|c| String::from_utf8_lossy(&c.tag).into_owned())
                .find(|t| t.ends_with('1') && t.bytes().all(|b| b.is_ascii_hexdigit()))
        };
        let mut checked = 0;
        for row in world_core::retail_weapon_skills::rows() {
            let bank = row.animation;
            if bank > 180 {
                continue;
            }
            let family = (bank - 1) / 15;
            let expected = format!("{:02}{:x}1", family, (bank - 1) % 15 + 1);
            assert_eq!(
                tag(bank).as_deref(),
                Some(expected.as_str()),
                "{}",
                row.name
            );
            assert_eq!(family_of(family), Some(row.family), "{}", row.name);
            checked += 1;
        }
        // re791's 28 rows at skill 290-357 add 19 banks up to 180 (re793).
        assert_eq!(checked, 142 + 19);
    }
    /// re708: the field bake's weapon-skill binding (Fast Blade, id 32, the
    /// legacy Warrior command) resolves the race's own WS bank, launches its
    /// particles and asks for the target's flinch with op 0x25, which the
    /// field predicates resolve to a full-strength front flinch. re784: its
    /// bank is its animation 1, not its id.
    #[test]
    fn owned_fast_blade_presents_and_asks_for_the_targets_flinch() {
        use scheduler::{Actor, Context, ReactionActor, Target};
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let (entry, _) = bake(Path::new(&root), LookRace::HumeMale, 3, 32, 1).unwrap();
        assert_eq!(entry.slot, 33228);
        let field = ReactionActor {
            state_backed: false,
            suppressed: false,
            excluded: false,
            alternate: false,
        };
        let actor = |entity| Actor {
            entity,
            reaction: Some(field),
            state: Some(holds::ActorHandle {
                entity,
                generation: 1,
            }),
            ..Default::default()
        };
        let context = Context {
            source: actor(0),
            targets: vec![Target {
                actor: actor(7),
                variables: Default::default(),
            }],
            enabled_content: 1,
            skip_unpresented_2c: true,
            ..Default::default()
        };
        let evaluated = entry
            .program
            .as_ref()
            .unwrap()
            .evaluate(&context, entry.window);
        assert!(evaluated
            .tracks
            .iter()
            .flat_map(|t| t.commands.iter())
            .any(|c| matches!(
                c.op,
                crate::original_emote_particle::ActionOp::Launch { .. }
            )));
        // Fast Blade's own bank first moves the target by op 0x23, which the
        // scheduler does not present: it says so and goes on, so the flinch
        // after it is still asked for.
        assert!(evaluated
            .diagnostics
            .iter()
            .any(|d| d.contains("op 23 is not yet presented")));
        assert!(evaluated.reactions.iter().any(|r| r.recipient == 7));
        assert!(!evaluated.trails.is_empty() && !entry.trails.is_empty());
        // Viper Bite's bank (32) still asks with op 0x25: a front flinch.
        let (viper, _) = bake(Path::new(&root), LookRace::HumeMale, 3, 17, 32).unwrap();
        let evaluated = viper
            .program
            .as_ref()
            .unwrap()
            .evaluate(&context, viper.window);
        let flinch = evaluated
            .reactions
            .iter()
            .find(|r| r.recipient == 7)
            .unwrap_or_else(|| panic!("{:?} {:?}", evaluated.reactions, evaluated.diagnostics));
        let resolved = flinch.resolve(Some(1.)).unwrap().unwrap();
        assert_eq!(resolved.family, *b"dfi?");
    }
    /// re711: every presented job ability is the owned client ability of its
    /// name (numeric row id and name row 512 + id) and its engine-authored
    /// bank is an owned job-ability effect file.
    #[test]
    fn ability_rows_are_owned_client_abilities() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let read = |slot: usize| {
            std::fs::read(formats::ftable::FileTables::path_for(
                root,
                &tables.resolve(slot).unwrap(),
            ))
            .unwrap()
        };
        let numeric = read(formats::weapon_skill_catalog::NUMERIC_SLOT);
        let numeric = formats::spell_records::SpellRecords::inspect(&numeric).unwrap();
        let names =
            formats::message::MessageTable::decode(&read(formats::weapon_skill_catalog::NAME_SLOT))
                .unwrap();
        for row in world_core::ability_effects::rows() {
            let id = usize::from(row.client);
            assert!(
                !numeric.candidates(id).unwrap().is_empty(),
                "{}: numeric row {id}",
                row.name
            );
            let named = names.single_string_bytes(512 + id);
            // An ability newer than the install has a dot for a name.
            if named == Some(b".") {
                assert_eq!(row.name, "Spirit Bond");
                continue;
            }
            assert_eq!(named, Some(row.name.as_bytes()), "{}", row.name);
            if row.category != world_core::ability_effects::CATEGORY {
                // re748: a body bank exists for every race (re753: every
                // weapon variant's too).
                for bank in row.banks() {
                    for race in LookRace::ALL {
                        let slot = resource_slot(row.category, bank, race, true).unwrap();
                        assert!(tables.resolve(slot as usize).is_some(), "{}", row.name);
                    }
                }
                continue;
            }
            let bank = world_core::ability_effects::BANK_BASE + u32::from(row.bank);
            assert_eq!(
                resource_slot(6, row.bank, LookRace::HumeMale, true),
                Ok(bank)
            );
            assert!(tables.resolve(bank as usize).is_some(), "{}", row.name);
        }
    }
    /// Every binding of the presented job abilities bakes for one body, as
    /// the game recipe's `classic-abilities` and `expansion` groups bake
    /// them for every body (a row whose owned effect file the readers
    /// refuse fails the whole cache).
    #[test]
    fn every_ability_binding_bakes() {
        let Some(root) = owned_tests::install() else {
            return;
        };
        let root = Path::new(&root);
        let failed: Vec<String> = world_core::ability_effects::rows()
            .iter()
            .flat_map(|row| row.bindings().into_iter().map(move |b| (row.name, b)))
            .filter_map(|(name, (category, action, bank))| {
                bake(root, LookRace::HumeMale, category, action, bank)
                    .err()
                    .map(|e| format!("{name} {category}:{action}:{bank}: {e}"))
            })
            .collect();
        assert!(failed.is_empty(), "{failed:#?}");
    }
    /// re748: the body-bank rows' owned per-race banks carry the texture
    /// group their row names (Steal "nusu", Mug "suru", the jumps "jump",
    /// the bashes "bash", Eagle Eye Shot "snip") and their own clips, and
    /// bake for every race; Steal's and Jump's programs launch particles and
    /// play their waves.
    #[test]
    fn owned_ability_body_banks_are_the_named_banks() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        for (name, tag) in [
            ("Steal", "nusu"),
            ("Mug", "suru"),
            ("Jump", "jump"),
            ("High Jump", "jump"),
            ("Super Jump", "jump"),
            ("Weapon Bash", "bash"),
            ("Blade Bash", "bash"),
            ("Eagle Eye Shot", "snip"),
            // re753: LandSandBoat's Shield Bash, Shadowbind and Angon.
            ("Shield Bash", "bash"),
            ("Shadowbind", "kage"),
            ("Angon", "throw"),
        ] {
            let row = world_core::ability_effects::by_name(name).unwrap();
            assert!(row.body, "{name}");
            let slot = resource_slot(3, row.bank, LookRace::HumeMale, true).unwrap();
            assert_eq!(slot, 33227 + u32::from(row.bank));
            let bytes = std::fs::read(formats::ftable::FileTables::path_for(
                root,
                &tables.resolve(slot as usize).unwrap(),
            ))
            .unwrap();
            let textures = formats::texture::textures(&bytes).unwrap();
            assert!(
                textures.iter().any(|t| t.name.starts_with(tag.as_bytes())),
                "{name}: texture group {tag}"
            );
            // re753: every variant bank bakes for every race.
            for (category, action, animation) in row.bindings() {
                for race in LookRace::ALL {
                    let (entry, _) = bake(root, race, category, action, animation)
                        .unwrap_or_else(|e| panic!("{name} {animation} {race:?}: {e}"));
                    assert_eq!(entry.key.category, 3);
                    assert_eq!(entry.slot, resource_slot(3, animation, race, true).unwrap());
                    // re766: the row's own bank; re765's failure bank (Steal
                    // 182) is a short routine of its own and not held to it.
                    if race == LookRace::HumeMale
                        && animation == row.bank
                        && matches!(name, "Steal" | "Jump")
                    {
                        assert!(!entry.particles.generators().is_empty(), "{name}");
                        assert!(!entry.sounds.is_empty(), "{name} bakes its waves");
                    }
                }
            }
        }
    }
    /// re711: Berserk and Provoke present their particles and waves; Chi
    /// Blast's op 0x25 reaction lands on the engaged opponent.
    #[test]
    fn owned_job_abilities_present_on_user_and_target() {
        use scheduler::{Actor, Context, ReactionActor, Target};
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let field = ReactionActor {
            state_backed: false,
            suppressed: false,
            excluded: false,
            alternate: false,
        };
        let actor = |entity| Actor {
            entity,
            reaction: Some(field),
            state: Some(holds::ActorHandle {
                entity,
                generation: 1,
            }),
            ..Default::default()
        };
        let evaluate = |name: &str, target: u32| {
            let row = world_core::ability_effects::by_name(name).unwrap();
            let (entry, _) = bake(
                Path::new(&root),
                LookRace::HumeMale,
                6,
                row.client,
                row.bank,
            )
            .unwrap();
            assert_eq!(entry.slot, 4412 + u32::from(row.bank));
            let context = Context {
                // re753: the job-ability category, as field play sends it.
                category: 6,
                source: actor(0),
                targets: vec![Target {
                    actor: actor(target),
                    variables: Default::default(),
                }],
                enabled_content: 1,
                skip_unpresented_2c: true,
                ..Default::default()
            };
            let evaluated = entry
                .program
                .as_ref()
                .unwrap()
                .evaluate(&context, entry.window);
            // Waves play from scheduler sound ops or sound particles.
            assert!(!entry.sounds.is_empty(), "{name} bakes its waves");
            (entry, evaluated)
        };
        let launches = |e: &scheduler::Evaluation, swapped: bool| {
            e.tracks.iter().filter(|t| t.swapped == swapped).any(|t| {
                t.commands.iter().any(|c| {
                    matches!(
                        c.op,
                        crate::original_emote_particle::ActionOp::Launch { .. }
                    )
                })
            })
        };
        let (berserk, evaluated) = evaluate("Berserk", 0);
        assert_eq!(berserk.sounds[0].wave, 7001);
        assert!(launches(&evaluated, false));
        let (_, provoke) = evaluate("Provoke", 7);
        assert!(
            provoke.sounds.iter().any(|s| s.wave == 7053),
            "{:?}",
            provoke.sounds
        );
        assert!(launches(&provoke, false));
        let (_, chi) = evaluate("Chi Blast", 7);
        assert!(
            chi.reactions.iter().any(|r| r.recipient == 7),
            "{:?}",
            chi.diagnostics
        );
        // re718: rows added from the bank census present their own particles
        // and waves on the user (Last Resort "sute", Footwork "keri_up",
        // Retaliation "counter", Hasso "sam_jyou", Spirit Surge "ryu_ken").
        // re748: Sentinel "tepp", Invincible "kisi", Convert "henk".
        for (name, wave) in [
            ("Last Resort", 7010),
            ("Footwork", 20070),
            ("Retaliation", 35150),
            ("Hasso", 20030),
            ("Spirit Surge", 7092),
            ("Sentinel", 7013),
            ("Invincible", 7049),
        ] {
            let (entry, evaluated) = evaluate(name, 0);
            assert!(
                launches(&evaluated, false) || launches(&evaluated, true),
                "{name}"
            );
            assert!(
                entry.sounds.iter().any(|s| s.wave == wave),
                "{name}: {:?}",
                entry.sounds.iter().map(|s| s.wave).collect::<Vec<_>>()
            );
        }
        // re748: Convert "henk" plays its own wave.
        let (convert, evaluated) = evaluate("Convert", 0);
        assert!(convert.sounds.iter().any(|s| s.wave == 7075));
        // re753: its `main` dims the user (ops 0x46/0x43/0x54, not
        // presented) before its seven launches; the job-ability category
        // goes on past them, so the generators launch.
        assert!(
            launches(&evaluated, false) || launches(&evaluated, true),
            "{:?}",
            evaluated.diagnostics
        );
        assert!(evaluated
            .diagnostics
            .iter()
            .any(|d| d.contains("job-ability actor tint op46")));
    }
    #[test]
    fn owned_action_resource_dispatch_keeps_pc_weapon_skills_in_race_bank() {
        assert_eq!(resource_slot(4, 1, LookRace::HumeMale, true).unwrap(), 2801);
        assert_eq!(
            resource_slot(4, 144, LookRace::HumeMale, true).unwrap(),
            2944
        );
        assert_eq!(
            resource_slot(3, 1, LookRace::HumeMale, true).unwrap(),
            33228
        );
        assert_eq!(
            resource_slot(3, 1, LookRace::HumeFemale, true).unwrap(),
            33996
        );
        assert_eq!(resource_slot(3, 256, LookRace::Galka, true).unwrap(), 61739);
        assert_eq!(
            resource_slot(3, 1, LookRace::HumeMale, false).unwrap(),
            3401
        );
        assert_eq!(
            resource_slot(7, 512, LookRace::HumeMale, false).unwrap(),
            50159
        );
        for (race, dance, ward) in [
            (LookRace::HumeMale, 58042, 88036),
            (LookRace::TarutaruFemale, 59578, 94180),
            (LookRace::Galka, 60346, 97252),
        ] {
            assert_eq!(resource_slot(14, 1, race, true).unwrap(), dance);
            assert_eq!(resource_slot(15, 1, race, true).unwrap(), ward);
        }
        assert!(resource_slot(4, 4096, LookRace::HumeMale, true).is_err());
    }
    #[test]
    fn owned_action_cache_roundtrip_and_corruption_are_bounded() {
        let cache = Cache {
            entries: vec![Entry {
                fire_provenance: None,
                trails: Vec::new(),
                actor_resources: None,
                cast: None,
                sounds: Vec::new(),
                key: Key {
                    category: 4,
                    action: 1,
                    race: 1,
                },
                animation: 1,
                slot: 2801,
                source: 9,
                window: 1800,
                tracks: vec![(0, Default::default())],
                program: None,
                particles: Default::default(),
                points: Vec::new(),
            }],
        };
        let bytes = cache.encode().unwrap();
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 6);
        assert_eq!(Cache::decode(&bytes).unwrap(), cache);
        let mut unsupported = bytes[..bytes.len() - 8].to_vec();
        unsupported[8..12].copy_from_slice(&8u32.to_le_bytes());
        unsupported.extend(fingerprint(&unsupported).to_le_bytes());
        assert!(Cache::decode(&unsupported).is_err());
        let mut prior = bytes.clone();
        // Remove v6's empty shared-bank count to get the preceding entry layout.
        prior.drain(16..20);
        // A genuine v1 body has no appended program-length word. Preserve the
        // old static schedule on upgrade, rather than rerunning a new branch.
        let mut legacy = prior[..prior.len() - 16].to_vec();
        legacy[8..12].copy_from_slice(&1u32.to_le_bytes());
        legacy.extend(fingerprint(&legacy).to_le_bytes());
        assert_eq!(Cache::decode(&legacy).unwrap(), cache);
        let mut v2 = prior[..prior.len() - 12].to_vec();
        v2[8..12].copy_from_slice(&2u32.to_le_bytes());
        v2.extend(fingerprint(&v2).to_le_bytes());
        assert_eq!(Cache::decode(&v2).unwrap(), cache);
        let mut v3 = prior[..prior.len() - 10].to_vec();
        v3[8..12].copy_from_slice(&3u32.to_le_bytes());
        v3.extend(fingerprint(&v3).to_le_bytes());
        assert_eq!(Cache::decode(&v3).unwrap(), cache);
        let mut v4 = prior[..prior.len() - 9].to_vec();
        v4[8..12].copy_from_slice(&4u32.to_le_bytes());
        v4.extend(fingerprint(&v4).to_le_bytes());
        assert_eq!(Cache::decode(&v4).unwrap(), cache);
        let mut v5 = prior[..prior.len() - 8].to_vec();
        v5[8..12].copy_from_slice(&5u32.to_le_bytes());
        v5.extend(fingerprint(&v5).to_le_bytes());
        assert_eq!(Cache::decode(&v5).unwrap(), cache);
        for n in 0..bytes.len() {
            assert!(Cache::decode(&bytes[..n]).is_err());
        }
        let mut corrupt = bytes.clone();
        corrupt[18] ^= 1;
        assert!(Cache::decode(&corrupt).is_err());
        let mut duplicate = cache.clone();
        duplicate.entries.push(duplicate.entries[0].clone());
        assert!(duplicate.encode().is_err());
    }
    #[test]
    fn owned_fire_v7_provenance_roundtrip_and_converted_integrity() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let (entry, _) = bake(Path::new(&root), LookRace::HumeMale, 4, 144, 144).unwrap();
        let proof = entry
            .fire_provenance
            .clone()
            .expect("owned Fire source must be certified at bake");
        let cache = Cache {
            entries: vec![entry],
        };
        let bytes = cache.encode().unwrap();
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 7);
        assert_eq!(Cache::decode(&bytes).unwrap(), cache);
        let mut altered = bytes.clone();
        let position = altered
            .windows(32)
            .position(|w| w == proof.converted_sha256)
            .expect("proof digest present");
        altered[position] ^= 1;
        let end = altered.len() - 8;
        let framing = fingerprint(&altered[..end]);
        altered[end..].copy_from_slice(&framing.to_le_bytes());
        assert!(
            Cache::decode(&altered).is_err(),
            "forged outer checksum cannot hide converted mismatch"
        );
        let mut invalid = cache.clone();
        invalid.entries[0]
            .fire_provenance
            .as_mut()
            .unwrap()
            .mesh_sha256[0] ^= 1;
        assert!(invalid.encode().is_err());
        // Ordinary caches carry no Fire admission and retain v6 encoding.
        let mut legacy = cache;
        legacy.entries[0].fire_provenance = None;
        let old = legacy.encode().unwrap();
        assert_eq!(u32::from_le_bytes(old[8..12].try_into().unwrap()), 6);
        assert!(!Cache::decode(&old).unwrap().entries[0].has_fire_provenance());
    }
    #[test]
    fn owned_action_pcm_bank_roundtrip_rejects_duplicate_and_invalid_metadata() {
        let mut cache = Cache {
            entries: vec![Entry {
                fire_provenance: None,
                trails: Vec::new(),
                actor_resources: None,
                cast: None,
                key: Key {
                    category: 4,
                    action: 1,
                    race: 1,
                },
                animation: 1,
                slot: 2801,
                source: 9,
                window: 1800,
                tracks: Vec::new(),
                program: None,
                particles: Default::default(),
                points: Vec::new(),
                sounds: vec![Sound {
                    wave: 5032,
                    source: 42,
                    external_decode: true,
                    pcm: crate::held::Held::new(formats::bgw::Music {
                        rate: 48000,
                        channels: 1,
                        loop_start: None,
                        samples: vec![1, -2, 3],
                    }),
                }],
            }],
        };
        assert_eq!(Cache::decode(&cache.encode().unwrap()).unwrap(), cache);
        let sound = cache.entries[0].sounds[0].clone();
        cache.entries[0].sounds.push(sound);
        assert!(cache.encode().is_err());
        cache.entries[0].sounds.pop();
        cache.entries[0].sounds[0].pcm.make_mut().rate = 0;
        assert!(cache.encode().is_err());
    }
    /// re778: a cache holding a wide battle key (a creature model from
    /// 2047) is version 8 and round-trips; one without keeps version 6; a
    /// wide key in an older version, version 8 without one and a wide band
    /// on a PC key are refused.
    #[test]
    fn wide_battle_keys_need_version_eight() {
        let battle_entry = |key: Key| Entry {
            fire_provenance: None,
            trails: Vec::new(),
            actor_resources: None,
            cast: None,
            key,
            animation: key.action,
            slot: u32::from(key.action),
            source: 9,
            window: 3600,
            tracks: Vec::new(),
            program: None,
            particles: Default::default(),
            points: Vec::new(),
            sounds: Vec::new(),
        };
        use battle::{key, Owner};
        let narrow = Cache {
            entries: vec![battle_entry(
                key(Owner::Creature(2033), battle::DAMAGE).unwrap(),
            )],
        };
        let old = narrow.encode().unwrap();
        assert_eq!(u32::from_le_bytes(old[8..12].try_into().unwrap()), 6);
        assert_eq!(Cache::decode(&old).unwrap(), narrow);
        let mut wide = narrow.clone();
        wide.entries.push(battle_entry(
            key(Owner::Creature(2049), battle::DAMAGE).unwrap(),
        ));
        wide.entries.sort_by_key(|e| e.key);
        let bytes = wide.encode().unwrap();
        assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 8);
        let back = Cache::decode(&bytes).unwrap();
        assert_eq!(back, wide);
        assert!(back
            .entry(key(Owner::Creature(2049), battle::DAMAGE).unwrap())
            .is_some());
        let reframe = |mut b: Vec<u8>, version: u32| {
            b[8..12].copy_from_slice(&version.to_le_bytes());
            let end = b.len() - 8;
            let framing = fingerprint(&b[..end]);
            b[end..].copy_from_slice(&framing.to_le_bytes());
            b
        };
        assert!(Cache::decode(&reframe(bytes.clone(), 7)).is_err());
        assert!(Cache::decode(&reframe(bytes, 6)).is_err());
        // Version 8 without a wide key is noncanonical (version 7's layout
        // with a provenance byte per entry).
        let mut v7 = Cache {
            entries: narrow.entries.clone(),
        }
        .encode()
        .unwrap();
        assert_eq!(u32::from_le_bytes(v7[8..12].try_into().unwrap()), 6);
        v7.truncate(v7.len() - 8);
        v7.push(0);
        v7.extend(0u64.to_le_bytes());
        assert!(Cache::decode(&reframe(v7, 8)).is_err());
        let mut pc = key(Owner::Pc(LookRace::Galka, 3), battle::HIT).unwrap();
        pc.race |= 0x20;
        assert!(Cache {
            entries: vec![battle_entry(pc)]
        }
        .encode()
        .is_err());
    }
    /// A cache past the old 4096-entry bound (a from-scratch `creatures pcs`
    /// battle cache: 5,237) round-trips; one past `MAX_ENTRIES`, a count
    /// field past it and a repeated key are refused.
    #[test]
    fn entry_bound_admits_a_from_scratch_battle_cache() {
        let entry = |action: u16, race: u8| Entry {
            fire_provenance: None,
            trails: Vec::new(),
            actor_resources: None,
            cast: None,
            key: Key {
                category: BATTLE_CATEGORY,
                action,
                race,
            },
            animation: action,
            slot: u32::from(action),
            source: 9,
            window: 3600,
            tracks: Vec::new(),
            program: None,
            particles: Default::default(),
            points: Vec::new(),
            sounds: Vec::new(),
        };
        // Distinct sorted keys (action 0..=0x7fff, races 1..=8).
        let keys = |n: usize| {
            (0..n)
                .map(|i| entry((i % 0x8000) as u16, 1 + (i / 0x8000) as u8))
                .collect::<Vec<_>>()
        };
        let sorted = |mut c: Cache| {
            c.entries.sort_by_key(|e| e.key);
            c
        };
        let big = sorted(Cache {
            entries: keys(5237),
        });
        let bytes = big.encode().unwrap();
        assert_eq!(Cache::decode(&bytes).unwrap(), big);
        let full = sorted(Cache {
            entries: keys(MAX_ENTRIES),
        });
        assert_eq!(Cache::decode(&full.encode().unwrap()).unwrap(), full);
        let over = sorted(Cache {
            entries: keys(MAX_ENTRIES + 1),
        });
        assert!(over.validate().is_err());
        assert!(over.encode().is_err());
        // A count field past the bound is refused before any entry is read.
        let mut b = bytes.clone();
        b[12..16].copy_from_slice(&(MAX_ENTRIES as u32 + 1).to_le_bytes());
        let end = b.len() - 8;
        let framing = fingerprint(&b[..end]);
        b[end..].copy_from_slice(&framing.to_le_bytes());
        assert_eq!(
            Cache::decode(&b).unwrap_err(),
            "Action cache count exceeded"
        );
        let mut twice = big.clone();
        twice.entries.insert(1, twice.entries[0].clone());
        assert!(twice.validate().is_err());
    }
    #[test]
    fn owned_action_cast_family_resources_use_real_movement_banks_and_finite_hooks() {
        assert_eq!(CastFamily::spell(1), Some(CastFamily::White));
        assert_eq!(CastFamily::spell(159), Some(CastFamily::Black));
        assert_eq!(CastFamily::spell(400), Some(CastFamily::Song));
        assert_eq!(CastFamily::spell(800), None);
        // By the spell's group: Siren summons, Firaja is black magic.
        assert_eq!(CastFamily::spell(355), Some(CastFamily::Summoning));
        assert_eq!(CastFamily::spell(496), Some(CastFamily::Black));
        assert_eq!(CastFamily::spell(896), None, "a Trust has its own");
        for family in CastFamily::ALL {
            for race in LookRace::ALL {
                assert!(resource_slot(CAST_CATEGORY, family as u16, race, true).is_ok());
            }
        }
        assert_eq!(
            resource_slot(CAST_CATEGORY, 0, LookRace::TarutaruFemale, true).unwrap(),
            19776
        );
        assert!(resource_slot(CAST_CATEGORY, 6, LookRace::HumeMale, true).is_err());
    }
    #[test]
    fn owned_action_cast_owned_all_six_staggers_and_cleanup_share_resources() {
        if std::env::var("FFXI_OWNED_CAST_PROOF").is_err() {
            return;
        }
        let cache = Cache::read(Path::new(
            &std::env::var_os("FFXI_ACTION_EFFECTS").expect("v4 cast cache required"),
        ))
        .unwrap();
        for race in LookRace::ALL {
            for family in CastFamily::ALL {
                let entry = cache
                    .entry(Key {
                        category: CAST_CATEGORY,
                        action: family as u16,
                        race: race as u8,
                    })
                    .expect("cast family must be baked for each body");
                let hooks = entry.cast.unwrap();
                let program = entry.program.as_ref().unwrap();
                let context = scheduler::Context {
                    category: 8,
                    source: scheduler::Actor {
                        entity: 1,
                        ..Default::default()
                    },
                    targets: vec![scheduler::Target {
                        actor: scheduler::Actor {
                            entity: 1,
                            ..Default::default()
                        },
                        ..Default::default()
                    }],
                    enabled_content: 1,
                    seed: 7,
                    ..Default::default()
                };
                let start = program.evaluate(&context, entry.window);
                let births: Vec<_> = start
                    .tracks
                    .iter()
                    .flat_map(|t| t.commands.iter())
                    .filter_map(|c| match c.op {
                        crate::original_emote_particle::ActionOp::Launch { generator, .. } => {
                            Some((
                                c.at,
                                entry.particles.generators()[generator as usize].name(),
                                generator,
                            ))
                        }
                        _ => None,
                    })
                    .collect();
                let expected: &[(u16, [u8; 4])] = match family {
                    CastFamily::White => &[(0, *b"gn20"), (0, *b"gn21")],
                    CastFamily::Black => {
                        &[(0, *b"gn12"), (3, *b"gn11"), (6, *b"gn10"), (9, *b"gn13")]
                    }
                    CastFamily::Summoning => &[(0, *b"gn42"), (0, *b"gn41"), (5, *b"gn40")],
                    CastFamily::Ninjutsu => &[
                        (0, *b"ge54"),
                        (0, *b"ge50"),
                        (10, *b"ge51"),
                        (20, *b"ge52"),
                        (30, *b"ge53"),
                    ],
                    CastFamily::Blue => &[(0, *b"am10"), (0, *b"am00")],
                    CastFamily::Song => &[(0, *b"gn50"), (5, *b"gn51"), (10, *b"gn52")],
                };
                for (at, name) in expected {
                    assert!(
                        births.iter().any(|b| b.0 == *at && b.1 == *name),
                        "{race:?}/{family:?} missing {name:?}@{at}: {births:?}"
                    );
                }
                assert!(
                    births.iter().all(|b| b.0 < 1800),
                    "finite hold must not renew"
                );
                let mut stop = program.clone();
                stop.entry = hooks.stop;
                let stop = stop.evaluate(&context, entry.window);
                for (_, name, index) in &births {
                    if expected.iter().any(|(_, n)| n == name) {
                        assert!(
                            stop.tracks
                                .iter()
                                .flat_map(|t| t.commands.iter())
                                .any(|c| c.op
                                    == crate::original_emote_particle::ActionOp::SoftStop(*index)),
                            "{race:?}/{family:?} cleanup must resolve exact launched resource"
                        );
                    }
                }
                println!("PASS owned finite cast {race:?}/{family:?}: start staggers and exact shared-resource soft stops; {} PCM waves",entry.sounds.len());
            }
        }
    }
    #[test]
    fn owned_action_song_actor_metadata_roundtrip_and_bounds() {
        let family = CastFamily::Song;
        let entry = Entry {
            fire_provenance: None,
            trails: Vec::new(),
            actor_resources: Some(ActorResources {
                empty_ranged_class: 0,
                empty_ranged_slot: 9416,
                empty_ranged_source: 3,
                heads: (0..16).map(|i| (7080 + i, 9)).collect(),
            }),
            cast: Some(CastHooks {
                stop: 1,
                release: 2,
            }),
            sounds: Vec::new(),
            key: Key {
                category: CAST_CATEGORY,
                action: family as u16,
                race: 1,
            },
            animation: family as u16,
            slot: 7072,
            source: 9,
            window: 3600,
            tracks: Vec::new(),
            points: Vec::new(),
            particles: Default::default(),
            program: Some(scheduler::ProgramSet {
                entry: 0,
                installed_content: 1,
                programs: family
                    .routines()
                    .into_iter()
                    .map(|name| scheduler::Program {
                        name,
                        resource: 0,
                        commands: Vec::new(),
                    })
                    .collect(),
            }),
        };
        let mut cache = Cache {
            entries: vec![entry],
        };
        assert_eq!(Cache::decode(&cache.encode().unwrap()).unwrap(), cache);
        cache.entries[0]
            .actor_resources
            .as_mut()
            .unwrap()
            .heads
            .pop();
        assert!(cache.encode().is_err());
    }
    #[test]
    fn owned_action_song_owned_head_and_instrument_invocation() {
        if std::env::var("FFXI_OWNED_SONG_PROOF").is_err() {
            return;
        }
        let cache = Cache::read(Path::new(
            &std::env::var_os("FFXI_ACTION_EFFECTS").expect("v5 Song cache required"),
        ))
        .unwrap();
        let voices = [21005, 21006, 21005, 21006, 21004, 21003, 21008, 21007];
        let heads = [7080, 10256, 13432, 16608, 19784, 22952, 23184, 26360];
        for (race_index, race) in LookRace::ALL.into_iter().enumerate() {
            let entry = cache
                .entry(Key {
                    category: CAST_CATEGORY,
                    action: CastFamily::Song as u16,
                    race: race as u8,
                })
                .unwrap();
            let resources = entry
                .actor_resources
                .as_ref()
                .expect("Song metadata missing; rebake v5");
            assert_eq!(resources.empty_ranged_class, 0);
            assert_eq!(resources.heads[0].0, heads[race_index]);
            let source = scheduler::Actor {
                entity: 0,
                invocation: Some(scheduler::Invocation {
                    resources: vec![3, 1, u16::MAX],
                    ranged_class: Some(resources.empty_ranged_class),
                    selection_suppressed: Some(false),
                }),
                ..Default::default()
            };
            let mut context = scheduler::Context {
                category: 8,
                source: source.clone(),
                targets: vec![scheduler::Target {
                    actor: source,
                    variables: Default::default(),
                }],
                enabled_content: 1,
                seed: 7,
                ..Default::default()
            };
            let program = entry.program.as_ref().unwrap();
            let start = program.evaluate(&context, entry.window);
            assert!(
                start
                    .calls
                    .iter()
                    .any(|c| c.name == *b"lc00" && c.at == 0 && c.resource == 1),
                "{race:?} must choose actual same-race lc00"
            );
            assert!(
                start
                    .calls
                    .iter()
                    .any(|c| c.name == *b"vsng" && c.at == 60 && c.resource == 3),
                "{race:?} must choose selected HEAD0 hook: {:?}",
                start.diagnostics
            );
            let voice = start
                .tracks
                .iter()
                .flat_map(|t| t.commands.iter())
                .find_map(|c| match c.op {
                    crate::original_emote_particle::ActionOp::Launch { generator, .. }
                        if c.at == 60
                            && entry.particles.generators()[generator as usize].wave()
                                == Some(voices[race_index]) =>
                    {
                        Some(generator)
                    }
                    _ => None,
                })
                .expect("selected owned head voice must launch at60");
            let mut stop = program.clone();
            stop.entry = entry.cast.unwrap().stop;
            let stop = stop.evaluate(&context, entry.window);
            assert!(stop
                .calls
                .iter()
                .any(|c| c.name == *b"ksng" && c.at == 30 && c.resource == 3));
            assert!(
                stop.tracks
                    .iter()
                    .flat_map(|t| t.commands.iter())
                    .any(|c| c.at == 30
                        && c.op == crate::original_emote_particle::ActionOp::HardStop(voice)),
                "selected HEAD cleanup must resolve same generator"
            );
            for class in [1, 2] {
                context.source.invocation.as_mut().unwrap().ranged_class = Some(class);
                let start = program.evaluate(&context, entry.window);
                let name = [b'l', b'c', b'0', b'0' + class as u8];
                assert!(start
                    .calls
                    .iter()
                    .any(|c| c.name == name && c.at == 0 && c.resource == 1));
                let generator = if class == 1 { *b"sefl" } else { *b"sehp" };
                assert!(start.tracks.iter().flat_map(|t|t.commands.iter()).any(|c|matches!(c.op,crate::original_emote_particle::ActionOp::Launch{generator:index,..} if c.at==60 && entry.particles.generators()[index as usize].name()==generator)),"{race:?} instrument{class} must launch exact sound emitter after draw clip; gaps={:?}",start.diagnostics);
            }
            context.source.invocation.as_mut().unwrap().resources = vec![18, 1, u16::MAX];
            context.source.invocation.as_mut().unwrap().ranged_class = Some(0);
            let selected = program.evaluate(&context, entry.window);
            assert!(
                selected
                    .calls
                    .iter()
                    .any(|c| c.name == *b"vsng" && c.resource == 18),
                "last selected head must not fall back to HEAD0"
            );
            println!("PASS {race:?} Song: owned empty range class0, correct HEAD0 voice{}, exact ksng cleanup@30, instrument1/2 draw-delay sounds, selected HEAD15",voices[race_index]);
        }
    }
    #[test]
    fn owned_action_shared_pcm_is_stored_once_and_decoded_with_shared_ownership() {
        let sound = Sound {
            wave: 5032,
            source: 42,
            external_decode: false,
            pcm: crate::held::Held::new(formats::bgw::Music {
                rate: 48000,
                channels: 1,
                loop_start: None,
                samples: vec![7; 100_000],
            }),
        };
        let entry = |race| Entry {
            fire_provenance: None,
            trails: Vec::new(),
            actor_resources: None,
            cast: None,
            sounds: vec![sound.clone()],
            key: Key {
                category: 4,
                action: 1,
                race,
            },
            animation: 1,
            slot: 2801,
            source: 9,
            window: 1800,
            tracks: Vec::new(),
            program: None,
            particles: Default::default(),
            points: Vec::new(),
        };
        let mut cache = Cache {
            entries: vec![entry(1), entry(2)],
        };
        let encoded = cache.encode().unwrap();
        assert_eq!(u32::from_le_bytes(encoded[16..20].try_into().unwrap()), 1);
        assert!(
            encoded.len() < 210_000,
            "PCM must not be duplicated per race"
        );
        let decoded = Cache::decode(&encoded).unwrap();
        assert_eq!(decoded, cache);
        assert!(Arc::ptr_eq(
            decoded.entries[0].sounds[0].pcm.shared(),
            decoded.entries[1].sounds[0].pcm.shared()
        ));
        cache.entries[1].sounds[0].pcm.make_mut().samples[0] = 9;
        assert!(
            cache.encode().is_err(),
            "same wave/source cannot alias conflicting PCM content"
        );
    }
    #[test]
    fn an_event_bank_entry_must_present_effects() {
        use scheduler::{Instruction, Program, ProgramSet};
        let program = |link| ProgramSet {
            entry: 0,
            programs: vec![Program {
                name: *b"wof2",
                resource: 0,
                commands: vec![Instruction {
                    opcode: 0x0a,
                    delay: 0,
                    duration: 1,
                    args: Vec::new(),
                    link,
                    issue: None,
                }],
            }],
            installed_content: 1,
        };
        let entry = |program| Entry {
            fire_provenance: None,
            trails: Vec::new(),
            actor_resources: None,
            cast: None,
            sounds: Vec::new(),
            key: Key {
                category: EVENT_BANK_CATEGORY,
                action: 32753,
                race: 6,
            },
            animation: 32753,
            slot: 32753,
            source: 9,
            window: 3600,
            tracks: Vec::new(),
            program,
            particles: Default::default(),
            points: Vec::new(),
        };
        // A linked wave presents; an unlinked one, or no program, does not.
        assert!(entry(Some(program(Some(5032)))).validate().is_ok());
        for empty in [Some(program(None)), None] {
            let error = entry(empty).validate().unwrap_err();
            assert!(error.contains(NO_PRESENTATION), "{error}");
        }
    }
    #[test]
    fn owned_action_v5_pcm_fixture_remains_readable_after_shared_bank_upgrade() {
        let sound = Sound {
            wave: 5032,
            source: 42,
            external_decode: false,
            pcm: crate::held::Held::new(formats::bgw::Music {
                rate: 48000,
                channels: 1,
                loop_start: None,
                samples: vec![1, -2, 3],
            }),
        };
        let entry = Entry {
            fire_provenance: None,
            trails: Vec::new(),
            actor_resources: None,
            cast: None,
            sounds: vec![sound.clone()],
            key: Key {
                category: 4,
                action: 1,
                race: 1,
            },
            animation: 1,
            slot: 2801,
            source: 9,
            window: 1800,
            tracks: Vec::new(),
            program: None,
            particles: Default::default(),
            points: Vec::new(),
        };
        let cache = Cache {
            entries: vec![entry],
        };
        let current = cache.encode().unwrap();
        let mut wave = Vec::new();
        put_sound(&mut wave, &sound).unwrap();
        let mut legacy = current.clone();
        legacy.drain(16..20 + wave.len());
        // The entry ends with sound-count1,index0,cast-none,actor-none,checksum.
        let index = legacy.len() - 8 - 2 - 4;
        legacy.splice(index..index + 4, wave);
        legacy.truncate(legacy.len() - 8);
        legacy[8..12].copy_from_slice(&5u32.to_le_bytes());
        legacy.extend(fingerprint(&legacy).to_le_bytes());
        assert_eq!(Cache::decode(&legacy).unwrap(), cache);
    }
    #[test]
    fn owned_action_stone_owned25_reaches_all_three_reactions_and_late_children() {
        if std::env::var("FFXI_OWNED_STONE_PROOF").is_err() {
            return;
        }
        let cache = Cache::read(Path::new(
            &std::env::var_os("FFXI_ACTION_EFFECTS").expect("owned Stone cache required"),
        ))
        .unwrap();
        for race in LookRace::ALL {
            let entry = cache
                .entry(Key {
                    category: 4,
                    action: 159,
                    race: race as u8,
                })
                .unwrap();
            let flags = scheduler::ReactionActor {
                state_backed: true,
                suppressed: false,
                excluded: false,
                alternate: false,
            };
            let mut variables = std::collections::BTreeMap::new();
            variables.insert(0x2c, scheduler::Value::Unsigned(1));
            variables.insert(0x28, scheduler::Value::Unsigned(0));
            let context = scheduler::Context {
                category: 4,
                source: scheduler::Actor {
                    entity: 101,
                    ..Default::default()
                },
                targets: vec![scheduler::Target {
                    actor: scheduler::Actor {
                        entity: 202,
                        reaction: Some(flags),
                        ..Default::default()
                    },
                    variables,
                }],
                enabled_content: 1,
                seed: 7,
                ..Default::default()
            };
            let out = entry
                .program
                .as_ref()
                .unwrap()
                .evaluate(&context, entry.window);
            assert_eq!(
                out.reactions.iter().map(|r| r.at).collect::<Vec<_>>(),
                [37, 67, 138],
                "{race:?}: {:?}",
                out.diagnostics
            );
            assert_eq!(
                out.reactions
                    .iter()
                    .map(|r| r.recipient)
                    .collect::<Vec<_>>(),
                [202; 3]
            );
            for (r, (family, scale)) in
                out.reactions
                    .iter()
                    .zip([(*b"dfi?", 0.20), (*b"dbi?", 0.175), (*b"dfi?", 0.25)])
            {
                let resolved = r.resolve(None).unwrap().unwrap();
                assert_eq!(resolved.family, family);
                assert!((f32::from_bits(resolved.fields[0]) - scale).abs() < 1e-6);
            }
            for (tick, name) in [(44, *b"hit0"), (154, *b"km01")] {
                assert!(out.tracks.iter().flat_map(|t|t.commands.iter()).any(|c|matches!(c.op,crate::original_emote_particle::ActionOp::Launch{generator,..} if c.at==tick && entry.particles.generators()[generator as usize].name()==name)),"{race:?} missing late{tick}/{name:?}");
            }
            assert!(out.calls.iter().any(|c| c.at == 198 && c.name == *b"mdam"));
            assert!(out.calls.iter().any(|c| c.at == 230 && c.name == *b"proc"));
            println!("PASS {race:?} owned Stone25: target202 front37/back67/front138; effectB1 quarter strength; hit044/km01154/mdam198/proc230; raw slot5 requests retained, native target motion/exclusions still unrendered");
        }
    }
    #[test]
    fn owned_action_stone82_and_black32_owned_metadata_and_feedback_curve() {
        if std::env::var("FFXI_OWNED_EMITTER_PROOF").is_err() {
            return;
        }
        use crate::original_emote_particle as px;
        let cache = Cache::read(Path::new(
            &std::env::var_os("FFXI_ACTION_EFFECTS").expect("fresh emitter cache required"),
        ))
        .unwrap();
        for race in LookRace::ALL {
            let entry = cache
                .entry(Key {
                    category: 4,
                    action: 159,
                    race: race as u8,
                })
                .unwrap();
            let null = entry
                .particles
                .generators()
                .iter()
                .find(|g| g.name() == *b"vib0")
                .expect("owned vib0 must be retained");
            assert_eq!(null.create().kind(), px::KIND_NULL);
            assert_eq!(null.create().life(), 150);
            assert_eq!(null.create().flags(), 1);
            assert_eq!(null.visual(), None);
            let descriptor = null.ops[px::Section::Init as usize]
                .iter()
                .find(|o| o.code() == 0x82)
                .unwrap();
            assert_eq!(descriptor.args()[2], 0);
            // Owned source is one ULP below the rounded decimal0.3 literal.
            assert_eq!(descriptor.args()[3], 0x3e99_9999);
            assert_eq!(descriptor.args()[4], 2);
            let curve = u16::try_from(descriptor.args()[1] - 1).unwrap();
            assert!(usize::from(curve) < entry.particles.curves.len());
            let local = px::FeedbackDescriptor {
                curve: Some(curve),
                mode: 0,
                scale: 1.,
            };
            let other = px::FeedbackDescriptor {
                scale: f32::from_bits(descriptor.args()[3]),
                ..local
            };
            let peak = f32::from_bits(0x3e59_2c49);
            assert_eq!(
                local
                    .evaluate(&entry.particles, peak, 0., [2., 10.], 0.)
                    .unwrap()
                    .unwrap()
                    .intensity,
                270
            );
            assert_eq!(
                other
                    .evaluate(&entry.particles, peak, 0., [2., 10.], 0.)
                    .unwrap()
                    .unwrap()
                    .intensity,
                81
            );
            assert_eq!(
                local
                    .evaluate(&entry.particles, peak, 6., [2., 10.], 0.)
                    .unwrap()
                    .unwrap()
                    .intensity,
                135
            );
            assert_eq!(
                other
                    .evaluate(&entry.particles, peak, 6., [2., 10.], 0.)
                    .unwrap()
                    .unwrap()
                    .intensity,
                40
            );
            assert!(local
                .evaluate(&entry.particles, peak, 10., [2., 10.], 0.)
                .unwrap()
                .is_none());
            let ring = entry
                .particles
                .generators()
                .iter()
                .find(|g| g.name() == *b"ge34")
                .expect("Black ge34 must be retained");
            assert_eq!(ring.create().kind(), px::KIND_RING);
            assert_ne!(ring.create().flags() & px::FLAG_DISTORTION, 0);
            assert_eq!(ring.create().life(), 60);
            let scalar_bits = ring.distortion_scalar32().map(f32::to_bits);
            println!(
                "OWNED {race:?} vib0 fallback bits={:08x}; ge34 init32 scalar bits={:08x}",
                descriptor.args()[3],
                scalar_bits.unwrap_or(0)
            );
            assert_eq!(scalar_bits, Some(0x3dcc_ccca));
            assert!(ring.visual().is_some());
            println!("PASS {race:?}: owned vib0 null kind87/life150, scoped vb00 index{curve}, peak270/81 and distance6 135/40; no far10 feedback; ge34 exact distortion scalar bits0x3DCCCCCA/life60 retained, screen distortion and final device/camera consumers remain unavailable");
        }
    }
    #[test]
    fn owned_action_ninjutsu_owned69_four_release_generators_keep_times_and_lifetimes() {
        if std::env::var("FFXI_OWNED_NINJUTSU_PROOF").is_err() {
            return;
        }
        use crate::original_emote_particle as px;
        let cache = Cache::read(Path::new(
            &std::env::var_os("FFXI_ACTION_EFFECTS").expect("fresh Ninjutsu cache required"),
        ))
        .unwrap();
        for race in LookRace::ALL {
            let entry = cache
                .entry(Key {
                    category: CAST_CATEGORY,
                    action: CastFamily::Ninjutsu as u16,
                    race: race as u8,
                })
                .unwrap();
            let mut program = entry.program.clone().unwrap();
            program.entry = entry.cast.unwrap().release;
            let context = scheduler::Context {
                category: 8,
                targets: vec![Default::default()],
                enabled_content: 1,
                seed: 7,
                ..Default::default()
            };
            let out = program.evaluate(&context, entry.window);
            for (name, tick, visual) in [
                (*b"gn30", 0, *b"ei50"),
                (*b"gn31", 15, *b"ei51"),
                (*b"gn32", 30, *b"ei52"),
                (*b"gn33", 45, *b"ei53"),
            ] {
                let (index, g) = entry
                    .particles
                    .generators()
                    .iter()
                    .enumerate()
                    .find(|(_, g)| g.name() == name)
                    .expect("all four Ninjutsu release generators must be retained");
                assert_eq!(g.create().kind(), 0x0b);
                assert_eq!(g.create().flags(), 1);
                assert_eq!(g.create().life(), 60);
                assert_eq!(
                    entry.particles.visuals()[g.visual().unwrap()].name(),
                    visual
                );
                let init = g.ops[px::Section::Init as usize]
                    .iter()
                    .find(|o| o.code() == 0x69)
                    .unwrap();
                assert_eq!(init.reg(), 0);
                assert_eq!(init.args()[2], 0);
                let curve = init.args()[1].checked_sub(1).unwrap() as usize;
                assert_eq!(entry.particles.curves[curve].points.len(), 4);
                let updates = &g.ops[px::Section::Update as usize];
                let target = updates.iter().position(|o| o.code() == 0x2c).unwrap();
                assert_eq!(updates[target].reg(), 9);
                assert!(updates.iter().position(|o| o.code() == 0x44).unwrap() < target);
                let points = &entry.particles.curves[curve].points;
                assert!((points[1][1] * 10. - 9.989982).abs() < 1e-5);
                assert!((points[2][1] * 10. - 5.579993).abs() < 1e-5);
                assert!(out.tracks.iter().flat_map(|t|t.commands.iter()).any(|c|matches!(c.op,px::ActionOp::Launch{generator,..} if generator as usize==index && c.at==tick)),"{race:?} {name:?} launch{tick} missing: {:?}",out.diagnostics);
            }
            println!("PASS {race:?}: Ninjutsu gn30/31/32/33 owned scoped kn32 descriptor captures vectorR9 damping; original release launches0/15/30/45, each life60; arbitrary cross-order sharing/full GPU fidelity remain separate");
        }
    }
}
