//! Stage S3l: the original ranged attack routines of the original-clip
//! bodies (SPEC-presentation-3 §1.2–1.4).
//!
//! - A ranged attack runs the movement file's `calg` (start), which runs
//!   `lc##`, and `shlg` (finish), which after one tick runs `ls##`. `##` is
//!   the ranged model's class (`info` byte 14) as two decimal digits.
//! - `lc##` plays the draw clip family over its stretch duration D, then the
//!   hold family from its start time, looping with period D, until `ls##`
//!   stops it. `ls##` plays the release family once and ends at its nominal
//!   length (scheduler header word +0x1c).
//! - Each clip spans exactly D scheduler ticks (op 0x05 stretch rule); both
//!   parts (`xx?0` legs and `xx?1` upper body with the weapon bones) play.
//! - The ranged weapon becomes visible only through the ranged bone scale
//!   these clips animate; there is no separate visibility toggle.
//! - Op 0x57 hooks (`lgin`, `kalg`, `lgot`) run the same-named routine of
//!   the ranged model file, which plays its same-named type-0x3D `SeSep`
//!   chunk; the wave is an owned `.spw` file. The waves used are pinned.
//!
//! Stage S3n (SPEC-motion-blend): the clip commands' blend words are the
//! blend-in (word 6) and blend-out (word 7 bits 0-15); the presentation
//! crossfades the shot's start, release and return to locomotion over them
//! (`original_blend`). Op 0x75 is read with its corrected polarity (0 =
//! show, non-zero = hide; D > 0 a temporary hide) per routine time; the bow
//! routines `lc06`/`ls06` carry none (owned data), so the bow keeps
//! showing only through the ranged bone scale of its clips.
//!
//! Not modelled: `hwso`, op 0x89 / 0x56 (busy / head-look windows), the
//! `ldad` projectile hook, `wash` and the instrument/handbell routine sounds
//! (op 0x03 launches).
use crate::original_blend::Visibility;
use crate::{
    original_action, original_body, original_presentation, original_weapon, pc_geometry,
    rig_probe::{self, SourceFile},
};
use formats::{
    motion::Motion,
    pc_tables::{LookRace, ModelSlot},
    sewave,
};
use std::{collections::BTreeMap, path::Path};

type Result<T> = std::result::Result<T, String>;

/// Every cached hook sound stays below this.
pub const MAX_SOUND_BYTES: usize = 2 * 1024 * 1024;
/// Ticks between the finish routine (`shlg`) and its release routine.
pub const RELEASE_DELAY: f32 = 1.;

