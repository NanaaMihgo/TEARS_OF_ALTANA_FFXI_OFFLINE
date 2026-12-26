//! The PC bodies' ground sit and riding motions (`body.shows`).
//!
//! Two presentations the original gives a PC body through its animation
//! state rather than its emote table, read from an owned install:
//!
//! - **Sitting on the ground.** The body's movement file holds `sit0` (sit
//!   down: its first clip step once, then the seated loop) and `sit2`
//!   (stand up). The client plays `sit0` when the character's animation
//!   becomes the sitting one and `sit2` when it stops being it.
//! - **Riding.** The body's action bank holds a riding file at ordinal 0
//!   (the fishing file is at ordinal 1): the rider's own `chi` (still),
//!   `wlk`, `run` and `mvb` (the back step) clips, and the routine `coff`
//!   (getting off; a step
//!   whose clip a race's file does not hold is left out). The
//!   clips lift the hip to saddle height themselves, so the rider stands
//!   at the mount's place.
//!
//! - **Synthesis.** The original has no synthesis routine: the body kneels
//!   with the rest-start routine `res0` and stands with the rest-end
//!   routine `res2`, and the crystal effect's work scheduler asks the body
//!   for the crafting clip `ri0` (blended over 30 ticks) 20 ticks after it
//!   starts. [`Show::Craft`] is the engine's joining of the two (ENGINE):
//!   `res0`'s first step, then `ri0` as a held loop; [`Show::Rise`] is
//!   `res2`.
//!
//! - **Using an item.** The body's movement file holds the item start
//!   `cait` (take it out and hold it) and the release `ssit`.
//!   [`Show::UseItem`] joins the two, one after the other (ENGINE).
//!
//! The cache keeps, per race, those routines' clip steps (start, stretch,
//! blends, loops) and parts 0 (legs) and 1 (upper body) of every clip they
//! name. Private: it holds only owned clip records.
use crate::{original_blend, original_cast, original_states};
use formats::{
    ftable::FileTables,
    motion::Motion,
    pc_tables::{self, LookRace, MotionCategory},
};
use std::{io::Read, path::Path};
use world_core::area::fingerprint;

type Result<T> = std::result::Result<T, String>;

pub const FILE_NAME: &str = "body.shows";
/// The riding file's ordinal in the action bank.
pub const RIDING_ORDINAL: u16 = 0;
const MAGIC: &[u8; 8] = b"FFXIBSHW";
const VERSION: u32 = 4;
/// The cache before the item use: still read, for the same reason.
const VERSION_3: u32 = 3;
/// The cache before the back step: still read, so that a build updated
/// without a rebake keeps its riders ([`RaceShows::ride_played`]).
const VERSION_2: u32 = 2;
pub const MAX_BYTES: usize = 64 * 1024 * 1024;
const MAX_FILE: u64 = 4 * 1024 * 1024;
const MAX_STEPS: usize = 8;
const MAX_CLIPS: usize = 32;

fn rules() -> u64 {
    fingerprint(
        b"engine-body-shows-v4:movement-sit0-sit2:action-ordinal0-chi-wlk-run-mvb-coff:craft-res0-first-step-then-ri0-loop-blend30:rise-res2:item-cait-then-ssit-once:parts-0-1:first-match",
    )
}

fn rules_v3() -> u64 {
    fingerprint(
        b"engine-body-shows-v3:movement-sit0-sit2:action-ordinal0-chi-wlk-run-mvb-coff:craft-res0-first-step-then-ri0-loop-blend30:rise-res2:parts-0-1:first-match",
    )
}

fn rules_v2() -> u64 {
    fingerprint(
        b"engine-body-shows-v2:movement-sit0-sit2:action-ordinal0-chi-wlk-run-coff:craft-res0-first-step-then-ri0-loop-blend30:rise-res2:parts-0-1:first-match",
    )
}

