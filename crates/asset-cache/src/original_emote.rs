//! Closed original Bow/Wave playback for the four remaining source bodies.
//! These clips and routine references are proof assets, not gameplay admission.
pub mod creature_defeat;
pub(crate) mod event_effects;
pub mod event_motion;

pub(crate) mod effect_model;
mod environment;
mod taru_event;
pub(crate) mod weather;
use crate::{
    character::{self, AnimatedCharacter},
    original_body,
    rig_probe::{self, Candidate, SourceFile},
};
use formats::{
    ftable::FileTables,
    motion::Motion,
    pc_tables::{self, LookRace, MotionCategory},
};
use std::path::Path;
pub use taru_event::TaruEventRig;

const SOURCES: [[SourceFile; 2]; 4] = [
    [
        SourceFile {
            path: "ROM/51/37.DAT",
            bytes: 420000,
            sha256: "9001669f583df689d90ddde9404a2cb0ab21f091273f6eca1d504a15ff4bc438",
        },
        SourceFile {
            path: "ROM/51/38.DAT",
            bytes: 319392,
            sha256: "d39b40477e4fe059efecb50d3d87784b1b0717c3a21f7563a443dd8767e5c61d",
        },
    ],
    [
        SourceFile {
            path: "ROM/51/71.DAT",
            bytes: 419392,
            sha256: "ac7f4000b01286ca56a3f9a9641ef6ddca377a22f24fa5856a0c9eac7a15ee19",
        },
        SourceFile {
            path: "ROM/51/72.DAT",
            bytes: 370288,
            sha256: "7fff8a56e0f7d028e1a3cb5d77f2d38548a03c6a31f45725216770d9d0c86d8c",
        },
    ],
    [
        SourceFile {
            path: "ROM/56/41.DAT",
            bytes: 482912,
            sha256: "6c2c62e61d418636d4da861bdb9328fee7e9b4248299e68ae4e0255d6e006252",
        },
        SourceFile {
            path: "ROM/56/42.DAT",
            bytes: 336000,
            sha256: "816027569a0d3002f185a2d107725fe52ec2df51246afa5daebd0fb59296bdd2",
        },
    ],
    [
        SourceFile {
            path: "ROM/61/8.DAT",
            bytes: 494736,
            sha256: "149b1881da88a64af7292f883503b282150fc30c37545a6ab86a0b1f6a8d47df",
        },
        SourceFile {
            path: "ROM/61/9.DAT",
            bytes: 336240,
            sha256: "642b155bd1ad20dc40b77a9d3f49b1850dc88deff7fa0f0490d3561c948077f6",
        },
    ],
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Emote {
    Bow,
    Wave,
}
impl Emote {
    pub const ALL: [Self; 2] = [Self::Bow, Self::Wave];
    fn index(self) -> usize {
        match self {
            Self::Bow => 0,
            Self::Wave => 1,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Bow => "bow",
            Self::Wave => "wave",
        }
    }
    fn tags(self) -> [[u8; 4]; 2] {
        match self {
            Self::Bow => [*b"bow0", *b"bow1"],
            Self::Wave => [*b"wav0", *b"wav1"],
        }
    }
    fn routine(self) -> [u8; 4] {
        match self {
            Self::Bow => *b"em00",
            Self::Wave => *b"em02",
        }
    }
    fn reference(self) -> [u8; 4] {
        match self {
            Self::Bow => *b"bow?",
            Self::Wave => *b"wav?",
        }
    }
}

fn candidate_index(candidate: Candidate) -> Result<usize, String> {
    original_body::CANDIDATES
        .iter()
        .position(|(_, c)| *c == candidate)
        .ok_or("Not an original-emote proof body".into())
}

fn decode(bytes: &[u8], emote: Emote, bones: usize) -> Result<[Motion; 2], String> {
    let records = formats::rom::walk_chunks(bytes).map_err(|e| e.to_string())?;
    let programs =
        formats::effect::collect_type7_programs(bytes, &records).map_err(|e| e.to_string())?;
    let routines: Vec<_> = programs
        .iter()
        .filter(|(_, tag, _)| *tag == emote.routine())
        .collect();
    if routines.len() != 1 {
        return Err("Missing/duplicate original emote routine".into());
    }
    let commands: Vec<_> = routines[0].2.sections[1]
        .commands
        .iter()
        .filter(|c| c.opcode() == 5)
        .collect();
    if commands.len() != 1
        || commands[0].header != 0x0a05
        || commands[0].data.len() != 36
        || commands[0].data[4..8] != emote.reference()
    {
        return Err("Original emote routine/clip reference mismatch".into());
    }
    let all = formats::motion::collect(bytes).map_err(|e| e.to_string())?;
    let mut pair = Vec::new();
    for tag in emote.tags() {
        let clips: Vec<_> = all.iter().filter(|c| c.tag == tag).collect();
        if clips.len() != 1
            || clips[0]
                .bones
                .iter()
                .any(|b| b.bone_index as usize >= bones)
        {
            return Err("Missing/duplicate/out-of-rig original emote track".into());
        }
        pair.push(clips[0].clone());
    }
    let pair: [Motion; 2] = pair.try_into().map_err(|_| "Incomplete original emote")?;
    if pair[0].frame_count != pair[1].frame_count
        || pair[0].timing.to_bits() != pair[1].timing.to_bits()
    {
        return Err("Original emote part timing mismatch".into());
    }
    Ok(pair)
}

/// The original Bow and Wave clip pairs of one proof body, read from its
/// emote bank and checked against the routine references.
pub(crate) fn load_clips(
    root: &Path,
    candidate: Candidate,
    bones: usize,
) -> Result<[[Motion; 2]; 2], String> {
    let index = candidate_index(candidate)?;
    load_sources(
        root,
        original_body::CANDIDATES[index].0,
        SOURCES[index],
        bones,
    )
}

/// The original Bow and Wave clip pairs of a presented authored-calibration
/// body (`original_presentation`), from its own pinned emote bank.
pub(crate) fn load_race_clips(
    root: &Path,
    race: LookRace,
    bones: usize,
) -> Result<[[Motion; 2]; 2], String> {
    let sources = PRESENTATION_SOURCES
        .iter()
        .find(|(r, _)| *r == race)
        .map(|(_, s)| *s)
        .ok_or("Not an original-emote presentation body")?;
    load_sources(root, race, sources, bones)
}

fn load_sources(
    root: &Path,
    race: LookRace,
    sources: [SourceFile; 2],
    bones: usize,
) -> Result<[[Motion; 2]; 2], String> {
    let dll = original_body::read_client(root).map(|(dll, _)| dll)?;
    let bank = pc_tables::motion_table(&dll, MotionCategory::Emote).map_err(|e| e.to_string())?;
    let tables = FileTables::open(root).map_err(|e| e.to_string())?;
    let mut clips = Vec::new();
    for emote in Emote::ALL {
        let source = sources[emote.index()];
        let file = tables
            .resolve(bank.bases[race as usize - 1] as usize + emote.index())
            .ok_or("Unowned original emote file")?;
        if file.relative_path() != source.path {
            return Err("Original emote bank/source mismatch".into());
        }
        let bytes = rig_probe::read_source(root, source)?;
        clips.push(decode(&bytes, emote, bones)?);
    }
    clips
        .try_into()
        .map_err(|_| "Incomplete original emote bank".into())
}

/// Pinned emote banks (base + 0, base + 1) of the four presented bodies.
const PRESENTATION_SOURCES: [(LookRace, [SourceFile; 2]); 4] = [
    (
        LookRace::HumeMale,
        [
            SourceFile {
                path: "ROM/32/40.DAT",
                bytes: 401392,
                sha256: "72a4b26a456760db9da2447e080d5dfb81e1c1bd336f2245aaf5315df9aff7d8",
            },
            SourceFile {
                path: "ROM/32/41.DAT",
                bytes: 280784,
                sha256: "92502d5c893664bd40d1423daf6651357e347242d3e816e91badb44d75dba9b1",
            },
        ],
    ),
    (
        LookRace::HumeFemale,
        [
            SourceFile {
                path: "ROM/37/13.DAT",
                bytes: 463728,
                sha256: "1abaf9e0dab47f388a323f8ab6dc37133af758eab26a3d2c083ce29fa4715040",
            },
            SourceFile {
                path: "ROM/37/14.DAT",
                bytes: 348208,
                sha256: "05de110137e4db29299df93ca07f3122b953ed8b449ac7aab6d9f7dccd78465e",
            },
        ],
    ),
    (
        LookRace::ElvaanMale,
        [
            SourceFile {
                path: "ROM/41/114.DAT",
                bytes: 477984,
                sha256: "f99038fbf878e532b80748fdee8c8e186da8735e7848ddbc460d90e41d8f9ffa",
            },
            SourceFile {
                path: "ROM/41/115.DAT",
                bytes: 348192,
                sha256: "c09b3e936bc591309cfb32668cc00bc6fbb63ea2a5beb625485ce94c6cfa03e7",
            },
        ],
    ),
    (
        LookRace::ElvaanFemale,
        [
            SourceFile {
                path: "ROM/46/75.DAT",
                bytes: 444880,
                sha256: "b1f7c7e1920f030d19b170de963b72feaa55184e43b010a08e8df288267743ee",
            },
            SourceFile {
                path: "ROM/46/76.DAT",
                bytes: 314080,
                sha256: "d73ea69ab0dc1d0a097bde3e1bab8bca7425acb4fab0a8be74905567a0d3eb7a",
            },
        ],
    ),
];

const EXTRA_SOURCES: &str = include_str!("original_emote_sources.tsv");

/// Stage S3p: the pinned emote file EMOTE[race] + `index` of one body.
fn extra_source(race: LookRace, index: u16) -> Result<SourceFile, String> {
    let mut result = None;
    for line in EXTRA_SOURCES.lines().filter(|s| !s.starts_with('#')) {
        let f: Vec<_> = line.split('\t').collect();
        if f.len() != 5 {
            return Err("Invalid emote source manifest".into());
        }
        if f[0].parse::<u8>().ok() == Some(race as u8) && f[1].parse::<u16>().ok() == Some(index) {
            if result.is_some() {
                return Err("Duplicate emote source".into());
            }
            result = Some(SourceFile {
                path: f[4],
                sha256: f[3],
                bytes: f[2].parse().map_err(|_| "Invalid emote extent")?,
            });
        }
    }
    result.ok_or_else(|| "Emote source outside verified scope".into())
}

/// Stage S3s: every emote wave stays below this (the Puppetmaster's
/// `4049` wave is 3.4 MiB); Stage S3t: 4 → 6 MiB for the decoded 41057
/// (46.6 s of mono PCM16, 4.5 MB). Older caches still read.
pub const MAX_WAVE_BYTES: usize = 6 * 1024 * 1024;

/// Stage S3s: owned routine-emote waves in ATRAC3, which the engine does
/// not decode at runtime. Stage S3t: a bake with the external decoder
/// ([`crate::external_decode`]) stores each as a decoded PCM16 wave with
/// its source sha256; without it their cues are left out as in S3s (a Blue
/// Mage, Red Mage, Summoner, Corsair, Dark Knight, Dragoon and Scholar
/// emote plays only its other sounds; the Dragoon's and Scholar's none).
pub const ATRAC3_WAVES: [u32; 10] = [
    5051, 35168, 39162, 39170, 41004, 41005, 41014, 41035, 41057, 153001,
];

/// Stage S3s: the pinned waves of the routine emotes (job emotes, /bell,
/// gathering): id, bytes, sha256, path.
const ROUTINE_WAVES: &str = include_str!("original_emote_waves.tsv");
/// Stage S3t: the pinned ATRAC3 routine waves ([`ATRAC3_WAVES`]), in the
/// same layout.
const ATRAC3_ROUTINE_WAVES: &str = include_str!("original_emote_atrac3_waves.tsv");

/// Stage S3q: owned waves the emote routines' `SeSep` chunks name (wave id,
/// source): the `clp0` clap of /clap and /praise, one wave per body
/// (Tarutaru male and female share 4001).
const WAVES: [(u32, SourceFile); 7] = [
    (
        4001,
        SourceFile {
            path: "sound/win/se/se004/se004001.spw",
            bytes: 56064,
            sha256: "6ac29c175b7f01c23f13547254419dd0f0560fb0084987508394c7e01289910e",
        },
    ),
    (
        4002,
        SourceFile {
            path: "sound/win/se/se004/se004002.spw",
            bytes: 81840,
            sha256: "99ad7fc64ede5ad2f803da81dde315488f476a6cc62261d004285cd613b4b425",
        },
    ),
    (
        4003,
        SourceFile {
            path: "sound/win/se/se004/se004003.spw",
            bytes: 83136,
            sha256: "a11d4ddb7ae1e3137c3b8eebf86e1460753f10e21009033936f68d1e7fc4a3a8",
        },
    ),
    (
        4004,
        SourceFile {
            path: "sound/win/se/se004/se004004.spw",
            bytes: 80112,
            sha256: "db2dce81e2f638b2519943aa12015b12474da1eaa4298d02a2ea238210fdd685",
        },
    ),
    (
        4005,
        SourceFile {
            path: "sound/win/se/se004/se004005.spw",
            bytes: 75792,
            sha256: "43fc58d1e5c7d00bc3555f53f2fc38eaa43d0184b55305e7bc820a19c8590a38",
        },
    ),
    (
        4006,
        SourceFile {
            path: "sound/win/se/se004/se004006.spw",
            bytes: 66144,
            sha256: "32fc4a4b27fda108e0893b50e4cb78a819df57387c589c6d49ff83a9411a8e8b",
        },
    ),
    (
        4007,
        SourceFile {
            path: "sound/win/se/se004/se004007.spw",
            bytes: 77808,
            sha256: "52c9bd290e338ccd9ac99ad076c9fbb089ff7c9bb9bc4852e8011976cbe7a013",
        },
    ),
];

/// Stage S3q: one sound an emote routine plays: its routine time (ticks
/// from the emote's start), the type-0x3D chunk it names and that
/// `SeSep`'s wave id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cue {
    pub(crate) at: u16,
    pub(crate) name: [u8; 4],
    pub(crate) wave: u32,
    /// Stage S3s: the routine tick an op 0x1e stops the sound at (a
    /// routine emote's cue only); `None` plays the whole wave.
    pub(crate) until: Option<u16>,
}
impl Cue {
    /// Stage S3s: the ticks the sound plays before it is stopped.
    pub fn span(&self) -> Option<u16> {
        self.until.map(|u| u - self.at)
    }
    pub fn until(&self) -> Option<u16> {
        self.until
    }
    pub fn at(&self) -> u16 {
        self.at
    }
    pub fn name(&self) -> [u8; 4] {
        self.name
    }
    pub fn wave(&self) -> u32 {
        self.wave
    }
}

/// Stage S3q: an owned emote wave, its `.spw` bytes unchanged. Stage S3t:
/// or an ATRAC3 wave decoded at bake by the external tool, held as a mono
/// PCM16 `.spw` image with its source's sha256.
#[derive(Clone, Debug, PartialEq)]
pub struct Wave {
    pub(crate) id: u32,
    pub(crate) bytes: Vec<u8>,
    /// Stage S3t: the sha256 of the owned ATRAC3 source this wave was
    /// decoded from ([`crate::external_decode::DECODED_NOTE`]); `None` for
    /// an owned wave kept byte for byte.
    pub(crate) decoded: Option<[u8; 32]>,
}
impl Wave {
    pub fn id(&self) -> u32 {
        self.id
    }
    /// Stage S3t: the source sha256 of a wave decoded at bake.
    pub fn decoded_source(&self) -> Option<&[u8; 32]> {
        self.decoded.as_ref()
    }
    /// The owned wave decoded.
    pub fn pcm(&self) -> Result<formats::bgw::Music, String> {
        formats::sewave::decode(&self.bytes).map_err(|e| e.to_string())
    }
}

/// One original emote of the S3p set: its command id, animation code, the
/// routine's op 0x05 timing and the clip's parts 0 and 1; Stage S3q: the
/// sounds the routine plays (empty in caches baked before S3q).
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub(crate) id: u8,
    pub(crate) code: u16,
    pub(crate) command: crate::original_blend::Command,
    pub(crate) parts: Vec<Motion>,
    pub(crate) cues: Vec<Cue>,
}
impl Entry {
    /// Stage S3q: the routine's resolved sounds, in time order.
    pub fn cues(&self) -> &[Cue] {
        &self.cues
    }
    /// Stage S3q: the cues with `from <= time < to` (routine ticks).
    pub fn cues_between(&self, from: u16, to: u16) -> impl Iterator<Item = &Cue> {
        self.cues.iter().filter(move |c| (from..to).contains(&c.at))
    }
    pub fn id(&self) -> u8 {
        self.id
    }
    pub fn code(&self) -> u16 {
        self.code
    }
    pub fn command(&self) -> crate::original_blend::Command {
        self.command
    }
    pub fn family(&self) -> [u8; 3] {
        [
            self.parts[0].tag[0],
            self.parts[0].tag[1],
            self.parts[0].tag[2],
        ]
    }
    pub(crate) fn parts(&self) -> &[Motion] {
        &self.parts
    }
}

/// Stage S3p: every standing emote of [`world_core::emote::Kind`] beyond
/// Wave and Bow, sorted by command id (sixth armory format).
#[derive(Clone, Debug, PartialEq)]
pub struct Emotes {
    pub(crate) entries: Vec<Entry>,
    /// Stage S3q: the waves the cues play, by ascending id (seventh armory
    /// format); `None` in caches baked before S3q.
    pub(crate) waves: Option<Vec<Wave>>,
    /// Stage S3r: the routine emotes in [`routine_kinds`] order (eighth
    /// armory format); `None` in caches baked before S3r.
    pub(crate) routines: Option<Vec<Routine>>,
    /// Stage S3s: the routines carry their sounds, hooks and lengths and
    /// cover every routine kind (ninth armory format).
    pub(crate) sounded: bool,
    /// Stage S3u: the effect models the routines' props draw (eleventh
    /// armory format); `None` before.
    pub(crate) models: Option<Vec<crate::original_emote_effect::Model>>,
    /// Stage S3v: the particle data the routines' schedules run (twelfth
    /// armory format); `None` before.
    pub(crate) particles: Option<crate::original_emote_particle::Particles>,
}
impl Emotes {
    /// Contents of the ninth armory format (Stage S3s).
    pub fn sounded(&self) -> bool {
        self.sounded
    }
    /// Contents of the eighth armory format (Stage S3r): the routine emotes.
    pub fn routed(&self) -> bool {
        self.routines.is_some()
    }
    pub fn routines(&self) -> &[Routine] {
        self.routines.as_deref().unwrap_or(&[])
    }
    pub fn routine(&self, kind: world_core::emote::Kind) -> Option<&Routine> {
        self.routines().iter().find(|r| r.kind == kind as u32)
    }
    /// Contents of the seventh armory format (Stage S3q): the emote sounds.
    pub fn voiced(&self) -> bool {
        self.waves.is_some()
    }
    pub fn waves(&self) -> &[Wave] {
        self.waves.as_deref().unwrap_or(&[])
    }
    pub fn wave(&self, id: u32) -> Option<&Wave> {
        self.waves().iter().find(|w| w.id == id)
    }
    /// Stage S3u: the routines carry their effects (eleventh format).
    pub fn effected(&self) -> bool {
        self.models.is_some()
    }
    pub fn models(&self) -> &[crate::original_emote_effect::Model] {
        self.models.as_deref().unwrap_or(&[])
    }
    /// Stage S3v: the routines run particles (twelfth format).
    pub fn particled(&self) -> bool {
        self.particles.is_some()
    }
    pub fn particles(&self) -> Option<&crate::original_emote_particle::Particles> {
        self.particles.as_ref()
    }
    /// Stage S3w: the particles hold the thirteenth format's contents
    /// (morph meshes, actor-size factors or op 0x3F hand-offs).
    pub fn morphed(&self) -> bool {
        self.particles.as_ref().is_some_and(|p| {
            p.visuals
                .iter()
                .any(|v| v.kind == crate::original_emote_particle::VisualKind::Morph)
                || p.generators.iter().any(|g| g.scale_factors != [0.; 2])
        }) || self
            .routines()
            .iter()
            .any(|r| !r.effects.schedule.handoffs.is_empty())
    }
    /// Stage S3t: some wave was decoded at bake (tenth armory format).
    pub fn decoded(&self) -> bool {
        self.waves().iter().any(|w| w.decoded.is_some())
    }
    /// A cue may play `id`: its wave is cached (an ATRAC3 one decoded).
    fn playable(&self, id: u32) -> bool {
        self.wave(id)
            .is_some_and(|w| w.decoded.is_some() == ATRAC3_WAVES.contains(&id))
    }
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }
    pub fn entry(&self, id: u8) -> Option<&Entry> {
        self.entries.iter().find(|e| e.id == id)
    }
    pub(crate) fn validate(&self, bones: usize) -> Result<(), String> {
        let expected: Vec<u8> = extra_kinds().map(|k| k.command_id()).collect();
        let ids: Vec<u8> = self.entries.iter().map(|e| e.id).collect();
        if ids != expected {
            return Err("Invalid original emote set".into());
        }
        for e in &self.entries {
            if e.parts.len() != 2
                || e.code >= 0x100
                || e.command.duration == 0
                || e.parts[0].tag[..3] != e.parts[1].tag[..3]
                || e.parts[0].tag[3] != b'0'
                || e.parts[1].tag[3] != b'1'
                || e.parts[0].frame_count != e.parts[1].frame_count
                || e.parts[0].timing.to_bits() != e.parts[1].timing.to_bits()
                || e.parts.iter().any(|c| {
                    c.frame_count < 2
                        || !c.timing.is_finite()
                        || c.timing <= 0.
                        || c.bones.iter().any(|b| b.bone_index as usize >= bones)
                })
            {
                return Err("Invalid original emote entry".into());
            }
            let window = extra_kinds()
                .find(|k| k.command_id() == e.id)
                .map_or(0, |k| k.ticks());
            if (self.waves.is_none() && !e.cues.is_empty())
                || e.cues.iter().any(|c| !self.playable(c.wave))
                || e.cues.windows(2).any(|w| w[0].at > w[1].at)
                || e.cues
                    .iter()
                    .any(|c| c.at >= window || self.wave(c.wave).is_none())
            {
                return Err("Invalid original emote sound cue".into());
            }
        }
        let waves = self.waves();
        if waves.windows(2).any(|w| w[0].id >= w[1].id)
            || waves.iter().any(|w| {
                w.bytes.is_empty()
                    || w.bytes.len() > MAX_WAVE_BYTES
                    || !valid_wave(w)
                    || !(self
                        .entries
                        .iter()
                        .flat_map(|e| &e.cues)
                        .chain(self.routines().iter().flat_map(|r| &r.cues))
                        .any(|c| c.wave == w.id)
                        || self
                            .particles
                            .iter()
                            .flat_map(|p| &p.generators)
                            .any(|g| g.wave == Some(w.id)))
            })
        {
            return Err("Invalid original emote wave".into());
        }
        if let Some(routines) = &self.routines {
            // Stage S3s: caches baked before S3s hold the S3r set without
            // sounds; the ninth format holds every routine kind. A cache
            // baked before the later kinds (`Kind::later`: the Geomancer's
            // and Rune Fencer's job emotes) holds the set without them.
            let expected = |later: bool| -> Vec<u32> {
                routine_kinds()
                    .filter(|k| self.sounded || !k.stage_s3s())
                    .filter(|k| later || !k.later())
                    .map(|k| k as u32)
                    .collect()
            };
            let kinds: Vec<u32> = routines.iter().map(|r| r.kind).collect();
            if self.waves.is_none() || (kinds != expected(true) && kinds != expected(false)) {
                return Err("Invalid original emote routine set".into());
            }
            for routine in routines {
                if (!self.sounded
                    && (!routine.cues.is_empty()
                        || !routine.hooks.is_empty()
                        || routine.length != 0))
                    || routine.cues.iter().any(|c| !self.playable(c.wave))
                {
                    return Err("Invalid original emote routine sound".into());
                }
                routine.validate(bones)?;
                // Stage S3u: only job and gathering routines carry effects.
                let kind = world_core::emote::Kind::decode(routine.kind)?;
                if (!self.effected() || !effected_kind(kind)) && !routine.effects.is_empty() {
                    return Err("Invalid original emote effects".into());
                }
                routine
                    .effects
                    .validate(self.models().len(), kind.ticks(), bones)?;
                // Stage S3v: the twelfth format plays schedules, not props.
                match &self.particles {
                    Some(set) => {
                        if !routine.effects.props.is_empty() {
                            return Err("Invalid original emote effects".into());
                        }
                        routine
                            .effects
                            .schedule
                            .validate(set.generators.len(), kind.ticks())?;
                    }
                    None if !routine.effects.schedule.is_empty() => {
                        return Err("Invalid original emote effects".into());
                    }
                    None => (),
                }
            }
        } else if self.sounded || self.effected() {
            return Err("Invalid original emote routine set".into());
        }
        if self.effected() && !self.sounded {
            return Err("Invalid original emote effects".into());
        }
        if let Some(set) = &self.particles {
            if !self.effected() || !self.models().is_empty() {
                return Err("Invalid original emote particles".into());
            }
            set.validate(bones)?;
            if set
                .generators
                .iter()
                .filter_map(|g| g.wave)
                .any(|id| !self.playable(id))
            {
                return Err("Invalid original emote particle sound".into());
            }
        }
        let models = self.models();
        if models.len() > crate::original_emote_effect::MAX_MODELS
            || models.iter().enumerate().any(|(i, m)| {
                m.validate().is_err()
                    || !self
                        .routines()
                        .iter()
                        .flat_map(|r| &r.effects.props)
                        .any(|p| p.model() == i)
            })
        {
            return Err("Invalid original emote effect model".into());
        }
        Ok(())
    }
}