/// Owned waves the closed ranged models' hooks play (wave id, source);
/// Gate S4a pins the wardrobe ranged models' waves 6086-6094, 6098-6101 and
/// 6111-6113.
const WAVES: [(u32, SourceFile); 19] = [
    (
        6086,
        SourceFile {
            path: "sound/win/se/se006/se006086.spw",
            bytes: 31584,
            sha256: "e4c35574d1674383cd253b66d816d0cf3ea1c0ff039fea1142c86997995f6166",
        },
    ),
    (
        6087,
        SourceFile {
            path: "sound/win/se/se006/se006087.spw",
            bytes: 37200,
            sha256: "5d91b176041d85b59da92707d71368a5847876cd5649e91f2e41e5dec188b343",
        },
    ),
    (
        6100,
        SourceFile {
            path: "sound/win/se/se006/se006100.spw",
            bytes: 35760,
            sha256: "0790ca210fdd50f1d103f77d15daec1eb4215bc7f514f37c04b557f47760bdba",
        },
    ),
    (
        6101,
        SourceFile {
            path: "sound/win/se/se006/se006101.spw",
            bytes: 49872,
            sha256: "ae105932a885f62da160126f79165b35eb8ec2a07a29a5942a92a34ad847066d",
        },
    ),
    (
        6111,
        SourceFile {
            path: "sound/win/se/se006/se006111.spw",
            bytes: 32016,
            sha256: "f7b3783190af0e0ddc2f58956453c9fe863ae706b868e51e92b1dc376ff21722",
        },
    ),
    (
        6112,
        SourceFile {
            path: "sound/win/se/se006/se006112.spw",
            bytes: 31728,
            sha256: "13cde730a4192686f8e09fa0cb6ee32788f1c0c8f1b2408ab7331ddf339607f3",
        },
    ),
    (
        6113,
        SourceFile {
            path: "sound/win/se/se006/se006113.spw",
            bytes: 41664,
            sha256: "8ee4ca45d8e7dc65fdad4402e0b32286aa50103ef6064212827dd5117288e2f5",
        },
    ),
    (
        6088,
        SourceFile {
            path: "sound/win/se/se006/se006088.spw",
            bytes: 43248,
            sha256: "52971a2f458d6a1a971b6121cdfcca6058855226f0bd9c496253ce0f8c2b3f0b",
        },
    ),
    (
        6089,
        SourceFile {
            path: "sound/win/se/se006/se006089.spw",
            bytes: 42384,
            sha256: "dab138975898296e13f3ecf1398ba7843bfd3f168927eaf8d66fb014646291c7",
        },
    ),
    (
        6090,
        SourceFile {
            path: "sound/win/se/se006/se006090.spw",
            bytes: 32304,
            sha256: "6d70b1469195aea0ac191acada38105391f937100e93ceafa6936a7f1d5bf560",
        },
    ),
    (
        6091,
        SourceFile {
            path: "sound/win/se/se006/se006091.spw",
            bytes: 33312,
            sha256: "d3ec3de1c8b78fbc9c6b78c2da16217ae8810fbac9eadd1b58acb56f27d37e0f",
        },
    ),
    (
        6092,
        SourceFile {
            path: "sound/win/se/se006/se006092.spw",
            bytes: 44976,
            sha256: "21bf1a63166705c91abf8731ddee232fe4890e4856b1ffdfc3fe674fbf10f9a1",
        },
    ),
    (
        6093,
        SourceFile {
            path: "sound/win/se/se006/se006093.spw",
            bytes: 44256,
            sha256: "689e5135080bf6c1a4edd1355c4ecdefa0fecb218b3b8aeab7852b593ff968b2",
        },
    ),
    (
        6094,
        SourceFile {
            path: "sound/win/se/se006/se006094.spw",
            bytes: 34320,
            sha256: "c92c463d86a6bfacf16ccd95d8ecf431c91215ba3182c793517c002e921c0ef8",
        },
    ),
    (
        6098,
        SourceFile {
            path: "sound/win/se/se006/se006098.spw",
            bytes: 40944,
            sha256: "a789031488dc039b50f02823129189b88e873258c37091ad83dc020bcbe52c71",
        },
    ),
    (
        6099,
        SourceFile {
            path: "sound/win/se/se006/se006099.spw",
            bytes: 38928,
            sha256: "b5204cd990289cb5098f035bb794e78758fbc2ebe5a87296531051ae99187406",
        },
    ),
    (
        6095,
        SourceFile {
            path: "sound/win/se/se006/se006095.spw",
            bytes: 34752,
            sha256: "6252a528e957bd67483787e9641ea5c667e0b7d444940fe514cd9fe9a3d67d5b",
        },
    ),
    (
        6096,
        SourceFile {
            path: "sound/win/se/se006/se006096.spw",
            bytes: 32160,
            sha256: "f2600f19e1e2507e9a9baf0bde22e75fc33f2f154c207139804bf26b1fc9ff0d",
        },
    ),
    (
        6097,
        SourceFile {
            path: "sound/win/se/se006/se006097.spw",
            bytes: 46272,
            sha256: "fc4454e911f4fb664fc09569ddffc9eed83ab679b14995f3fee31eb2c5372dfc",
        },
    ),
];

/// One clip family a routine plays: start time and stretch duration D in
/// scheduler ticks, and the command's blend-in (word 6) and blend-out
/// (word 7 bits 0-15) ticks (SPEC-motion-blend §2.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub(crate) family: [u8; 3],
    pub(crate) start: u16,
    pub(crate) duration: u16,
    pub(crate) blend_in: u16,
    pub(crate) blend_out: u16,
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
}

/// The aim (`lc##`) and release (`ls##`) routines of one ranged class with
/// their clips (part 0 and part 1 of every family, sorted by tag).
#[derive(Clone, Debug, PartialEq)]
pub struct Routine {
    pub(crate) class: u8,
    pub(crate) aim: Vec<Step>,
    pub(crate) aim_length: u16,
    pub(crate) release: Vec<Step>,
    pub(crate) release_length: u16,
    /// Op 0x57 hooks: (time, routine name).
    pub(crate) aim_hooks: Vec<(u16, [u8; 4])>,
    pub(crate) release_hooks: Vec<(u16, [u8; 4])>,
    /// Stage S3n: op 0x75 weapon visibility commands (time, command).
    pub(crate) aim_shown: Vec<(u16, Visibility)>,
    pub(crate) release_shown: Vec<(u16, Visibility)>,
    pub(crate) clips: Vec<Motion>,
}

