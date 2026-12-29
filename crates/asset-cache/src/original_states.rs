//! Stage S3o: the original rest, death and casting routines and the hit
//! reactions of the original-clip bodies (SPEC-motion-blend §1.3–§1.6,
//! §2.3; SPEC-presentation-3 §1.6; SPEC-pc-bodies §4.3).
//!
//! - Every routine is read from the body's own movement file (`MOVE`): rest
//!   `res0` (`rx0?` once, then the `rx1?` loop) and `res2` (`rx2?`), death
//!   `dead` (`ded?`, then the `cor?` corpse loop), the generic cast start
//!   `cast` (`mb0?`) and the release `ssbk` (`mb1?`, then `mb2?`). Each op
//!   0x05 command keeps its start (the cumulative delays), stretch D,
//!   blend-in (word 6), loop count and blend-out (word 7) (§2.1); both
//!   parts (`xxx0` legs, `xxx1` upper body and weapon bones) play.
//! - Which `ca??` start and which `sh??` finish a spell plays is chosen by
//!   the server's action packet (start) and by the spell's effect file
//!   (finish); the specs give no spell → family table. Every cast plays the
//!   generic `cast` routine and the release of its own clip family
//!   (`mb0?` → `ssbk`, which `shbk` runs one tick after the finish).
//! - Hit reactions are overlay poses (§1.5): the damage routine `damg`
//!   (op 0x21) and the guard/parry routines `gurd`/`pary` (op 0x5a) give
//!   loops, blend-in and blend-out; the 2-frame all-bone pose clips are
//!   `dfi6`/`dbi6` (front/back) and `gdi6` from movement + 3 (waist bank
//!   k = 0, loaded even when body byte 9 is 0), and while engaged the battle
//!   bank's own part-2 companion (`dfi6`/`dbi6`/`gdi6`/`pyi6`, cached per
//!   bank by `original_armory`).
//!
//! Not modelled: ops 0x1f/0x07/0x2e/0x78 of these routines, the `hwmg`
//! effect launch, the reaction strength (a server value; the routines'
//! base amplitude 1.0 is used) and the attacker counter beyond the
//! viewer's own swing window.
use crate::{
    original_action, original_blend, original_ranged, pc_geometry,
    rig_probe::{self, SourceFile},
};
use formats::{motion::Motion, pc_tables::LookRace};
use std::{collections::BTreeMap, path::Path};

type Result<T> = std::result::Result<T, String>;

/// Overlay pose clips of movement + 3 (sorted).
pub(crate) const OVERLAY_TAGS: [[u8; 4]; 3] = [*b"dbi6", *b"dfi6", *b"gdi6"];
/// Overlay pose clips of a battle bank's part-2 companion (sorted).
pub(crate) const BANK_OVERLAY_TAGS: [[u8; 4]; 4] = [*b"dbi6", *b"dfi6", *b"gdi6", *b"pyi6"];

/// The overlay tags a bank may cache: none before S3o; afterwards the
/// damage and guard poses, plus parry when the bank holds it.
pub(crate) fn bank_overlays_valid(tags: &[[u8; 4]], staged: bool) -> bool {
    if !staged {
        return tags.is_empty();
    }
    tags == &BANK_OVERLAY_TAGS[..] || tags == &BANK_OVERLAY_TAGS[..3]
}