/// The world emotes the S3p set covers (all but Wave and Bow), in command
/// id order.
pub fn extra_kinds() -> impl Iterator<Item = world_core::emote::Kind> {
    let mut kinds: Vec<_> = world_core::emote::Kind::ALL
        .into_iter()
        .filter(|k| {
            !k.routine()
                && !k.body_show()
                && !matches!(
                    k,
                    world_core::emote::Kind::Wave | world_core::emote::Kind::Bow
                )
        })
        .collect();
    kinds.sort_by_key(|k| k.command_id());
    kinds.into_iter()
}

/// The animation code of a command id from the owned standing table
/// (SPEC-pc-bodies §4.3): plain codes as stored, the fixed special 0x7E →
/// 0x48; every other special (salute, job emotes, …) and −2 is refused.
pub fn standing_code(codes: &[i16], id: u8) -> Result<u16, String> {
    let code = *codes
        .get(usize::from(id))
        .ok_or("Emote command outside the code table")?;
    match code {
        0x7e => Ok(0x48),
        c if (0..pc_tables::EMOTE_SPECIAL_CODES).contains(&c) => Ok(c as u16),
        _ => Err("Emote command has no plain standing code".into()),
    }
}

/// Stage S3q: the time-ordered sound plays of section 1 of a routine:
/// (time, chunk name). Op 0x0a / 0x60 play the named type-0x3D chunk; an
/// op 0x57 hook runs the same file's same-named routine when it exists,
/// whose plays start at the hook's time (SPEC-presentation-3 §0.1).
fn routine_plays(
    programs: &[(usize, [u8; 4], formats::effect::Type7Program<'_>)],
    program: &formats::effect::Type7Program<'_>,
    hooked: bool,
) -> Result<Vec<(u16, [u8; 4])>, String> {
    let sound = |op: u8| matches!(op, 0x0a | 0x57 | 0x60);
    if [0, 2].into_iter().any(|i| {
        program.sections[i]
            .commands
            .iter()
            .any(|c| sound(c.opcode()))
    }) {
        return Err("Unexpected original emote sound section".into());
    }
    let mut time = 0u32;
    let mut plays = Vec::new();
    for command in &program.sections[1].commands {
        let at = u16::try_from(time).map_err(|_| "Original emote routine time overflow")?;
        let op = command.opcode();
        if sound(op) {
            let data = command.data;
            if data.len() < 8 || data[8..].iter().any(|b| *b != 0) {
                return Err("Unverified original emote sound op".into());
            }
            let name: [u8; 4] = data[4..8].try_into().unwrap();
            if op != 0x57 {
                plays.push((at, name));
            } else if hooked {
                return Err("Nested original emote hook".into());
            } else {
                let mut found = programs.iter().filter(|(_, t, _)| *t == name);
                match (found.next(), found.next()) {
                    (None, _) => (),
                    (Some((_, _, hook)), None) => {
                        for (t, n) in routine_plays(programs, hook, true)? {
                            let t = at
                                .checked_add(t)
                                .ok_or("Original emote routine time overflow")?;
                            plays.push((t, n));
                        }
                    }
                    _ => return Err("Duplicate original emote hook routine".into()),
                }
            }
        }
        if let Some(delay) = command.data.get(..2) {
            time += u32::from(u16::from_le_bytes([delay[0], delay[1]]));
        }
    }
    plays.sort_by_key(|(t, _)| *t);
    Ok(plays)
}

/// Stage S3q: the plays whose same-file type-0x3D chunk is a `SeSep`, with
/// its wave id; a name without such a chunk plays nothing.
fn resolve_plays(
    bytes: &[u8],
    records: &[formats::rom::ChunkHead],
    plays: &[(u16, [u8; 4])],
) -> Result<Vec<Cue>, String> {
    let mut cues = Vec::new();
    for &(at, name) in plays {
        let mut chunks = records
            .iter()
            .filter(|c| c.declared & 0x7f == 0x3d && c.tag == name);
        let chunk = match (chunks.next(), chunks.next()) {
            (None, _) => continue,
            (Some(c), None) => c,
            _ => return Err("Duplicate original emote sound chunk".into()),
        };
        let payload = bytes
            .get(chunk.payload_at()..chunk.offset + chunk.region())
            .ok_or("Original emote sound chunk outside its file")?;
        if let Some(wave) = formats::sewave::sesep_wave_id(payload).map_err(|e| e.to_string())? {
            cues.push(Cue {
                at,
                name,
                wave,
                until: None,
            });
        }
    }
    Ok(cues)
}

/// Stage S3s: the pinned routine wave `id` of the manifest.
fn routine_wave(id: u32) -> Result<SourceFile, String> {
    let mut result = None;
    for line in ROUTINE_WAVES
        .lines()
        .chain(ATRAC3_ROUTINE_WAVES.lines())
        .filter(|s| !s.starts_with('#'))
    {
        let f: Vec<_> = line.split('\t').collect();
        if f.len() != 4 {
            return Err("Invalid emote wave manifest".into());
        }
        if f[0].parse::<u32>().ok() == Some(id) {
            if result.is_some() {
                return Err("Duplicate emote wave".into());
            }
            result = Some(SourceFile {
                path: f[3],
                sha256: f[2],
                bytes: f[1].parse().map_err(|_| "Invalid emote wave extent")?,
            });
        }
    }
    result.ok_or_else(|| "Original emote wave outside the pinned scope".into())
}

/// Stage S3t: a cached wave is an owned non-ATRAC3 `.spw` kept byte for
/// byte, or a listed ATRAC3 one decoded at bake and held as mono PCM16
/// under its own id.
fn valid_wave(w: &Wave) -> bool {
    let header = formats::sewave::parse_header(&w.bytes);
    match w.decoded {
        Some(_) => header.is_ok_and(|h| {
            ATRAC3_WAVES.contains(&w.id)
                && h.wave_id == w.id
                && h.encoding == formats::sewave::Encoding::Pcm16
                && h.channels == 1
        }),
        None => {
            !ATRAC3_WAVES.contains(&w.id)
                && !header.is_ok_and(|h| h.encoding == formats::sewave::Encoding::Atrac3)
        }
    }
}

fn sha256_bytes(hex: &str) -> Result<[u8; 32], String> {
    let mut out = [0u8; 32];
    if hex.len() != 64 {
        return Err("Invalid pinned sha256".into());
    }
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).map_err(|_| "Invalid pinned sha256")?;
    }
    Ok(out)
}

/// Stage S3q: the pinned owned wave `id`, checked mono and in bounds.
/// Stage S3t: an ATRAC3 wave is decoded by `tool` at bake (`None`: no
/// tool, the wave is left out and so are its cues).
fn load_wave(root: &Path, id: u32, tool: Option<&Path>) -> Result<Option<Wave>, String> {
    let source = match WAVES.iter().find(|(w, _)| *w == id) {
        Some((_, s)) => *s,
        None => routine_wave(id)?,
    };
    if source.path != formats::sewave::wave_path(id) {
        return Err("Original emote wave path mismatch".into());
    }
    let mut bytes = rig_probe::read_source(root, source)?;
    let header = formats::sewave::parse_header(&bytes).map_err(|e| e.to_string())?;
    let mut decoded = None;
    if header.encoding == formats::sewave::Encoding::Atrac3 {
        if !ATRAC3_WAVES.contains(&id) {
            return Err("Unlisted ATRAC3 original emote wave".into());
        }
        // The source's own hash: another client's wave may differ from the
        // pinned reference one.
        let source_hash = crate::external_decode::sha256(&bytes);
        match crate::external_decode::decode_atrac3(tool, &bytes)? {
            Some(image) => {
                bytes = image;
                decoded = Some(source_hash);
            }
            None => return Ok(None),
        }
    }
    if bytes.len() > MAX_WAVE_BYTES {
        return Err("Original emote wave exceeds its bound".into());
    }
    let pcm = formats::sewave::decode(&bytes).map_err(|e| e.to_string())?;
    // Stage S3s: three routine waves are stereo (mixed to mono on play).
    if !(1..=2).contains(&pcm.channels) || pcm.samples.is_empty() {
        return Err("Original emote wave is not mono or stereo".into());
    }
    Ok(Some(Wave { id, bytes, decoded }))
}

/// The single op 0x05 clip step of routine `routine`, its two clip parts
/// and (Stage S3q) its resolved sounds: (command, parts, cues).
fn decode_routine(
    bytes: &[u8],
    routine: [u8; 4],
    bones: usize,
) -> Result<(crate::original_blend::Command, Vec<Motion>, Vec<Cue>), String> {
    let records = formats::rom::walk_chunks(bytes).map_err(|e| e.to_string())?;
    let programs =
        formats::effect::collect_type7_programs(bytes, &records).map_err(|e| e.to_string())?;
    let routines: Vec<_> = programs.iter().filter(|(_, t, _)| *t == routine).collect();
    if routines.len() != 1 {
        return Err("Missing/duplicate original emote routine".into());
    }
    let commands: Vec<_> = routines[0]
        .2
        .sections
        .iter()
        .flat_map(|s| s.commands.iter())
        .filter(|c| c.opcode() == 5)
        .collect();
    if commands.len() != 1 || commands[0].header != 0x0a05 || commands[0].data.len() != 36 {
        return Err("Original emote routine lacks one clip step".into());
    }
    let data: [u8; 36] = commands[0].data.try_into().unwrap();
    if data[7] != b'?' || crate::original_blend::Command::loops(&data) != 1 {
        return Err("Original emote clip step is not a single family play".into());
    }
    let family = [data[4], data[5], data[6]];
    let all = formats::motion::collect(bytes).map_err(|e| e.to_string())?;
    let mut parts = Vec::new();
    for part in *b"01" {
        let tag = [family[0], family[1], family[2], part];
        let clips: Vec<_> = all.iter().filter(|c| c.tag == tag).collect();
        if clips.len() != 1
            || clips[0]
                .bones
                .iter()
                .any(|b| b.bone_index as usize >= bones)
        {
            return Err("Missing/duplicate/out-of-rig original emote track".into());
        }
        parts.push(clips[0].clone());
    }
    if parts[0].frame_count != parts[1].frame_count
        || parts[0].timing.to_bits() != parts[1].timing.to_bits()
    {
        return Err("Original emote part timing mismatch".into());
    }
    let plays = routine_plays(&programs, &routines[0].2, false)?;
    let cues = resolve_plays(bytes, &records, &plays)?;
    Ok((
        crate::original_blend::Command::from_data(&data),
        parts,
        cues,
    ))
}

/// Stage S3p: the S3p emote set of one body from its own emote banks: code
/// from the owned standing table, file EMOTE[race] + (code >> 3), routine
/// `em0` + (code & 7) (SPEC-pc-bodies §4.3; Tarutaru female has its own
/// banks). Part 2 is not loaded: no default outfit has body byte 9 ≠ 0.
pub(crate) fn load_extra(root: &Path, race: LookRace, bones: usize) -> Result<Emotes, String> {
    let dll = original_body::read_client(root).map(|(dll, _)| dll)?;
    let codes = pc_tables::standing_emote_codes(&dll).map_err(|e| e.to_string())?;
    let bank = pc_tables::motion_bank(&dll, MotionCategory::Emote).map_err(|e| e.to_string())?;
    let tables = FileTables::open(root).map_err(|e| e.to_string())?;
    let mut files: Vec<(u16, Vec<u8>)> = Vec::new();
    let mut entries = Vec::new();
    for kind in extra_kinds() {
        let id = kind.command_id();
        let code = standing_code(&codes, id)?;
        let index = code >> 3;
        if index >= 32 {
            return Err("Emote code outside the emote banks".into());
        }
        if !files.iter().any(|(i, _)| *i == index) {
            let [file, _, _] = bank.resources(race, index).map_err(|e| e.to_string())?;
            let source = extra_source(race, index)?;
            let resolved = tables
                .resolve(usize::from(file))
                .ok_or("Unowned original emote file")?;
            if resolved.relative_path() != source.path {
                return Err("Original emote bank/source mismatch".into());
            }
            files.push((index, rig_probe::read_source(root, source)?));
        }
        let bytes = &files.iter().find(|(i, _)| *i == index).unwrap().1;
        let routine = [b'e', b'm', b'0', b'0' + (code & 7) as u8];
        let (command, parts, cues) = decode_routine(bytes, routine, bones)?;
        entries.push(Entry {
            id,
            code,
            command,
            parts,
            cues,
        });
    }
    let (routines, particles) = load_routines(root, race, bones)?;
    let mut particles = particles;
    let mut ids: Vec<u32> = entries
        .iter()
        .flat_map(|e: &Entry| e.cues.iter().map(|c| c.wave))
        .chain(routines.iter().flat_map(|r| r.cues.iter().map(|c| c.wave)))
        .chain(particles.generators.iter().filter_map(|g| g.wave))
        .collect();
    ids.sort_unstable();
    ids.dedup();
    // Stage S3t: ATRAC3 waves are decoded by the external tool at bake;
    // without one they and their cues are left out (the S3s behaviour).
    let tool = crate::external_decode::ffmpeg();
    let mut waves = Vec::new();
    for id in ids {
        if let Some(wave) = load_wave(root, id, tool.as_deref())? {
            waves.push(wave);
        }
    }
    let kept = |c: &Cue| waves.iter().any(|w| w.id == c.wave);
    for e in &mut entries {
        e.cues.retain(kept);
    }
    let mut routines = routines;
    for r in &mut routines {
        r.cues.retain(kept);
    }
    // Stage S3v: a sound particle whose wave is not cached plays nothing.
    for g in &mut particles.generators {
        g.wave = g.wave.filter(|id| waves.iter().any(|w| w.id == *id));
    }
    let emotes = Emotes {
        entries,
        waves: Some(waves),
        routines: Some(routines),
        sounded: true,
        // Stage S3v: the particle data replaces the S3u props.
        models: Some(Vec::new()),
        particles: Some(particles),
    };
    emotes.validate(bones)?;
    Ok(emotes)
}

/// Stage S3r: one op 0x05 clip step of a parameterised or multi-step emote
/// routine: its family, start (cumulative routine ticks, through op 0x03
/// launches), op 0x05 timing and loop count (0 = forever).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub(crate) family: [u8; 3],
    pub(crate) start: u16,
    pub(crate) command: crate::original_blend::Command,
    pub(crate) loops: u8,
}
impl Step {
    pub fn family(&self) -> [u8; 3] {
        self.family
    }
    pub fn start(&self) -> u16 {
        self.start
    }
    pub fn command(&self) -> crate::original_blend::Command {
        self.command
    }
    pub fn loops(&self) -> u8 {
        self.loops
    }
    /// Ticks the step plays (D per loop); `None` when it loops forever.
    pub fn span(&self) -> Option<u32> {
        (self.loops != 0).then(|| u32::from(self.command.duration) * u32::from(self.loops))
    }
}

/// Stage S3r: a routine emote of [`world_core::emote::Kind`] (salute,
/// dances, chair, job emotes, aim): its wire value, animation code, clip
/// steps in start order and parts 0 and 1 of every step family (sorted by
/// tag).
#[derive(Clone, Debug, PartialEq)]
pub struct Routine {
    pub(crate) kind: u32,
    pub(crate) code: u16,
    pub(crate) steps: Vec<Step>,
    pub(crate) clips: Vec<Motion>,
    /// Stage S3s (ninth armory format; empty and 0 before): the routine's
    /// sounds in time order, its op 0x57 hooks (time, name; the actor's
    /// own resource plays them) and its length (the latest task end).
    pub(crate) cues: Vec<Cue>,
    pub(crate) hooks: Vec<(u16, [u8; 4])>,
    pub(crate) length: u16,
    /// Stage S3u (eleventh armory format; empty before): the played
    /// effect props, actor colour drives and display offsets.
    pub(crate) effects: crate::original_emote_effect::Effects,
}
impl Routine {
    /// Stage S3u: the routine's played effects.
    pub fn effects(&self) -> &crate::original_emote_effect::Effects {
        &self.effects
    }
    /// Stage S3s: the routine's sounds, in time order.
    pub fn cues(&self) -> &[Cue] {
        &self.cues
    }
    /// Stage S3s: the cues with `from <= time < to` (routine ticks).
    pub fn cues_between(&self, from: u16, to: u16) -> impl Iterator<Item = &Cue> {
        self.cues.iter().filter(move |c| (from..to).contains(&c.at))
    }
    /// Stage S3s: the op 0x57 hooks with `from <= time < to`.
    pub fn hooks_between(&self, from: u16, to: u16) -> impl Iterator<Item = [u8; 4]> + '_ {
        self.hooks
            .iter()
            .filter(move |(t, _)| (from..to).contains(t))
            .map(|(_, n)| *n)
    }
    pub fn hooks(&self) -> &[(u16, [u8; 4])] {
        &self.hooks
    }
    /// Stage S3s: the latest end of any task the routine launches (0 in
    /// caches baked before S3s).
    pub fn length(&self) -> u16 {
        self.length
    }
    pub fn kind(&self) -> u32 {
        self.kind
    }
    pub fn code(&self) -> u16 {
        self.code
    }
    pub fn steps(&self) -> &[Step] {
        &self.steps
    }
    /// The last step's end (ticks); `None` when a step loops forever.
    pub fn end(&self) -> Option<u32> {
        self.steps
            .iter()
            .map(|s| s.span().map(|n| u32::from(s.start) + n))
            .try_fold(0, |a, e| e.map(|e| a.max(e)))
    }
    /// The body's own window: the end plus the ending step's blend-out;
    /// `None` when a step loops forever.
    pub fn window(&self) -> Option<u32> {
        let end = self.end()?;
        let out = self
            .steps
            .iter()
            .filter(|s| s.span().map(|n| u32::from(s.start) + n) == Some(end))
            .map(|s| u32::from(s.command.blend_out))
            .max()?;
        Some(end + out)
    }
    /// Parts 0 and 1 of a step family.
    pub(crate) fn parts(&self, family: [u8; 3]) -> Option<[&Motion; 2]> {
        let find = |p: u8| {
            self.clips
                .iter()
                .find(|c| c.tag == [family[0], family[1], family[2], p])
        };
        Some([find(b'0')?, find(b'1')?])
    }
    /// The step playing at `ticks` (the last one started; the first before
    /// any start) and its index.
    pub fn step_at(&self, ticks: f32) -> (usize, Step) {
        let index = self
            .steps
            .iter()
            .rposition(|s| f32::from(s.start) <= ticks)
            .unwrap_or(0);
        (index, self.steps[index])
    }
    /// The fraction of its clip cycle step `index` plays at routine time
    /// `ticks`: each loop spans D ticks (every part its own cycle); a finite
    /// loop count holds the last frame once played; loop count 0 wraps.
    pub(crate) fn fraction(&self, index: usize, ticks: f32) -> Option<f32> {
        let step = self.steps.get(index)?;
        let duration = f32::from(step.command.duration.max(1));
        let local = (ticks - f32::from(step.start)).max(0.);
        Some(
            if step.loops != 0 && local >= f32::from(step.loops) * duration {
                1.
            } else {
                local.rem_euclid(duration) / duration
            },
        )
    }
    pub(crate) fn validate(&self, bones: usize) -> Result<(), String> {
        let kind = world_core::emote::Kind::decode(self.kind)?;
        let ticks = kind.ticks();
        // Stage S3s: an effect-only job emote has no step, only sounds
        // within its length; every cue and hook falls inside the window.
        if self.steps.is_empty() != kind.effect_only()
            || (kind.effect_only() && (self.length == 0 || self.length > ticks))
            || self.cues.windows(2).any(|w| w[0].at > w[1].at)
            || self
                .cues
                .iter()
                .any(|c| c.at >= ticks || c.at > self.length || c.until.is_some_and(|u| u <= c.at))
            || self.hooks.windows(2).any(|w| w[0].0 > w[1].0)
            || self.hooks.iter().any(|h| h.0 >= ticks)
        {
            return Err("Invalid original emote routine sound".into());
        }
        if !kind.routine()
            || self.steps.len() > MAX_STEPS
            || self.code >= 0x100
            || self.steps.windows(2).any(|w| w[0].start > w[1].start)
            || self.steps.iter().any(|s| {
                s.command.duration == 0 || s.loops > 0x7f || self.parts(s.family).is_none()
            })
            || self.clips.windows(2).any(|w| w[0].tag >= w[1].tag)
            || self.clips.iter().any(|c| {
                !self.steps.iter().any(|s| c.tag[..3] == s.family)
                    || !matches!(c.tag[3], b'0' | b'1')
                    || c.frame_count < 2
                    || !c.timing.is_finite()
                    || c.timing <= 0.
                    || c.bones.iter().any(|b| b.bone_index as usize >= bones)
            })
            || (self.end().is_none()
                && !matches!(
                    kind,
                    world_core::emote::Kind::ChairSit | world_core::emote::Kind::ChairHold
                ))
            || (!kind.held() && self.window().is_some_and(|w| w > u32::from(kind.ticks())))
        {
            return Err("Invalid original emote routine".into());
        }
        Ok(())
    }
}

/// Stage S3r: at most this many clip steps per routine.
pub(crate) const MAX_STEPS: usize = 8;

/// Stage S3r: the animation code of a routine emote from the owned
/// standing table (SPEC-emotes-2 §1–§4): the salute's 0x7F is 2 + nation,
/// the job emote's 0x7B is 0x88 + 8·(j >> 1) + (j & 1) with j = job − 1,
/// the aim's 0x7A is 0xE0 + variant; the chair and dance ids keep their
/// plain codes.
pub fn routine_code(codes: &[i16], kind: world_core::emote::Kind) -> Result<u16, String> {
    let id = kind.command_id();
    let param = u16::from(kind.param());
    let code = *codes
        .get(usize::from(id))
        .ok_or("Emote command outside the code table")?;
    match (code, kind.param_rule()) {
        (0x7f, Some(world_core::emote::ParamRule::Nation)) if param < 3 => Ok(2 + param),
        (0x7b, Some(world_core::emote::ParamRule::Job)) if param < 22 => {
            Ok(0x88 + 8 * (param >> 1) + (param & 1))
        }
        (0x7a, Some(world_core::emote::ParamRule::Aim)) if param < 4 => Ok(0xe0 + param),
        // Stage S3s: /bell's 0x7C is 0x68 + (note value − 6).
        (0x7c, Some(world_core::emote::ParamRule::Bell))
            if param < u16::from(world_core::emote::BELL_NOTES) =>
        {
            Ok(0x68 + param)
        }
        (c, None) if (0..pc_tables::EMOTE_SPECIAL_CODES).contains(&c) => Ok(c as u16),
        _ => Err("Emote command has no such routine code".into()),
    }
}

/// Stage S3s: a routine flattened into its timeline (SPEC-emotes-3 §1,
/// §3): the clip steps, the sounds (with the tick an op 0x1e stops them),
/// the op 0x57 hooks the actor resolves, and the routine's length (the
/// latest end of any launched task).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Timeline {
    pub(crate) steps: Vec<Step>,
    pub(crate) cues: Vec<Cue>,
    pub(crate) hooks: Vec<(u16, [u8; 4])>,
    pub(crate) length: u16,
    /// Stage S3u: the effect generators launched by op 0x02 (time, name,
    /// the launching routine's record; Stage S3v: and D) and the op 0x29
    /// actor colour drives (time, D, colour).
    pub(crate) generators: Vec<(u16, [u8; 4], usize, u16)>,
    pub(crate) fades: Vec<(u16, u16, u32)>,
    /// Stage S3v: op 0x1e stops of non-numeric generators (time, name,
    /// the stopping routine's record).
    pub(crate) generator_stops: Vec<(u16, [u8; 4], usize)>,
    /// Stage S3w: op 0x3F particle hand-offs (time, from, to, the
    /// routine's record).
    pub(crate) handoffs: Vec<(u16, [u8; 4], [u8; 4], usize)>,
}