/// A routine shown on the body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Show {
    /// `sit0`: sit down, then the seated loop.
    SitDown = 0,
    /// `sit2`: stand up.
    SitUp = 1,
    /// `coff`: get off the mount.
    GetOff = 2,
    /// Kneel (`res0`'s first step), then the crafting clip as a loop.
    Craft = 3,
    /// `res2`: stand up from the kneel.
    Rise = 4,
    /// `cait` then `ssit`: use an item. A cache before version 4 lacks it.
    UseItem = 5,
}
/// The first clip of `ssit`, the release of an item.
const ITEM_RELEASE: [u8; 3] = *b"mi2";
/// The crafting clip the crystal effects ask the body for.
pub const CRAFT_CLIP: [u8; 3] = *b"ri0";
/// Its blend, from the crystal effects' own request.
pub const CRAFT_BLEND: u16 = 30;
/// How long after the crystal effect's work scheduler starts it asks for
/// the crafting clip.
pub const CRAFT_CLIP_DELAY: u16 = 20;
impl Show {
    /// The routines of every cache version; a new one holds [`Self::UseItem`]
    /// besides.
    const BEFORE_ITEMS: usize = 5;
    pub const ALL: [Self; 6] = [
        Self::SitDown,
        Self::SitUp,
        Self::GetOff,
        Self::Craft,
        Self::Rise,
        Self::UseItem,
    ];
    pub fn routine(self) -> [u8; 4] {
        match self {
            Self::SitDown => *b"sit0",
            Self::SitUp => *b"sit2",
            Self::GetOff => *b"coff",
            Self::Craft => *b"res0",
            Self::Rise => *b"res2",
            Self::UseItem => *b"cait",
        }
    }
    /// A routine that plays once and returns the body to its stance.
    pub fn ends(self) -> bool {
        !matches!(self, Self::SitDown | Self::Craft)
    }
}

/// The rider's own locomotion clips. The rider's mount (the install's
/// rider's chocobo) holds clips of the same names, part 0 only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ride {
    Still = 0,
    Walk = 1,
    Run = 2,
    /// The back step, as the movement files' `mvb` is on foot.
    Back = 3,
}
impl Ride {
    pub const ALL: [Self; 4] = [Self::Still, Self::Walk, Self::Run, Self::Back];
    pub fn family(self) -> [u8; 3] {
        match self {
            Self::Still => *b"chi",
            Self::Walk => *b"wlk",
            Self::Run => *b"run",
            Self::Back => *b"mvb",
        }
    }
}