/// Which routine of a shot is playing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// `lc##`: draw, then hold.
    Aim,
    /// `ls##`: release.
    Release,
}

/// A ranged shot in progress: the ranged class and the ticks since its
/// routine started.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub class: u8,
    pub phase: Phase,
    pub ticks: f32,
}

/// A hook sound of a ranged model: the owned `.spw` bytes unchanged.
#[derive(Clone, Debug, PartialEq)]
pub struct Sound {
    pub(crate) slot: u8,
    pub(crate) model: u16,
    pub(crate) name: [u8; 4],
    pub(crate) wave: u32,
    pub(crate) bytes: Vec<u8>,
}
impl Sound {
    pub fn model(&self) -> (u8, u16) {
        (self.slot, self.model)
    }
    pub fn name(&self) -> [u8; 4] {
        self.name
    }
    pub fn wave(&self) -> u32 {
        self.wave
    }
    /// The owned wave decoded.
    pub fn pcm(&self) -> Result<formats::bgw::Music> {
        sewave::decode(&self.bytes).map_err(|e| e.to_string())
    }
}

impl Routine {
    pub fn class(&self) -> u8 {
        self.class
    }
    pub fn aim(&self) -> &[Step] {
        &self.aim
    }
    pub fn release(&self) -> &[Step] {
        &self.release
    }
    pub fn aim_length(&self) -> u16 {
        self.aim_length
    }
    pub fn release_length(&self) -> u16 {
        self.release_length
    }
    pub fn hooks(&self, phase: Phase) -> &[(u16, [u8; 4])] {
        match phase {
            Phase::Aim => &self.aim_hooks,
            Phase::Release => &self.release_hooks,
        }
    }
    fn steps(&self, phase: Phase) -> &[Step] {
        match phase {
            Phase::Aim => &self.aim,
            Phase::Release => &self.release,
        }
    }
    pub(crate) fn clip(&self, tag: [u8; 4]) -> Option<&Motion> {
        self.clips.iter().find(|c| c.tag == tag)
    }
    /// The playing step at `ticks` and its clip time in source ticks (the
    /// step's span stretched onto the whole clip), and whether it loops.
    /// The last aim step (the hold) loops with period D.
    pub(crate) fn sample(&self, phase: Phase, ticks: f32) -> Option<(Step, f32, bool)> {
        if !ticks.is_finite() || ticks < 0. {
            return None;
        }
        let steps = self.steps(phase);
        let index = steps.iter().rposition(|s| f32::from(s.start) <= ticks)?;
        let step = steps[index];
        let lead = self.clip([step.family[0], step.family[1], step.family[2], b'0'])?;
        let length = crate::original_blend::cycle_ticks(lead);
        let duration = f32::from(step.duration);
        let local = ticks - f32::from(step.start);
        let hold = phase == Phase::Aim && index == steps.len() - 1;
        let fraction = if hold {
            local.rem_euclid(duration) / duration
        } else {
            (local / duration).min(1.)
        };
        Some((step, fraction * length, hold))
    }
    /// Whether the routine carries op 0x75 weapon visibility commands.
    pub fn sets_visibility(&self) -> bool {
        !self.aim_shown.is_empty() || !self.release_shown.is_empty()
    }
    /// The step playing at `ticks` (the first before its start).
    pub fn step_at(&self, phase: Phase, ticks: f32) -> Step {
        let steps = self.steps(phase);
        let index = steps
            .iter()
            .rposition(|s| f32::from(s.start) <= ticks)
            .unwrap_or(0);
        steps[index]
    }
    /// Op 0x75 commands with `from <= time < to`.
    pub fn shown_between(&self, phase: Phase, from: f32, to: f32) -> Vec<Visibility> {
        match phase {
            Phase::Aim => &self.aim_shown,
            Phase::Release => &self.release_shown,
        }
        .iter()
        .filter(|(t, _)| from <= f32::from(*t) && f32::from(*t) < to)
        .map(|(_, v)| *v)
        .collect()
    }
    /// Whether `ticks` is past the end of the release routine.
    pub fn finished(&self, phase: Phase, ticks: f32) -> bool {
        phase == Phase::Release && ticks >= f32::from(self.release_length)
    }
    /// Hooks with `from <= time < to`.
    pub fn hooks_between(&self, phase: Phase, from: f32, to: f32) -> Vec<[u8; 4]> {
        self.hooks(phase)
            .iter()
            .filter(|(t, _)| from <= f32::from(*t) && f32::from(*t) < to)
            .map(|(_, n)| *n)
            .collect()
    }
    pub(crate) fn validate(&self, bones: usize) -> Result<()> {
        let tags: Vec<_> = self.clips.iter().map(|c| c.tag).collect();
        let mut expected: Vec<[u8; 4]> = self
            .aim
            .iter()
            .chain(&self.release)
            .flat_map(|s| b"01".map(|p| [s.family[0], s.family[1], s.family[2], p]))
            .collect();
        expected.sort_unstable();
        expected.dedup();
        if self.class > 99 || tags != expected {
            return Err("Invalid original ranged routine clips".into());
        }
        for (steps, length) in [
            (&self.aim, self.aim_length),
            (&self.release, self.release_length),
        ] {
            if steps.is_empty()
                || steps[0].start != 0
                || steps.windows(2).any(|p| p[0].start >= p[1].start)
                || steps
                    .iter()
                    .any(|s| s.duration == 0 || u32::from(s.start) >= u32::from(length))
            {
                return Err("Invalid original ranged routine timing".into());
            }
        }
        let release = self.release[self.release.len() - 1];
        if u32::from(release.start) + u32::from(release.duration) > u32::from(self.release_length)
            || self.aim_hooks.iter().any(|(t, _)| *t > self.aim_length)
            || self
                .release_hooks
                .iter()
                .any(|(t, _)| *t > self.release_length)
            || [&self.aim_hooks, &self.release_hooks]
                .iter()
                .any(|h| h.windows(2).any(|p| p[0].0 > p[1].0))
            || [
                (&self.aim_shown, self.aim_length),
                (&self.release_shown, self.release_length),
            ]
            .iter()
            .any(|(v, len)| v.windows(2).any(|p| p[0].0 > p[1].0) || v.iter().any(|(t, _)| t > len))
        {
            return Err("Invalid original ranged routine hooks".into());
        }
        for clip in &self.clips {
            crate::original_armory::valid_clip(clip, bones)?;
        }
        Ok(())
    }
}