impl Timeline {
    /// re916: the flattened routine's sounds, in time order.
    pub fn cues(&self) -> &[Cue] {
        &self.cues
    }
    /// re916: the effect generators it launches (time, name, record, D).
    pub fn generators(&self) -> &[(u16, [u8; 4], usize, u16)] {
        &self.generators
    }
}

/// Stage S3s: a 4-digit numeric generator name is a sound emitter
/// (SPEC-emotes-3 §3.1, op 0x02).
fn numeric(name: [u8; 4]) -> bool {
    name.iter().all(u8::is_ascii_digit)
}

/// Stage S3s: one emote file's chunks with the folder each sits in (a
/// type-1 chunk opens a folder, a type-0 chunk closes it) and its routines.
pub(crate) struct Scoped<'a> {
    pub(crate) bytes: &'a [u8],
    pub(crate) records: Vec<formats::rom::ChunkHead>,
    pub(crate) folders: Vec<Vec<usize>>,
    programs: Vec<(usize, [u8; 4], formats::effect::Type7Program<'a>)>,
}

/// Stage S3w: an op 0x3F hand-off event (tick, order, from, to, record).
type EventHandoff = (u32, usize, [u8; 4], [u8; 4], usize);

#[derive(Default)]
struct Events {
    steps: Vec<Step>,
    /// The calling scheduler for each step, retaining its folder lookup scope.
    step_records: Vec<usize>,
    /// Literal four-byte selectors are admitted only by the non-PC event path.
    step_selectors: Vec<[u8; 4]>,
    /// (tick, order, name, Some(wave) start / None stop).
    sounds: Vec<(u32, usize, [u8; 4], Option<u32>)>,
    hooks: Vec<(u32, [u8; 4])>,
    length: u32,
    /// Stage S3u: (tick, order, generator name, launching record, D).
    generators: Vec<(u32, usize, [u8; 4], usize, u16)>,
    /// Stage S3v: (tick, order, generator name, stopping record).
    generator_stops: Vec<(u32, usize, [u8; 4], usize)>,
    /// Stage S3u: (tick, order, D, colour).
    fades: Vec<(u32, usize, u16, u32)>,
    /// Stage S3w: (tick, order, from, to, record).
    handoffs: Vec<EventHandoff>,
}
impl Events {
    fn presents(&self) -> bool {
        !self.steps.is_empty()
            || !self.hooks.is_empty()
            || self.sounds.iter().any(|s| s.3.is_some())
    }
}

impl<'a> Scoped<'a> {
    /// Hash the complete source chunk, including its owned header. This is a
    /// bake-time provenance check, not authentication of a later cache file.
    fn chunk_sha256_matches(&self, record: usize, expected: &str) -> bool {
        let Some(chunk) = self.records.get(record) else {
            return false;
        };
        let Some(end) = chunk.offset.checked_add(chunk.region()) else {
            return false;
        };
        let Some(bytes) = self.bytes.get(chunk.offset..end) else {
            return false;
        };
        sha256_bytes(expected)
            .is_ok_and(|expected| crate::external_decode::sha256(bytes) == expected)
    }
    pub(crate) fn new(bytes: &'a [u8]) -> Result<Self, String> {
        let records = formats::rom::walk_chunks(bytes).map_err(|e| e.to_string())?;
        let programs =
            formats::effect::collect_type7_programs(bytes, &records).map_err(|e| e.to_string())?;
        let mut stack = Vec::new();
        let mut folders = Vec::with_capacity(records.len());
        for (i, r) in records.iter().enumerate() {
            folders.push(stack.clone());
            match r.declared & 0x7f {
                1 => stack.push(i),
                0 => {
                    stack.pop();
                }
                _ => (),
            }
        }
        Ok(Self {
            bytes,
            records,
            folders,
            programs,
        })
    }
    /// The client's lookup: the first chunk of `kind` named `name` in file
    /// order inside the scope folder (sub-folders included), else in each
    /// parent up to the file's root.
    /// The record of an action's main scheduler: the file's only type-7
    /// record of that name. re753: two owned banks (the Shadowbind "kage"
    /// banks HumeM 33415 and ElvaanM 34952) hold the whole routine set twice,
    /// in two folders of one tag; the last folder's set is
    /// the one every other race's bank holds alone, and it is used.
    pub(crate) fn main_root(&self, name: [u8; 4]) -> Result<usize, String> {
        let roots: Vec<usize> = (0..self.records.len())
            .filter(|i| self.records[*i].declared & 0x7f == 7 && self.records[*i].tag == name)
            .collect();
        match roots[..] {
            [root] => Ok(root),
            [first, last] if self.folders[first] != self.folders[last] => Ok(last),
            _ => Err("Missing or duplicate action main scheduler".into()),
        }
    }
    pub(crate) fn find(&self, kind: u32, name: [u8; 4], scope: &[usize]) -> Option<usize> {
        self.find_where(kind, scope, |r| r.tag == name)
    }
    /// Stage S3u: the same lookup with any test of the chunk.
    pub(crate) fn find_where(
        &self,
        kind: u32,
        scope: &[usize],
        test: impl Fn(&formats::rom::ChunkHead) -> bool,
    ) -> Option<usize> {
        let mut scope = scope.to_vec();
        loop {
            if let Some(i) = self.records.iter().enumerate().position(|(i, r)| {
                r.declared & 0x7f == kind && self.folders[i].starts_with(&scope) && test(r)
            }) {
                return Some(i);
            }
            scope.pop()?;
        }
    }
    /// Stage S3u: a chunk's payload.
    pub(crate) fn payload(&self, record: usize) -> Result<&'a [u8], String> {
        let c = &self.records[record];
        self.bytes
            .get(c.payload_at()..c.offset + c.region())
            .ok_or_else(|| "Original emote chunk outside its file".into())
    }
    /// The wave of the SeSep `name` seen from `scope`; `None` when the name
    /// has no such chunk (plays nothing).
    fn wave(&self, name: [u8; 4], scope: &[usize]) -> Result<Option<u32>, String> {
        let Some(i) = self.find(0x3d, name, scope) else {
            return Ok(None);
        };
        let c = &self.records[i];
        let payload = self
            .bytes
            .get(c.payload_at()..c.offset + c.region())
            .ok_or("Original emote sound chunk outside its file")?;
        formats::sewave::sesep_wave_id(payload).map_err(|e| e.to_string())
    }
    fn program(&self, record: usize) -> Result<&formats::effect::Type7Program<'a>, String> {
        let offset = self.records[record].offset;
        self.programs
            .iter()
            .find(|(o, _, _)| *o == offset)
            .map(|(_, _, p)| p)
            .ok_or_else(|| "Original emote routine is not a program".into())
    }
    fn run(&self, record: usize, at: u32, depth: usize, out: &mut Events) -> Result<(), String> {
        self.run_policy(record, at, depth, out, false)
    }
    fn run_policy(
        &self,
        record: usize,
        at: u32,
        depth: usize,
        out: &mut Events,
        non_pc: bool,
    ) -> Result<(), String> {
        if depth > 8 {
            return Err("Original emote routine nests too deep".into());
        }
        let program = self.program(record)?;
        if [0, 2].into_iter().any(|i| {
            program.sections[i]
                .commands
                .iter()
                .any(|c| matches!(c.opcode(), 3 | 5))
        }) {
            return Err("Unexpected original emote routine section".into());
        }
        let scope = &self.folders[record];
        let name_of = |c: &formats::effect::Command<'_>| -> Result<[u8; 4], String> {
            Ok(c.data
                .get(4..8)
                .ok_or("Truncated original emote command")?
                .try_into()
                .unwrap())
        };
        let delay = |c: &formats::effect::Command<'_>| {
            c.data
                .get(..2)
                .map_or(0, |d| u32::from(u16::from_le_bytes([d[0], d[1]])))
        };
        let commands = &program.sections[1].commands;
        let mut time = at;
        let mut i = 0;
        while i < commands.len() {
            let command = &commands[i];
            let tick = || u16::try_from(time).map_err(|_| "Original emote time overflow");
            match command.opcode() {
                // A random branch runs one of its commands; only launches of
                // effect-only routines are accepted, and the time continues
                // after its end with the end's delay.
                0x3d => {
                    let end = commands[i + 1..]
                        .iter()
                        .position(|c| c.opcode() == 0x3e)
                        .map(|n| i + 1 + n)
                        .ok_or("Unterminated original emote random branch")?;
                    for (n, alt) in commands[i + 1..end].iter().enumerate() {
                        if alt.opcode() != 3 {
                            return Err("Unverified original emote random branch".into());
                        }
                        let mut scratch = Events::default();
                        if let Some(sub) = self.find(7, name_of(alt)?, scope) {
                            self.run_policy(sub, time, depth + 1, &mut scratch, non_pc)?;
                        }
                        if scratch.presents() {
                            return Err("Original emote random branch presents".into());
                        }
                        // Stage S3v: the first alternative's generators,
                        // stops and colour drives play (a fixed choice in
                        // place of the client's random pick).
                        if n == 0 {
                            for (t, _, name, r, d) in scratch.generators {
                                let order = out.generators.len();
                                out.generators.push((t, order, name, r, d));
                            }
                            for (t, _, name, r) in scratch.generator_stops {
                                let order = out.generator_stops.len();
                                out.generator_stops.push((t, order, name, r));
                            }
                            for (t, _, d, c) in scratch.fades {
                                let order = out.fades.len();
                                out.fades.push((t, order, d, c));
                            }
                            for (t, _, a, b, r) in scratch.handoffs {
                                let order = out.handoffs.len();
                                out.handoffs.push((t, order, a, b, r));
                            }
                        }
                    }
                    time += delay(&commands[end]);
                    i = end + 1;
                    continue;
                }
                5 => {
                    if command.header != 0x0a05 || command.data.len() != 36 {
                        return Err("Unverified original emote clip step".into());
                    }
                    let data: [u8; 36] = command.data.try_into().unwrap();
                    let supported_selector =
                        data[7] == b'?' || (non_pc && (b'0'..=b'6').contains(&data[7]));
                    if !supported_selector || crate::original_blend::Command::half_mode(&data) != 0
                    {
                        return Err("Original emote clip step is not a family play".into());
                    }
                    out.steps.push(Step {
                        family: [data[4], data[5], data[6]],
                        start: tick()?,
                        command: crate::original_blend::Command::from_data(&data),
                        loops: crate::original_blend::Command::loops(&data),
                    });
                    out.step_records.push(record);
                    out.step_selectors.push(data[4..8].try_into().unwrap());
                }
                3 => {
                    // A name found nowhere in the file (a global routine such
                    // as `hwso`/`hwmg`) launches nothing here.
                    if let Some(sub) = self.find(7, name_of(command)?, scope) {
                        self.run_policy(sub, time, depth + 1, out, non_pc)?;
                    }
                }
                op @ (2 | 0x0a | 0xb3) => {
                    let name = name_of(command)?;
                    if op != 2 || numeric(name) {
                        if let Some(wave) = self.wave(name, scope)? {
                            let order = out.sounds.len();
                            out.sounds.push((time, order, name, Some(wave)));
                        }
                    } else {
                        // Stage S3u: an effect generator, resolved later
                        // from the launching routine's folder.
                        let duration = command
                            .data
                            .get(2..4)
                            .map_or(0, |d| u16::from_le_bytes([d[0], d[1]]));
                        let order = out.generators.len();
                        out.generators.push((time, order, name, record, duration));
                    }
                }
                // Stage S3u: the actor's colour drive.
                0x29 => {
                    let duration = command
                        .data
                        .get(2..4)
                        .map_or(0, |d| u16::from_le_bytes([d[0], d[1]]));
                    let value: [u8; 4] = command
                        .data
                        .get(4..8)
                        .ok_or("Truncated original emote command")?
                        .try_into()
                        .unwrap();
                    let order = out.fades.len();
                    out.fades
                        .push((time, order, duration, u32::from_le_bytes(value)));
                }
                0x1e => {
                    let name = name_of(command)?;
                    if numeric(name) {
                        let order = out.sounds.len();
                        out.sounds.push((time, order, name, None));
                    } else {
                        let order = out.generator_stops.len();
                        out.generator_stops.push((time, order, name, record));
                    }
                }
                0x57 => out.hooks.push((time, name_of(command)?)),
                // Stage S3w: a particle hand-off (generator A at +0x08,
                // generator B at +0x10 from the command start).
                0x3f => {
                    let from = name_of(command)?;
                    let to: [u8; 4] = command
                        .data
                        .get(12..16)
                        .ok_or("Truncated original emote command")?
                        .try_into()
                        .unwrap();
                    let order = out.handoffs.len();
                    out.handoffs.push((time, order, from, to, record));
                }
                _ => (),
            }
            time += delay(command);
            i += 1;
        }
        out.length = out.length.max(time);
        Ok(())
    }
}

/// Stage S3s: the timeline of routine `name` of one emote file (its single
/// root routine of that name), flattened through op 0x03 launches with the
/// client's folder-scoped lookup: each command at its cumulative time (op
/// 0x01's delay included), numeric op 0x02 generators and ops 0x0a / 0xb3
/// playing the scoped SeSep, op 0x1e on a numeric name stopping the latest
/// such sound still playing, and op 0x57 hooks kept by name.
pub fn routine_timeline(own: &[u8], name: [u8; 4]) -> Result<Timeline, String> {
    let scoped = Scoped::new(own)?;
    let roots: Vec<usize> = (0..scoped.records.len())
        .filter(|&i| scoped.records[i].declared & 0x7f == 7 && scoped.records[i].tag == name)
        .collect();
    let [root] = roots[..] else {
        return Err("Missing/duplicate original emote routine".into());
    };
    let mut events = Events::default();
    scoped.run(root, 0, 0, &mut events)?;
    events.sounds.sort_by_key(|s| (s.0, s.1));
    let mut cues: Vec<Cue> = Vec::new();
    let tick = |t: u32| u16::try_from(t).map_err(|_| "Original emote time overflow".to_string());
    for (t, _, name, wave) in events.sounds {
        match wave {
            Some(wave) => cues.push(Cue {
                at: tick(t)?,
                name,
                wave,
                until: None,
            }),
            None => {
                if let Some(c) = cues
                    .iter_mut()
                    .rev()
                    .find(|c| c.name == name && c.until.is_none())
                {
                    c.until = Some(tick(t)?);
                }
            }
        }
    }
    // A sound stopped on its start tick plays nothing.
    cues.retain(|c| c.until.is_none_or(|u| u > c.at));
    cues.sort_by_key(|c| c.at);
    let mut steps = events.steps;
    steps.sort_by_key(|s| s.start);
    let mut hooks = events
        .hooks
        .into_iter()
        .map(|(t, n)| Ok((tick(t)?, n)))
        .collect::<Result<Vec<_>, String>>()?;
    hooks.sort_by_key(|h| h.0);
    // Stage S3u: generator launches and colour drives in time
    // order (launch order within a tick).
    let mut generators = events.generators;
    generators.sort_by_key(|g| (g.0, g.1));
    let generators = generators
        .into_iter()
        .map(|(t, _, n, r, d)| Ok((tick(t)?, n, r, d)))
        .collect::<Result<Vec<_>, String>>()?;
    let mut generator_stops = events.generator_stops;
    generator_stops.sort_by_key(|g| (g.0, g.1));
    let generator_stops = generator_stops
        .into_iter()
        .map(|(t, _, n, r)| Ok((tick(t)?, n, r)))
        .collect::<Result<Vec<_>, String>>()?;
    let mut handoffs = events.handoffs;
    handoffs.sort_by_key(|h| (h.0, h.1));
    let handoffs = handoffs
        .into_iter()
        .map(|(t, _, a, b, r)| Ok((tick(t)?, a, b, r)))
        .collect::<Result<Vec<_>, String>>()?;
    let mut fades = events.fades;
    fades.sort_by_key(|f| (f.0, f.1));
    let fades = fades
        .into_iter()
        .map(|(t, _, d, c)| Ok((tick(t)?, d, c)))
        .collect::<Result<Vec<_>, String>>()?;
    Ok(Timeline {
        steps,
        cues,
        hooks,
        length: tick(events.length)?,
        generators,
        fades,
        generator_stops,
        handoffs,
    })
}

/// Stage S3r: the clip steps reachable from routine `name` (Stage S3s:
/// through [`routine_timeline`]), with parts 0 and 1 of every step family.
/// Clips are searched in `own`, then `movement` (the client searches every
/// loaded motion resource; the first file holding the family wins); each
/// family needs a unique part 0 and 1. A routine without clip steps is an
/// error unless `effect_only`.
pub fn resolve_routine(
    own: &[u8],
    movement: &[u8],
    name: [u8; 4],
    bones: usize,
    effect_only: bool,
) -> Result<(Timeline, Vec<Motion>), String> {
    let timeline = routine_timeline(own, name)?;
    let steps = &timeline.steps;
    if steps.len() > MAX_STEPS || steps.is_empty() != effect_only {
        return Err("Original emote routine has no clip steps".into());
    }
    let own_clips = formats::motion::collect(own).map_err(|e| e.to_string())?;
    let movement_clips = formats::motion::collect(movement).map_err(|e| e.to_string())?;
    let mut clips = std::collections::BTreeMap::new();
    for step in steps {
        let has = |all: &[Motion]| all.iter().any(|c| c.tag[..3] == step.family);
        let source = if has(&own_clips) {
            &own_clips
        } else {
            &movement_clips
        };
        for part in *b"01" {
            let tag = [step.family[0], step.family[1], step.family[2], part];
            let clip = crate::original_states::unique(source, tag)?;
            if clip.bones.iter().any(|b| b.bone_index as usize >= bones) {
                return Err("Out-of-rig original emote track".into());
            }
            clips.insert(tag, clip);
        }
    }
    Ok((timeline, clips.into_values().collect()))
}

/// Stage S3r: every routine emote of one body: code from the owned standing
/// table ([`routine_code`]), file EMOTE[race] + (code >> 3), routine `em0` +
/// (code & 7), resolved by [`resolve_routine`] against the body's own
/// movement file. Stage S3s: with the routine's sounds, hooks and length.
/// Stage S3u/S3v: with the job and gathering routines' generator schedules
/// and the particle data they run ([`crate::original_emote_particle`]).
pub(crate) fn load_routines(
    root: &Path,
    race: LookRace,
    bones: usize,
) -> Result<(Vec<Routine>, crate::original_emote_particle::Particles), String> {
    let (routines, particles, _) = resolve_routines(root, race, bones)?;
    for routine in &routines {
        routine.validate(bones)?;
    }
    Ok((routines, particles))
}

/// Stage S3u/S3v (research): one body's routines with their effects, the
/// particle data and the generator launches that are not played, with the
/// reason.
#[allow(clippy::type_complexity)]
pub fn effect_audit(
    root: &Path,
    race: LookRace,
) -> Result<
    (
        Vec<Routine>,
        crate::original_emote_particle::Particles,
        Vec<(
            world_core::emote::Kind,
            crate::original_emote_effect::Skipped,
        )>,
    ),
    String,
> {
    resolve_routines(root, race, 256)
}

/// Stage S3u: whether a routine kind's effects are played (the job and
/// gathering emotes).
pub fn effected_kind(kind: world_core::emote::Kind) -> bool {
    use world_core::emote::Kind;
    matches!(
        kind,
        Kind::GatherAxe | Kind::GatherPickaxe | Kind::GatherSickle
    ) || kind.param_rule() == Some(world_core::emote::ParamRule::Job)
}

/// Stage S3u: the body's semantic point table, from its movement file.
fn semantic_points(movement: &[u8]) -> Result<formats::skeleton::SemanticTable, String> {
    let records = formats::rom::walk_chunks(movement).map_err(|e| e.to_string())?;
    let skeletons: Vec<_> = records
        .iter()
        .filter(|c| c.declared & 0x7f == 0x29)
        .collect();
    let [skeleton] = skeletons[..] else {
        return Err("Movement file lacks exactly one skeleton".into());
    };
    formats::skeleton::parse_semantic_table(movement, skeleton).map_err(|e| e.to_string())
}

/// Stage S3w: the resident system effect bank (file id 0), whose
/// `syst/effe` folder holds the global effect resources a job bank names
/// without holding them (`hit6`; SPEC-effects-2 §2).
const SYSTEM_EFFECTS: SourceFile = SourceFile {
    path: "ROM/0/0.DAT",
    bytes: 520768,
    sha256: "f10cf89153e653e1b6f324d980649ebd5a40d99004e20c7887b135e33402b952",
};
/// Stage S3w: the interning key of the system bank's records.
const SYSTEM_FILE: u16 = u16::MAX;

/// Stage S3w: the scope of the system bank's `syst/effe` folder (the
/// file's `syst` root is not a chunk of its walk: `effe` sits at the top,
/// or under a `syst` folder).
fn system_scope(system: &Scoped<'_>) -> Option<Vec<usize>> {
    (0..system.records.len()).find_map(|i| {
        let r = &system.records[i];
        let parent = system.folders[i].last().map(|&f| system.records[f].tag);
        let top = parent.is_none_or(|p| p == *b"syst");
        (r.declared & 0x7f == 1 && r.tag == *b"effe" && top).then(|| {
            let mut scope = system.folders[i].clone();
            scope.push(i);
            scope
        })
    })
}

/// Stage S3v: the particle data of one body, interned per (emote file,
/// record) as generators are resolved.
#[derive(Default)]
struct ParticleBake {
    /// A battle routine (re704, SPEC-battle-fx): op 0x09 children belong to
    /// the other actor and the system result routine `dada` is its own
    /// entry, so neither is linked here; the battle runtime hands them off.
    battle: bool,
    /// Test-only isolated candidate conversion; never used by cache baking.
    #[cfg(any(test, feature = "lightning-owned-probe"))]
    candidate_lightning: bool,
    /// Only selected weather supplies the camera/distance owner required by
    /// emitter0A. Other bakers continue to diagnose that unavailable context.
    weather: bool,
    /// Exact Outer194 event graph, independently bound to its owned provider.
    /// This is not permission to admit arbitrary non-weather MMB resources.
    event_mmb: bool,
    /// An event action program presented by the event actor host, which
    /// supplies the scene camera: update 2E (camera-distance opacity) is
    /// admitted on the confirmed frame branches (SPEC-weather-distance-
    /// spatial-timing): create bit17 and bit26 clear, not the bit2+bit3 2D path.
    event_view: bool,
    /// Actual activation area for native area/tag-specific MMB load semantics.
    weather_area: Option<u16>,
    /// Independently validated owned literal/encoded MMB calibration. Never
    /// borrowed from another model by matching geometry or a zone placement.
    /// Event bakes supply it for their scenery models (SPEC-event-area-mmb-
    /// scenery); a decoder-free event resolution only reserves those indices.
    weather_mmb: Option<std::rc::Rc<formats::mmb_encoded::Decoder>>,
    /// Stage S3w: the system effect bank's bytes, the fallback for names
    /// the emote file does not hold.
    system: Option<std::rc::Rc<Vec<u8>>>,
    set: crate::original_emote_particle::Particles,
    generators: Vec<((u16, usize), Result<u16, String>)>,
    curves: Vec<((u16, usize), u16)>,
    visuals: Vec<((u16, usize, bool, bool), u16)>,
    /// Mesh visuals with an environment map: (plain visual, map chunk).
    environments: Vec<(environment::Key, u16)>,
}

impl ParticleBake {
    fn curve(&mut self, scoped: &Scoped<'_>, file: u16, record: usize) -> Result<u16, String> {
        if let Some((_, i)) = self.curves.iter().find(|(k, _)| *k == (file, record)) {
            return Ok(*i);
        }
        let points = crate::original_emote_effect::curve_points(scoped.payload(record)?)?;
        let index = u16::try_from(self.set.curves.len()).map_err(|_| "Too many curves")?;
        self.set
            .curves
            .push(crate::original_emote_particle::CurvePoints { points });
        self.curves.push(((file, record), index));
        Ok(index)
    }

    /// The scoped type-0x20 image named `name` (16 bytes) seen from `scope`.
    fn image(
        scoped: &Scoped<'_>,
        scope: &[usize],
        name: [u8; 16],
    ) -> Result<engine::surface::RgbaImage, String> {
        let record = scoped
            .find_where(0x20, scope, |r| {
                scoped
                    .bytes
                    .get(r.payload_at() + 1..r.payload_at() + 17)
                    .is_some_and(|n| n == name)
            })
            .ok_or("no image")?;
        crate::original_emote_effect::particle_image(scoped.payload(record)?)
    }