/// Pinned movement + 3 (waist bank k = 0) file of every original-clip and
/// presented body.
const OVERLAY_SOURCES: [(LookRace, SourceFile); 8] = {
    const TARU: SourceFile = SourceFile {
        path: "ROM/46/96.DAT",
        bytes: 278768,
        sha256: "a8a7921e09f36f7ff82532d7a80e063a93cb5a82f703e16bbe9b12da640a37d9",
    };
    [
        (
            LookRace::HumeMale,
            SourceFile {
                path: "ROM/27/85.DAT",
                bytes: 277088,
                sha256: "3b2a34d19d06a2f3ee9890938052528ff679f8af3c7565365575e8c49ba1a8b2",
            },
        ),
        (
            LookRace::HumeFemale,
            SourceFile {
                path: "ROM/32/61.DAT",
                bytes: 187408,
                sha256: "e48680fa3032f8953d208ee072bacf2330f94b15ac46809736d24c73b28b8ebd",
            },
        ),
        (
            LookRace::ElvaanMale,
            SourceFile {
                path: "ROM/37/34.DAT",
                bytes: 360576,
                sha256: "7d35772727e6dd73ef5dde5de38fd4f930b10192d05f60d6a5f0f1525235ed09",
            },
        ),
        (
            LookRace::ElvaanFemale,
            SourceFile {
                path: "ROM/42/7.DAT",
                bytes: 414592,
                sha256: "d04c2b7b20a15806eb2c0f2443c461cedba54a2df58a2650522451b8ecb0172a",
            },
        ),
        (LookRace::TarutaruMale, TARU),
        (LookRace::TarutaruFemale, TARU),
        (
            LookRace::Mithra,
            SourceFile {
                path: "ROM/51/92.DAT",
                bytes: 298688,
                sha256: "71e7cf14d6dd1fdc43083d581bcf9ea77db93260744b9bd7dfb5470a09db5f98",
            },
        ),
        (
            LookRace::Galka,
            SourceFile {
                path: "ROM/56/62.DAT",
                bytes: 287680,
                sha256: "c26ad7f5d4d596e9ba7441ae2ea25105002f9dfcb2bba1c3941e2cf9b645ea5f",
            },
        ),
    ]
};

/// A body-state routine of the movement file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// `res0`: sit down into rest, then the rest loop.
    RestStart,
    /// `res2`: stand up from rest.
    RestEnd,
    /// `dead`: fall, then the corpse loop.
    Death,
    /// `cast`: the generic cast start loop.
    Cast,
    /// `ssbk`: the release of the cast's clip family.
    Release,
}
impl Act {
    pub const ALL: [Self; 5] = [
        Self::RestStart,
        Self::RestEnd,
        Self::Death,
        Self::Cast,
        Self::Release,
    ];
    fn index(self) -> usize {
        self as usize
    }
    /// The routine name in the movement file.
    pub fn routine(self) -> [u8; 4] {
        match self {
            Self::RestStart => *b"res0",
            Self::RestEnd => *b"res2",
            Self::Death => *b"dead",
            Self::Cast => *b"cast",
            Self::Release => *b"ssbk",
        }
    }
    /// One-shots end at their nominal length; the others hold or loop
    /// until the world changes state.
    pub fn ends(self) -> bool {
        matches!(self, Self::RestEnd | Self::Release)
    }
}

/// One op 0x05 clip command of a routine (ticks).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub(crate) family: [u8; 3],
    pub(crate) start: u16,
    pub(crate) duration: u16,
    pub(crate) blend_in: u16,
    pub(crate) blend_out: u16,
    /// 0 = forever.
    pub(crate) loops: u8,
}
impl Step {
    pub fn family(&self) -> [u8; 3] {
        self.family
    }
    pub fn start(&self) -> u16 {
        self.start
    }
    pub fn duration(&self) -> u16 {
        self.duration
    }
    pub fn blend_in(&self) -> u16 {
        self.blend_in
    }
    pub fn blend_out(&self) -> u16 {
        self.blend_out
    }
    pub fn loops(&self) -> u8 {
        self.loops
    }
}

/// The clip steps of one routine and its nominal length (header +0x1c).
#[derive(Clone, Debug, PartialEq)]
pub struct Routine {
    pub(crate) steps: Vec<Step>,
    pub(crate) length: u16,
}
impl Routine {
    pub fn steps(&self) -> &[Step] {
        &self.steps
    }
    pub fn length(&self) -> u16 {
        self.length
    }
}

/// A hit reaction (SPEC-motion-blend §2.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reaction {
    Damage,
    Guard,
    Parry,
}
impl Reaction {
    pub const ALL: [Self; 3] = [Self::Damage, Self::Guard, Self::Parry];
    fn index(self) -> usize {
        self as usize
    }
    fn routine(self) -> [u8; 4] {
        match self {
            Self::Damage => *b"damg",
            Self::Guard => *b"gurd",
            Self::Parry => *b"pary",
        }
    }
    /// The overlay pose clip: front/back damage, guard, parry.
    pub fn overlay(self, front: bool) -> [u8; 4] {
        match self {
            Self::Damage if front => *b"dfi6",
            Self::Damage => *b"dbi6",
            Self::Guard => *b"gdi6",
            Self::Parry => *b"pyi6",
        }
    }
}