/// Pinned movement (skeleton + part 0) file of an original-clip body.
pub(crate) fn movement_source(race: LookRace) -> Result<SourceFile> {
    if let Some((_, candidate)) = original_body::CANDIDATES.iter().find(|(r, _)| *r == race) {
        return Ok(rig_probe::files(*candidate)[0]);
    }
    original_presentation::SKELETONS
        .iter()
        .find(|(r, _)| *r == race)
        .map(|(_, s)| *s)
        .ok_or_else(|| "No original movement file for this body".into())
}

/// Steps, hooks (time, name), op 0x75 visibility and nominal length of one
/// routine.
type Parsed = (Vec<Step>, Vec<(u16, [u8; 4])>, Vec<(u16, Visibility)>, u16);

/// The time-ordered steps and hooks of one routine.
fn parse(program: &formats::effect::Type7Program<'_>, stops: Option<[u8; 4]>) -> Result<Parsed> {
    if [0, 2]
        .into_iter()
        .any(|i| program.sections[i].commands.iter().any(|c| c.opcode() == 5))
    {
        return Err("Unexpected original ranged command section".into());
    }
    let length = u32::from_le_bytes(
        program
            .header
            .get(0x1c..0x20)
            .ok_or("Truncated original ranged routine")?
            .try_into()
            .unwrap(),
    );
    let length = u16::try_from(length).map_err(|_| "Original ranged routine too long")?;
    let mut time = 0u32;
    let mut steps = Vec::new();
    let mut hooks = Vec::new();
    let mut shown = Vec::new();
    let mut stopped = false;
    for command in &program.sections[1].commands {
        let at = u16::try_from(time).map_err(|_| "Original ranged routine time overflow")?;
        match command.opcode() {
            5 => {
                let family: [u8; 3] = command
                    .data
                    .get(4..7)
                    .ok_or("Truncated original ranged clip")?
                    .try_into()
                    .unwrap();
                let data = original_action::play_clip(command, family)?;
                let word = |i: usize| u16::from_le_bytes([data[i], data[i + 1]]);
                steps.push(Step {
                    family,
                    start: at,
                    duration: word(2),
                    blend_in: word(20),
                    blend_out: word(24),
                });
            }
            0x57 => {
                let data = command.data;
                if data.len() != 12 || data[8..] != [0; 4] {
                    return Err("Unverified original ranged hook".into());
                }
                hooks.push((at, data[4..8].try_into().unwrap()));
            }
            0x75 => shown.push((
                at,
                Visibility::from_data(command.data).ok_or("Unverified original op 0x75")?,
            )),
            0x5f if stops.is_some_and(|s| command.data.get(4..8) == Some(&s[..])) => {
                stopped = true;
            }
            _ => (),
        }
        if let Some(delay) = command.data.get(..2) {
            time += u32::from(u16::from_le_bytes([delay[0], delay[1]]));
        }
    }
    if stops.is_some() != stopped {
        return Err("Original release routine does not stop its aim".into());
    }
    Ok((steps, hooks, shown, length))
}