    fn visual(
        &mut self,
        scoped: &Scoped<'_>,
        source: (u16, usize),
        kind: crate::original_emote_particle::VisualKind,
        repeat: bool,
        fog: bool,
        ring: Option<&[u32]>,
    ) -> Result<u16, String> {
        use crate::original_emote_particle as px;
        let (file, record) = source;
        let key = (file, record, repeat, fog);
        if let Some((_, i)) = self.visuals.iter().find(|(k, _)| *k == key) {
            return Ok(*i);
        }
        let scope = &scoped.folders[record];
        let mmb = (self.weather || self.event_mmb || self.event_view)
            && scoped.records[record].declared & 0x7f == 0x2e;
        if mmb && self.weather {
            weather::mmb::validate_load_offset(self.weather_area, scoped.records[record].tag)?;
        }
        // SPEC-event-area-mmb-scenery: packaged play re-resolves a baked event
        // program without install access, so without the owned MMB
        // calibration an encoded model only reserves its index (never drawn;
        // the host always draws the baked entry's visual). Literal models
        // convert identically in both modes.
        if mmb
            && self.event_view
            && !self.weather
            && !self.event_mmb
            && self.weather_mmb.is_none()
            && !scoped.payload(record)?.starts_with(b"MMB")
        {
            let index = u16::try_from(self.set.visuals.len()).map_err(|_| "Too many visuals")?;
            self.set
                .visuals
                .push(px::Visual::unbaked_mmb(scoped.records[record].tag));
            self.visuals.push((key, index));
            return Ok(index);
        }
        let image_of = |name: [u8; 16]| {
            if mmb {
                weather::mmb::image(scoped, scope, name)
            } else {
                Self::image(scoped, scope, name)
            }
        };
        let mut targets = Vec::new();
        let mut mmb_layer = None;
        let geometry = match (kind, ring) {
            (px::VisualKind::Ring, Some(args)) => px::ring_geometry(args)?,
            (px::VisualKind::Mesh, _) if scoped.records[record].declared & 0x7f == 0x2e => {
                let payload = scoped.payload(record)?;
                let model = if payload.starts_with(b"MMB") {
                    formats::mmb::parse_mmb(payload).map_err(|e| e.to_string())?
                } else {
                    self.weather_mmb
                        .as_ref()
                        .ok_or("weather MMB owned calibration unavailable")?
                        .decode(payload)
                        .map_err(|e| e.to_string())?
                        .1
                };
                // Event scenery keeps the authored MMB normals for its
                // bit16 vertex lighting (SPEC-event-area-mmb-scenery §5.1).
                mmb_layer = Some(weather::mmb::layer_with_normals(
                    &model,
                    &image_of,
                    fog,
                    self.event_view && !self.weather && !self.event_mmb,
                )?);
                // The MMB layer has its own native RGBA normalization/stages.
                px::Geometry {
                    frames: Vec::new(),
                    images: Vec::new(),
                }
            }
            (px::VisualKind::Mesh, _) => px::mesh_geometry(scoped.payload(record)?, &image_of)?,
            (px::VisualKind::Sprite, _) => px::sprite_geometry(scoped.payload(record)?, &image_of)?,
            (px::VisualKind::Flare, _) => px::flare_geometry(scoped.payload(record)?, &image_of)?,
            (px::VisualKind::Morph, _) => {
                let (geometry, all) = px::morph_geometry(scoped.payload(record)?, &image_of)?;
                targets = all;
                geometry
            }
            _ => return Err("ring without parameters".into()),
        };
        let (mut layer, frames, mmb_sections, kind) =
            if let Some((layer, frames, sections, kind)) = mmb_layer {
                (layer, frames, sections, kind)
            } else if kind == px::VisualKind::Morph {
                let (layer, frames) = px::morph_layer(&geometry, repeat)?;
                (layer, frames, Vec::new(), kind)
            } else if kind == px::VisualKind::Flare {
                let (layer, frames) = px::flare_layer(&geometry)?;
                (layer, frames, Vec::new(), kind)
            } else {
                let (layer, frames) = px::visual_layer(&geometry, repeat)?;
                (layer, frames, Vec::new(), kind)
            };
        layer.fog = !kind.is_mmb() || fog;
        let name: [u8; 4] = scoped.records[record].tag;
        let index = u16::try_from(self.set.visuals.len()).map_err(|_| "Too many visuals")?;
        self.set.visuals.push(px::Visual {
            name,
            kind,
            frames,
            layer: std::sync::Arc::new(layer),
            targets,
            mmb_sections,
        });
        self.visuals.push((key, index));
        Ok(index)
    }

    /// Intern the type-5 generator `record` of emote file `file`.
    fn generator(
        &mut self,
        scoped: &Scoped<'_>,
        file: u16,
        record: usize,
        points: &formats::skeleton::SemanticTable,
        depth: usize,
    ) -> Result<u16, String> {
        if let Some((_, r)) = self.generators.iter().find(|(k, _)| *k == (file, record)) {
            return r.clone();
        }
        let result = self.build(scoped, file, record, points, depth);
        self.generators.push(((file, record), result.clone()));
        result
    }

    fn build(
        &mut self,
        scoped: &Scoped<'_>,
        file: u16,
        record: usize,
        points: &formats::skeleton::SemanticTable,
        depth: usize,
    ) -> Result<u16, String> {
        use crate::original_emote_particle as px;
        // Engine recursion bound (no client limit is known). re734: 8, so
        // Lufaise Meadows' program-launched lightning chains (five levels)
        // build; every chain is still finite and memoised.
        if depth > 8 {
            return Err("child generators nest too deep".into());
        }
        let payload = scoped.payload(record)?;
        let program = formats::effect::parse_type5_program(payload).map_err(|e| e.to_string())?;
        let header = program.header;
        let u32_at = |at: usize| u32::from_le_bytes(header[at..at + 4].try_into().unwrap());
        let i16_at = |at: usize| i16::from_le_bytes([header[at], header[at + 1]]);
        let anchor = u32_at(0);
        // Stage S3w: the actor-size factors of the frame and particle scale.
        let scale_factors = [0x10, 0x14].map(|at| f32::from_bits(u32_at(at)));
        if scale_factors.iter().any(|k| !k.is_finite()) {
            return Err("generator scale factors".into());
        }
        let interval = [i16_at(0x66), i16_at(0x64)];
        let flags = u32_at(0x68);
        let scope = &scoped.folders[record];
        let sections = [
            px::Section::Emitter,
            px::Section::Init,
            px::Section::Update,
            px::Section::Death,
        ];
        let mut lists: Vec<Vec<(u32, Vec<u32>)>> = Vec::with_capacity(4);
        for (s, section) in program.sections.iter().enumerate() {
            lists.push(if s == px::Section::Update as usize {
                px::commands(&px::ops_e::update_section(section))?
            } else {
                px::commands(section)?
            });
        }
        let create_command = program.sections[1]
            .commands
            .first()
            .filter(|c| c.opcode() == 1)
            .ok_or("no particle")?;
        let (create, reference) = px::create(create_command.data)?;
        lists[1].remove(0);
        // Init 0x94 fills an unnamed init 0x4E list at run time (ops_h).
        let copied_points = lists[1].iter().any(|(h, _)| *h as u8 == 0x94);
        // Points 0x30-0x35 are special (no bone); 0x36-0x3C remap to
        // 0x7E, 0x7F, 0x66-0x6A (SPEC-effects §8).
        let point = |index: u8| -> Result<px::Point, String> {
            let index = match index {
                0x36 => 0x7e,
                0x37 => 0x7f,
                0x38..=0x3c => index - 0x38 + 0x66,
                i => i,
            };
            if (0x30..=0x35).contains(&index) {
                return Ok(px::Point {
                    index,
                    bone: 0,
                    offset: [0.; 3],
                    rotation: [0.; 3],
                });
            }
            if usize::from(index) >= points.points.len() {
                return Err(format!("anchor point {index:#x}"));
            }
            let p = points.get(usize::from(index));
            Ok(px::Point {
                index,
                bone: p.bone,
                offset: p.offset,
                rotation: p.rotation,
            })
        };
        let caster = point(px::caster_point(anchor))?;
        let target = point(px::target_point(anchor))?;
        let mut ops: [Vec<px::Op>; 4] = Default::default();
        for (s, list) in lists.into_iter().enumerate() {
            let section = sections[s];
            for (header, mut args) in list {
                let code = header as u8;
                #[cfg(any(test, feature = "lightning-owned-probe"))]
                let candidate_command = self.candidate_lightning
                    && self.weather
                    && section == px::Section::Update
                    && code == 0x60;
                #[cfg(not(any(test, feature = "lightning-owned-probe")))]
                let candidate_command = false;
                // re738: weather admits update 0x60 (the live screen flash).
                let weather_flash = self.weather
                    && (section == px::Section::Update && matches!(code, 0x33 | 0x60)
                        || section == px::Section::Emitter && code == 0x15);
                if !px::known(section, code) && !candidate_command && !weather_flash {
                    return Err(format!("op {s}/{code:02x}"));
                }
                if self.weather
                    && section == px::Section::Update
                    && (code == 0x60 && px::weather::lightning::Flash60::from_words(&args).is_err()
                        || code == 0x53
                            && px::weather::lightning::Query53::from_words(&args).is_err())
                {
                    return Err(
                        "weather lightning53/60 operands outside the evidenced live shape".into(),
                    );
                }
                let fire_mesh = scoped.records[record].tag == *b"g005"
                    && reference == *b"hi17"
                    && create.kind == 0x0b
                    && create.flags == 0x0010_0003
                    && args.get(1).copied() == Some(0x3dcc_cccd)
                    && scoped.chunk_sha256_matches(
                        record,
                        "173401edc0199d53af69a82cf7ea7274c98fca2d8739576761e46273493fa672",
                    );
                if section == px::Section::Init
                    && code == 0x32
                    && create.kind != px::KIND_RING
                    && !fire_mesh
                {
                    return Err("init32 unsupported particle subtype override".into());
                }
                if section == px::Section::Update
                    && code == 0x24
                    && !px::ops_e::update24_supported(create.kind, create.flags)
                {
                    return Err("update24 unsupported particle subtype parameter".into());
                }
                if section == px::Section::Emitter
                    && code == 0x0a
                    && !self.weather
                    && (!self.event_mmb
                        || anchor != 0
                        || flags != 0
                        || create.life() <= 0
                        || args.len() != 3
                        || args[2] != 0
                        || !f32::from_bits(args[0]).is_finite()
                        || !f32::from_bits(args[1]).is_finite()
                        || f32::from_bits(args[0]) <= 0.
                        || f32::from_bits(args[1]) < 0.
                        || f32::from_bits(args[1]) > f32::from_bits(args[0]))
                {
                    return Err(
                        "emitter0A requires certified world-fixed scene camera context".into(),
                    );
                }
                let scene_spatial = self.event_mmb
                    && section == px::Section::Update
                    && code == 0x2e
                    && anchor == 0
                    && flags == 0
                    && create.kind() == 0x0b
                    && create.flags() == 0x4000
                    && args.len() == 3
                    && args[2] == 0
                    && f32::from_bits(args[0]).is_finite()
                    && f32::from_bits(args[1]).is_finite()
                    && f32::from_bits(args[0]) >= 0.
                    && f32::from_bits(args[1]) > f32::from_bits(args[0])
                    && scoped.records[record].tag == *b"jk06"
                    && scoped.chunk_sha256_matches(
                        record,
                        "e082b9037aeb429d4be3f21b6dbbd9e0995588dbb4a1da1d7b456ea45209892c",
                    );
                let event_distance = self.event_view
                    && section == px::Section::Update
                    && code == 0x2e
                    && create.flags & ((1 << 17) | px::FLAG_WORLD) == 0
                    && create.flags & 12 != 12
                    && args.len() == 3
                    && f32::from_bits(args[0]).is_finite()
                    && f32::from_bits(args[1]).is_finite()
                    && f32::from_bits(args[0]) >= 0.
                    && f32::from_bits(args[1]) >= 0.;
                if !self.weather
                    && !scene_spatial
                    && !event_distance
                    && matches!(
                        (section, code),
                        (px::Section::Init, 0x60..=0x63)
                            | (px::Section::Update, 0x3c..=0x3f | 0x2e)
                    )
                {
                    return Err(format!(
                        "day/spatial opacity ({section:?} {code:02x}) requires an explicit weather update context"
                    ));
                }
                if section == px::Section::Init && matches!(code, 0x4e | 0x4f) {
                    let name = args.get(1).copied().unwrap_or(0).to_le_bytes();
                    let list = scoped
                        .find(0x3e, name, scope)
                        .map(|r| scoped.payload(r))
                        .transpose()?;
                    px::ops_h::bake_point_list(
                        code,
                        &mut args,
                        list,
                        flags & px::GEN_SINGLE_FILE != 0,
                        copied_points,
                    )?;
                }
                match px::reference(section, code) {
                    px::Reference::None => (),
                    kind => {
                        let name = args.get(1).copied().unwrap_or(0).to_le_bytes();
                        if name == [0; 4] {
                            args.resize(args.len().max(2), 0);
                            args[1] = 0;
                        } else if kind == px::Reference::Curve {
                            if let Some(c) = scoped.find(0x19, name, scope) {
                                args[1] = u32::from(self.curve(scoped, file, c)?) + 1;
                            } else if section == px::Section::Init
                                && matches!(code, 0x60..=0x63 | 0x69 | 0x82)
                            {
                                args[1] = 0;
                                log::debug!(
                                    "missing scoped optional particle curve {}; retained null descriptor",
                                    String::from_utf8_lossy(&name)
                                );
                            } else {
                                return Err(format!("no curve {}", String::from_utf8_lossy(&name)));
                            }
                        } else {
                            let g = scoped.find(5, name, scope).ok_or_else(|| {
                                format!("no generator {}", String::from_utf8_lossy(&name))
                            })?;
                            let child = self.generator(scoped, file, g, points, depth + 1)?;
                            args[1] = u32::from(child) + 1;
                        }
                    }
                }
                // Init 0x54: the type-0x3E path named in word 4 is copied
                // into the op (ops_d).
                if section == px::Section::Init && code == 0x54 {
                    let name = args.get(4).copied().unwrap_or(0).to_le_bytes();
                    let path = scoped
                        .find(0x3e, name, scope)
                        .ok_or_else(|| format!("no path {}", String::from_utf8_lossy(&name)))?;
                    px::ops_d::inline_path(&mut args, scoped.payload(path)?)?;
                }
                // Init 0x6B: the type-0x4A line set named in word 0 is
                // copied into the op (ops_g).
                if section == px::Section::Init && code == 0x6b {
                    let name = args.first().copied().unwrap_or(0).to_le_bytes();
                    let lines = scoped
                        .find(0x4a, name, scope)
                        .ok_or_else(|| format!("no line set {}", String::from_utf8_lossy(&name)))?;
                    px::ops_g::inline_lines(&mut args, scoped.payload(lines)?)?;
                }
                ops[s].push(px::Op {
                    code,
                    reg: ((header >> 13) & 0x3f) as u8,
                    args,
                });
            }
        }
        let scrolled = ops[1].iter().any(|o| matches!(o.code, 0x2e | 0x2f))
            || ops[2]
                .iter()
                .any(|o| matches!(o.code, 0x1c | 0x1d | 0x27 | 0x28 | 0x55));
        // Stage S3w: a resource the emote file does not hold resolves in
        // the system bank's `syst/effe` folder.
        let system = self.system.clone();
        let system = system.as_deref().map(|b| Scoped::new(b)).transpose()?;
        let fog = !self.weather || create.flags & (1 << 25) == 0;
        let resource = |this: &mut Self,
                        kind: u32,
                        visual: px::VisualKind,
                        missing: &str|
         -> Result<u16, String> {
            if let Some(m) = scoped.find(kind, reference, scope) {
                return this.visual(scoped, (file, m), visual, scrolled, fog, None);
            }
            let system = system.as_ref().ok_or(missing)?;
            let effe = system_scope(system).ok_or(missing)?;
            let m = system.find(kind, reference, &effe).ok_or(missing)?;
            this.visual(system, (SYSTEM_FILE, m), visual, scrolled, fog, None)
        };
        let visual = match create.kind {
            k if px::KIND_MESH.contains(&k) => {
                if scoped.records[record].tag == *b"g005"
                    && create.kind == 0x0b
                    && create.flags == 0x0010_0003
                {
                    // The evidenced Fire fixture resolves only via resident0's
                    // syst/effe hi17; never substitute a local same-name model.
                    if scoped.find(0x1f, reference, scope).is_some() {
                        return Err("Fire hi17 unexpectedly shadows resident resource".into());
                    }
                    let system = system.as_ref().ok_or("Fire resident0 unavailable")?;
                    let effe = system_scope(system).ok_or("Fire resident0 scope unavailable")?;
                    let m = system
                        .find(0x1f, reference, &effe)
                        .ok_or("Fire resident hi17 unavailable")?;
                    if reference != *b"hi17" {
                        return Err("Fire resident hi17 source identity mismatch".into());
                    }
                    if !system.chunk_sha256_matches(
                        m,
                        "56a1c608f178042fd972b34eb52c989672b8f209074478fc5cdbbba20d8129b8",
                    ) {
                        report_revised_model("hi17");
                    }
                    Some(self.visual(
                        system,
                        (SYSTEM_FILE, m),
                        px::VisualKind::Mesh,
                        scrolled,
                        fog,
                        None,
                    )?)
                } else if self.event_mmb {
                    let (resident, kind, model) =
                        weather::mmb::resolve(scoped, scope, system.as_ref(), reference)
                            .ok_or("no scoped scene1F or2E model")?;
                    if kind == 0x2e
                        && (resident
                            || reference != *b"hk  "
                            || create.kind != 0x0b
                            || create.flags != 0x4000)
                    {
                        return Err("scene MMB is outside the exact owned hk contract".into());
                    }
                    if kind == 0x2e
                        && !scoped.chunk_sha256_matches(
                            model,
                            "6eec64526cf0f52bc56315fa8cfef53acd2da327ec610cd94d7120b2f09ebdda",
                        )
                    {
                        report_revised_model("hk");
                    }
                    let provider = if resident {
                        system.as_ref().unwrap()
                    } else {
                        scoped
                    };
                    Some(self.visual(
                        provider,
                        (if resident { SYSTEM_FILE } else { file }, model),
                        px::VisualKind::Mesh,
                        scrolled,
                        fog,
                        None,
                    )?)
                } else if self.weather {
                    // Exhaust legitimate1F providers before attempting2E. A
                    // malformed1F is an error, never permission to replace it.
                    let (resident, kind, m) =
                        weather::mmb::resolve(scoped, scope, system.as_ref(), reference)
                            .ok_or("no scoped1F or2E model")?;
                    // re731: day RGB (60-62/3C-3E) and day alpha (63/3F) on
                    // type-1F meshes use the same stored-colour consumers as
                    // on MMB meshes; the ordinary mesh raster draws them.
                    if kind == 0x2e {
                        // Test-only VM/audio exercise for exact owned wez4
                        // signatures. Their distinct MMB draw lifecycle is
                        // not thereby certified or admitted to live weather.
                        #[cfg(any(test, feature = "lightning-owned-probe"))]
                        let candidate_child = self.candidate_lightning
                            && px::weather::mmb::owned_vm_test_supported(
                                scoped.records[record].tag,
                                reference,
                                &create,
                                anchor,
                                flags,
                                interval,
                                &ops,
                                false,
                            );
                        #[cfg(not(any(test, feature = "lightning-owned-probe")))]
                        let candidate_child = false;
                        if !candidate_child {
                            weather::mmb::certify(&create, anchor, flags, &ops)?;
                        }
                    }
                    let s = if resident {
                        system.as_ref().unwrap()
                    } else {
                        scoped
                    };
                    Some(self.visual(
                        s,
                        (if resident { SYSTEM_FILE } else { file }, m),
                        px::VisualKind::Mesh,
                        scrolled,
                        fog,
                        None,
                    )?)
                } else if let Some((resident, _, model)) = self
                    .event_view
                    .then(|| weather::mmb::resolve(scoped, scope, system.as_ref(), reference))
                    .flatten()
                    .filter(|(_, kind, _)| *kind == 0x2e)
                {
                    // SPEC-event-area-mmb-scenery: kind-0B anchor-0 scenery
                    // with the evidenced create flags, presented by the event
                    // actor host's ordered MMB path.
                    px::event_mmb::admit(&create, anchor, &ops)?;
                    let provider = if resident {
                        system.as_ref().unwrap()
                    } else {
                        scoped
                    };
                    Some(self.visual(
                        provider,
                        (if resident { SYSTEM_FILE } else { file }, model),
                        px::VisualKind::Mesh,
                        scrolled,
                        fog,
                        None,
                    )?)
                } else {
                    let mmb = weather::mmb::resolve(scoped, scope, system.as_ref(), reference)
                        .filter(|(_, kind, _)| *kind == 0x2e);
                    let missing = if let Some((resident, _, m)) = mmb {
                        let provider = if resident {
                            system.as_ref().unwrap()
                        } else {
                            scoped
                        };
                        let materials = provider
                            .payload(m)
                            .ok()
                            .filter(|p| p.starts_with(b"MMB"))
                            .and_then(|p| formats::mmb::parse_mmb(p).ok())
                            .map(|model| {
                                let mut blends: Vec<_> = model
                                    .pieces
                                    .iter()
                                    .flat_map(|p| &p.models)
                                    .map(|m| m.blend)
                                    .collect();
                                blends.sort_unstable();
                                blends.dedup();
                                format!("{blends:04x?}")
                            })
                            .unwrap_or_else(|| "encoded".into());
                        format!(
                            "model {} is an MMB (type 2E) resource (create {:02x}/{:08x}, anchor {anchor:08x}, materials {materials})",
                            String::from_utf8_lossy(&reference),
                            create.kind,
                            create.flags
                        )
                    } else {
                        format!("no model {}", String::from_utf8_lossy(&reference))
                    };
                    Some(resource(self, 0x1f, px::VisualKind::Mesh, &missing)?)
                }
            }
            k if px::KIND_SPRITE.contains(&k) => {
                Some(resource(self, 0x21, px::VisualKind::Sprite, "no quad set")?)
            }
            px::KIND_MORPH => Some(resource(
                self,
                0x25,
                px::VisualKind::Morph,
                "no morph mesh",
            )?),
            // re738: the lens flare / glare class draws in screen space
            // from its same-name flare-form quad set (weather only).
            px::KIND_FLARE if self.weather => Some(resource(
                self,
                0x21,
                px::VisualKind::Flare,
                "no flare quad set",
            )?),
            px::KIND_RING => {
                let args = ops[1]
                    .iter()
                    .find(|o| o.code == 0x3a)
                    .map(|o| o.args.clone())
                    .ok_or("ring without op 3a")?;
                Some(self.visual(
                    scoped,
                    (file, record),
                    px::VisualKind::Ring,
                    scrolled,
                    fog,
                    Some(&args),
                )?)
            }
            // The point light draws nothing (the client skips its lookup).
            px::KIND_SOUND | px::KIND_NULL | px::KIND_LIGHT => None,
            k => return Err(format!("kind {k:02x}")),
        };
        // Stage S3v: a sound particle plays its scoped SeSep's wave.
        let wave = if create.kind == px::KIND_SOUND {
            scoped.wave(reference, scope)?
        } else {
            None
        };
        // A layered mesh's environment map (original_emote/environment.rs).
        let visual = self.environment(
            scoped,
            file,
            scope,
            system.as_ref(),
            &create,
            visual,
            &mut ops[1],
        )?;
        if visual.is_some_and(|v| {
            let kind = self.set.visuals[usize::from(v)].kind;
            kind.is_mmb() || kind == px::VisualKind::MmbUnbaked
        }) {
            for op in &mut ops[1] {
                if op.code == 0x16 {
                    let c = op.args.first().copied().unwrap_or(0);
                    op.args[0] = (c & 0xff00ff00) | ((c & 255) << 16) | ((c >> 16) & 255);
                }
            }
        }
        let index = u16::try_from(self.set.generators.len()).map_err(|_| "Too many generators")?;
        self.set.generators.push(px::Generator {
            name: scoped.records[record].tag,
            anchor,
            caster,
            target,
            interval,
            flags,
            scale_factors,
            create,
            visual,
            wave,
            ops,
        });
        Ok(index)
    }
}