/// The command words of a reaction routine: amplitude base, loops,
/// blend-in and blend-out (ticks).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReactionCommand {
    pub(crate) amplitude: f32,
    pub(crate) loops: u8,
    pub(crate) blend_in: u16,
    pub(crate) blend_out: u16,
}
impl ReactionCommand {
    pub fn amplitude(&self) -> f32 {
        self.amplitude
    }
    pub fn loops(&self) -> u8 {
        self.loops
    }
    pub fn blend_in(&self) -> u16 {
        self.blend_in
    }
    pub fn blend_out(&self) -> u16 {
        self.blend_out
    }
}

/// The body-state routines, reactions and their clips of one body.
#[derive(Clone, Debug, PartialEq)]
pub struct States {
    /// In [`Act::ALL`] order.
    pub(crate) routines: Vec<Routine>,
    /// In [`Reaction::ALL`] order.
    pub(crate) reactions: Vec<ReactionCommand>,
    /// Parts 0 and 1 of every step family, sorted by tag.
    pub(crate) clips: Vec<Motion>,
    /// [`OVERLAY_TAGS`] of movement + 3.
    pub(crate) overlays: Vec<Motion>,
}

impl States {
    pub fn routine(&self, act: Act) -> &Routine {
        &self.routines[act.index()]
    }
    pub fn reaction(&self, reaction: Reaction) -> ReactionCommand {
        self.reactions[reaction.index()]
    }
    pub(crate) fn clip(&self, tag: [u8; 4]) -> Option<&Motion> {
        self.clips.iter().find(|c| c.tag == tag)
    }
    pub(crate) fn overlay(&self, tag: [u8; 4]) -> Option<&Motion> {
        self.overlays.iter().find(|c| c.tag == tag)
    }
    /// The step playing at `ticks` (the first before its start) and its
    /// index.
    pub fn step_at(&self, act: Act, ticks: f32) -> (usize, Step) {
        let steps = &self.routine(act).steps;
        let index = steps
            .iter()
            .rposition(|s| f32::from(s.start) <= ticks)
            .unwrap_or(0);
        (index, steps[index])
    }
    /// Whether a one-shot routine has reached its nominal end.
    pub fn finished(&self, act: Act, ticks: f32) -> bool {
        act.ends() && ticks >= f32::from(self.routine(act).length)
    }
    /// The playing step at `ticks` and the fraction of its clip cycle:
    /// each cycle spans D ticks (op 0x05 stretch); a finite loop count
    /// holds the last frame once played (parts 0-2, §1.4); loop count 0
    /// wraps.
    /// A retiring layer keeps sampling its own `step` past its end.
    pub(crate) fn sample(&self, act: Act, step: usize, ticks: f32) -> Option<(Step, f32)> {
        if !ticks.is_finite() || ticks < 0. {
            return None;
        }
        let step = *self.routine(act).steps.get(step)?;
        let duration = f32::from(step.duration);
        let local = (ticks - f32::from(step.start)).max(0.);
        let fraction = if step.loops != 0 && local >= f32::from(step.loops) * duration {
            1.
        } else {
            local.rem_euclid(duration) / duration
        };
        Some((step, fraction))
    }
    /// The overlay weight of a reaction `ticks` after it started: rising
    /// linearly over its blend-in, held while its clip plays its loops (one
    /// cycle each), then fading linearly over its blend-out (§1.4, parts
    /// 3-6). `None` once faded out.
    pub fn reaction_weight(&self, reaction: Reaction, ticks: f32) -> Option<f32> {
        if !ticks.is_finite() || ticks < 0. {
            return None;
        }
        let command = self.reaction(reaction);
        let lead = self.overlay(reaction.overlay(true)).or_else(|| {
            // Parry has no movement + 3 clip; its clip has the same frames
            // and timing as the others (owned data).
            self.overlays.first()
        })?;
        let hold = f32::from(command.loops.max(1)) * original_blend::cycle_ticks(lead);
        let fade = original_blend::ticks(command.blend_out);
        if ticks >= hold + fade {
            return None;
        }
        let rise = (ticks / original_blend::ticks(command.blend_in)).clamp(0., 1.);
        let fall = 1. - ((ticks - hold) / fade).clamp(0., 1.);
        Some(rise * fall)
    }
    pub(crate) fn validate(&self, bones: usize) -> Result<()> {
        if self.routines.len() != Act::ALL.len() || self.reactions.len() != Reaction::ALL.len() {
            return Err("Invalid original state routines".into());
        }
        let mut expected: Vec<[u8; 4]> = self
            .routines
            .iter()
            .flat_map(|r| &r.steps)
            .flat_map(|s| b"01".map(|p| [s.family[0], s.family[1], s.family[2], p]))
            .collect();
        expected.sort_unstable();
        expected.dedup();
        let tags: Vec<_> = self.clips.iter().map(|c| c.tag).collect();
        let overlays: Vec<_> = self.overlays.iter().map(|c| c.tag).collect();
        if tags != expected || overlays != OVERLAY_TAGS {
            return Err("Invalid original state clips".into());
        }
        for routine in &self.routines {
            if routine.steps.is_empty()
                || routine.steps[0].start != 0
                || routine.steps.windows(2).any(|p| p[0].start >= p[1].start)
                || routine.steps.iter().any(|s| s.duration == 0)
            {
                return Err("Invalid original state routine timing".into());
            }
        }
        for act in [Act::RestEnd, Act::Release] {
            let routine = self.routine(act);
            let last = routine.steps[routine.steps.len() - 1];
            if last.loops == 0
                || u32::from(last.start) + u32::from(last.duration) * u32::from(last.loops)
                    > u32::from(routine.length)
            {
                return Err("Invalid original one-shot routine length".into());
            }
        }
        for r in &self.reactions {
            if !r.amplitude.is_finite() || !(0. ..=1.).contains(&r.amplitude) || r.loops == 0 {
                return Err("Invalid original reaction".into());
            }
        }
        for clip in self.clips.iter().chain(&self.overlays) {
            crate::original_armory::valid_clip(clip, bones)?;
        }
        for clip in &self.overlays {
            if clip.frame_count != self.overlays[0].frame_count
                || clip.timing.to_bits() != self.overlays[0].timing.to_bits()
            {
                return Err("Original overlay timing mismatch".into());
            }
        }
        Ok(())
    }
}