/// One race's routines and clips.
#[derive(Clone, Debug, PartialEq)]
pub struct RaceShows {
    pub race: u8,
    /// In [`Show::ALL`] order.
    routines: Vec<original_states::Routine>,
    /// Parts 0 and 1 of every family the routines and [`Ride`] name,
    /// sorted by tag. The movement file's and the riding file's clips are
    /// kept apart (both hold `wlk` and `run`).
    sit_clips: Vec<Motion>,
    ride_clips: Vec<Motion>,
}
impl RaceShows {
    pub fn routine(&self, show: Show) -> &original_states::Routine {
        &self.routines[show as usize]
    }
    /// Whether the cache holds a routine.
    pub fn has(&self, show: Show) -> bool {
        (show as usize) < self.routines.len()
    }
    /// The ticks into [`Show::UseItem`] at which the item is released.
    pub fn item_release(&self) -> Option<u16> {
        self.routines
            .get(Show::UseItem as usize)?
            .steps()
            .iter()
            .find(|s| s.family() == ITEM_RELEASE)
            .map(|s| s.start())
    }
    fn clips(&self, show: Show) -> &[Motion] {
        match show {
            Show::SitDown | Show::SitUp | Show::Craft | Show::Rise | Show::UseItem => {
                &self.sit_clips
            }
            Show::GetOff => &self.ride_clips,
        }
    }
    fn pair(clips: &[Motion], family: [u8; 3]) -> Option<[&Motion; 2]> {
        let part = |p: u8| {
            clips
                .iter()
                .find(|c| c.tag == [family[0], family[1], family[2], p])
        };
        Some([part(b'0')?, part(b'1')?])
    }
    /// Parts 0 and 1 of a routine step's family.
    pub fn parts(&self, show: Show, family: [u8; 3]) -> Option<[&Motion; 2]> {
        Self::pair(self.clips(show), family)
    }
    /// Parts 0 and 1 of the rider's clip.
    pub fn ride(&self, ride: Ride) -> Option<[&Motion; 2]> {
        Self::pair(&self.ride_clips, ride.family())
    }
    /// The clip played for the rider's clip: the clip itself, or for the
    /// back step of a version-2 cache (which has none) the walk.
    pub fn ride_played(&self, ride: Ride) -> Option<(Ride, [&Motion; 2])> {
        match self.ride(ride) {
            Some(clips) => Some((ride, clips)),
            None if ride == Ride::Back => Some((Ride::Walk, self.ride(Ride::Walk)?)),
            None => None,
        }
    }
    /// Whether every clip fits a skeleton of `bones` bones.
    pub fn fits(&self, bones: usize) -> bool {
        self.sit_clips
            .iter()
            .chain(&self.ride_clips)
            .all(|c| c.bones.iter().all(|b| (b.bone_index as usize) < bones))
    }
    fn validate(&self) -> Result<()> {
        if LookRace::ALL.iter().all(|r| *r as u8 != self.race)
            || !(Show::BEFORE_ITEMS..=Show::ALL.len()).contains(&self.routines.len())
            || self.sit_clips.len() > MAX_CLIPS
            || self.ride_clips.len() > MAX_CLIPS
        {
            return Err("Invalid body shows race".into());
        }
        for clips in [&self.sit_clips, &self.ride_clips] {
            if clips.windows(2).any(|p| p[0].tag >= p[1].tag)
                || clips.iter().any(|c| {
                    !matches!(c.tag[3], b'0' | b'1')
                        || c.frame_count < 2
                        || !c.timing.is_finite()
                        || c.timing <= 0.
                })
            {
                return Err("Invalid body show clips".into());
            }
        }
        for show in Show::ALL.into_iter().filter(|s| self.has(*s)) {
            let r = self.routine(show);
            if r.steps().is_empty()
                || r.steps().len() > MAX_STEPS
                || r.steps()[0].start() != 0
                || r.steps().windows(2).any(|p| p[0].start() >= p[1].start())
                || r.steps().iter().any(|s| s.duration() == 0)
                || r.steps()
                    .iter()
                    .any(|s| self.parts(show, s.family()).is_none())
            {
                return Err("Invalid body show routine".into());
            }
            let last = r.steps()[r.steps().len() - 1];
            // A routine that ends has a last step that ends; the sit's
            // last step is its seated loop.
            if show.ends() != (last.loops() != 0) {
                return Err("Invalid body show routine end".into());
            }
        }
        // The back step is required of a new cache only (`BodyShows::decode`).
        if Ride::ALL
            .iter()
            .any(|r| *r != Ride::Back && self.ride(*r).is_none())
        {
            return Err("Body shows lack a riding clip".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BodyShows {
    /// Sorted by race.
    pub races: Vec<RaceShows>,
}
impl BodyShows {
    pub fn race(&self, race: LookRace) -> Option<&RaceShows> {
        self.races.iter().find(|r| r.race == race as u8)
    }
    pub fn validate(&self) -> Result<()> {
        if self.races.windows(2).any(|p| p[0].race >= p[1].race) {
            return Err("Body shows are not sorted by race".into());
        }
        self.races.iter().try_for_each(RaceShows::validate)
    }
    pub fn encode(&self) -> Result<Vec<u8>> {
        if self.races.iter().any(|r| r.ride(Ride::Back).is_none()) {
            return Err("Body shows lack the back step".into());
        }
        if self.races.iter().any(|r| !r.has(Show::UseItem)) {
            return Err("Body shows lack the item use".into());
        }
        self.encode_as(VERSION, rules())
    }
    fn encode_as(&self, version: u32, rules: u64) -> Result<Vec<u8>> {
        self.validate()?;
        let mut w = original_cast::W(Vec::new());
        w.0.extend(MAGIC);
        w.u32(version);
        w.0.extend(rules.to_le_bytes());
        w.u32(self.races.len() as u32);
        for r in &self.races {
            w.u8(r.race);
            for routine in &r.routines {
                w.u32(routine.steps().len() as u32);
                for s in routine.steps() {
                    w.0.extend(s.family());
                    for v in [s.start(), s.duration(), s.blend_in(), s.blend_out()] {
                        w.u16(v);
                    }
                    w.u8(s.loops());
                }
                w.u16(routine.length());
            }
            for clips in [&r.sit_clips, &r.ride_clips] {
                w.u32(clips.len() as u32);
                for c in clips {
                    w.clip(c);
                }
            }
        }
        let sum = fingerprint(&w.0);
        w.0.extend(sum.to_le_bytes());
        if w.0.len() > MAX_BYTES {
            return Err("Body shows cache exceeds its bound".into());
        }
        Ok(w.0)
    }
    pub fn decode(b: &[u8]) -> Result<Self> {
        let bad = || "Invalid body shows cache header/rules/checksum.".to_string();
        if b.len() > MAX_BYTES || b.len() < 32 {
            return Err(bad());
        }
        let (body, sum) = b.split_at(b.len() - 8);
        if fingerprint(body).to_le_bytes() != sum {
            return Err(bad());
        }
        let mut r = original_cast::R(body, 0);
        if r.take(8)? != MAGIC {
            return Err(bad());
        }
        let version = r.u32()?;
        let expected = match version {
            VERSION => rules(),
            VERSION_3 => rules_v3(),
            VERSION_2 => rules_v2(),
            _ => return Err(bad()),
        };
        if r.take(8)? != expected.to_le_bytes() {
            return Err(bad());
        }
        let n = r.count(LookRace::ALL.len() as u32)?;
        let mut races = Vec::with_capacity(n);
        for _ in 0..n {
            let race = r.u8()?;
            let mut routines = Vec::with_capacity(Show::ALL.len());
            let held = if version == VERSION {
                Show::ALL.len()
            } else {
                Show::BEFORE_ITEMS
            };
            for _ in 0..held {
                let count = r.count(MAX_STEPS as u32)?;
                let mut steps = Vec::with_capacity(count);
                for _ in 0..count {
                    steps.push(original_states::Step {
                        family: r.take(3)?.try_into().unwrap(),
                        start: r.u16()?,
                        duration: r.u16()?,
                        blend_in: r.u16()?,
                        blend_out: r.u16()?,
                        loops: r.u8()?,
                    });
                }
                routines.push(original_states::Routine {
                    steps,
                    length: r.u16()?,
                });
            }
            let mut clips = || -> Result<Vec<Motion>> {
                let count = r.count(MAX_CLIPS as u32)?;
                (0..count).map(|_| r.clip()).collect()
            };
            let sit_clips = clips()?;
            let ride_clips = clips()?;
            races.push(RaceShows {
                race,
                routines,
                sit_clips,
                ride_clips,
            });
        }
        if r.1 != body.len() {
            return Err(bad());
        }
        let out = Self { races };
        out.validate().map_err(|_| bad())?;
        if version != VERSION_2 && out.races.iter().any(|r| r.ride(Ride::Back).is_none()) {
            return Err(bad());
        }
        Ok(out)
    }
}

pub fn read(path: &Path) -> Result<BodyShows> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    BodyShows::decode(&bytes)
}

pub fn write(path: &Path, shows: &BodyShows) -> Result<()> {
    crate::area::write_payload(path, &shows.encode()?)
}

fn read_owned(root: &Path, files: &FileTables, id: u32) -> Result<Vec<u8>> {
    let path = files
        .resolve(id as usize)
        .ok_or_else(|| format!("file {id} is not in the install"))?
        .relative_path();
    let mut bytes = Vec::new();
    std::fs::File::open(root.join(&path))
        .map_err(|e| format!("{path}: {e}"))?
        .take(MAX_FILE + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_FILE {
        return Err(format!("{path} exceeds its size bound"));
    }
    Ok(bytes)
}

/// A file's named routine (the first of its copies, which must agree).
fn routine(bytes: &[u8], name: [u8; 4]) -> Result<original_states::Routine> {
    let records = formats::rom::walk_chunks(bytes).map_err(|e| e.to_string())?;
    let programs =
        formats::effect::collect_type7_programs(bytes, &records).map_err(|e| e.to_string())?;
    let mut found = programs
        .iter()
        .filter(|(_, n, _)| *n == name)
        .map(|(_, _, p)| original_states::parse(p));
    let first = found
        .next()
        .ok_or_else(|| format!("no routine {}", String::from_utf8_lossy(&name)))??;
    for other in found {
        if other? != first {
            return Err(format!(
                "copies of {} differ",
                String::from_utf8_lossy(&name)
            ));
        }
    }
    Ok(first)
}

/// Parts 0 and 1 of `families` among a file's clips, sorted by tag.
fn clips_of(bytes: &[u8], families: &[[u8; 3]]) -> Result<Vec<Motion>> {
    let all = formats::motion::collect(bytes).map_err(|e| e.to_string())?;
    let mut out: Vec<Motion> = Vec::new();
    for family in families {
        for part in *b"01" {
            let tag = [family[0], family[1], family[2], part];
            if out.iter().any(|c| c.tag == tag) {
                continue;
            }
            let clip = all
                .iter()
                .find(|c| c.tag == tag)
                .ok_or_else(|| format!("no clip {}", String::from_utf8_lossy(&tag)))?;
            out.push(Motion {
                record_offset: 0,
                header_word: 0,
                ..clip.clone()
            });
        }
    }
    out.sort_by_key(|c| c.tag);
    Ok(out)
}

/// The crafting routine of a movement file: the kneel of `res0` (its first
/// step, once), then the crafting clip as a held loop at its own rate.
fn craft(moves: &[u8]) -> Result<original_states::Routine> {
    let kneel = routine(moves, Show::Craft.routine())?;
    let first = *kneel.steps().first().ok_or("res0 has no clip step")?;
    if first.start() != 0 || first.loops() != 1 {
        return Err("res0 does not start with a clip played once".into());
    }
    let clip = clips_of(moves, &[CRAFT_CLIP])?;
    let cycle = original_blend::cycle_ticks(&clip[0]).round();
    if !(1. ..=f32::from(u16::MAX)).contains(&cycle) {
        return Err("the crafting clip has no usable length".into());
    }
    let at = first.duration();
    let cycle = cycle as u16;
    Ok(original_states::Routine {
        steps: vec![
            first,
            original_states::Step {
                family: CRAFT_CLIP,
                start: at,
                duration: cycle,
                blend_in: CRAFT_BLEND,
                blend_out: CRAFT_BLEND,
                loops: 0,
            },
        ],
        length: at.saturating_add(cycle),
    })
}

/// The item use of a movement file: `cait`, then `ssit`, each clip once.
fn use_item(moves: &[u8]) -> Result<original_states::Routine> {
    let mut steps = Vec::new();
    let mut at = 0u16;
    for name in [Show::UseItem.routine(), *b"ssit"] {
        let part = routine(moves, name)?;
        for s in part.steps() {
            steps.push(original_states::Step {
                start: at.saturating_add(s.start()),
                loops: 1,
                ..*s
            });
        }
        at = steps
            .last()
            .map_or(at, |s| s.start.saturating_add(s.duration));
    }
    Ok(original_states::Routine { steps, length: at })
}

/// Bake every race's ground sit and riding motions. A race whose files
/// lack them is reported and left out.
pub fn bake(root: &Path) -> Result<(BodyShows, Vec<String>)> {
    let mut dll = Vec::new();
    std::fs::File::open(root.join("FFXiMain.dll"))
        .map_err(|e| format!("FFXiMain.dll: {e}"))?
        .take(64 << 20)
        .read_to_end(&mut dll)
        .map_err(|e| e.to_string())?;
    let movement =
        pc_tables::motion_table(&dll, MotionCategory::Movement).map_err(|e| e.to_string())?;
    let action = pc_tables::motion_bank(&dll, MotionCategory::Action).map_err(|e| e.to_string())?;
    let files = FileTables::open(root).map_err(|e| e.to_string())?;
    let mut out = BodyShows::default();
    let mut left_out = Vec::new();
    for race in LookRace::ALL {
        let one = || -> Result<RaceShows> {
            let moves = read_owned(root, &files, u32::from(movement.bases[race as usize - 1]))?;
            let riding = read_owned(
                root,
                &files,
                u32::from(
                    action
                        .resources(race, RIDING_ORDINAL)
                        .map_err(|e| e.to_string())?[0],
                ),
            )?;
            // A step whose clip the file does not hold is not played (the
            // Tarutaru riding files lack the second getting-off clip).
            let held = |bytes: &[u8], r: original_states::Routine| -> Result<_> {
                let all = formats::motion::collect(bytes).map_err(|e| e.to_string())?;
                let steps: Vec<_> = r
                    .steps()
                    .iter()
                    .copied()
                    .filter(|s| {
                        b"01".iter().all(|p| {
                            let f = s.family();
                            all.iter().any(|c| c.tag == [f[0], f[1], f[2], *p])
                        })
                    })
                    .collect();
                Ok(original_states::Routine {
                    steps,
                    length: r.length(),
                })
            };
            let routines = vec![
                held(&moves, routine(&moves, Show::SitDown.routine())?)?,
                held(&moves, routine(&moves, Show::SitUp.routine())?)?,
                held(&riding, routine(&riding, Show::GetOff.routine())?)?,
                craft(&moves)?,
                held(&moves, routine(&moves, Show::Rise.routine())?)?,
                use_item(&moves)?,
            ];
            let families = |r: &original_states::Routine| -> Vec<[u8; 3]> {
                r.steps().iter().map(|s| s.family()).collect()
            };
            let mut sit = families(&routines[0]);
            sit.extend(families(&routines[1]));
            sit.extend(families(&routines[3]));
            sit.extend(families(&routines[4]));
            sit.extend(families(&routines[5]));
            let mut ride: Vec<[u8; 3]> = Ride::ALL.iter().map(|r| r.family()).collect();
            ride.extend(families(&routines[2]));
            let shows = RaceShows {
                race: race as u8,
                sit_clips: clips_of(&moves, &sit)?,
                ride_clips: clips_of(&riding, &ride)?,
                routines,
            };
            shows.validate()?;
            Ok(shows)
        };
        match one() {
            Ok(r) => out.races.push(r),
            Err(why) => left_out.push(format!("{race:?}: {why}")),
        }
    }
    out.validate()?;
    Ok((out, left_out))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Owned contract: on any install every race bakes the rider's still,
    /// walking, running and back-step clips (legs and upper body, each
    /// lifting the hips to the saddle), getting off, and the synthesis
    /// kneel and stand.
    #[test]
    fn every_race_rides_and_crafts_on_any_install() {
        let Some(root) = owned_tests::install() else {
            return;
        };
        let (shows, left_out) = bake(Path::new(&root)).unwrap();
        assert!(left_out.is_empty(), "{left_out:?}");
        assert_eq!(shows.races.len(), LookRace::ALL.len());
        for r in &shows.races {
            for ride in Ride::ALL {
                let [legs, upper] = r
                    .ride(ride)
                    .unwrap_or_else(|| panic!("{} {ride:?}", r.race));
                assert!(legs.frame_count >= 2 && upper.frame_count >= 2);
                // The riding clips seat the rider: a root bone (the
                // first, second or third, by race) is lifted well above
                // where it is on foot (source space, Y down).
                let lift = legs
                    .bones
                    .iter()
                    .filter(|b| b.bone_index <= 2)
                    .map(|b| {
                        let t = &b.translation[1];
                        -t.samples.first().copied().unwrap_or(t.constant)
                    })
                    .fold(0f32, f32::max);
                assert!(lift > 0.3, "{} {ride:?}: {lift}", r.race);
            }
            assert!(!r.routine(Show::GetOff).steps().is_empty());
            assert!(!r.routine(Show::Craft).steps().is_empty());
            assert!(!r.routine(Show::Rise).steps().is_empty());
            // An item is taken out, held, and released: four clips, once each.
            let item = r.routine(Show::UseItem);
            assert_eq!(item.steps().len(), 4);
            let release = r.item_release().unwrap();
            assert!(release > 60 && release < item.length(), "{release}");
        }
    }

    /// Owned contract: a version-2 cache (before the back step) still
    /// loads, and its riders step back on the walk; a version-3 cache
    /// without the back step is refused.
    #[test]
    fn a_version_2_cache_still_rides() {
        let Some(root) = owned_tests::install() else {
            return;
        };
        let (mut shows, _) = bake(Path::new(&root)).unwrap();
        for r in &mut shows.races {
            r.ride_clips.retain(|c| c.tag[..3] != *b"mvb");
            r.routines.truncate(Show::BEFORE_ITEMS);
        }
        assert!(shows.encode().is_err());
        let old = shows.encode_as(VERSION_2, rules_v2()).unwrap();
        let read = BodyShows::decode(&old).unwrap();
        assert_eq!(read.races.len(), LookRace::ALL.len());
        for r in &read.races {
            assert!(r.ride(Ride::Back).is_none());
            for ride in [Ride::Still, Ride::Walk, Ride::Run] {
                assert_eq!(r.ride_played(ride).map(|(p, _)| p), Some(ride));
            }
            let (played, [legs, _]) = r.ride_played(Ride::Back).unwrap();
            assert_eq!(played, Ride::Walk);
            assert_eq!(legs.tag, *b"wlk0");
        }
        // The same clips under the new version are refused, as are the
        // old rules under it.
        let bad = shows.encode_as(VERSION, rules()).unwrap();
        assert!(BodyShows::decode(&bad).is_err());
        let mixed = shows.encode_as(VERSION_2, rules()).unwrap();
        assert!(BodyShows::decode(&mixed).is_err());
    }

    /// Owned data: every race has its sit and riding motions; prints the
    /// routine shapes the host's windows are taken from.
    #[test]
    fn the_owned_bodies_hold_their_sit_and_riding_motions() {
        let Ok(root) = owned_tests::reference_var() else {
            return;
        };
        let (shows, left_out) = bake(Path::new(&root)).unwrap();
        assert!(left_out.is_empty(), "{left_out:?}");
        assert_eq!(shows.races.len(), LookRace::ALL.len());
        for r in &shows.races {
            for show in Show::ALL {
                let routine = r.routine(show);
                eprintln!(
                    "race {} {:?}: length {} steps {:?}",
                    r.race,
                    show,
                    routine.length(),
                    routine
                        .steps()
                        .iter()
                        .map(|s| (
                            String::from_utf8_lossy(&s.family()).into_owned(),
                            s.start(),
                            s.duration(),
                            s.blend_in(),
                            s.blend_out(),
                            s.loops()
                        ))
                        .collect::<Vec<_>>()
                );
            }
            // Sit down: a clip once, then the seated loop.
            let down = r.routine(Show::SitDown).steps();
            assert!(down.len() == 2 && down[0].loops() == 1 && down[1].loops() == 0);
            assert!(r.ride(Ride::Still).is_some());
            // Craft: the kneel once, then the crafting loop; then a stand.
            let craft = r.routine(Show::Craft).steps();
            assert!(craft.len() == 2 && craft[0].loops() == 1 && craft[1].loops() == 0);
            assert_eq!(craft[1].family(), CRAFT_CLIP);
            assert_eq!(craft[1].start(), craft[0].duration());
            assert!(r.routine(Show::Rise).steps().iter().all(|s| s.loops() == 1));
        }
        let bytes = shows.encode().unwrap();
        assert_eq!(BodyShows::decode(&bytes).unwrap(), shows);
        let mut bad = bytes.clone();
        *bad.last_mut().unwrap() ^= 1;
        assert!(BodyShows::decode(&bad).is_err());
    }
}