/// Stage S3u/S3v: resolve one routine's generator launches and stops (each
/// from the launching routine's folder) and its colour drives.
fn resolve_effects(
    own: &[u8],
    index: u16,
    timeline: &Timeline,
    kind: world_core::emote::Kind,
    points: &formats::skeleton::SemanticTable,
    bake: &mut ParticleBake,
    skipped: &mut Vec<(
        world_core::emote::Kind,
        crate::original_emote_effect::Skipped,
    )>,
) -> Result<crate::original_emote_effect::Effects, String> {
    use crate::original_emote_effect as fx;
    use crate::original_emote_particle as px;
    if !effected_kind(kind) {
        return Ok(fx::Effects::default());
    }
    let scoped = Scoped::new(own)?;
    let ticks = kind.ticks();
    let mut schedule = px::Schedule::default();
    for &(at, name, caller, duration) in &timeline.generators {
        let mut skip = |reason: String| {
            skipped.push((kind, fx::Skipped { name, at, reason }));
        };
        if at >= ticks {
            skip("after the world window".into());
            continue;
        }
        let Some(generator) = scoped.find(5, name, &scoped.folders[caller]) else {
            skip("no generator".into());
            continue;
        };
        match bake.generator(&scoped, index, generator, points, 0) {
            Ok(g) => schedule.launches.push(px::Launch {
                at,
                duration,
                generator: g,
            }),
            Err(e) => skip(e),
        }
    }
    for &(at, name, caller) in &timeline.generator_stops {
        if at >= ticks {
            continue;
        }
        let Some(generator) = scoped.find(5, name, &scoped.folders[caller]) else {
            continue;
        };
        if let Some((_, Ok(g))) = bake
            .generators
            .iter()
            .find(|(k, _)| *k == (index, generator))
        {
            // A stop before any launch of its generator (the `kil*`
            // routines' cancel) stops nothing.
            if schedule
                .launches
                .iter()
                .any(|l| l.generator == *g && l.at < at)
            {
                schedule.stops.push((at, *g));
            }
        }
    }
    // Stage S3w: op 0x3F hand-offs between two resolvable generators.
    for &(at, from, to, caller) in &timeline.handoffs {
        let mut skip = |reason: String| {
            skipped.push((
                kind,
                fx::Skipped {
                    name: to,
                    at,
                    reason,
                },
            ));
        };
        if at >= ticks {
            skip("hand-off after the world window".into());
            continue;
        }
        let scope = &scoped.folders[caller];
        let (Some(a), Some(b)) = (scoped.find(5, from, scope), scoped.find(5, to, scope)) else {
            skip("no hand-off generator".into());
            continue;
        };
        let resolved = bake
            .generator(&scoped, index, a, points, 0)
            .and_then(|a| Ok((a, bake.generator(&scoped, index, b, points, 0)?)));
        match resolved {
            Ok((from, to)) if from != to => schedule.handoffs.push(px::Handoff { at, from, to }),
            Ok(_) => skip("hand-off to itself".into()),
            Err(e) => skip(e),
        }
    }
    // Only the job emotes drive the actor's own colour.
    let gathering = matches!(
        kind,
        world_core::emote::Kind::GatherAxe
            | world_core::emote::Kind::GatherPickaxe
            | world_core::emote::Kind::GatherSickle
    );
    let fades = if gathering {
        Vec::new()
    } else {
        timeline
            .fades
            .iter()
            .filter(|f| f.0 < ticks)
            .map(|&(at, ticks, colour)| fx::Fade { at, ticks, colour })
            .collect()
    };
    Ok(fx::Effects {
        props: Vec::new(),
        fades,
        schedule,
    })
}

/// The routines of [`load_routines`] before their validation, the particle
/// data and the generator launches left out.
#[allow(clippy::type_complexity)]
fn resolve_routines(
    root: &Path,
    race: LookRace,
    bones: usize,
) -> Result<
    (
        Vec<Routine>,
        crate::original_emote_particle::Particles,
        Vec<(
            world_core::emote::Kind,
            crate::original_emote_effect::Skipped,
        )>,
    ),
    String,
> {
    let dll = original_body::read_client(root).map(|(dll, _)| dll)?;
    let codes = pc_tables::standing_emote_codes(&dll).map_err(|e| e.to_string())?;
    let bank = pc_tables::motion_bank(&dll, MotionCategory::Emote).map_err(|e| e.to_string())?;
    let tables = FileTables::open(root).map_err(|e| e.to_string())?;
    let movement = rig_probe::read_source(root, crate::original_ranged::movement_source(race)?)?;
    let points = semantic_points(&movement)?;
    let mut files: Vec<(u16, Vec<u8>)> = Vec::new();
    let mut routines = Vec::new();
    let mut bake = ParticleBake {
        system: Some(std::rc::Rc::new(rig_probe::read_source(
            root,
            SYSTEM_EFFECTS,
        )?)),
        ..ParticleBake::default()
    };
    let mut skipped = Vec::new();
    for kind in routine_kinds() {
        let code = routine_code(&codes, kind)?;
        let index = code >> 3;
        if !files.iter().any(|(i, _)| *i == index) {
            let [file, _, _] = bank.resources(race, index).map_err(|e| e.to_string())?;
            let source = extra_source(race, index)?;
            let resolved = tables
                .resolve(usize::from(file))
                .ok_or("Unowned original emote file")?;
            if resolved.relative_path() != source.path {
                return Err("Original emote bank/source mismatch".into());
            }
            files.push((index, rig_probe::read_source(root, source)?));
        }
        let bytes = &files.iter().find(|(i, _)| *i == index).unwrap().1;
        let name = [b'e', b'm', b'0', b'0' + (code & 7) as u8];
        let (timeline, clips) = resolve_routine(bytes, &movement, name, bones, kind.effect_only())?;
        // Stage S3t: ATRAC3 cues are kept here; `load_extra` leaves them
        // out when the bake has no decoder.
        let effects = resolve_effects(
            bytes,
            index,
            &timeline,
            kind,
            &points,
            &mut bake,
            &mut skipped,
        )?;
        let cues = timeline.cues;
        let routine = Routine {
            kind: kind as u32,
            code,
            steps: timeline.steps,
            clips,
            cues,
            hooks: timeline.hooks,
            length: timeline.length,
            effects,
        };
        routines.push(routine);
    }
    Ok((routines, bake.set, skipped))
}

/// Resolve an ordinary action's effect schedules against its own folder tree,
/// the actor's resident movement resource, and the resident system effect bank.
/// The bool identifies the owning actor (false source, true target). Body motion
/// commands remain with the animation layer; no gameplay result is evaluated here.
#[allow(clippy::type_complexity)]
pub fn resolve_action_effects(
    own: &[u8],
    system: Option<Vec<u8>>,
    movement: &[u8],
    name: [u8; 4],
    max_ticks: u16,
) -> Result<
    (
        Vec<(u8, crate::original_emote_particle::Schedule)>,
        crate::original_emote_particle::Particles,
        Vec<crate::original_emote_effect::Skipped>,
    ),
    String,