/// The op 0x05 steps and nominal length of one routine.
pub(crate) fn parse(program: &formats::effect::Type7Program<'_>) -> Result<Routine> {
    if [0, 2]
        .into_iter()
        .any(|i| program.sections[i].commands.iter().any(|c| c.opcode() == 5))
    {
        return Err("Unexpected original state command section".into());
    }
    let length = u32::from_le_bytes(
        program
            .header
            .get(0x1c..0x20)
            .ok_or("Truncated original state routine")?
            .try_into()
            .unwrap(),
    );
    let length = u16::try_from(length).map_err(|_| "Original state routine too long")?;
    let mut time = 0u32;
    let mut steps = Vec::new();
    for command in &program.sections[1].commands {
        if command.opcode() == 5 {
            let family: [u8; 3] = command
                .data
                .get(4..7)
                .ok_or("Truncated original state clip")?
                .try_into()
                .unwrap();
            let data = original_action::play_clip(command, family)?;
            if original_blend::Command::half_mode(&data) != 0 || data[26] & 0x80 != 0 {
                return Err("Unverified original state clip mode".into());
            }
            let c = original_blend::Command::from_data(&data);
            steps.push(Step {
                family,
                start: u16::try_from(time).map_err(|_| "Original state time overflow")?,
                duration: c.duration,
                blend_in: c.blend_in,
                blend_out: c.blend_out,
                loops: original_blend::Command::loops(&data),
            });
        }
        if let Some(delay) = command.data.get(..2) {
            time += u32::from(u16::from_le_bytes([delay[0], delay[1]]));
        }
    }
    Ok(Routine { steps, length })
}

/// A float command word that must hold a whole number of ticks.
fn whole(bytes: &[u8]) -> Result<u16> {
    let v = f32::from_le_bytes(bytes.try_into().map_err(|_| "Truncated reaction word")?);
    if !v.is_finite() || !(0. ..=1000.).contains(&v) || v.fract() != 0. {
        return Err("Unverified original reaction ticks".into());
    }
    Ok(v as u16)
}