/// The routines of the ranged `classes` that the body's movement file holds
/// (a class without an `lc##`/`ls##` pair plays no motion).
pub(crate) fn load(
    root: &Path,
    race: LookRace,
    bones: usize,
    classes: &[u8],
) -> Result<Vec<Routine>> {
    if classes.is_empty() {
        return Ok(Vec::new());
    }
    let source = movement_source(race)?;
    if pc_geometry::Tables::open(root)?.movement_path(race, 0)? != source.path {
        return Err("Ranged movement table/source mismatch".into());
    }
    let bytes = rig_probe::read_source(root, source)?;
    let records = formats::rom::walk_chunks(&bytes).map_err(|e| e.to_string())?;
    let programs =
        formats::effect::collect_type7_programs(&bytes, &records).map_err(|e| e.to_string())?;
    let motions = formats::motion::collect(&bytes).map_err(|e| e.to_string())?;
    let find = |name: [u8; 4]| -> Result<Option<&formats::effect::Type7Program<'_>>> {
        let mut found = programs.iter().filter(|(_, t, _)| *t == name);
        match (found.next(), found.next()) {
            (Some((_, _, p)), None) => Ok(Some(p)),
            (None, _) => Ok(None),
            _ => Err("Duplicate original ranged routine".into()),
        }
    };
    let mut classes = classes.to_vec();
    classes.sort_unstable();
    classes.dedup();
    let mut routines = Vec::new();
    for class in classes {
        if class > 99 {
            return Err("Invalid ranged class".into());
        }
        let digits = [b'0' + class / 10, b'0' + class % 10];
        let aim_name = [b'l', b'c', digits[0], digits[1]];
        let release_name = [b'l', b's', digits[0], digits[1]];
        let (aim, release) = match (find(aim_name)?, find(release_name)?) {
            (Some(a), Some(r)) => (a, r),
            (None, None) => continue,
            _ => return Err("Unpaired original ranged routine".into()),
        };
        let (aim, aim_hooks, aim_shown, aim_length) = parse(aim, None)?;
        let (release, release_hooks, release_shown, release_length) =
            parse(release, Some(aim_name))?;
        let mut clips = BTreeMap::new();
        for step in aim.iter().chain(&release) {
            for part in *b"01" {
                let tag = [step.family[0], step.family[1], step.family[2], part];
                let mut found = motions.iter().filter(|m| m.tag == tag);
                let (Some(clip), None) = (found.next(), found.next()) else {
                    return Err(format!(
                        "Missing/duplicate original ranged clip {}",
                        String::from_utf8_lossy(&tag)
                    ));
                };
                clips.insert(
                    tag,
                    Motion {
                        record_offset: 0,
                        header_word: 0,
                        ..clip.clone()
                    },
                );
            }
        }
        let routine = Routine {
            class,
            aim,
            aim_length,
            release,
            release_length,
            aim_hooks,
            release_hooks,
            aim_shown,
            release_shown,
            clips: clips.into_values().collect(),
        };
        routine.validate(bones)?;
        routines.push(routine);
    }
    Ok(routines)
}