> {
    use crate::original_emote_effect::Skipped;
    use crate::original_emote_particle::{Launch, Schedule};
    if max_ticks == 0 || max_ticks > 3600 {
        return Err("Action effect window outside bounded policy".into());
    }
    let points = semantic_points(movement)?;
    let mut resources = vec![Scoped::new(own)?, Scoped::new(movement)?];
    if let Some(bytes) = system.as_ref() {
        resources.push(Scoped::new(bytes)?);
    }
    let root = resources[0].main_root(name)?;
    let mut bake = ParticleBake {
        system: system.as_ref().map(|b| std::rc::Rc::new(b.clone())),
        ..Default::default()
    };
    let mut schedules: [Schedule; 4] = Default::default();
    let mut skipped = Vec::new();
    #[allow(clippy::too_many_arguments)]
    fn walk(
        resources: &[Scoped<'_>],
        file: usize,
        record: usize,
        owner: bool,
        per_target: bool,
        start: u32,
        depth: usize,
        max: u16,
        points: &formats::skeleton::SemanticTable,
        bake: &mut ParticleBake,
        schedules: &mut [Schedule; 4],
        skipped: &mut Vec<Skipped>,
    ) -> Result<(), String> {
        let scoped = &resources[file];
        if depth > 12 {
            skipped.push(Skipped {
                name: scoped.records[record].tag,
                at: start.min(u16::MAX.into()) as u16,
                reason: "action routine nesting exceeds12".into(),
            });
            return Ok(());
        }
        let scope = &scoped.folders[record];
        let key = if file == 2 { SYSTEM_FILE } else { file as u16 };
        let mut time = start;
        let mut in_target_loop = per_target;
        let commands = &scoped.program(record)?.sections[1].commands;
        let mut pc = 0;
        while pc < commands.len() {
            let command = &commands[pc];
            if time >= u32::from(max) {
                break;
            }
            let at = time as u16;
            let named = || -> Result<[u8; 4], String> {
                Ok(command
                    .data
                    .get(4..8)
                    .ok_or("Truncated named action command")?
                    .try_into()
                    .unwrap())
            };
            let duration = command
                .data
                .get(2..4)
                .map_or(0, |b| u16::from_le_bytes([b[0], b[1]]));
            match command.opcode() {
                0x31 => in_target_loop = true,
                0x32 => in_target_loop = per_target,
                0x3d | 0xaf => {
                    let end = commands[pc + 1..]
                        .iter()
                        .position(|c| c.opcode() == 0x3e)
                        .map(|i| pc + 1 + i)
                        .ok_or("Unterminated action random block")?;
                    skipped.push(Skipped { name: scoped.records[record].tag, at, reason: format!("action random op {:02x} state masks are not yet mapped; alternatives not executed", command.opcode()) });
                    let delay = commands[end]
                        .data
                        .get(..2)
                        .map_or(0, |b| u32::from(u16::from_le_bytes([b[0], b[1]])));
                    time = time
                        .checked_add(delay)
                        .ok_or("Action scheduler time overflow")?;
                    pc = end + 1;
                    continue;
                }
                0x64 | 0x65 | 0x67 | 0x6a => {
                    skipped.push(Skipped { name: scoped.records[record].tag, at, reason: format!("action conditional op {:02x} typed-stack execution unresolved; routine retired", command.opcode()) });
                    break;
                }
                3 | 9 | 0x3c | 0x57 => {
                    let name = named()?;
                    let next_owner = if command.opcode() == 9 { !owner } else { owner };
                    let found = (command.opcode() == 0x57)
                        .then(|| resources[1].find(7, name, &[]).map(|r| (1, r)))
                        .flatten()
                        .or_else(|| scoped.find(7, name, scope).map(|r| (file, r)))
                        .or_else(|| {
                            (1..resources.len())
                                .filter(|i| *i != file)
                                .find_map(|i| resources[i].find(7, name, &[]).map(|r| (i, r)))
                        });
                    if let Some((file, record)) = found {
                        walk(
                            resources,
                            file,
                            record,
                            next_owner,
                            in_target_loop,
                            time,
                            depth + 1,
                            max,
                            points,
                            bake,
                            schedules,
                            skipped,
                        )?;
                    } else {
                        skipped.push(Skipped { name, at, reason: "named action routine absent from loaded resource, movement and system banks".into() });
                    }
                }
                2 => {
                    let name = named()?;
                    if !numeric(name) {
                        match scoped
                            .find(5, name, scope)
                            .ok_or_else(|| "missing scoped action generator".to_owned())
                            .and_then(|r| bake.generator(scoped, key, r, points, 0))
                        {
                            Ok(generator) => schedules
                                [usize::from(owner) + 2 * usize::from(in_target_loop)]
                            .launches
                            .push(Launch {
                                at,
                                duration,
                                generator,
                            }),
                            Err(reason) => skipped.push(Skipped { name, at, reason }),
                        }
                    }
                }
                0x1e => {
                    let name = named()?;
                    if let Some(record) = scoped.find(5, name, scope) {
                        if let Some((_, Ok(generator))) =
                            bake.generators.iter().find(|(k, _)| *k == (key, record))
                        {
                            schedules[usize::from(owner) + 2 * usize::from(in_target_loop)]
                                .stops
                                .push((at, *generator));
                        }
                    }
                }
                // Body animation, visibility and sound are independent consumers.
                0 | 1 | 5 | 0x0a | 0x29 | 0x56 | 0x59 | 0x60 | 0xb3 | 0xb4 => {}
                opcode => skipped.push(Skipped {
                    name: scoped.records[record].tag,
                    at,
                    reason: format!("action scheduler op {opcode:02x} is not yet presented"),
                }),
            }
            let delay = command
                .data
                .get(..2)
                .map_or(0, |b| u32::from(u16::from_le_bytes([b[0], b[1]])));
            time = time
                .checked_add(delay)
                .ok_or("Action scheduler time overflow")?;
            pc += 1;
        }
        Ok(())
    }
    walk(
        &resources,
        0,
        root,
        false,
        false,
        0,
        0,
        max_ticks,
        &points,
        &mut bake,
        &mut schedules,
        &mut skipped,
    )?;
    let mut tracks = Vec::new();
    for (owner, mut schedule) in schedules.into_iter().enumerate() {
        schedule.launches.sort_by_key(|l| l.at);
        schedule.stops.sort_by_key(|s| s.0);
        schedule.validate(bake.set.generators.len(), max_ticks)?;
        if !schedule.is_empty() {
            tracks.push((owner as u8, schedule));
        }
    }
    bake.set.validate(256)?;
    Ok((tracks, bake.set, skipped))
}

/// Link every action branch without selecting an arbitrary action result at
/// asset-load time. Runtime evaluation owns conditions, target loops and RNG.
pub fn resolve_action_program(
    own: &[u8],
    system: Option<Vec<u8>>,
    movement: &[u8],
    name: [u8; 4],
) -> Result<
    (
        crate::action_effects::scheduler::ProgramSet,
        crate::original_emote_particle::Particles,
        Vec<crate::original_emote_effect::Skipped>,
    ),
    String,
> {
    resolve_action_program_roots(own, system, movement, &[name])
        .map(|(program, particles, skipped, _)| (program, particles, skipped))
}
/// [`resolve_action_program`] for a program the event actor host presents
/// with the scene camera (its update 2E distance opacity is admitted). The
/// baker and the event runtime must both use this so their sets compare equal.
pub fn resolve_event_action_program(
    own: &[u8],
    system: Option<Vec<u8>>,
    movement: &[u8],
    name: [u8; 4],
) -> Result<
    (
        crate::action_effects::scheduler::ProgramSet,
        crate::original_emote_particle::Particles,
        Vec<crate::original_emote_effect::Skipped>,
    ),
    String,
> {
    resolve_action_program_inner(own, system, movement, &[name], &[], true, None, false)
        .map(|(program, particles, skipped, _)| (program, particles, skipped))
}
/// [`resolve_event_action_program`] with the owned MMB calibration, as the
/// baker runs it: event MMB scenery models (SPEC-event-area-mmb-scenery) are
/// converted instead of only reserving their visual index. The program set
/// equals the decoder-free resolution's exactly; only visuals differ.
pub fn resolve_event_action_program_baked(
    own: &[u8],
    system: Option<Vec<u8>>,
    movement: &[u8],
    name: [u8; 4],
    mmb: std::rc::Rc<formats::mmb_encoded::Decoder>,
) -> Result<
    (
        crate::action_effects::scheduler::ProgramSet,
        crate::original_emote_particle::Particles,
        Vec<crate::original_emote_effect::Skipped>,
    ),
    String,
> {
    resolve_action_program_inner(own, system, movement, &[name], &[], true, Some(mmb), false)
        .map(|(program, particles, skipped, _)| (program, particles, skipped))
}
/// [`resolve_action_program_roots`] for event-presented actor programs, with
/// the owned MMB calibration of the baker.
pub(crate) fn resolve_event_action_program_roots(
    own: &[u8],
    system: Option<Vec<u8>>,
    movement: &[u8],
    names: &[[u8; 4]],
    mmb: std::rc::Rc<formats::mmb_encoded::Decoder>,
) -> Result<
    (
        crate::action_effects::scheduler::ProgramSet,
        crate::original_emote_particle::Particles,
        Vec<crate::original_emote_effect::Skipped>,
        Vec<u16>,
    ),
    String,
> {
    resolve_action_program_inner(own, system, movement, names, &[], true, Some(mmb), false)
}
/// One battle routine (re704, SPEC-battle-fx) resolved in the event view: its
/// own file, the actor's MOVE/model file, the resident system bank and the
/// actor's hook files (a PC's main weapon), each a resolver file from 3 on.
pub(crate) fn resolve_battle_program(
    own: &[u8],
    system: Vec<u8>,
    movement: &[u8],
    name: [u8; 4],
    hooks: &[Vec<u8>],
    mmb: std::rc::Rc<formats::mmb_encoded::Decoder>,
) -> Result<
    (
        crate::action_effects::scheduler::ProgramSet,
        crate::original_emote_particle::Particles,
        Vec<crate::original_emote_effect::Skipped>,
    ),
    String,
> {
    resolve_action_program_inner(
        own,
        Some(system),
        movement,
        &[name],
        hooks,
        true,
        Some(mmb),
        true,
    )
    .map(|(program, particles, skipped, _)| (program, particles, skipped))
}
/// Shared linked identities for cast start, stop and release resources.
pub(crate) fn resolve_action_program_roots(
    own: &[u8],
    system: Option<Vec<u8>>,
    movement: &[u8],
    names: &[[u8; 4]],
) -> Result<
    (
        crate::action_effects::scheduler::ProgramSet,
        crate::original_emote_particle::Particles,
        Vec<crate::original_emote_effect::Skipped>,
        Vec<u16>,
    ),
    String,
> {
    resolve_action_program_with_heads(own, system, movement, names, &[])
}
/// Song actor resources: HEAD index3+faceModel, MOVE1, resident SYSTEM_FILE.
pub(crate) fn resolve_action_program_with_heads(
    own: &[u8],
    system: Option<Vec<u8>>,
    movement: &[u8],
    names: &[[u8; 4]],
    heads: &[Vec<u8>],
) -> Result<
    (
        crate::action_effects::scheduler::ProgramSet,
        crate::original_emote_particle::Particles,
        Vec<crate::original_emote_effect::Skipped>,
        Vec<u16>,
    ),
    String,
> {
    resolve_action_program_inner(own, system, movement, names, heads, false, None, false)
}
#[allow(clippy::too_many_arguments)] // One resolution's full resource set and mode.
fn resolve_action_program_inner(
    own: &[u8],
    system: Option<Vec<u8>>,
    movement: &[u8],
    names: &[[u8; 4]],
    heads: &[Vec<u8>],
    event_view: bool,
    mmb: Option<std::rc::Rc<formats::mmb_encoded::Decoder>>,
    battle: bool,
) -> Result<
    (
        crate::action_effects::scheduler::ProgramSet,
        crate::original_emote_particle::Particles,
        Vec<crate::original_emote_effect::Skipped>,
        Vec<u16>,
    ),
    String,
> {
    use crate::action_effects::scheduler::{Instruction, Program, ProgramSet};
    use crate::original_emote_effect::Skipped;
    let points = semantic_points(movement)?;
    let mut resources = vec![Scoped::new(own)?, Scoped::new(movement)?];
    if let Some(bytes) = system.as_ref() {
        resources.push(Scoped::new(bytes)?);
    }
    if !heads.is_empty() && !event_view && (system.is_none() || heads.len() != 16) {
        return Err("Song actor HEAD resources must contain sixteen legitimate face models and resident data".into());
    }
    // Battle hook files (re704): an actor's own equipment, searched for its
    // op 0x57 hooks like HEAD files; at most four, with resident data.
    if !heads.is_empty() && event_view && (system.is_none() || heads.len() > 4) {
        return Err("Battle hook resources must be at most four files with resident data".into());
    }
    for head in heads {
        resources.push(Scoped::new(head)?);
    }
    if names.is_empty() || names.len() > 3 {
        return Err("Invalid action root count".into());
    }
    let main = resources[0].main_root(names[0])?;
    // Only a doubled bank resolves its other roots from the chosen folder;
    // every other file keeps the first match.
    let doubled = resources[0].find(7, names[0], &[]) != Some(main);
    let roots = names
        .iter()
        .enumerate()
        .map(|(n, name)| {
            // re753: the main root is the one `main_root` chose; the others
            // resolve from its folder outward.
            if n == 0 {
                return Ok((0, main));
            }
            resources
                .iter()
                .enumerate()
                .find_map(|(file, resource)| {
                    let scope: &[usize] = if file == 0 && doubled {
                        &resource.folders[main]
                    } else {
                        &[]
                    };
                    resource.find(7, *name, scope).map(|record| (file, record))
                })
                .ok_or_else(|| format!("Missing action root {}", String::from_utf8_lossy(name)))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut bake = ParticleBake {
        system: system.as_ref().map(|b| std::rc::Rc::new(b.clone())),
        event_view,
        weather_mmb: mmb.filter(|_| event_view),
        battle,
        ..Default::default()
    };
    let mut programs = Vec::new();
    let mut linked = Vec::new();
    let mut skipped = Vec::new();
    #[allow(clippy::too_many_arguments)]
    fn link(
        resources: &[Scoped<'_>],
        file: usize,
        record: usize,
        points: &formats::skeleton::SemanticTable,
        bake: &mut ParticleBake,
        programs: &mut Vec<Program>,
        linked: &mut Vec<(usize, usize)>,
        skipped: &mut Vec<Skipped>,
    ) -> Result<u32, String> {
        if let Some(n) = linked.iter().position(|p| *p == (file, record)) {
            return Ok(n as u32);
        }
        if linked.len() >= 256 {
            return Err("Action linked program bound exceeded".into());
        }
        let index = linked.len();
        linked.push((file, record));
        let scoped = &resources[file];
        let scope = &scoped.folders[record];
        let key = if file == 2 { SYSTEM_FILE } else { file as u16 };
        programs.push(Program {
            name: scoped.records[record].tag,
            resource: key,
            commands: Vec::new(),
        });
        let mut commands = Vec::new();
        for command in &scoped.program(record)?.sections[1].commands {
            let timing = command
                .data
                .get(..4)
                .ok_or("Truncated action timing word")?;
            // slice::as_chunks requires Rust 1.88; retain workspace MSRV 1.87.
            #[allow(clippy::chunks_exact_to_as_chunks)]
            let mut i = Instruction {
                opcode: command.opcode(),
                delay: i16::from_le_bytes(timing[..2].try_into().unwrap()),
                duration: u16::from_le_bytes(timing[2..].try_into().unwrap()),
                args: command.data[4..]
                    .chunks_exact(4)
                    .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
                    .collect(),
                link: None,
                issue: None,
            };
            if (command.data.len() - 4) % 4 != 0 {
                return Err("Unaligned action command payload".into());
            }
            let named = || {
                i.args
                    .first()
                    .map(|w| w.to_le_bytes())
                    .ok_or_else(|| "Truncated named action command".to_owned())
            };
            let resolved = (|| -> Result<Option<u32>, String> {
                match i.opcode {
                    0x76 | 0x77 => {
                        let classes: &[u8] = match i
                            .args
                            .first()
                            .copied()
                            .ok_or("Truncated ranged-class mode")?
                        {
                            1 => &[0, 1, 2],
                            2 => &[10, 11],
                            _ => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
                        };
                        for &class in classes {
                            let name = [
                                b'l',
                                if i.opcode == 0x77 { b's' } else { b'c' },
                                b'0' + class / 10,
                                b'0' + class % 10,
                            ];
                            if let Some(r) = resources[1].find(7, name, &[]) {
                                link(resources, 1, r, points, bake, programs, linked, skipped)?;
                            }
                        }
                        Ok(None)
                    }
                    0x57 => {
                        let name = named()?;
                        let mut head = false;
                        for file in 3..resources.len() {
                            if let Some(r) = resources[file].find(7, name, &[]) {
                                link(resources, file, r, points, bake, programs, linked, skipped)?;
                                head = true;
                            }
                        }
                        let found = resources[1]
                            .find(7, name, &[])
                            .map(|r| (1, r))
                            .or_else(|| {
                                (file < 3)
                                    .then(|| scoped.find(7, name, scope).map(|r| (file, r)))
                                    .flatten()
                            })
                            .or_else(|| {
                                resources
                                    .get(2)
                                    .and_then(|r| r.find(7, name, &[]))
                                    .map(|r| (2, r))
                            });
                        if let Some((f, r)) = found {
                            Ok(Some(link(
                                resources, f, r, points, bake, programs, linked, skipped,
                            )?))
                        } else if head {
                            Ok(None)
                        } else {
                            Err(format!("Actor hook {} absent from legitimate loaded MOVE/HEAD/resident resources",String::from_utf8_lossy(&name)))
                        }
                    }
                    3 | 9 | 0x3b | 0x3c | 0x5f => {
                        let name = named()?;
                        if bake.battle && (i.opcode == 9 || (i.opcode == 3 && name == *b"dada")) {
                            return Ok(None);
                        }
                        let found = scoped.find(7, name, scope).map(|r| (file, r)).or_else(|| {
                            (1..resources.len().min(3))
                                .filter(|f| *f != file)
                                .find_map(|f| resources[f].find(7, name, &[]).map(|r| (f, r)))
                        });
                        let (f,r)=found.ok_or_else(||format!("Named action routine {} absent from loaded action, movement and system banks{}",String::from_utf8_lossy(&name),if i.opcode==9 {"; target actor invocation banks are not loaded"}else{""}))?;
                        Ok(Some(link(
                            resources, f, r, points, bake, programs, linked, skipped,
                        )?))
                    }
                    2 | 0x1e | 0x2d => {
                        let name = named()?;
                        if i.opcode == 2 && numeric(name) {
                            scoped.wave(name, scope)
                        } else {
                            let r = scoped
                                .find(5, name, scope)
                                .ok_or("Missing scoped action generator")?;
                            bake.generator(scoped, key, r, points, 0)
                                .map(|g| Some(u32::from(g)))
                        }
                    }
                    0x0a | 0x0b | 0x53 => scoped.wave(named()?, scope),
                    // Op 0x60 plays a type-0x3D sound by name with no spatial
                    // source (SPEC-presentation-3 §0.1; the scene path's 60).
                    // The player banks' `main` plays its `5042` this way
                    // (SPEC-event-player-bank-7d). Only the form whose
                    // optional controls are all zero is certified; another
                    // form stays unlinked (silent, as before) and is noted.
                    0x60 => {
                        if i.args.len() != 6 || i.args[1..].iter().any(|v| *v != 0) {
                            skipped.push(Skipped {
                                name: scoped.records[record].tag,
                                at: 0,
                                reason: "Action60 optional sound controls are not certified; sound not linked".into(),
                            });
                            return Ok(None);
                        }
                        scoped.wave(named()?, scope)
                    }
                    0x2b => Ok(None),
                    // Both names are TYPE5 programs in the caller's scope;
                    // the consumer matches active work by name and endpoints.
                    // Payload: from-name, 0, to-name, 0, 0. When both build
                    // as cached generators the link packs FROM (low half)
                    // and TO (high half) for the active transfer
                    // (SPEC-action-3f-active-transfer §1); otherwise the
                    // link stays absent and only an empty registry admits it.
                    0x3f => {
                        if i.args.len() < 3 {
                            return Err("Truncated generator transition".into());
                        }
                        let mut found = [0; 2];
                        for (slot, word) in found.iter_mut().zip([i.args[0], i.args[2]]) {
                            *slot = scoped
                                .find(5, word.to_le_bytes(), scope)
                                .ok_or("Missing scoped generator transition resource")?;
                        }
                        let built = found.map(|r| bake.generator(scoped, key, r, points, 0).ok());
                        Ok(match built {
                            [Some(from), Some(to)] => {
                                Some(crate::action_effects::scheduler::transition_link(from, to))
                            }
                            _ => None,
                        })
                    }

                    0 | 1 | 5 | 0x1f | 0x20 | 0x21 | 0x22 | 0x25 | 0x29 | 0x2e | 0x2f | 0x31
                    | 0x32 | 0x79 | 0x3d | 0x3e | 0x50 | 0x56 | 0x59 | 0x75 | 0x89 | 0x64
                    | 0x65 | 0x67 | 0x69 | 0x6a | 0x6b | 0xaf | 0xb3 | 0xb4 => Ok(None),
                    op => Err(format!("Action scheduler op {op:02x} is not yet presented")),
                }
            })();
            match resolved {
                Ok(value) => i.link = value,
                Err(reason) => {
                    skipped.push(Skipped {
                        name: scoped.records[record].tag,
                        at: 0,
                        reason: reason.clone(),
                    });
                    i.issue = Some(reason);
                }
            }
            if matches!(i.opcode, 0x21 | 0x25) {
                skipped.push(Skipped{name:scoped.records[record].tag,at:0,reason:"Action21/25 typed actor reaction request retained; opaque recipient exclusions and exact native motion-play fields remain unrendered; timeline continues".into()});
            }
            if i.opcode == 0x89 {
                skipped.push(Skipped{name:scoped.records[record].tag,at:0,reason:"Action89 independent source head-look suppression window not rendered (no automatic head tracking); scheduler timeline continues".into()});
            }
            if i.opcode == 0x22 {
                skipped.push(Skipped{name:scoped.records[record].tag,at:0,reason:"Action22 independent frozen-source proxy/rebinding remains unimplemented; scheduler timeline continues".into()});
            }
            if matches!(i.opcode, 0x76 | 0x77) {
                skipped.push(Skipped{name:scoped.records[record].tag,at:0,reason:"Action76/77 retained actor equipment/resource context selects lcNN/lsNN; body/selection marker presentation remains incomplete".into()});
            }
            if matches!(i.opcode, 0x2e | 0x75) {
                skipped.push(Skipped{name:scoped.records[record].tag,at:0,reason:format!("Action{:02x} independent actor control/visibility consumer remains pending; scheduler timeline continues",i.opcode)});
            }
            if i.opcode == 0x3b && i.delay != 0 {
                skipped.push(Skipped{name:scoped.records[record].tag,at:0,reason:"Nonzero3B residual countdown timing remains unverified; evaluated caller will retire with a diagnostic".into()});
            }
            if i.opcode == 0x53 {
                skipped.push(Skipped{name:scoped.records[record].tag,at:0,reason:"Action53 nearest-action-target sound is implemented; native spatial loudness/pan/occlusion remain unresolved (engine-authored attenuation)".into()});
            }
            if i.opcode == 0x1e {
                skipped.push(Skipped{name:scoped.records[record].tag,at:0,reason:"Action1E supports ordinary baked instances and per-voice count-based fades; native protected-resource subclasses and exact audible loudness curve remain unresolved".into()});
            }
            if i.opcode == 0x5f {
                skipped.push(Skipped{name:scoped.records[record].tag,at:0,reason:"Action5F stops exact scheduler resources within this action; native global resource-instance registry remains unresolved".into()});
            }
            commands.push(i);
        }
        programs[index].commands = commands;
        Ok(index as u32)
    }
    let mut entries = Vec::new();
    for (file, root) in roots {
        entries.push(link(
            &resources,
            file,
            root,
            &points,
            &mut bake,
            &mut programs,
            &mut linked,
            &mut skipped,
        )? as u16);
    }
    let entry = entries[0];
    // Base bit is proven by these owned resources. Expansion availability is
    // intentionally not inferred from unrelated gameplay result flags.
    let program = ProgramSet {
        entry,
        programs,
        installed_content: 1,
    };
    program.validate(bake.set.generators.len())?;
    bake.set.validate(256)?;
    for generator in bake.set.generators() {
        if generator.distortion_scalar32().is_some() {
            skipped.push(Skipped{name:generator.name(),at:0,reason:"init32 distortion scalar retained as subtype metadata; screen-distortion render pass remains unavailable".into()});
        }
        if generator.create().kind() == crate::original_emote_particle::KIND_LIGHT {
            skipped.push(Skipped{name:generator.name(),at:0,reason:"point-light particle retained without geometry; Simulation::lights gives its light, which the viewer does not draw yet".into()});
        }
        if generator.create().kind() == crate::original_emote_particle::KIND_NULL {
            skipped.push(Skipped{name:generator.name(),at:0,reason:"native null/haptic particle retained without geometry; feedback eligibility is explicit engine policy and final device/camera consumers remain unrendered".into()});
        }
    }
    Ok((program, bake.set, skipped, entries))
}

/// Stage S3r: the routine emotes, in wire order.
pub fn routine_kinds() -> impl Iterator<Item = world_core::emote::Kind> {
    let mut kinds: Vec<_> = world_core::emote::Kind::ALL
        .into_iter()
        .filter(|k| k.routine())
        .collect();
    kinds.sort_by_key(|k| *k as u32);
    kinds.into_iter()
}

pub struct Playback {
    character: AnimatedCharacter,
    clips: [[Motion; 2]; 2],
    index: usize,
}
impl Playback {
    pub fn load(root: &Path, candidate: Candidate) -> Result<Self, String> {
        let index = candidate_index(candidate)?;
        let character = rig_probe::load_owned(root, candidate)?;
        let clips = load_clips(root, candidate, character.skeleton.bones.len())?;
        Ok(Self {
            character,
            clips,
            index,
        })
    }
    pub fn sources(&self) -> &'static [SourceFile; 2] {
        &SOURCES[self.index]
    }
    pub fn surface(&self) -> Result<engine::surface::MeshSurface, String> {
        let mut surface = self.character.surface().map_err(|e| e.to_string())?;
        // The original entity neutral-alpha convention doubles sampled alpha
        // before the solid-pass threshold. Taru's BC2 alpha alternates 7/15
        // and 8/15 across opaque skin/clothes: the legacy 0.5 raw cutoff drops
        // half those texels. Express the neutral solid threshold in raw alpha
        // space, preserving image bytes and zero-alpha cutouts. This closed
        // proof path does not infer other materials' blend/occlusion rules.
        for vertex in &mut surface.vertices {
            vertex.alpha_cutoff = 0.25;
        }
        Ok(surface)
    }
    pub fn clip_evidence(&self, emote: Emote) -> String {
        self.clips[emote.index()]
            .iter()
            .map(|c| {
                format!(
                    "{}@{:x}:{}frames/timing{}",
                    String::from_utf8_lossy(&c.tag),
                    c.record_offset,
                    c.frame_count,
                    c.timing
                )
            })
            .collect::<Vec<_>>()
            .join(" ")
    }
    pub fn mesh(&self, emote: Emote, fraction: f32) -> Result<engine::mesh::MeshData, String> {
        if !fraction.is_finite() || !(0. ..=1.).contains(&fraction) {
            return Err("Original emote fraction outside range".into());
        }
        let pair = &self.clips[emote.index()];
        let pose = character::sample_original_pose_clamped(
            &self.character.skeleton,
            &[&pair[0], &pair[1]],
            fraction * (pair[0].frame_count - 1) as f32,
        )
        .map_err(|e| e.to_string())?;
        character::pose_mesh(&self.character.parts, &pose).map_err(|e| e.to_string())
    }
}

/// One compat line per effect model whose bytes differ from the reference
/// client's: it is decoded and validated as the install has it.
fn report_revised_model(name: &str) {
    static SEEN: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
    let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if seen.iter().any(|n| n == name) {
        return;
    }
    seen.push(name.to_string());
    eprintln!(
        "{}",
        formats::client_profile::compat_line(
            "effect model",
            name,
            formats::client_profile::CompatStatus::Resolved,
            "differs from the reference client's; decoded as the install has it",
        )
    );
}

#[cfg(test)]
pub(crate) mod tests {
    #[test]
    fn owned_emote_routines_blend_in_and_out_over_ten_ticks() {
        // Stage S3n (SPEC-motion-blend §1.6: `em0n` 10 / 1 loop / 10).
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = Path::new(&root);
        let mut checked = 0;
        for sources in SOURCES
            .iter()
            .chain(PRESENTATION_SOURCES.iter().map(|(_, s)| s))
        {
            for emote in Emote::ALL {
                let bytes = rig_probe::read_source(root, sources[emote.index()]).unwrap();
                let records = formats::rom::walk_chunks(&bytes).unwrap();
                let programs = formats::effect::collect_type7_programs(&bytes, &records).unwrap();
                let (_, _, program) = programs
                    .iter()
                    .find(|(_, t, _)| *t == emote.routine())
                    .unwrap();
                let command = program.sections[1]
                    .commands
                    .iter()
                    .find(|c| c.opcode() == 5)
                    .unwrap();
                let data: [u8; 36] = command.data.try_into().unwrap();
                let c = crate::original_blend::Command::from_data(&data);
                assert_eq!(
                    (c.blend_in, c.blend_out),
                    crate::original_blend::table::EMOTE,
                    "{:?}",
                    sources[emote.index()].path
                );
                assert_eq!(crate::original_blend::Command::loops(&data), 1);
                assert_eq!(
                    c.duration,
                    match emote {
                        Emote::Bow => crate::original_blend::table::BOW_TICKS,
                        Emote::Wave => crate::original_blend::table::WAVE_TICKS,
                    }
                );
                checked += 1;
            }
        }
        assert_eq!(checked, 16);
    }
    use super::*;

    #[test]
    fn s3p_owned_emote_set_and_part_two_companions() {
        // The owned code table joins /bow and /wave as the spec confirms; the
        // emote companion bank (EMOTE + 64 / + 128) holds an `xxx2` for every
        // S3p clip family on all eight bodies (part 2 itself stays off).
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = Path::new(&root);
        let dll = original_body::read_client(root)
            .map(|(dll, _)| dll)
            .unwrap();
        let codes = pc_tables::standing_emote_codes(&dll).unwrap();
        assert_eq!(standing_code(&codes, 1), Ok(0));
        assert_eq!(standing_code(&codes, 8), Ok(10));
        assert!(standing_code(&codes, 2).is_err()); // salute: nation argument
        assert!(standing_code(&codes, 15).is_err()); // smile: not allowed
        let bank = pc_tables::motion_bank(&dll, MotionCategory::Emote).unwrap();
        let tables = FileTables::open(root).unwrap();
        for race in LookRace::ALL {
            let i = race as usize - 1;
            assert_eq!(
                bank.companions[i],
                [bank.table.bases[i] + 64, bank.table.bases[i] + 128]
            );
            let emotes = load_extra(root, race, 256).unwrap();
            assert_eq!(emotes.entries().len(), extra_kinds().count());
            for e in emotes.entries() {
                let [_, companion, _] = bank.resources(race, e.code() >> 3).unwrap();
                let file = tables.resolve(usize::from(companion)).unwrap();
                let bytes = std::fs::read(root.join(file.relative_path())).unwrap();
                let f = e.family();
                let tag = [f[0], f[1], f[2], b'2'];
                assert!(
                    formats::motion::collect(&bytes)
                        .unwrap()
                        .iter()
                        .any(|m| m.tag == tag),
                    "{race:?} {}",
                    String::from_utf8_lossy(&tag)
                );
            }
        }
    }

    fn fixture() -> Vec<u8> {
        fn record(out: &mut Vec<u8>, tag: &[u8; 4], kind: u32, payload: &[u8]) {
            out.extend_from_slice(tag);
            out.extend_from_slice(&(((payload.len() as u32 + 16) << 3) | kind).to_le_bytes());
            out.extend_from_slice(&[0; 8]);
            out.extend_from_slice(payload);
        }
        let mut out = vec![0; 32];
        out[..4].copy_from_slice(b"d_da");
        out[4..8].copy_from_slice(&0x101u32.to_le_bytes());
        let mut program = vec![0; 96];
        for (at, value) in [
            (16, 48u32),
            (20, 52),
            (24, 96),
            (32, 0x100),
            (36, 0xa05),
            (76, 0x100),
            (80, 0x100),
        ] {
            program[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        program[44..48].copy_from_slice(b"wav?");
        record(&mut out, b"em02", 7, &program);
        for tag in [b"wav0", b"wav1"] {
            let mut clip = vec![0; 96];
            clip[2..4].copy_from_slice(&1u16.to_le_bytes());
            clip[4..6].copy_from_slice(&2u16.to_le_bytes());
            clip[6..10].copy_from_slice(&0.5f32.to_le_bytes());
            clip[42..46].copy_from_slice(&1f32.to_le_bytes());
            record(&mut out, tag, 0x2b, &clip);
        }
        out
    }

    #[test]
    fn requires_original_routine_join_both_parts_and_matching_timing() {
        let good = fixture();
        assert!(decode(&good, Emote::Wave, 1).is_ok());
        assert!(decode(&good, Emote::Bow, 1).is_err());
        for length in 0..good.len() {
            assert!(decode(&good[..length], Emote::Wave, 1).is_err());
        }
        for (at, value) in [
            (92, b"bow?".to_vec()),             // wrong source command target
            (256, b"wav0".to_vec()),            // duplicate lower part, missing upper
            (276, 3u16.to_le_bytes().to_vec()), // differing part duration
            (282, 1u32.to_le_bytes().to_vec()), // upper part outside skeleton
        ] {
            let mut bad = good.clone();
            bad[at..at + value.len()].copy_from_slice(&value);
            assert!(
                decode(&bad, Emote::Wave, 1).is_err(),
                "accepted corruption at {at}"
            );
        }
    }
    /// Stage S3q: an `em07` routine whose clip step waits 10 ticks, then
    /// plays `clp0`, waits 5, runs hook `hk00` (whose routine plays `clp0`)
    /// and plays `none` (no chunk); plus the `clp0` SeSep (wave 4002).
    fn voiced_fixture() -> Vec<u8> {
        fn record(out: &mut Vec<u8>, tag: &[u8; 4], kind: u32, payload: &[u8]) {
            out.extend_from_slice(tag);
            out.extend_from_slice(&(((payload.len() as u32 + 16) << 3) | kind).to_le_bytes());
            out.extend_from_slice(&[0; 8]);
            out.extend_from_slice(payload);
        }
        fn put(program: &mut [u8], at: usize, value: u32) {
            program[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        let mut out = vec![0; 32];
        out[..4].copy_from_slice(b"d_da");
        out[4..8].copy_from_slice(&0x101u32.to_le_bytes());
        let mut program = vec![0; 176];
        for (at, value) in [
            (16, 48u32),
            (20, 52),
            (24, 184),
            (32, 0x100),
            (36, 0x201),
            (44, 0xa05),
            (48, 10 | (20 << 16)),
            (84, 0x80a),
            (88, 5),
            (116, 0x457),
            (132, 0x80a),
            (164, 0x100),
            (168, 0x100),
        ] {
            put(&mut program, at, value);
        }
        program[52..56].copy_from_slice(b"clp?");
        program[74] = 1;
        program[92..96].copy_from_slice(b"clp0");
        program[124..128].copy_from_slice(b"hk00");
        program[140..144].copy_from_slice(b"none");
        record(&mut out, b"em07", 7, &program);
        let mut hook = vec![0; 80];
        for (at, value) in [
            (16, 48u32),
            (20, 52),
            (24, 88),
            (32, 0x100),
            (36, 0x80a),
            (68, 0x100),
            (72, 0x100),
        ] {
            put(&mut hook, at, value);
        }
        hook[44..48].copy_from_slice(b"clp0");
        record(&mut out, b"hk00", 7, &hook);
        let mut sesep = vec![0; 16];
        sesep[..8].copy_from_slice(b"SeSep  \0");
        sesep[8..12].copy_from_slice(&4002u32.to_le_bytes());
        record(&mut out, b"clp0", 0x3d, &sesep);
        for tag in [b"clp0", b"clp1"] {
            let mut clip = vec![0; 96];
            clip[2..4].copy_from_slice(&1u16.to_le_bytes());
            clip[4..6].copy_from_slice(&2u16.to_le_bytes());
            clip[6..10].copy_from_slice(&0.5f32.to_le_bytes());
            clip[42..46].copy_from_slice(&1f32.to_le_bytes());
            record(&mut out, tag, 0x2b, &clip);
        }
        out
    }

    #[test]
    fn s3q_routine_sound_ops_resolve_to_sesep_waves_at_their_ticks() {
        let bytes = voiced_fixture();
        let (command, parts, cues) = decode_routine(&bytes, *b"em07", 1).unwrap();
        assert_eq!((command.duration, parts.len()), (20, 2));
        // Direct play at 10, the hook's play at its own time 15; `none`
        // has no type-0x3D chunk and plays nothing.
        let clp = |at| Cue {
            at,
            name: *b"clp0",
            wave: 4002,
            until: None,
        };
        assert_eq!(cues, vec![clp(10), clp(15)]);
        let entry = Entry {
            id: 13,
            code: 15,
            command,
            parts,
            cues,
        };
        assert_eq!(entry.cues_between(0, 10).count(), 0);
        assert_eq!(entry.cues_between(10, 11).count(), 1);
        assert_eq!(entry.cues_between(11, 15).count(), 0);
        assert_eq!(entry.cues_between(0, 190).count(), 2);
        // A hook without a routine plays nothing; a non-zero tail after the
        // name is refused.
        let mut unhooked = bytes.clone();
        let at = unhooked.windows(4).rposition(|w| w == b"hk00").unwrap();
        unhooked[at..at + 4].copy_from_slice(b"hk01");
        let (_, _, cues) = decode_routine(&unhooked, *b"em07", 1).unwrap();
        assert_eq!(cues, vec![clp(10)]);
        let mut tail = bytes.clone();
        tail[48 + 92 + 4] = 1;
        assert!(decode_routine(&tail, *b"em07", 1).is_err());
        // Without the SeSep chunk nothing resolves.
        let mut silent = bytes.clone();
        let at = silent.windows(5).position(|w| w == b"SeSep").unwrap();
        silent[at] = b'X';
        assert!(decode_routine(&silent, *b"em07", 1).unwrap().2.is_empty());
    }

    /// A valid emote set (one-bone parts) with the given cues per command
    /// id, voiced (seventh format) or not.
    pub(crate) fn sample(voiced: bool) -> Emotes {
        let entries = extra_kinds()
            .map(|k| {
                let id = k.command_id();
                let family = [b'e', b'0' + id / 10, b'0' + id % 10];
                Entry {
                    id,
                    code: u16::from(id) + 2,
                    command: crate::original_blend::Command::new(20, 10, 10),
                    parts: (*b"01")
                        .map(|p| {
                            crate::original_states::tests::clip(
                                [family[0], family[1], family[2], p],
                                3,
                                0.5,
                            )
                        })
                        .to_vec(),
                    cues: match (voiced, k) {
                        (true, world_core::emote::Kind::Clap) => vec![Cue {
                            at: 10,
                            name: *b"clp0",
                            wave: 4002,
                            until: None,
                        }],
                        _ => Vec::new(),
                    },
                }
            })
            .collect();
        Emotes {
            entries,
            waves: voiced.then(|| {
                vec![Wave {
                    id: 4002,
                    bytes: vec![1, 2, 3],
                    decoded: None,
                }]
            }),
            routines: None,
            sounded: false,
            models: None,
            particles: None,
        }
    }

    /// Stage S3s: a valid ninth-format set: every routine kind, each
    /// effect-only job a stepless routine whose one cue plays wave 4002
    /// (stopped at 5), the aims hooking `lgin` at 14.
    pub(crate) fn sample_sounded() -> Emotes {
        let mut emotes = sample(true);
        let mut routines = sample_routines_of(true);
        for r in &mut routines {
            let kind = world_core::emote::Kind::decode(r.kind).unwrap();
            if kind.effect_only() {
                r.steps.clear();
                r.clips.clear();
                r.length = kind.ticks();
                r.cues = vec![Cue {
                    at: 1,
                    name: *b"6046",
                    wave: 4002,
                    until: Some(5),
                }];
            }
            if kind.param_rule() == Some(world_core::emote::ParamRule::Aim) {
                r.hooks = vec![(14, *b"lgin")];
            }
        }
        emotes.routines = Some(routines);
        emotes.sounded = true;
        emotes
    }

    pub(crate) fn sample_routines() -> Vec<Routine> {
        sample_routines_of(false)
    }

    /// Stage S3r: a valid routine set (one-bone parts): one step per
    /// routine (two for the aims), the chair sit and hold looping forever.
    fn sample_routines_of(sounded: bool) -> Vec<Routine> {
        use world_core::emote::Kind;
        routine_kinds()
            .filter(|k| sounded || !k.stage_s3s())
            .map(|k| {
                let family = [
                    b'r',
                    b'a' + (k as u32 % 26) as u8,
                    b'a' + (k as u32 / 26 % 26) as u8,
                ];
                let other = [b'q', family[1], family[2]];
                let forever = matches!(k, Kind::ChairSit | Kind::ChairHold);
                let mut steps = vec![Step {
                    family,
                    start: 0,
                    command: crate::original_blend::Command::new(20, 10, 10),
                    loops: u8::from(!forever),
                }];
                if k.param_rule() == Some(world_core::emote::ParamRule::Aim) {
                    steps.push(Step {
                        family: other,
                        start: 20,
                        command: crate::original_blend::Command::new(10, 0, 20),
                        loops: 4,
                    });
                }
                let mut clips: Vec<Motion> = steps
                    .iter()
                    .flat_map(|s| {
                        (*b"01").map(|p| {
                            crate::original_states::tests::clip(
                                [s.family[0], s.family[1], s.family[2], p],
                                3,
                                0.5,
                            )
                        })
                    })
                    .collect();
                clips.sort_by_key(|c| c.tag);
                Routine {
                    kind: k as u32,
                    code: 0x60,
                    steps,
                    clips,
                    cues: Vec::new(),
                    hooks: Vec::new(),
                    length: 0,
                    effects: Default::default(),
                }
            })
            .collect()
    }

    #[test]
    fn s3r_routines_validate_their_steps_clips_and_windows() {
        let mut emotes = sample(true);
        emotes.routines = Some(sample_routines());
        emotes.validate(2).unwrap();
        assert!(emotes.routed());
        let aim = emotes.routine(world_core::emote::Kind::AimBow).unwrap();
        assert_eq!((aim.end(), aim.window()), (Some(60), Some(80)));
        assert_eq!(aim.step_at(19.).0, 0);
        assert_eq!(aim.step_at(20.).0, 1);
        // Finite loops hold the last frame; the clip runs one cycle per D.
        assert_eq!(aim.fraction(1, 25.), Some(0.5));
        assert_eq!(aim.fraction(1, 1000.), Some(1.));
        let sit = emotes.routine(world_core::emote::Kind::ChairSit).unwrap();
        assert_eq!(sit.end(), None);
        assert_eq!(sit.fraction(0, 25.), Some(0.25));
        let index = |k: world_core::emote::Kind| {
            emotes
                .routines()
                .iter()
                .position(|r| r.kind == k as u32)
                .unwrap()
        };
        let corrupt = |f: &dyn Fn(&mut Routine)| {
            let mut bad = emotes.clone();
            let i = index(world_core::emote::Kind::AimBow);
            f(&mut bad.routines.as_mut().unwrap()[i]);
            bad.validate(2).is_err()
        };
        assert!(corrupt(&|r| r.steps[0].start = 30)); // out of start order
        assert!(corrupt(&|r| r.steps[1].loops = 0)); // only the chair loops forever
        assert!(corrupt(&|r| r.steps[1].command.duration = 0));
        assert!(corrupt(&|r| {
            r.clips.pop();
        }));
        assert!(corrupt(&|r| r.clips.swap(0, 1)));
        assert!(corrupt(&|r| r.steps[1].loops = 100)); // past the world window
        assert!(corrupt(&|r| r.kind = world_core::emote::Kind::Cheer as u32));
        // The set is exactly the routine kinds, and needs the sounds.
        let mut short = emotes.clone();
        short.routines.as_mut().unwrap().pop();
        assert!(short.validate(2).is_err());
        let mut unvoiced = emotes.clone();
        unvoiced.waves = None;
        unvoiced.entries.iter_mut().for_each(|e| e.cues.clear());
        assert!(unvoiced.validate(2).is_err());
    }

    #[test]
    fn s3s_routine_sounds_validate_against_their_kinds_and_format() {
        use world_core::emote::Kind;
        let emotes = sample_sounded();
        emotes.validate(2).unwrap();
        assert!(emotes.sounded() && emotes.routed());
        let pld = emotes.routine(Kind::JobPaladin).unwrap();
        assert!(pld.steps().is_empty());
        assert_eq!(pld.cues()[0].span(), Some(4));
        assert_eq!(pld.cues_between(0, 2).count(), 1);
        let aim = emotes.routine(Kind::AimGun).unwrap();
        assert_eq!(aim.hooks_between(14, 15).collect::<Vec<_>>(), [*b"lgin"]);
        assert_eq!(aim.hooks_between(0, 14).count(), 0);
        let corrupt = |kind: Kind, f: &dyn Fn(&mut Routine)| {
            let mut bad = emotes.clone();
            let r = bad
                .routines
                .as_mut()
                .unwrap()
                .iter_mut()
                .find(|r| r.kind == kind as u32)
                .unwrap();
            f(r);
            bad.validate(2).is_err()
        };
        // An effect-only job has no step but sounds within its length; a
        // clip job keeps its steps; cues inside the window, stops after
        // their start, waves present; hooks inside the window.
        assert!(corrupt(Kind::JobPaladin, &|r| r.length = 0));
        assert!(corrupt(Kind::JobPaladin, &|r| r.cues[0].wave = ATRAC3_WAVES[0]));
        assert!(corrupt(Kind::JobPaladin, &|r| r.length =
            Kind::JobPaladin.ticks() + 1));
        assert!(corrupt(Kind::JobPaladin, &|r| r.cues[0].until = Some(1)));
        assert!(corrupt(Kind::JobPaladin, &|r| r.cues[0].wave = 4003));
        assert!(corrupt(Kind::JobPaladin, &|r| r.cues[0].at =
            Kind::JobPaladin.ticks()));
        assert!(corrupt(Kind::JobBard, &|r| {
            r.steps.clear();
            r.clips.clear();
        }));
        assert!(corrupt(Kind::AimBow, &|r| r.hooks[0].0 = Kind::AimBow.ticks()));
        // The ninth format covers every kind; the eighth only the S3r set,
        // without sounds.
        let mut short = emotes.clone();
        short
            .routines
            .as_mut()
            .unwrap()
            .retain(|r| !Kind::decode(r.kind).unwrap().stage_s3s());
        assert!(short.validate(2).is_err());
        short.sounded = false;
        assert!(short.validate(2).is_err()); // the aims' hooks
        for r in short.routines.as_mut().unwrap() {
            r.hooks.clear();
        }
        short.validate(2).unwrap();
        // A cache baked before the later job emotes holds none of them,
        // and is still valid; one with only one of them is not.
        let mut earlier = emotes.clone();
        earlier
            .routines
            .as_mut()
            .unwrap()
            .retain(|r| !Kind::decode(r.kind).unwrap().later());
        earlier.validate(2).unwrap();
        let mut partial = emotes.clone();
        partial
            .routines
            .as_mut()
            .unwrap()
            .retain(|r| r.kind != Kind::JobRuneFencer as u32);
        assert!(partial.validate(2).is_err());
        let mut unsounded = emotes.clone();
        unsounded.sounded = false;
        assert!(unsounded.validate(2).is_err());
    }

    #[test]
    fn s3s_timeline_scopes_names_counts_delays_and_stops_sounds() {
        // Root folder `root` { em00, folder `job2` { `cst0` (a clip step) },
        // folder `job1` { routine `job1`, `cst0` (plays and stops `4010`),
        // SeSep `4010` } }: `job1` launches its own folder's `cst0`, not
        // the earlier sibling folder's.
        fn record(out: &mut Vec<u8>, tag: &[u8; 4], kind: u32, payload: &[u8]) {
            out.extend_from_slice(tag);
            out.extend_from_slice(&(((payload.len() as u32 + 16) << 3) | kind).to_le_bytes());
            out.extend_from_slice(&[0; 8]);
            out.extend_from_slice(payload);
        }
        // A program whose section 1 holds `commands` (each a header plus
        // its words), sections 0 and 2 just their terminator.
        fn program(commands: &[(u32, Vec<u32>)]) -> Vec<u8> {
            let mut body = Vec::new();
            for (header, words) in commands {
                body.extend_from_slice(&header.to_le_bytes());
                for w in words {
                    body.extend_from_slice(&w.to_le_bytes());
                }
            }
            body.extend_from_slice(&0x100u32.to_le_bytes());
            let s1 = 32 + 4;
            let s2 = s1 + body.len();
            let mut p = vec![0; 32];
            for (i, at) in [32usize, s1, s2].into_iter().enumerate() {
                p[16 + i * 4..20 + i * 4].copy_from_slice(&(at as u32 + 16).to_le_bytes());
            }
            p.extend_from_slice(&0x100u32.to_le_bytes());
            p.extend_from_slice(&body);
            p.extend_from_slice(&0x100u32.to_le_bytes());
            while !p.len().is_multiple_of(16) {
                p.push(0);
            }
            p
        }
        let name = |n: &[u8; 4]| u32::from_le_bytes(*n);
        let mut out = vec![0; 32];
        out[..4].copy_from_slice(b"root");
        out[4..8].copy_from_slice(&0x101u32.to_le_bytes());
        // em00: op 0x01 waits 2, launches `job1`.
        record(
            &mut out,
            b"em00",
            7,
            &program(&[(0x201, vec![2]), (0x303, vec![0, name(b"job1")])]),
        );
        record(&mut out, b"job2", 1, &[0; 16]);
        let mut clip = vec![120 << 16, name(b"zzz?")];
        clip.resize(9, 0);
        record(&mut out, b"cst0", 7, &program(&[(0xa05, clip)]));
        record(&mut out, b"end\0", 0, &[0; 16]);
        record(&mut out, b"job1", 1, &[0; 16]);
        // job1: waits 3, launches `cst0`; the 0x57 hook at 5.
        record(
            &mut out,
            b"job1",
            7,
            &program(&[
                (0x303, vec![3, name(b"zzzz")]),
                (0x303, vec![0, name(b"cst0")]),
                (0x357, vec![0, name(b"lgin")]),
            ]),
        );
        // cst0: numeric generator `4010` at once, waits 10, stops it,
        // plays `none` (no chunk), waits 4, plays `4010` again (op 0x0a).
        record(
            &mut out,
            b"cst0",
            7,
            &program(&[
                (0x302, vec![10, name(b"4010")]),
                (0x31e, vec![0, name(b"4010")]),
                (0x30a, vec![4, name(b"none")]),
                (0x30a, vec![0, name(b"4010")]),
            ]),
        );
        let mut sesep = vec![0; 16];
        sesep[..8].copy_from_slice(b"SeSep  \0");
        sesep[8..12].copy_from_slice(&4010u32.to_le_bytes());
        record(&mut out, b"4010", 0x3d, &sesep);
        record(&mut out, b"end\0", 0, &[0; 16]);
        let timeline = routine_timeline(&out, *b"em00").unwrap();
        assert!(timeline.steps.is_empty(), "job2's cst0 is out of scope");
        assert_eq!(
            timeline.cues,
            [
                Cue {
                    at: 5,
                    name: *b"4010",
                    wave: 4010,
                    until: Some(15),
                },
                Cue {
                    at: 19,
                    name: *b"4010",
                    wave: 4010,
                    until: None,
                },
            ]
        );
        assert_eq!(timeline.hooks, [(5, *b"lgin")]);
        assert_eq!(timeline.length, 19);
        assert!(routine_timeline(&out, *b"cst0").is_err()); // two roots
        assert!(routine_timeline(&out, *b"none").is_err());
    }

    #[test]
    fn s3q_emote_cues_need_their_wave_and_fall_inside_the_window() {
        sample(false).validate(2).unwrap();
        let voiced = sample(true);
        voiced.validate(2).unwrap();
        assert!(voiced.voiced() && !sample(false).voiced());
        let clap = world_core::emote::Kind::Clap.command_id();
        let index = voiced.entries.iter().position(|e| e.id == clap).unwrap();
        let mut late = voiced.clone();
        late.entries[index].cues[0].at = world_core::emote::Kind::Clap.ticks();
        assert!(late.validate(2).is_err());
        let mut unknown = voiced.clone();
        unknown.entries[index].cues[0].wave = 4003;
        assert!(unknown.validate(2).is_err());
        let mut unused = voiced.clone();
        unused.entries[index].cues.clear();
        assert!(unused.validate(2).is_err());
        let mut unvoiced = voiced.clone();
        unvoiced.waves = None;
        assert!(unvoiced.validate(2).is_err());
        let mut empty = voiced;
        empty.waves.as_mut().unwrap()[0].bytes.clear();
        assert!(empty.validate(2).is_err());
    }

    #[test]
    fn s3q_owned_clap_and_praise_play_their_body_clap_at_the_routine_tick() {
        // Every body's /clap (em07) and /praise (em00 of the next bank)
        // play their own file's `clp0` SeSep once; no other S3p emote
        // routine has a sound op that resolves (owned survey).
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = Path::new(&root);
        let expected = [
            (LookRace::HumeMale, 10, 4002),
            (LookRace::HumeFemale, 10, 4003),
            (LookRace::ElvaanMale, 16, 4004),
            (LookRace::ElvaanFemale, 16, 4005),
            (LookRace::TarutaruMale, 14, 4001),
            (LookRace::TarutaruFemale, 14, 4001),
            (LookRace::Mithra, 14, 4006),
            (LookRace::Galka, 12, 4007),
        ];
        for (race, at, wave) in expected {
            let emotes = load_extra(root, race, 256).unwrap();
            assert!(emotes.voiced());
            for e in emotes.entries() {
                let voiced = [
                    world_core::emote::Kind::Clap.command_id(),
                    world_core::emote::Kind::Praise.command_id(),
                ]
                .contains(&e.id());
                let want: &[Cue] = &[Cue {
                    at,
                    name: *b"clp0",
                    wave,
                    until: None,
                }];
                assert_eq!(
                    e.cues(),
                    if voiced { want } else { &[] },
                    "{race:?} {}",
                    e.id()
                );
            }
            // Stage S3s: the other waves are the routine emotes'.
            assert!(emotes.wave(wave).is_some());
            let pcm = emotes.wave(wave).unwrap().pcm().unwrap();
            assert_eq!(pcm.channels, 1);
            assert!(!pcm.samples.is_empty());
        }
    }
    #[test]
    fn s3r_owned_routines_resolve_on_all_eight_bodies() {
        // Every routine emote resolves from the pinned banks on all eight
        // bodies; each kind's world window is the longest body's routine
        // (the chair sit's is its header length 142, the hold wraps).
        use world_core::emote::Kind;
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = Path::new(&root);
        let dll = original_body::read_client(root)
            .map(|(dll, _)| dll)
            .unwrap();
        let codes = pc_tables::standing_emote_codes(&dll).unwrap();
        assert_eq!(
            [2usize, 31, 45, 46, 47, 65, 68, 74, 96].map(|i| codes[i]),
            [0x7f, 0x21, 0x50, 0x51, 0x52, 0x60, 0x63, 0x7b, 0x7a]
        );
        let mut longest = std::collections::BTreeMap::new();
        for race in LookRace::ALL {
            let (routines, _) = load_routines(root, race, 256).unwrap();
            assert_eq!(routines.len(), routine_kinds().count());
            for r in &routines {
                let kind = Kind::decode(r.kind).unwrap();
                assert_eq!(r.code, routine_code(&codes, kind).unwrap());
                // Stage S3s: the window also covers the last sound or hook;
                // an effect-only job's is its length.
                let heard = r
                    .cues
                    .iter()
                    .map(|c| u32::from(c.at) + 1)
                    .chain(r.hooks.iter().map(|h| u32::from(h.0) + 1))
                    .max()
                    .unwrap_or(0);
                let w: &mut u32 = longest.entry(r.kind).or_default();
                *w = (*w).max(r.window().unwrap_or(0)).max(heard);
                // ENGINE: the Rune Fencer's effects launch after its one
                // step ends (at 137 and 140, against a window of 122), so
                // its window is its routine length, as an effect-only
                // job's is.
                if r.steps.is_empty() || kind == Kind::JobRuneFencer {
                    *w = (*w).max(u32::from(r.length));
                }
            }
            let get = |k: Kind| routines.iter().find(|r| r.kind == k as u32).unwrap();
            // Salutes: sl1/sl2/sl3 in nation order; the dances one dc clip.
            for (k, f) in [
                (Kind::SaluteSanDoria, *b"sl1"),
                (Kind::SaluteBastok, *b"sl2"),
                (Kind::SaluteWindurst, *b"sl3"),
                (Kind::Dance1, *b"dc0"),
                (Kind::Dance4, *b"dc3"),
            ] {
                assert_eq!(get(k).steps.len(), 1);
                assert_eq!(get(k).steps[0].family, f);
            }
            // Per race: Tarutaru sit on `rh?`; the chair sit and hold loop.
            let taru = matches!(race, LookRace::TarutaruMale | LookRace::TarutaruFemale);
            assert_eq!(
                get(Kind::ChairSit).steps[0].family,
                if taru { *b"rh0" } else { *b"rx0" }
            );
            assert_eq!(get(Kind::ChairSit).end(), None);
            let aim = get(Kind::AimBow);
            assert_eq!(
                aim.steps.iter().map(|s| s.family).collect::<Vec<_>>(),
                [*b"yu0", *b"yu1"]
            );
        }
        for kind in routine_kinds().filter(|k| !matches!(k, Kind::ChairSit | Kind::ChairHold)) {
            assert_eq!(longest[&(kind as u32)], u32::from(kind.ticks()), "{kind:?}");
        }
        // Every job has its emote, the Geomancer's and Rune Fencer's
        // from emote file 27.
        for job in world_core::jobs::Job::ROSTER {
            assert!(Kind::job_emote(job).is_some(), "{job:?}");
        }
    }
    #[test]
    fn s3s_owned_routine_sounds_hooks_and_lengths_on_all_eight_bodies() {
        // SPEC-emotes-3 §1-§4 on the owned banks: folder-scoped names give
        // BRD/SMN/BLU their clips, the effect-only jobs none; every job's
        // sounds (§3.2) are the same on all eight bodies; /bell plays its
        // note at 92; gathering its wave at the per-body tick; the aims hook
        // `lgin` at 14; id 39 is silent.
        use world_core::emote::Kind;
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = Path::new(&root);
        let cue = |name: &[u8; 4], wave, at, until| Cue {
            at,
            name: *name,
            wave,
            until,
        };
        let gather = [
            (LookRace::HumeMale, [111, 98, 77]),
            (LookRace::HumeFemale, [109, 98, 86]),
            (LookRace::ElvaanMale, [109, 97, 80]),
            (LookRace::ElvaanFemale, [110, 96, 78]),
            (LookRace::TarutaruMale, [109, 97, 76]),
            (LookRace::TarutaruFemale, [109, 97, 76]),
            (LookRace::Mithra, [111, 98, 77]),
            (LookRace::Galka, [111, 98, 74]),
        ];
        let bells = [
            6142, 6143, 6144, 6145, 6146, 6147, 6148, 6149, 6165, 6166, 6167, 6168, 6169, 6153,
            6155, 6157, 6158, 6160, 6162, 6164, 6154, 6156, 6159, 6161, 6163,
        ];
        let decoding = crate::external_decode::ffmpeg().is_some();
        let mut first: Option<Vec<Routine>> = None;
        for (race, ticks) in gather {
            let emotes = load_extra(root, race, 256).unwrap();
            assert!(emotes.sounded());
            let get = |k: Kind| emotes.routine(k).unwrap();
            // Stage S3t: the ATRAC3 cues play when the bake decoded their
            // waves, and are left out (S3s) without the external tool.
            assert_eq!(emotes.decoded(), decoding, "{race:?}");
            let heard = |cues: Vec<Cue>| -> Vec<Cue> {
                cues.into_iter()
                    .filter(|c| decoding || !ATRAC3_WAVES.contains(&c.wave))
                    .collect()
            };
            for (kind, cues) in [
                (Kind::JobRedMage, vec![cue(b"9170", 39170, 55, None)]),
                (
                    Kind::JobDarkKnight,
                    vec![
                        cue(b"1035", 41035, 61, Some(81)),
                        cue(b"1035", 41035, 82, Some(131)),
                    ],
                ),
                (
                    Kind::JobDragoon,
                    vec![
                        cue(b"5168", 35168, 0, None),
                        cue(b"1057", 41057, 0, Some(580)),
                    ],
                ),
                (
                    Kind::JobSummoner,
                    vec![
                        cue(b"1005", 41005, 120, None),
                        cue(b"3001", 153001, 130, None),
                    ],
                ),
            ] {
                let atrac: Vec<_> = get(kind)
                    .cues
                    .iter()
                    .filter(|c| ATRAC3_WAVES.contains(&c.wave))
                    .copied()
                    .collect();
                assert_eq!(atrac, heard(cues), "{race:?} {kind:?}");
            }
            for wave in emotes.waves() {
                assert_eq!(
                    wave.decoded.is_some(),
                    ATRAC3_WAVES.contains(&wave.id),
                    "{}",
                    wave.id
                );
            }
            for kind in routine_kinds()
                .filter(|k| k.param_rule() == Some(world_core::emote::ParamRule::Job))
            {
                let r = get(kind);
                assert_eq!(r.steps.is_empty(), kind.effect_only(), "{race:?} {kind:?}");
                if let Some(first) = &first {
                    let other = first.iter().find(|o| o.kind == r.kind).unwrap();
                    assert_eq!(r.cues, other.cues, "{race:?} {kind:?}");
                }
            }
            let families = |k: Kind| {
                get(k)
                    .steps
                    .iter()
                    .map(|s| (s.family, s.start, s.command.duration))
                    .collect::<Vec<_>>()
            };
            assert_eq!(families(Kind::JobBard), [(*b"jba", 0, 252)]);
            assert_eq!(
                families(Kind::JobSummoner),
                [(*b"ms1", 0, 80), (*b"ms2", 80, 80)]
            );
            assert_eq!(
                families(Kind::JobBlueMage),
                [(*b"ma1", 0, 60), (*b"ma2", 60, 64)]
            );
            assert_eq!(
                get(Kind::JobWarrior).cues,
                [
                    cue(b"4010", 4010, 47, None),
                    cue(b"4009", 4009, 47, None),
                    cue(b"4010", 4010, 105, None)
                ]
            );
            assert_eq!(
                get(Kind::JobPaladin).cues,
                [cue(b"6046", 16046, 0, Some(440))]
            );
            assert_eq!(get(Kind::JobPaladin).length, 500);
            // The Scholar's only sound (41014) is ATRAC3: Stage S3t plays
            // it when decoded at bake.
            assert_eq!(
                get(Kind::JobScholar).cues,
                heard(vec![cue(b"1014", 41014, 0, None)])
            );
            assert_eq!(get(Kind::JobScholar).length, 178);
            // The Geomancer's and Rune Fencer's routines (emote file 27,
            // `em00` and `em01`): the same steps and sounds on every body.
            assert_eq!(
                families(Kind::JobGeomancer),
                [(*b"gc0", 0, 40), (*b"gc1", 40, 68), (*b"gc2", 108, 148)]
            );
            assert_eq!(get(Kind::JobGeomancer).cues, [cue(b"4019", 4019, 15, None)]);
            assert_eq!(get(Kind::JobGeomancer).length, 274);
            assert_eq!(families(Kind::JobRuneFencer), [(*b"rn0", 0, 112)]);
            assert_eq!(get(Kind::JobRuneFencer).cues, [cue(b"4020", 4020, 0, None)]);
            assert_eq!(get(Kind::JobRuneFencer).length, 680);
            assert_eq!(
                get(Kind::JobPuppetmaster).cues,
                [
                    cue(b"2208", 2208, 1, Some(121)),
                    cue(b"2053", 2053, 1, Some(141)),
                    cue(b"4017", 4017, 121, None),
                    cue(b"4049", 34049, 251, Some(256)),
                ]
            );
            assert_eq!(get(Kind::JobBard).cues, [cue(b"4015", 4015, 40, None)]);
            assert_eq!(
                get(Kind::JobBlueMage).cues,
                heard(vec![
                    cue(b"5051", 5051, 0, None),
                    cue(b"9162", 39162, 60, Some(62)),
                    cue(b"0017", 10017, 94, None),
                    cue(b"2033", 32033, 150, None),
                    cue(b"9170", 39170, 210, None),
                ])
            );
            // Corsair: after the random coin branch (+39), and its own stop
            // of the first `4013` before the second (41004 is ATRAC3).
            assert_eq!(
                get(Kind::JobCorsair).cues,
                heard(vec![
                    cue(b"8040", 28040, 20, None),
                    cue(b"4013", 4013, 122, Some(223)),
                    cue(b"1004", 41004, 180, Some(233)),
                    cue(b"6003", 16003, 223, None),
                    cue(b"4013", 4013, 223, None),
                ])
            );
            for (p, wave) in bells.into_iter().enumerate() {
                let r = get(Kind::bell(p as u8).unwrap());
                assert_eq!(r.code, 0x68 + p as u16);
                let name = [b'b', b'e', b'0', b'1' + (p % 8) as u8];
                assert_eq!(r.cues, [cue(&name, wave, 92, None)]);
                assert_eq!(families(Kind::bell(p as u8).unwrap()), [(*b"bel", 0, 192)]);
            }
            for ((kind, (name, wave)), at) in
                [Kind::GatherAxe, Kind::GatherPickaxe, Kind::GatherSickle]
                    .into_iter()
                    .zip([(b"6108", 16108), (b"6109", 16109), (b"6110", 16110)])
                    .zip(ticks)
            {
                assert_eq!(
                    get(kind).cues,
                    [cue(name, wave, at, None)],
                    "{race:?} {kind:?}"
                );
                assert_eq!(get(kind).steps.len(), 1);
                assert_eq!(get(kind).steps[0].command.duration, 180);
            }
            assert!(get(Kind::Crouch).cues.is_empty());
            for kind in [Kind::AimBow, Kind::AimGun, Kind::AimThrow] {
                assert_eq!(get(kind).hooks, [(14, *b"lgin")]);
            }
            for wave in emotes.waves() {
                let pcm = wave.pcm().unwrap();
                let stereo = [4019, 4020, 32033, 34049].contains(&wave.id);
                assert_eq!(pcm.channels, 1 + u16::from(stereo), "{}", wave.id);
                assert!(!pcm.samples.is_empty());
            }
            first.get_or_insert_with(|| emotes.routines().to_vec());
        }
        // The ATRAC3 waves are format 3 in the owned install.
        for id in ATRAC3_WAVES {
            let bytes = std::fs::read(root.join(formats::sewave::wave_path(id))).unwrap();
            assert_eq!(
                formats::sewave::parse_header(&bytes).unwrap().encoding,
                formats::sewave::Encoding::Atrac3,
                "{id}"
            );
        }
    }
    #[test]
    fn female_emotes_have_independent_sources_and_unknown_bodies_reject() {
        assert_ne!(SOURCES[0][0].sha256, SOURCES[1][0].sha256);
        assert_ne!(SOURCES[0][1].sha256, SOURCES[1][1].sha256);
        assert!(candidate_index(Candidate::Em99).is_err());
        assert!(candidate_index(Candidate::Ef99).is_err());
        assert!(decode(&[], Emote::Wave, 93).is_err());
    }
}

/// Gate E2: an event routine (a named type-7 scheduler of an event motion
/// file, ops 0x5B/0x66): its clip steps, flattened like the emote
/// routines ([`routine_timeline`]). PC families retain paired-part admission;
/// non-PC selectors retain an exact name or each present wildcard part.
#[derive(Clone, Debug, PartialEq)]
pub struct EventRoutine {
    steps: Vec<Step>,
    clips: Vec<Vec<Motion>>,
    selectors: Vec<[u8; 4]>,
    unresolved: Vec<MissingEventClip>,
    /// Certified93-joint Tarutaru core0/1 only; garment metadata was not
    /// admitted. Untracked joints retain the caller's lower-composed locals.
    taru_core_only: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MissingEventClip {
    pub at: u16,
    pub selector: [u8; 4],
}

impl EventRoutine {
    /// Resolve `name` in the motion file `own` for a skeleton of `bones`
    /// bones. The clips must fit that skeleton: every track inside it and
    /// the deepest track within four bones of its end (the event motion
    /// files are per body; a smaller body's clips are refused rather than
    /// played on the wrong joints).
    pub fn resolve(own: &[u8], name: [u8; 4], bones: usize) -> Result<Self, String> {
        Self::resolve_parts(own, &[], name, bones, true, false)
    }

    /// Non-PC event files can contain a single full-body part instead of the
    /// PC lower/upper pair. Resolve each present wildcard part in the calling
    /// scheduler's folder, while retaining the same rig compatibility checks.
    pub fn resolve_creature(own: &[u8], name: [u8; 4], bones: usize) -> Result<Self, String> {
        Self::resolve_parts(own, &[], name, bones, false, false)
    }

    /// An explicitly selected actor's additional model/motion resources, in
    /// legitimate lookup order. Never selects a body or bank by bone count.
    pub fn resolve_creature_with_sources(
        own: &[u8],
        actor_sources: &[&[u8]],
        name: [u8; 4],
        bones: usize,
    ) -> Result<Self, String> {
        Self::resolve_parts(own, actor_sources, name, bones, false, false)
    }

    /// Narrow owned resource/canonical-rig proof (Horutoto PC event spec).
    /// Mandatory PC0/1 stay paired; no inferred garment gate or companion.
    /// This never substitutes an83-joint skeleton for the real93-joint rig.
    pub fn resolve_taru_pc_core(
        own: &[u8],
        file: u32,
        name: [u8; 4],
        rig: &TaruEventRig,
    ) -> Result<Self, String> {
        rig.require_source(file, own)?;
        Self::resolve_parts(own, &[], name, 93, true, true)
    }
    pub fn taru_core_only(&self) -> bool {
        self.taru_core_only
    }

    fn resolve_parts(
        own: &[u8],
        actor_sources: &[&[u8]],
        name: [u8; 4],
        bones: usize,
        paired: bool,
        taru_core_only: bool,
    ) -> Result<Self, String> {
        Self::resolve_parts_policy(
            own,
            actor_sources,
            name,
            bones,
            paired,
            taru_core_only,
            false,
        )
    }
    // Bound named-event callers have already joined the exact full source
    // rig. Their literal selectors are shared native05 routing, separate
    // from the generic PC emote's paired-family admission policy.
    #[allow(clippy::too_many_arguments)]
    fn resolve_parts_policy(
        own: &[u8],
        actor_sources: &[&[u8]],
        name: [u8; 4],
        bones: usize,
        paired: bool,
        taru_core_only: bool,
        bound_event: bool,
    ) -> Result<Self, String> {
        let scoped = Scoped::new(own)?;
        if actor_sources.len() > if bound_event { 64 } else { 16 } {
            return Err("Too many event actor motion resources".into());
        }
        let sources = actor_sources
            .iter()
            .map(|bytes| Scoped::new(bytes))
            .collect::<Result<Vec<_>, _>>()?;
        let roots: Vec<_> = scoped
            .records
            .iter()
            .enumerate()
            .filter(|(_, r)| r.declared & 0x7f == 7 && r.tag == name)
            .map(|(i, _)| i)
            .collect();
        let [root] = roots[..] else {
            return Err("Missing/duplicate event routine".into());
        };
        let mut events = Events::default();
        scoped.run_policy(root, 0, 0, &mut events, !paired || bound_event)?;
        if events.steps.len() > MAX_STEPS {
            return Err("Too many event routine steps".into());
        }
        let mut ordered: Vec<_> = events
            .steps
            .into_iter()
            .zip(events.step_records)
            .zip(events.step_selectors)
            .map(|((step, record), selector)| (step, record, selector))
            .collect();
        ordered.sort_by_key(|(step, _, _)| step.start);
        let mut steps = Vec::new();
        let mut clips = Vec::new();
        let mut selectors = Vec::new();
        let mut unresolved = Vec::new();
        for (step, record, selector) in ordered {
            let mut parts = Vec::new();
            let part_ids: &[u8] = if paired { b"01" } else { b"0123456789" };
            let tags = if selector[3] == b'?' {
                part_ids
                    .iter()
                    .map(|part| [selector[0], selector[1], selector[2], *part])
                    .collect::<Vec<_>>()
            } else {
                vec![selector]
            };
            for tag in tags {
                let found = scoped
                    .find(0x2b, tag, &scoped.folders[record])
                    .map(|index| (&scoped, index))
                    .or_else(|| {
                        sources.iter().find_map(|source| {
                            source.find(0x2b, tag, &[]).map(|index| (source, index))
                        })
                    });
                if let Some((source, index)) = found {
                    parts.push(
                        formats::motion::parse_record(source.bytes, &source.records[index])
                            .map_err(|e| e.to_string())?,
                    );
                }
            }
            // A bound scheduler05 wildcard fills each part slot whose suffix
            // its scopes hold (SPEC-horutoto-pc-event-motion-parts): a single
            // part0 family is legitimate there. The ordinary emote path keeps
            // its own mandatory 0/1 pair.
            if parts.is_empty()
                || (paired && !bound_event && selector[3] == b'?' && parts.len() != 2)
            {
                if taru_core_only {
                    return Err("Certified Tarutaru core requires both mandatory PC parts".into());
                }
                unresolved.push(MissingEventClip {
                    at: step.start,
                    selector,
                });
                log::warn!("event body routine {} unresolved clip selector {} at{}; later motion steps remain eligible",String::from_utf8_lossy(&name),String::from_utf8_lossy(&selector),step.start);
                continue;
            }
            if taru_core_only {
                taru_event::validate_core(&parts)?;
            }
            clips.push(parts);
            steps.push(step);
            selectors.push(selector);
        }
        if steps.is_empty() {
            return Err("Event routine has no playable clip step".into());
        }
        // A bound event clip is never rejected for its skeleton: tracks for
        // bones the body has apply and the rest have no effect
        // (SPEC-event-clip-scope, sampling).
        if bound_event {
            for clip in clips.iter_mut().flatten() {
                clip.bones.retain(|b| (b.bone_index as usize) < bones);
            }
        }
        let deepest = clips
            .iter()
            .flatten()
            .flat_map(|c| c.bones.iter().map(|b| b.bone_index as usize + 1))
            .max()
            .unwrap_or(0);
        if deepest > bones || (!bound_event && !taru_core_only && deepest + 4 < bones) {
            return Err(format!(
                "Event routine {} clips do not fit this body (deepest bone {deepest}, body {bones}, selectors {})",
                String::from_utf8_lossy(&name),
                selectors
                    .iter()
                    .map(|s| String::from_utf8_lossy(s).into_owned())
                    .collect::<Vec<_>>()
                    .join(",")
            ));
        }
        if clips
            .iter()
            .flatten()
            .any(|c| c.frame_count < 2 || !c.timing.is_finite() || c.timing <= 0.)
        {
            return Err("Invalid event routine clip".into());
        }
        Ok(Self {
            steps,
            clips,
            selectors,
            unresolved,
            taru_core_only,
        })
    }
    pub fn steps(&self) -> &[Step] {
        &self.steps
    }
    pub fn selectors(&self) -> &[[u8; 4]] {
        &self.selectors
    }
    pub fn unresolved_clips(&self) -> &[MissingEventClip] {
        &self.unresolved
    }
    /// The resolved clip layers of one step, preserving folder-scoped identity.
    pub(crate) fn layers(&self, index: usize) -> Option<&[Motion]> {
        self.clips.get(index).map(Vec::as_slice)
    }
    /// The last step's end (ticks); `None` when a step loops forever.
    pub fn end(&self) -> Option<u32> {
        self.steps
            .iter()
            .map(|s| s.span().map(|n| u32::from(s.start) + n))
            .try_fold(0, |a, e| e.map(|e| a.max(e)))
    }
    /// Ticks until the routine has blended back out (`None`: it holds or
    /// loops until replaced).
    pub fn window(&self) -> Option<f32> {
        let end = self.end()?;
        let out = self
            .steps
            .iter()
            .map(|s| s.command.blend_out)
            .max()
            .unwrap_or(0);
        Some(end as f32 + crate::original_blend::ticks(out))
    }
    /// The step playing at `ticks` and its index.
    pub fn step_at(&self, ticks: f32) -> (usize, Step) {
        let index = self
            .steps
            .iter()
            .rposition(|s| f32::from(s.start) <= ticks)
            .unwrap_or(0);
        (index, self.steps[index])
    }
    /// The cycle fraction step `index` plays at routine time `ticks` (as
    /// [`Routine`]: D per loop, a finite loop holds its last frame).
    pub(crate) fn fraction(&self, index: usize, ticks: f32) -> Option<f32> {
        let step = self.steps.get(index)?;
        let duration = f32::from(step.command.duration.max(1));
        let local = (ticks - f32::from(step.start)).max(0.);
        Some(
            if step.loops != 0 && local >= f32::from(step.loops) * duration {
                1.
            } else {
                local.rem_euclid(duration) / duration
            },
        )
    }
}

#[cfg(test)]
mod event_routine_tests {
    use super::*;

    fn record(out: &mut Vec<u8>, tag: &[u8; 4], kind: u32, payload: &[u8]) {
        let mut payload = payload.to_vec();
        payload.resize(payload.len().next_multiple_of(16), 0);
        out.extend(tag);
        out.extend((((payload.len() as u32 + 16) << 3) | kind).to_le_bytes());
        out.extend([0; 8]);
        out.extend(payload);
    }

    fn single_part_fixture() -> Vec<u8> {
        let mut bytes = Vec::new();
        record(&mut bytes, b"root", 1, &[0; 16]);
        record(&mut bytes, b"else", 1, &[0; 16]);
        let motion = |bone: u32| {
            let mut p = vec![0; 96];
            p[2..4].copy_from_slice(&1u16.to_le_bytes());
            p[4..6].copy_from_slice(&2u16.to_le_bytes());
            p[6..10].copy_from_slice(&1f32.to_le_bytes());
            p[10..14].copy_from_slice(&bone.to_le_bytes());
            p
        };
        record(&mut bytes, b"shk0", 0x2b, &motion(99));
        record(&mut bytes, b"end\0", 0, &[0; 16]);
        record(&mut bytes, b"here", 1, &[0; 16]);
        let mut p = vec![0; 32];
        // Sections zero and two contain only their terminator; section one
        // plays shk? once over 30 ticks with no blend-in or blend-out.
        for (i, offset) in [32u32, 36, 80].into_iter().enumerate() {
            p[16 + i * 4..20 + i * 4].copy_from_slice(&(offset + 16).to_le_bytes());
        }
        p.extend(0x100u32.to_le_bytes());
        p.extend(0xa05u32.to_le_bytes());
        let mut command = [0u8; 36];
        command[2..4].copy_from_slice(&30u16.to_le_bytes());
        command[4..8].copy_from_slice(b"shk?");
        command[26] = 1;
        p.extend(command);
        p.extend(0x100u32.to_le_bytes());
        p.extend(0x100u32.to_le_bytes());
        record(&mut bytes, b"sck0", 7, &p);
        record(&mut bytes, b"shk0", 0x2b, &motion(0));
        record(&mut bytes, b"end\0", 0, &[0; 16]);
        record(&mut bytes, b"end\0", 0, &[0; 16]);
        bytes
    }
    fn selector_fixture(selectors: &[([u8; 4], u16, u16, u8)], present: &[[u8; 4]]) -> Vec<u8> {
        let mut bytes = Vec::new();
        record(&mut bytes, b"root", 1, &[0; 16]);
        let mut p = vec![0; 32];
        for (i, offset) in [32u32, 36, 40 + 40 * selectors.len() as u32]
            .into_iter()
            .enumerate()
        {
            p[16 + i * 4..20 + i * 4].copy_from_slice(&(offset + 16).to_le_bytes());
        }
        p.extend(0x100u32.to_le_bytes());
        for (selector, delay, duration, loops) in selectors {
            p.extend(0xa05u32.to_le_bytes());
            let mut data = [0u8; 36];
            data[..2].copy_from_slice(&delay.to_le_bytes());
            data[2..4].copy_from_slice(&duration.to_le_bytes());
            data[4..8].copy_from_slice(selector);
            data[26] = *loops;
            p.extend(data);
        }
        p.extend(0x100u32.to_le_bytes());
        p.extend(0x100u32.to_le_bytes());
        record(&mut bytes, b"test", 7, &p);
        for tag in present {
            let mut motion = vec![0; 96];
            motion[2..4].copy_from_slice(&1u16.to_le_bytes());
            motion[4..6].copy_from_slice(&2u16.to_le_bytes());
            motion[6..10].copy_from_slice(&1f32.to_le_bytes());
            motion[42..46].copy_from_slice(&1f32.to_le_bytes());
            for at in [82, 86, 90] {
                motion[at..at + 4].copy_from_slice(&1f32.to_le_bytes());
            }
            motion[58..62].copy_from_slice(&4f32.to_le_bytes());
            record(&mut bytes, tag, 0x2b, &motion);
        }
        record(&mut bytes, b"end\0", 0, &[0; 16]);
        bytes
    }

    #[test]
    fn event_nonpc_literal_selector_is_exact_and_pc_policy_stays_strict() {
        let bytes = selector_fixture(
            &[(*b"th10", 86, 86, 1), (*b"th20", 0, 133, 0)],
            &[*b"th10", *b"th11", *b"th20"],
        );
        let routine = EventRoutine::resolve_creature(&bytes, *b"test", 1).unwrap();
        assert_eq!(routine.selectors(), &[*b"th10", *b"th20"]);
        assert_eq!(
            routine
                .layers(0)
                .unwrap()
                .iter()
                .map(|m| m.tag)
                .collect::<Vec<_>>(),
            [*b"th10"]
        );
        assert_eq!(
            routine
                .steps()
                .iter()
                .map(|s| s.start())
                .collect::<Vec<_>>(),
            [0, 86]
        );
        assert_eq!(routine.step_at(85.).0, 0);
        assert_eq!(routine.step_at(86.).0, 1);
        assert_eq!(routine.fraction(0, 43.), Some(0.5));
        assert_eq!(routine.end(), None);
        assert!(
            EventRoutine::resolve(&bytes, *b"test", 1).is_err(),
            "PC path must reject literals even when a same-family pair exists"
        );
        let bytes = selector_fixture(&[(*b"th1?", 0, 86, 1)], &[*b"th10", *b"th11"]);
        assert_eq!(
            EventRoutine::resolve_creature(&bytes, *b"test", 1)
                .unwrap()
                .layers(0)
                .unwrap()
                .len(),
            2
        );
        assert!(
            EventRoutine::resolve(&bytes, *b"test", 1).is_ok(),
            "paired PC wildcard policy remains admitted"
        );
    }
    #[test]
    fn bound_pc_event_literal_keeps_exact_slot_missing_delay_and_generic_emote_policy() {
        let bytes = selector_fixture(
            &[(*b"th10", 86, 86, 1), (*b"th20", 0, 133, 0)],
            &[*b"th11", *b"th20"],
        );
        let routine =
            EventRoutine::resolve_parts_policy(&bytes, &[], *b"test", 1, true, false, true)
                .unwrap();
        assert_eq!(routine.selectors(), &[*b"th20"]);
        assert_eq!(routine.steps()[0].start(), 86);
        assert_eq!(routine.layers(0).unwrap().len(), 1);
        assert_eq!(routine.layers(0).unwrap()[0].tag, *b"th20");
        assert_eq!(
            routine.unresolved_clips(),
            &[MissingEventClip {
                at: 0,
                selector: *b"th10"
            }]
        );
        assert!(EventRoutine::resolve(&bytes, *b"test", 1).is_err());
    }
    #[test]
    fn event_nonpc_missing_literal_keeps_later_delay_without_substituting_part1() {
        let bytes = selector_fixture(
            &[(*b"th10", 86, 86, 1), (*b"th20", 0, 133, 0)],
            &[*b"th11", *b"th20"],
        );
        let routine = EventRoutine::resolve_creature(&bytes, *b"test", 1).unwrap();
        assert_eq!(routine.selectors(), &[*b"th20"]);
        assert_eq!(routine.steps()[0].start(), 86);
        assert_eq!(
            routine.unresolved_clips(),
            &[MissingEventClip {
                at: 0,
                selector: *b"th10"
            }]
        );
        assert_eq!(routine.layers(0).unwrap()[0].tag, *b"th20");
        let skeleton = formats::skeleton::Skeleton {
            tag: *b"test",
            record_offset: 0,
            header_word: 0,
            opaque_tail_len: 0,
            bones: vec![formats::skeleton::Bone {
                parent: 0,
                flags: 0,
                rotation: glam::Quat::IDENTITY.to_array(),
                translation: [0.; 3],
            }],
        };
        let base = crate::character::sample_creature_locals(&skeleton, &[], 0., false).unwrap();
        let character = crate::character::AnimatedCharacter {
            binding: Default::default(),
            skeleton,
            parts: Vec::new(),
            clips: Vec::new(),
            images: Vec::new(),
            alternate_surface: None,
            original: None,
        };
        for tick in [0., 43., 85., 86.] {
            assert_eq!(character.event_local_rig(&routine,&base,tick).unwrap(),base,"missing first clip must preserve existing pose until the later valid command begins");
        }
        assert_ne!(
            character.event_local_rig(&routine, &base, 87.).unwrap(),
            base,
            "later clip starts its blend at authored86, not routine0"
        );
        let absent = selector_fixture(&[(*b"th10", 0, 86, 1)], &[*b"th11"]);
        assert!(EventRoutine::resolve_creature(&absent, *b"test", 1)
            .unwrap_err()
            .contains("no playable clip"));
    }
    #[test]
    fn event_nonpc_exact_fallback_requires_explicit_actor_resource_and_valid_slot() {
        let own = selector_fixture(&[(*b"th10", 0, 86, 1)], &[*b"th11"]);
        let actor = selector_fixture(&[], &[*b"th10"]);
        assert!(EventRoutine::resolve_creature(&own, *b"test", 1).is_err());
        let routine =
            EventRoutine::resolve_creature_with_sources(&own, &[&actor], *b"test", 1).unwrap();
        assert_eq!(routine.layers(0).unwrap()[0].tag, *b"th10");
        for selector in [*b"th17", *b"th1a"] {
            let invalid = selector_fixture(&[(selector, 0, 86, 1)], &[selector]);
            assert!(EventRoutine::resolve_creature(&invalid, *b"test", 1).is_err());
        }
        let mut half = own.clone();
        let marker = half.windows(4).position(|s| s == b"th10").unwrap();
        half[marker + 23] = 0x10;
        assert!(
            EventRoutine::resolve_creature_with_sources(&half, &[&actor], *b"test", 1).is_err(),
            "literal half-mode remains outside admitted fixtures"
        );
    }

    #[test]
    fn event_nonpc_owned_star_lion_selectors_sample_the_selected_full_rigs() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root).canonicalize().unwrap();
        let tables = formats::ftable::FileTables::open(&root).unwrap();
        for (model, identity, rows) in [
            (
                "ROM/3/49.DAT",
                0x7c8ccbdbf86e3157u64,
                vec![
                    (32274, *b"tlc0", vec![(*b"tl2?", 0, 80)]),
                    (
                        32274,
                        *b"zet0",
                        vec![(*b"zet?", 0, 228), (*b"ze1?", 228, 80)],
                    ),
                ],
            ),
            (
                "ROM/3/34.DAT",
                0x65d3088c163d0b7au64,
                vec![
                    (
                        32200,
                        *b"tlc0",
                        vec![(*b"tc1?", 0, 60), (*b"tc2?", 60, 200)],
                    ),
                    (
                        32199,
                        *b"thk1",
                        vec![(*b"th10", 0, 86), (*b"th20", 86, 133)],
                    ),
                    (32199, *b"thk2", vec![(*b"th30", 0, 86)]),
                    (32199, *b"iam0", vec![(*b"iam0", 0, 300)]),
                ],
            ),
        ] {
            let rig = crate::creature::Creature::load_owned_interactable(
                &root,
                std::path::Path::new(model),
            )
            .unwrap();
            assert_eq!(rig.identity().unwrap(), identity);
            for (slot, name, expected) in rows {
                let path = root
                    .join(tables.resolve(slot).unwrap().relative_path())
                    .canonicalize()
                    .unwrap();
                assert!(path.starts_with(&root));
                let bytes = std::fs::read(path).unwrap();
                assert!(bytes.len() <= 16 * 1024 * 1024);
                let routine =
                    EventRoutine::resolve_creature(&bytes, name, rig.bone_count()).unwrap();
                assert_eq!(
                    routine.selectors(),
                    expected.iter().map(|r| r.0).collect::<Vec<_>>()
                );
                assert_eq!(
                    routine
                        .steps()
                        .iter()
                        .map(|s| (s.start(), s.command().duration))
                        .collect::<Vec<_>>(),
                    expected.iter().map(|r| (r.1, r.2)).collect::<Vec<_>>()
                );
                assert!(routine.unresolved_clips().is_empty());
                assert!(EventRoutine::resolve(&bytes, name, rig.bone_count()).is_err());
                let mut samples = Vec::new();
                for tick in [0., 43., 85., 86., 150., 400.] {
                    let mesh = rig
                        .event_mesh(crate::creature::Motion::Idle, 0., &routine, tick)
                        .unwrap();
                    assert!(mesh
                        .vertices
                        .iter()
                        .flat_map(|v| v.position)
                        .all(f32::is_finite));
                    assert!(mesh
                        .indices
                        .iter()
                        .all(|i| (*i as usize) < mesh.vertices.len()));
                    samples.push(mesh);
                }
                if name == *b"thk1" {
                    assert!(
                        samples[0]
                            .vertices
                            .iter()
                            .zip(&samples[1].vertices)
                            .any(|(a, b)| (glam::Vec3::from(a.position)
                                - glam::Vec3::from(b.position))
                            .length()
                                > 0.001),
                        "actual Lion must visibly change pose"
                    );
                }
            }
        }
    }

    #[test]
    fn event_creature_single_part_uses_its_scheduler_folder_and_rig() {
        let bytes = single_part_fixture();
        let routine = EventRoutine::resolve_creature(&bytes, *b"sck0", 1).unwrap();
        assert_eq!(routine.steps().len(), 1);
        assert_eq!(routine.layers(0).unwrap().len(), 1);
        assert_eq!(routine.layers(0).unwrap()[0].bones[0].bone_index, 0);
        assert_eq!(routine.end(), Some(30));
        assert_eq!(routine.fraction(0, 15.), Some(0.5));
        assert_eq!(routine.fraction(0, 31.), Some(1.));
        assert!(
            EventRoutine::resolve(&bytes, *b"sck0", 1).is_err(),
            "PC path still requires both parts"
        );
        assert!(
            EventRoutine::resolve_creature(&bytes, *b"sck0", 8).is_err(),
            "unrelated larger skeleton rejected"
        );
    }
}