/// The command words of a reaction routine (op 0x21 damage, op 0x5a
/// guard/parry), checked against the spec's layout.
fn reaction(program: &formats::effect::Type7Program<'_>, r: Reaction) -> Result<ReactionCommand> {
    let (opcode, size) = match r {
        Reaction::Damage => (0x21, 32),
        _ => (0x5a, 24),
    };
    let mut found = program
        .sections
        .iter()
        .flat_map(|s| &s.commands)
        .filter(|c| c.opcode() == opcode);
    let (Some(command), None) = (found.next(), found.next()) else {
        return Err("Missing/duplicate original reaction command".into());
    };
    let d = command.data;
    if d.len() != size {
        return Err("Original reaction command extent mismatch".into());
    }
    let word = |i: usize| u32::from_le_bytes(d[4 * i - 4..4 * i].try_into().unwrap());
    let one = 1f32.to_bits();
    match r {
        Reaction::Damage => {
            // amplitude base, rate, loops, blend-in, blend-out, direction.
            if word(3) != one || word(4) == 0 || word(4) > 0x7f || word(7) != 0 || word(8) != 0 {
                return Err("Unverified original damage reaction".into());
            }
            Ok(ReactionCommand {
                amplitude: f32::from_bits(word(2)),
                loops: word(4) as u8,
                blend_in: whole(&d[16..20])?,
                blend_out: whole(&d[20..24])?,
            })
        }
        _ => {
            // rate, loops | kind << 16, blend-in, blend-out.
            let kind = u32::from(r == Reaction::Parry);
            let loops = word(3) & 0xffff;
            if word(2) != one || word(3) >> 16 != kind || loops == 0 || loops > 0x7f || word(6) != 0
            {
                return Err("Unverified original guard/parry reaction".into());
            }
            Ok(ReactionCommand {
                amplitude: 1.,
                loops: loops as u8,
                blend_in: whole(&d[12..16])?,
                blend_out: whole(&d[16..20])?,
            })
        }
    }
}

/// A unique clip of `tag` among `clips`, without its source offsets.
pub(crate) fn unique(clips: &[Motion], tag: [u8; 4]) -> Result<Motion> {
    let mut found = clips.iter().filter(|m| m.tag == tag);
    let (Some(clip), None) = (found.next(), found.next()) else {
        return Err(format!(
            "Missing/duplicate original state clip {}",
            String::from_utf8_lossy(&tag)
        ));
    };
    Ok(Motion {
        record_offset: 0,
        header_word: 0,
        ..clip.clone()
    })
}