/// The hook sounds of one ranged model: each named hook whose routine the
/// model file holds plays its same-named `SeSep` chunk. Hooks the file lacks
/// play nothing.
pub(crate) fn sounds(
    root: &Path,
    race: LookRace,
    model: u16,
    hooks: &[[u8; 4]],
) -> Result<Vec<Sound>> {
    let source = original_weapon::source(race, ModelSlot::Ranged, model)?;
    sounds_in(root, model, &rig_probe::read_source(root, source)?, hooks)
}

/// [`sounds`] of a model file already read (a wardrobe's). A wave outside
/// [`WAVES`] is read from the install as it is.
pub(crate) fn sounds_in(
    root: &Path,
    model: u16,
    bytes: &[u8],
    hooks: &[[u8; 4]],
) -> Result<Vec<Sound>> {
    let records = formats::rom::walk_chunks(bytes).map_err(|e| e.to_string())?;
    let programs =
        formats::effect::collect_type7_programs(bytes, &records).map_err(|e| e.to_string())?;
    let mut hooks = hooks.to_vec();
    hooks.sort_unstable();
    hooks.dedup();
    let mut result = Vec::new();
    for name in hooks {
        let mut found = programs.iter().filter(|(_, t, _)| *t == name);
        let program = match (found.next(), found.next()) {
            (Some((_, _, p)), None) => p,
            (None, _) => continue,
            _ => return Err("Duplicate ranged model hook routine".into()),
        };
        let plays: Vec<_> = program
            .sections
            .iter()
            .flat_map(|s| &s.commands)
            .filter(|c| matches!(c.opcode(), 0x0a | 0x60))
            .collect();
        if plays.len() != 1 || plays[0].data.get(4..8) != Some(&name[..]) {
            return Err("Unverified ranged model hook sound".into());
        }
        let mut chunks = records
            .iter()
            .filter(|c| c.declared & 0x7f == 0x3d && c.tag == name);
        let (Some(chunk), None) = (chunks.next(), chunks.next()) else {
            return Err("Missing/duplicate ranged model sound chunk".into());
        };
        let payload = bytes
            .get(chunk.payload_at()..chunk.offset + chunk.region())
            .ok_or("Ranged sound chunk outside its file")?;
        let wave = sewave::sesep_wave_id(payload)
            .map_err(|e| e.to_string())?
            .ok_or("Ranged sound chunk is not a SeSep")?;
        let path = sewave::wave_path(wave);
        let wave_bytes = match WAVES.iter().find(|(id, _)| *id == wave) {
            Some((_, pinned)) if pinned.path == path => rig_probe::read_source(root, *pinned)?,
            Some(_) => return Err("Ranged sound wave path mismatch".into()),
            None => rig_probe::read_installed(root, &path)?,
        };
        if wave_bytes.len() > MAX_SOUND_BYTES {
            return Err("Ranged sound wave exceeds its bound".into());
        }
        let pcm = sewave::decode(&wave_bytes).map_err(|e| e.to_string())?;
        if pcm.channels != 1 {
            return Err("Ranged sound wave is not mono".into());
        }
        result.push(Sound {
            slot: ModelSlot::Ranged as u8,
            model,
            name,
            wave,
            bytes: wave_bytes,
        });
    }
    Ok(result)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use formats::motion::{BoneTracks, Track};
    pub(crate) fn clip(tag: [u8; 4], frames: u16) -> Motion {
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
    /// A bow-shaped routine (class 6) as the owned HumeM data holds it.
    pub(crate) fn sample() -> Routine {
        let step = |family: &[u8; 3], start, duration, blend_in, blend_out| Step {
            family: *family,
            start,
            duration,
            blend_in,
            blend_out,
        };
        let mut clips: Vec<_> = [*b"yu00", *b"yu01", *b"yu10", *b"yu11", *b"yu20", *b"yu21"]
            .into_iter()
            .map(|t| clip(t, 30))
            .collect();
        clips.sort_by_key(|c| c.tag);
        Routine {
            class: 6,
            aim: vec![step(b"yu0", 0, 116, 10, 10), step(b"yu1", 116, 85, 0, 20)],
            aim_length: 800,
            release: vec![step(b"yu2", 0, 86, 0, 10)],
            release_length: 86,
            aim_hooks: vec![(14, *b"lgin")],
            release_hooks: vec![(4, *b"kalg"), (68, *b"lgot")],
            aim_shown: Vec::new(),
            release_shown: Vec::new(),
            clips,
        }
    }
    /// Largest vertex distance from the first vertex (0 = collapsed).
    fn extent(mesh: &engine::mesh::MeshData) -> f32 {
        let first = glam::Vec3::from(mesh.vertices[0].position);
        mesh.vertices
            .iter()
            .map(|v| glam::Vec3::from(v.position).distance(first))
            .fold(0., f32::max)
    }
    #[test]
    fn owned_op_0x75_reads_zero_as_show() {
        // SPEC-motion-blend §4: the handbell `lc11` shows the ranged item
        // and hides main/sub while engaged; `lc10` and `lc00` hide all
        // three; the bow `lc06`/`ls06` carry none.
        use crate::original_blend::{Visibility, WeaponSlot};
        let Ok(root) = owned_tests::reference_var() else {
            return;
        };
        let root = Path::new(&root);
        for (race, _) in original_body::CANDIDATES {
            let bytes = rig_probe::read_source(root, movement_source(race).unwrap()).unwrap();
            let records = formats::rom::walk_chunks(&bytes).unwrap();
            let programs = formats::effect::collect_type7_programs(&bytes, &records).unwrap();
            let shown = |name: &[u8; 4]| {
                let (_, _, p) = programs.iter().find(|(_, t, _)| t == name).unwrap();
                parse(p, None).map(|(_, _, v, _)| v).unwrap_or_else(|_| {
                    parse(p, Some(*b"lc11"))
                        .or_else(|_| parse(p, Some(*b"lc10")))
                        .or_else(|_| parse(p, Some(*b"lc06")))
                        .map(|(_, _, v, _)| v)
                        .unwrap()
                })
            };
            let op = |hide, slot, engaged_only| Visibility {
                hide,
                slot,
                engaged_only,
                duration: 0,
            };
            let all_hidden = vec![
                (0, op(true, WeaponSlot::Ranged, false)),
                (0, op(true, WeaponSlot::Sub, true)),
                (0, op(true, WeaponSlot::Main, true)),
            ];
            let mut bell = all_hidden.clone();
            bell[0].1.hide = false;
            assert_eq!(shown(b"lc11"), bell, "{race:?}");
            assert_eq!(shown(b"lc10"), all_hidden, "{race:?}");
            assert_eq!(shown(b"lc00"), all_hidden, "{race:?}");
            assert!(shown(b"lc06").is_empty() && shown(b"ls06").is_empty());
        }
    }
    #[test]
    fn owned_bow_routine_matches_the_spec_and_shows_the_bow_only_for_the_shot() {
        use crate::{
            character::{AnimatedCharacter, Locomotion},
            original_armory::{Armament, Stance},
        };
        let Ok(root) = owned_tests::reference_var() else {
            return;
        };
        let root = Path::new(&root);
        let hume = AnimatedCharacter::load_hume(root).unwrap();
        let bodies = [
            crate::original_avatar::load(root, world_core::appearance::Appearance::TarutaruMale)
                .unwrap(),
            crate::original_avatar::load(root, world_core::appearance::Appearance::Galka).unwrap(),
            crate::original_presentation::load(
                root,
                world_core::appearance::BodyKey::HumeMale,
                &hume,
            )
            .unwrap(),
        ];
        for body in &bodies {
            let armory = body.armory().unwrap();
            let routine = armory.shot_routine(&[(8, 33)]).unwrap();
            assert_eq!(routine.class(), 6);
            let spans = |s: &[Step]| {
                s.iter()
                    .map(|s| (s.family, s.start, s.duration))
                    .collect::<Vec<_>>()
            };
            assert_eq!(
                spans(routine.aim()),
                [(*b"yu0", 0, 116), (*b"yu1", 116, 85)]
            );
            assert_eq!(spans(routine.release()), [(*b"yu2", 0, 86)]);
            assert_eq!((routine.aim_length(), routine.release_length()), (800, 86));
            assert_eq!(routine.hooks(Phase::Aim), [(14, *b"lgin")]);
            assert_eq!(
                routine.hooks(Phase::Release),
                [(4, *b"kalg"), (68, *b"lgot")]
            );
            let waves: Vec<_> = armory
                .sounds()
                .iter()
                .map(|s| (s.name(), s.wave()))
                .collect();
            assert_eq!(
                waves,
                [(*b"kalg", 6097), (*b"lgin", 6095), (*b"lgot", 6096)]
            );
            for sound in armory.sounds() {
                assert!(!sound.pcm().unwrap().samples.is_empty());
            }
            let shown = |phase, ticks| {
                let shot = Shot {
                    class: 6,
                    phase,
                    ticks,
                };
                let local = body
                    .sample_armed_shot(
                        Locomotion::Idle,
                        0.,
                        Armament::UNARMED,
                        Stance::Sheathed,
                        0.,
                        Some(shot),
                    )
                    .unwrap();
                extent(
                    &body
                        .armed_weapons(&local, None, Armament::UNARMED, &[(8, 33)])
                        .unwrap(),
                )
            };
            // Hidden at the draw start, shown from the draw's frames 6-7
            // through the hold and most of the release, hidden at its end.
            assert!(shown(Phase::Aim, 1.) < 1e-3);
            assert!(shown(Phase::Aim, 60.) > 0.3);
            assert!(shown(Phase::Aim, 300.) > 0.3);
            assert!(shown(Phase::Release, 20.) > 0.3);
            assert!(shown(Phase::Release, 85.) < 1e-3);
            // Without a shot the parked bow stays collapsed.
            let local = body
                .sample_armed(
                    Locomotion::Idle,
                    0.,
                    Armament::UNARMED,
                    Stance::Sheathed,
                    0.,
                )
                .unwrap();
            let rest = body
                .armed_weapons(&local, None, Armament::UNARMED, &[(8, 33)])
                .unwrap();
            assert!(extent(&rest) < 1e-3);
        }
    }
    #[test]
    fn ranged_routine_stretches_holds_releases_and_fires_hooks() {
        let r = sample();
        r.validate(4).unwrap();
        // One cycle = 2 × frames / timing ticks (SPEC-motion-blend §0.1).
        let length = 2. * (29. / 0.5);
        // The draw spans D = 116 ticks over the whole clip.
        let (s, t, looping) = r.sample(Phase::Aim, 58.).unwrap();
        assert_eq!((s.family, looping), (*b"yu0", false));
        assert!((t - length / 2.).abs() < 1e-4);
        // The hold loops with period 85 from tick 116.
        let (s, t, looping) = r.sample(Phase::Aim, 116. + 85. + 42.5).unwrap();
        assert_eq!((s.family, looping), (*b"yu1", true));
        assert!((t - length / 2.).abs() < 1e-3);
        // The release plays once and clamps at its end.
        let (s, t, _) = r.sample(Phase::Release, 200.).unwrap();
        assert_eq!(s.family, *b"yu2");
        assert_eq!(t, length);
        assert!(r.sample(Phase::Aim, -1.).is_none());
        // Blend words: the draw blends in over 10, the release returns
        // over its blend-out (SPEC-motion-blend §1.6: yu0 10/10, yu2 0/10).
        assert_eq!(r.step_at(Phase::Aim, 0.).blend_in(), 10);
        assert_eq!(r.step_at(Phase::Aim, 200.).family(), *b"yu1");
        assert_eq!(r.step_at(Phase::Release, 40.).blend_out(), 10);
        assert!(r.shown_between(Phase::Aim, 0., 800.).is_empty());
        assert!(r.finished(Phase::Release, 86.) && !r.finished(Phase::Aim, 900.));
        assert_eq!(r.hooks_between(Phase::Aim, 0., 14.), Vec::<[u8; 4]>::new());
        assert_eq!(r.hooks_between(Phase::Aim, 13.5, 14.5), vec![*b"lgin"]);
        assert_eq!(
            r.hooks_between(Phase::Release, 0., 100.),
            vec![*b"kalg", *b"lgot"]
        );
        // Missing clips, bad timing or hooks past the routine are rejected.
        let mut bad = sample();
        bad.clips.pop();
        assert!(bad.validate(4).is_err());
        let mut bad = sample();
        bad.aim[1].start = 0;
        assert!(bad.validate(4).is_err());
        let mut bad = sample();
        bad.release_length = 80;
        assert!(bad.validate(4).is_err());
        let mut bad = sample();
        bad.release_hooks.push((90, *b"lgot"));
        assert!(bad.validate(4).is_err());
        assert!(sample().validate(1).is_err());
    }
}