/// Load one body's state routines, reactions and clips from its pinned
/// movement file and movement + 3.
pub(crate) fn load(root: &Path, race: LookRace, bones: usize) -> Result<States> {
    let source = original_ranged::movement_source(race)?;
    let tables = pc_geometry::Tables::open(root)?;
    if tables.movement_path(race, 0)? != source.path {
        return Err("State movement table/source mismatch".into());
    }
    let bytes = rig_probe::read_source(root, source)?;
    let records = formats::rom::walk_chunks(&bytes).map_err(|e| e.to_string())?;
    let programs =
        formats::effect::collect_type7_programs(&bytes, &records).map_err(|e| e.to_string())?;
    let motions = formats::motion::collect(&bytes).map_err(|e| e.to_string())?;
    let find = |name: [u8; 4]| -> Result<&formats::effect::Type7Program<'_>> {
        let mut found = programs.iter().filter(|(_, t, _)| *t == name);
        match (found.next(), found.next()) {
            (Some((_, _, p)), None) => Ok(p),
            _ => Err(format!(
                "Missing/duplicate original state routine {}",
                String::from_utf8_lossy(&name)
            )),
        }
    };
    let mut routines = Vec::new();
    let mut clips = BTreeMap::new();
    for act in Act::ALL {
        let routine = parse(find(act.routine())?)?;
        for step in &routine.steps {
            for part in *b"01" {
                let tag = [step.family[0], step.family[1], step.family[2], part];
                clips.insert(tag, unique(&motions, tag)?);
            }
        }
        routines.push(routine);
    }
    let reactions = Reaction::ALL
        .into_iter()
        .map(|r| reaction(find(r.routine())?, r))
        .collect::<Result<Vec<_>>>()?;
    let overlay = OVERLAY_SOURCES
        .iter()
        .find(|(r, _)| *r == race)
        .map(|(_, s)| *s)
        .ok_or("No overlay movement file for this body")?;
    if tables.movement_path(race, 3)? != overlay.path {
        return Err("Overlay movement table/source mismatch".into());
    }
    let waist = formats::motion::collect(&rig_probe::read_source(root, overlay)?)
        .map_err(|e| e.to_string())?;
    let overlays = OVERLAY_TAGS
        .iter()
        .map(|t| unique(&waist, *t))
        .collect::<Result<Vec<_>>>()?;
    let states = States {
        routines,
        reactions,
        clips: clips.into_values().collect(),
        overlays,
    };
    states.validate(bones)?;
    Ok(states)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use formats::motion::{BoneTracks, Track};
    pub(crate) fn clip(tag: [u8; 4], frames: u16, timing: f32) -> Motion {
        let track = |v: f32| Track {
            reference: 0,
            constant: v,
            samples: Vec::new(),
        };
        Motion {
            tag,
            record_offset: 0,
            header_word: 0,
            frame_count: frames,
            timing,
            bones: vec![BoneTracks {
                bone_index: 1,
                rotation: [track(0.), track(0.), track(0.), track(1.)],
                translation: [track(0.), track(0.), track(0.)],
                scale: [track(1.), track(1.), track(1.)],
            }]
            .into(),
        }
    }
    fn step(family: &[u8; 3], start: u16, duration: u16, b: u16, o: u16, loops: u8) -> Step {
        Step {
            family: *family,
            start,
            duration,
            blend_in: b,
            blend_out: o,
            loops,
        }
    }
    /// The HumeM routines (owned data) over minimal clips.
    pub(crate) fn sample() -> States {
        let routines = vec![
            Routine {
                steps: vec![step(b"rx0", 0, 52, 10, 0, 1), step(b"rx1", 52, 93, 0, 0, 0)],
                length: 145,
            },
            Routine {
                steps: vec![step(b"rx2", 0, 56, 10, 20, 1)],
                length: 56,
            },
            Routine {
                steps: vec![
                    step(b"ded", 0, 116, 16, 0, 1),
                    step(b"cor", 116, 2, 20, 0, 0),
                ],
                length: 118,
            },
            Routine {
                steps: vec![step(b"mb0", 0, 33, 16, 10, 63)],
                length: 33,
            },
            Routine {
                steps: vec![
                    step(b"mb1", 0, 58, 10, 0, 1),
                    step(b"mb2", 58, 61, 0, 15, 2),
                ],
                length: 180,
            },
        ];
        let mut clips: Vec<_> = routines
            .iter()
            .flat_map(|r| &r.steps)
            .flat_map(|s| b"01".map(|p| [s.family[0], s.family[1], s.family[2], p]))
            .map(|t| clip(t, 16, 0.5))
            .collect();
        clips.sort_by_key(|c| c.tag);
        States {
            routines,
            reactions: vec![
                ReactionCommand {
                    amplitude: 1.,
                    loops: 2,
                    blend_in: 1,
                    blend_out: 24,
                },
                ReactionCommand {
                    amplitude: 1.,
                    loops: 4,
                    blend_in: 1,
                    blend_out: 16,
                },
                ReactionCommand {
                    amplitude: 1.,
                    loops: 4,
                    blend_in: 1,
                    blend_out: 16,
                },
            ],
            clips,
            overlays: OVERLAY_TAGS.iter().map(|t| clip(*t, 2, 1.)).collect(),
        }
    }
    #[test]
    fn routines_step_loop_hold_and_end_by_their_commands() {
        let s = sample();
        s.validate(4).unwrap();
        // Rest: rx0 once over 52 ticks, then rx1 loops with period 93.
        assert_eq!(s.step_at(Act::RestStart, 51.).0, 0);
        assert_eq!(s.step_at(Act::RestStart, 52.).0, 1);
        let (step, t) = s.sample(Act::RestStart, 0, 26.).unwrap();
        assert_eq!(step.family, *b"rx0");
        assert!((t - 0.5).abs() < 1e-6);
        let (_, a) = s.sample(Act::RestStart, 1, 52. + 10.).unwrap();
        let (_, b) = s.sample(Act::RestStart, 1, 52. + 93. + 10.).unwrap();
        assert!((a - b).abs() < 1e-3);
        // A retiring rx0 layer holds its last frame past its 52 ticks.
        assert_eq!(s.sample(Act::RestStart, 0, 60.).unwrap().1, 1.);
        assert!(s.sample(Act::RestStart, 2, 0.).is_none());
        // A finite loop count holds the last frame (cast: 63 × 33).
        let (_, t) = s.sample(Act::Cast, 0, 63. * 33. + 5.).unwrap();
        assert_eq!(t, 1.);
        // The release's mb2 plays twice, then the routine ends at 180.
        assert!(!s.finished(Act::Release, 179.));
        assert!(s.finished(Act::Release, 180.));
        assert!(!s.finished(Act::Death, 10_000.));
        assert!(!s.finished(Act::Cast, 10_000.));
    }
    #[test]
    fn reactions_rise_hold_and_fade_over_their_command_words() {
        let s = sample();
        // Damage: 1 tick in, 2 loops of the 2-tick pose clip, 24 ticks out.
        assert_eq!(s.reaction_weight(Reaction::Damage, 0.), Some(0.));
        assert_eq!(s.reaction_weight(Reaction::Damage, 1.), Some(1.));
        assert_eq!(s.reaction_weight(Reaction::Damage, 4.), Some(1.));
        assert_eq!(s.reaction_weight(Reaction::Damage, 16.), Some(0.5));
        assert_eq!(s.reaction_weight(Reaction::Damage, 28.), None);
        // Guard/parry: 4 loops, 16 out.
        assert_eq!(s.reaction_weight(Reaction::Guard, 8.), Some(1.));
        assert_eq!(s.reaction_weight(Reaction::Parry, 16.), Some(0.5));
        assert_eq!(s.reaction_weight(Reaction::Parry, 24.), None);
        assert_eq!(Reaction::Damage.overlay(false), *b"dbi6");
        assert_eq!(Reaction::Parry.overlay(true), *b"pyi6");
    }
    #[test]
    fn invalid_state_routines_are_rejected() {
        let mut broken = sample();
        broken.clips.pop();
        assert!(broken.validate(4).is_err());
        let mut broken = sample();
        broken.overlays.pop();
        assert!(broken.validate(4).is_err());
        let mut broken = sample();
        broken.routines[4].length = 100;
        assert!(broken.validate(4).is_err());
        let mut broken = sample();
        broken.reactions[0].loops = 0;
        assert!(broken.validate(4).is_err());
        let mut broken = sample();
        broken.routines[0].steps[1].start = 0;
        assert!(broken.validate(4).is_err());
        assert!(sample().validate(1).is_err());
    }
    #[test]
    fn owned_state_routines_follow_the_movement_file() {
        // HumeM/Galka (owned): res0 rx0 52 then rx1 93; res2 rx2 56 10/20;
        // dead ded then cor (HumeM 116, 16/20; Galka 120, 0/20); cast mb0
        // 33 16/63/10; ssbk mb1 58 then mb2 61 ×2, 15 out, end 180; damg
        // 1/2/24, gurd/pary 1/4/16.
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = Path::new(&root);
        for (race, bones) in [(LookRace::HumeMale, 94), (LookRace::Galka, 107)] {
            let s = load(root, race, bones).unwrap();
            let rest = s.routine(Act::RestStart);
            assert_eq!(rest.steps.len(), 2);
            assert_eq!((rest.steps[0].duration, rest.steps[0].blend_in), (52, 10));
            assert_eq!((rest.steps[1].start, rest.steps[1].loops), (52, 0));
            let end = s.routine(Act::RestEnd).steps[0];
            assert_eq!((end.duration, end.blend_in, end.blend_out), (56, 10, 20));
            let death = s.routine(Act::Death);
            assert_eq!(death.steps[1].family, *b"cor");
            assert_eq!((death.steps[1].blend_in, death.steps[1].loops), (20, 0));
            let cast = s.routine(Act::Cast).steps[0];
            assert_eq!(
                (cast.duration, cast.blend_in, cast.loops, cast.blend_out),
                (33, 16, 63, 10)
            );
            let release = s.routine(Act::Release);
            assert_eq!(release.length, 180);
            assert_eq!(release.steps[1].blend_out, 15);
            let damage = s.reaction(Reaction::Damage);
            assert_eq!(
                (damage.blend_in, damage.loops, damage.blend_out),
                (1, 2, 24)
            );
            let guard = s.reaction(Reaction::Guard);
            assert_eq!((guard.blend_in, guard.loops, guard.blend_out), (1, 4, 16));
            assert_eq!(s.reaction(Reaction::Parry), guard);
            assert_eq!(s.overlays.len(), 3);
        }
    }
}
