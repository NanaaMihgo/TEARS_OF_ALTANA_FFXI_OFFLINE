//! The sound particle (kind 0x3D): the init and update ops that shape how
//! loud it is and where it sounds, read from the client's behaviour.
//!
//! The engine keeps a sound particle as a voice owner, not as a drawn
//! particle, so its program is not run by the ordinary interpreters. At
//! birth [`SoundState::born`] walks the generator's init list for the ops
//! below; each update [`update`] runs its update op 0x43.
//!
//! - Init 0x4C gives the sound its range: word 0 the far distance, word 1
//!   the near one (a zero takes 30 and 3), and a volume of 127. On a
//!   generator of anchor type 0 (a world-fixed one) it also selects the
//!   plain 3D distance.
//! - Init 0x8A keeps the sound faintly audible (volume 1 of 127) beyond its
//!   far distance instead of silencing it. Init 0x92 selects the plain 3D
//!   distance, 0x9E the horizontal distance. Without either (and on an
//!   actor-anchored generator) the vertical difference counts three times.
//! - Init 0x6B places the sound on a line set (a type-0x4A chunk the bake
//!   copies into the op, [`inline_lines`]): at the point of the set nearest
//!   the listener, pulled toward the listener by the line's radius at that
//!   point (the listener inside the line's width hears it at its own
//!   position). Rivers and shores sound from their nearest bank this way.
//!   It is placed once, when the sound is born.
//! - Update 0x43 sets the volume from the curve bound at its register N
//!   (mode at N+1, usually by init 0x68) at the time of day: curve x 127,
//!   rounded to the nearest whole number.
//!
//! How loud a voice is at a distance ([`SoundLevel::gain`]): full volume
//! within the near distance, falling linearly to nothing at the far
//! distance, silent (or volume 1 with init 0x8A) beyond it.
//!
//! ENGINE: the client also scales a source behind the listener by 0.65
//! and pans it; the engine's voices are mono and carry no
//! listener orientation, so neither is done. Out of range, the client stops
//! the voice and starts it again from its beginning when the listener comes
//! back; the engine keeps it playing at zero gain. The listener is the
//! camera the simulation was given (the client's listener object is not
//! identified). Without a time of day (paths other than the weather one)
//! update 0x43 keeps the last volume.

use super::{reference, Generator, Op, Particles, Reference, Section, Simulation, REGISTERS};
use glam::Vec3;

/// Words of init 0x6B before its copied line set: the chunk's name, then
/// (after the bake) the vertex and segment counts.
const LINE_HEAD: usize = 3;
/// Largest line set the bake copies (the reference install's largest has
/// 145 vertices and 138 segments).
pub const MAX_LINE_VERTICES: usize = 256;
pub const MAX_LINE_SEGMENTS: usize = 256;
/// Largest stored init 0x6B: head, four words a vertex, one a segment.
pub const MAX_LINE_ARGS: usize = LINE_HEAD + 4 * MAX_LINE_VERTICES + MAX_LINE_SEGMENTS;
/// The client's default near and far distances.
const DEFAULT_NEAR: f32 = 3.;
const DEFAULT_FAR: f32 = 30.;

/// How the distance to a sound is measured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundDistance {
    /// The vertical difference counts three times (the client's default).
    Vertical,
    /// Plain 3D distance.
    Direct,
    /// Horizontal distance only.
    Horizontal,
}

/// The range init 0x4C gives a sound (with 0x8A, 0x92, 0x9E).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoundRange {
    pub near: f32,
    pub far: f32,
    pub distance: SoundDistance,
    /// Init 0x8A: volume 1 beyond the far distance instead of silence.
    pub keep: bool,
}

/// A sound particle's loudness: its volume (0 to 127, the client's scale)
/// and, when its program sets one, its range.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoundLevel {
    pub volume: i16,
    pub range: Option<SoundRange>,
}
impl Default for SoundLevel {
    fn default() -> Self {
        Self {
            volume: 127,
            range: None,
        }
    }
}
impl SoundLevel {
    /// The volume as a gain factor, 0 to 1.
    pub fn factor(&self) -> f32 {
        (f32::from(self.volume) / 127.).clamp(0., 1.)
    }
    /// The gain (0 to 1) heard at `listener` from `source` under the
    /// sound's range; `None` when its program set no range (the caller's
    /// own attenuation applies, times [`Self::factor`]). Works in either
    /// world orientation: only the vertical axis is treated apart.
    pub fn gain(&self, listener: Vec3, source: Vec3) -> Option<f32> {
        let range = self.range?;
        let mut d = listener - source;
        match range.distance {
            SoundDistance::Vertical => d.y *= 3.,
            SoundDistance::Horizontal => d.y = 0.,
            SoundDistance::Direct => (),
        }
        let distance = d.length();
        let volume = i32::from(self.volume);
        let near = if range.near == 0. {
            DEFAULT_NEAR
        } else {
            range.near
        };
        let far = if range.far == 0. {
            DEFAULT_FAR
        } else {
            range.far
        };
        let heard = if !distance.is_finite() {
            0
        } else if distance < 0.1 {
            volume
        } else if distance > far {
            i32::from(range.keep)
        } else if distance > near {
            // Truncated toward zero, as the client converts.
            ((1. - (distance - near) / (far - near)) * volume as f32) as i32
        } else {
            volume
        };
        Some((heard as f32 / 127.).clamp(0., 1.))
    }
}

/// What a sound particle carries beyond its voice: its level, its day
/// volume binding (update 0x43's curve and mode) and the point init 0x6B
/// placed it at.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct SoundState {
    pub level: SoundLevel,
    day: Option<(u32, u32)>,
    /// Local position replacing the generator's spawn point.
    pub placed: Option<Vec3>,
}
impl SoundState {
    /// Run the sound-particle init ops of `g` (see the module notes), then
    /// one update (the client updates a sound before its voice starts).
    pub fn born(
        set: &Particles,
        g: &Generator,
        listener: Option<Vec3>,
        day_phase: Option<f32>,
    ) -> Self {
        let mut state = Self::default();
        let mut regs = [0u32; REGISTERS];
        for op in &g.ops[Section::Init as usize] {
            let r = usize::from(op.reg);
            match op.code {
                0x4c => {
                    let anchored = super::anchor_type(g.anchor) != 0;
                    let distance = state
                        .level
                        .range
                        .map_or(SoundDistance::Vertical, |r| r.distance);
                    state.level = SoundLevel {
                        volume: 127,
                        range: Some(SoundRange {
                            near: op.f(1),
                            far: op.f(0),
                            distance: if anchored {
                                distance
                            } else {
                                SoundDistance::Direct
                            },
                            keep: state.level.range.is_some_and(|r| r.keep),
                        }),
                    };
                }
                0x8a | 0x92 | 0x9e => {
                    let range = state.level.range.get_or_insert(SoundRange {
                        near: 0.,
                        far: 0.,
                        distance: SoundDistance::Vertical,
                        keep: false,
                    });
                    match op.code {
                        0x8a => range.keep = true,
                        0x92 => range.distance = SoundDistance::Direct,
                        _ => range.distance = SoundDistance::Horizontal,
                    }
                }
                0x6b => {
                    if let (Some(listener), Some(offset)) =
                        (listener, listener.and_then(|l| nearest(op, l)))
                    {
                        state.placed = Some(listener + offset);
                    }
                }
                // ENGINE: every curve-binding init op writes its curve at N
                // and its mode at N+1; only those two are kept for 0x43.
                code if reference(Section::Init, code) == Reference::Curve && r + 1 < REGISTERS => {
                    regs[r] = op.word(1);
                    regs[r + 1] = op.word(2);
                }
                _ => (),
            }
        }
        // The last update 0x43 wins (each overwrites the volume).
        state.day = g.ops[Section::Update as usize]
            .iter()
            .rfind(|op| op.code == 0x43)
            .map(|op| {
                let r = usize::from(op.reg);
                (
                    regs.get(r).copied().unwrap_or(0),
                    regs.get(r + 1).copied().unwrap_or(0),
                )
            });
        if let Some(phase) = day_phase {
            update(set, &mut state, phase);
        }
        state
    }
    /// A range set by 0x8A/0x92/0x9E alone (no init 0x4C) is not one: the
    /// client's range then holds whatever its constructor left. ENGINE: the
    /// engine's own attenuation applies then.
    fn finish(mut self, g: &Generator) -> Self {
        if !g.ops[Section::Init as usize].iter().any(|o| o.code == 0x4c) {
            self.level.range = None;
        }
        self
    }
}

/// Update 0x43: the volume from the day curve. No curve gives 0 (the
/// client evaluates a missing curve as 0).
fn update(set: &Particles, state: &mut SoundState, day_phase: f32) {
    let Some((curve, mode)) = state.day else {
        return;
    };
    let value = curve
        .checked_sub(1)
        .and_then(|i| set.curves.get(i as usize))
        .map_or(0., |c| c.at(mode, None, day_phase))
        * 127.;
    // ENGINE: a negative or non-finite value is silence (the client's
    // rounding is only defined for small non-negative values).
    state.level.volume = if value.is_finite() && value > 0. {
        value.round_ties_even().min(f32::from(i16::MAX)) as i16
    } else {
        0
    };
}

/// The listener for init 0x6B: the scene camera, the weather camera or the
/// cast's eye, whichever the current service supplies (source space).
fn listener(sim: &Simulation) -> Option<Vec3> {
    sim.scene_emission_camera
        .map(|c| Vec3::from(c.eye))
        .or_else(|| sim.weather_context.map(|c| c.camera.eye()))
        .or_else(|| sim.feedback_context.map(|c| Vec3::from(c.eye)))
}

/// The state of a sound particle of `g` born now in `sim`.
pub(super) fn born(sim: &Simulation, set: &Particles, g: &Generator) -> SoundState {
    SoundState::born(
        set,
        g,
        listener(sim),
        sim.weather_context.map(|c| c.day_phase),
    )
    .finish(g)
}

/// Update 0x43 of every live sound particle, when the service has a time of
/// day.
pub(super) fn update_sounds(sim: &mut Simulation, set: &Particles) {
    let Some(phase) = sim.weather_context.map(|c| c.day_phase) else {
        return;
    };
    for sound in &mut sim.sound_particles {
        update(set, &mut sound.state, phase);
    }
}

/// Whether the init list holds ops this module reads (the weather service
/// then supplies its camera and time of day).
pub(super) fn listens(set: &Particles) -> bool {
    set.generators.iter().any(|g| {
        g.ops[Section::Update as usize]
            .iter()
            .any(|o| o.code == 0x43)
            || g.ops[Section::Init as usize].iter().any(|o| o.code == 0x6b)
    })
}

/// The line set copied into init 0x6B: vertices (x, y, z, radius) and
/// segments (vertex index pairs).
type Lines = (Vec<[f32; 4]>, Vec<(usize, usize)>);
fn lines(op: &Op) -> Option<Lines> {
    let nv = op.args.get(1).copied()? as usize;
    let ns = op.args.get(2).copied()? as usize;
    if !(1..=MAX_LINE_VERTICES).contains(&nv)
        || !(1..=MAX_LINE_SEGMENTS).contains(&ns)
        || op.args.len() != LINE_HEAD + 4 * nv + ns
    {
        return None;
    }
    let vertices: Vec<[f32; 4]> = op.args[LINE_HEAD..LINE_HEAD + 4 * nv]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|w| {
            [
                f32::from_bits(w[0]),
                f32::from_bits(w[1]),
                f32::from_bits(w[2]),
                f32::from_bits(w[3]),
            ]
        })
        .collect();
    if vertices.iter().flatten().any(|v| !v.is_finite()) {
        return None;
    }
    let segments: Vec<(usize, usize)> = op.args[LINE_HEAD + 4 * nv..]
        .iter()
        .map(|w| ((w & 0xffff) as usize, (w >> 16) as usize))
        .collect();
    if segments.iter().any(|&(a, b)| a >= nv || b >= nv) {
        return None;
    }
    Some((vertices, segments))
}

/// The offset from `listener` to init 0x6B's sound point: over every
/// segment A-B, the point of the segment nearest the listener, moved toward
/// the listener by the radius interpolated along the segment (to the
/// listener itself when inside it); the segment giving the smallest
/// remaining distance wins (the first on a tie). A zero-length segment
/// counts as its point A, radius ignored.
fn nearest(op: &Op, listener: Vec3) -> Option<Vec3> {
    let (vertices, segments) = lines(op)?;
    let mut best = 1e9_f32;
    let mut found = None;
    for (a, b) in segments {
        let (va, vb) = (vertices[a], vertices[b]);
        let pa = Vec3::new(va[0], va[1], va[2]);
        let pb = Vec3::new(vb[0], vb[1], vb[2]);
        let along = pa - pb;
        let length = along.length();
        let (offset, remaining) = if length > 0. {
            let dir = along / length;
            // Signed distance from A toward the listener, kept on A-B.
            let t = dir.dot(listener - pa).clamp(-length, 0.);
            let to = pa + dir * t - listener;
            let distance = to.length();
            let s = -t / length;
            let radius = (1. - s) * va[3] + s * vb[3];
            let remaining = (distance - radius).max(0.);
            let offset = if distance > 0. {
                to / distance * remaining
            } else {
                Vec3::ZERO
            };
            (offset, remaining)
        } else {
            let to = pa - listener;
            (to, to.length())
        };
        if remaining < best {
            best = remaining;
            found = Some(offset);
        }
    }
    found
}

/// Whether a stored op of this module is well formed: init 0x6B carries a
/// complete line set. `None` for every other op.
pub(super) fn valid(section: Section, op: &Op) -> Option<bool> {
    ((section, op.code) == (Section::Init, 0x6b)).then(|| lines(op).is_some())
}

/// Bake: copies the type-0x4A line set `payload` into init 0x6B's `args`
/// (word 0, the set's name, is kept): word 1 the vertex count, word 2 the
/// segment count, then each vertex as x, y, z, radius and each segment as
/// its two vertex indices (16 bits each).
pub(crate) fn inline_lines(args: &mut Vec<u32>, payload: &[u8]) -> Result<(), String> {
    if args.len() != LINE_HEAD {
        return Err("init6b operand count".into());
    }
    let word = |at: usize| -> Option<u32> {
        Some(u32::from_le_bytes(
            payload.get(at..at.checked_add(4)?)?.try_into().ok()?,
        ))
    };
    let vertex_table = word(0x10).ok_or("line set header")? as usize;
    let segment_table = word(0x14).ok_or("line set header")? as usize;
    let nv = word(vertex_table).ok_or("line set vertices")? as usize;
    let ns = word(segment_table).ok_or("line set segments")? as usize;
    if !(1..=MAX_LINE_VERTICES).contains(&nv) || !(1..=MAX_LINE_SEGMENTS).contains(&ns) {
        return Err(format!("line set of {nv} vertices, {ns} segments"));
    }
    args[1] = nv as u32;
    args[2] = ns as u32;
    for k in 0..nv {
        for i in 0..4 {
            let v = word(vertex_table + 16 + 32 * k + 4 * i).ok_or("line set vertex")?;
            if !f32::from_bits(v).is_finite() {
                return Err("line set vertex".into());
            }
            args.push(v);
        }
    }
    for k in 0..ns {
        let mut pair = 0u32;
        for i in 0..2 {
            // The top byte of each index word is not part of the index.
            let index =
                word(segment_table + 16 + 8 * k + 4 * i).ok_or("line set segment")? & 0xff_ffff;
            if index as usize >= nv {
                return Err("line set segment index".into());
            }
            pair |= index << (16 * i);
        }
        args.push(pair);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::original_emote_particle::{Create, CurvePoints, Point, KIND_SOUND};

    fn op(code: u8, reg: u8, args: &[u32]) -> Op {
        Op {
            code,
            reg,
            args: args.to_vec(),
        }
    }
    fn point() -> Point {
        Point {
            index: 0,
            bone: 0,
            offset: [0.; 3],
            rotation: [0.; 3],
        }
    }
    fn generator(anchor: u32, init: Vec<Op>, update: Vec<Op>) -> Generator {
        Generator {
            name: *b"snd0",
            anchor,
            caster: point(),
            target: point(),
            interval: [0, 0],
            flags: 0,
            scale_factors: [0.; 2],
            create: Create {
                flags: 0,
                position: [0.; 3],
                kind: KIND_SOUND,
                life: 0,
                life_random: 0,
            },
            visual: None,
            wave: Some(1),
            ops: [vec![], init, update, vec![]],
        }
    }
    fn f(v: f32) -> u32 {
        v.to_bits()
    }
    /// A type-0x4A payload: header, vertex table at 0x30, segment table after.
    fn line_payload(vertices: &[[f32; 4]], segments: &[(u32, u32)]) -> Vec<u8> {
        let vt = 0x30usize;
        let st = vt + 16 + 32 * vertices.len();
        let mut p = vec![0u8; st + 16 + 8 * segments.len()];
        p[0..4].copy_from_slice(b"RAB\0");
        p[0x10..0x14].copy_from_slice(&(vt as u32).to_le_bytes());
        p[0x14..0x18].copy_from_slice(&(st as u32).to_le_bytes());
        p[vt..vt + 4].copy_from_slice(&(vertices.len() as u32).to_le_bytes());
        for (k, v) in vertices.iter().enumerate() {
            for (i, x) in v.iter().enumerate() {
                let at = vt + 16 + 32 * k + 4 * i;
                p[at..at + 4].copy_from_slice(&x.to_le_bytes());
            }
        }
        p[st..st + 4].copy_from_slice(&(segments.len() as u32).to_le_bytes());
        for (k, (a, b)) in segments.iter().enumerate() {
            let at = st + 16 + 8 * k;
            // A flag in the top byte, as the data holds.
            p[at..at + 4].copy_from_slice(&(a | 0x0100_0000).to_le_bytes());
            p[at + 4..at + 8].copy_from_slice(&b.to_le_bytes());
        }
        p
    }

    #[test]
    fn init_4c_sets_range_volume_and_distance_by_anchor() {
        let set = Particles::default();
        let init = vec![op(0x4c, 0, &[f(20.), 0, 0])];
        let world = SoundState::born(&set, &generator(0, init.clone(), vec![]), None, None);
        assert_eq!(
            world.level,
            SoundLevel {
                volume: 127,
                range: Some(SoundRange {
                    near: 0.,
                    far: 20.,
                    distance: SoundDistance::Direct,
                    keep: false
                })
            }
        );
        // An actor-anchored generator keeps the vertical measure.
        let actor = SoundState::born(&set, &generator(1, init, vec![]), None, None);
        assert_eq!(actor.level.range.unwrap().distance, SoundDistance::Vertical);
    }

    #[test]
    fn init_8a_92_9e_set_keep_and_distance_mode() {
        let set = Particles::default();
        let range = |init: Vec<Op>| {
            SoundState::born(&set, &generator(1, init, vec![]), None, None)
                .finish(&generator(1, vec![op(0x4c, 0, &[])], vec![]))
                .level
                .range
                .unwrap()
        };
        let r = range(vec![op(0x4c, 0, &[f(10.), f(2.), 0]), op(0x8a, 0, &[])]);
        assert!(r.keep);
        assert_eq!(r.distance, SoundDistance::Vertical);
        let r = range(vec![op(0x4c, 0, &[f(10.), f(2.), 0]), op(0x92, 0, &[])]);
        assert_eq!(r.distance, SoundDistance::Direct);
        let r = range(vec![op(0x9e, 0, &[]), op(0x4c, 0, &[f(10.), f(2.), 0])]);
        // 0x4C on an actor-anchored generator keeps the mode set before it.
        assert_eq!(r.distance, SoundDistance::Horizontal);
        assert_eq!((r.near, r.far), (2., 10.));
        // Without init 0x4C there is no range.
        let g = generator(1, vec![op(0x92, 0, &[])], vec![]);
        assert_eq!(born_without_sim(&set, &g).level.range, None);
    }
    fn born_without_sim(set: &Particles, g: &Generator) -> SoundState {
        SoundState::born(set, g, None, None).finish(g)
    }

    #[test]
    fn gain_falls_linearly_from_near_to_far_by_distance_mode() {
        let level = |distance, keep| SoundLevel {
            volume: 127,
            range: Some(SoundRange {
                near: 2.,
                far: 12.,
                distance,
                keep,
            }),
        };
        let direct = level(SoundDistance::Direct, false);
        assert_eq!(direct.gain(Vec3::ZERO, Vec3::X), Some(1.));
        // Halfway: 127 x 0.5 truncated to 63.
        assert_eq!(direct.gain(Vec3::ZERO, Vec3::X * 7.), Some(63. / 127.));
        assert_eq!(direct.gain(Vec3::ZERO, Vec3::X * 13.), Some(0.));
        let keep = level(SoundDistance::Direct, true);
        assert_eq!(keep.gain(Vec3::ZERO, Vec3::X * 13.), Some(1. / 127.));
        // Vertical: 4 up counts as 12.
        let vertical = level(SoundDistance::Vertical, false);
        assert_eq!(vertical.gain(Vec3::ZERO, Vec3::Y * 4.), Some(0.));
        // 1 - 2/10 of 127 is 101.6, truncated.
        assert_eq!(direct.gain(Vec3::ZERO, Vec3::Y * 4.), Some(101. / 127.));
        let horizontal = level(SoundDistance::Horizontal, false);
        assert_eq!(horizontal.gain(Vec3::ZERO, Vec3::Y * 40.), Some(1.));
        // Zero near/far take the client's 3 and 30.
        let defaults = SoundLevel {
            volume: 127,
            range: Some(SoundRange {
                near: 0.,
                far: 0.,
                distance: SoundDistance::Direct,
                keep: false,
            }),
        };
        assert_eq!(defaults.gain(Vec3::ZERO, Vec3::X * 3.), Some(1.));
        assert_eq!(defaults.gain(Vec3::ZERO, Vec3::X * 31.), Some(0.));
        // The volume scales the result; no range leaves attenuation to the caller.
        let half = SoundLevel {
            volume: 64,
            ..direct
        };
        assert_eq!(half.gain(Vec3::ZERO, Vec3::X * 7.), Some(32. / 127.));
        assert_eq!(SoundLevel::default().gain(Vec3::ZERO, Vec3::X), None);
        assert_eq!(half.factor(), 64. / 127.);
    }

    #[test]
    fn update_43_sets_volume_from_the_day_curve() {
        let mut set = Particles::default();
        set.curves.push(CurvePoints {
            points: vec![[0., 0.], [0.5, 1.], [1., 0.]],
        });
        let g = generator(
            0,
            vec![op(0x4c, 0, &[f(20.), 0, 0]), op(0x68, 3, &[0, 1, 0])],
            vec![op(0x0e, 0, &[]), op(0x43, 3, &[])],
        );
        let state = SoundState::born(&set, &g, None, Some(0.5));
        assert_eq!(state.level.volume, 127);
        let mut state = SoundState::born(&set, &g, None, Some(0.25));
        assert_eq!(state.level.volume, 64); // 63.5 rounds to even
        update(&set, &mut state, 0.);
        assert_eq!(state.level.volume, 0);
        // No time of day: the volume stays at init 0x4C's 127.
        assert_eq!(SoundState::born(&set, &g, None, None).level.volume, 127);
        // A missing curve evaluates as 0.
        let g = generator(
            0,
            vec![op(0x4c, 0, &[f(20.), 0, 0])],
            vec![op(0x43, 3, &[])],
        );
        assert_eq!(SoundState::born(&set, &g, None, Some(0.5)).level.volume, 0);
    }

    #[test]
    fn init_6b_bakes_the_line_set_and_places_at_the_nearest_bank() {
        // An L-shaped river: (0,0,0)-(10,0,0)-(10,0,10), radius 1 then 3.
        let payload = line_payload(
            &[[0., 0., 0., 1.], [10., 0., 0., 1.], [10., 0., 10., 3.]],
            &[(0, 1), (1, 2)],
        );
        let mut args = vec![u32::from_le_bytes(*b"kawa"), 0, 0];
        inline_lines(&mut args, &payload).unwrap();
        assert_eq!(&args[..3], &[u32::from_le_bytes(*b"kawa"), 3, 2]);
        let line = op(0x6b, 0, &args);
        assert_eq!(valid(Section::Init, &line), Some(true));
        assert_eq!(valid(Section::Init, &op(0x6b, 0, &[0, 0, 0])), Some(false));
        assert_eq!(valid(Section::Update, &line), None);
        // Listener 5 above the first segment's middle: 1 of radius off.
        let listener = Vec3::new(5., 0., -5.);
        let at = listener + nearest(&line, listener).unwrap();
        assert!(at.abs_diff_eq(Vec3::new(5., 0., -1.), 1e-5), "{at}");
        // Beside the second segment's middle (radius 2 there).
        let listener = Vec3::new(20., 0., 5.);
        let at = listener + nearest(&line, listener).unwrap();
        assert!(at.abs_diff_eq(Vec3::new(12., 0., 5.), 1e-5), "{at}");
        // Past the end of the line: toward the end point, less its radius.
        let listener = Vec3::new(10., 0., 20.);
        let at = listener + nearest(&line, listener).unwrap();
        assert!(at.abs_diff_eq(Vec3::new(10., 0., 13.), 1e-5), "{at}");
        // Inside the line's width: at the listener.
        let listener = Vec3::new(3., 0.5, 0.);
        assert!(nearest(&line, listener)
            .unwrap()
            .abs_diff_eq(Vec3::ZERO, 1e-6));
        // Born through the init list: placed only with a listener.
        let set = Particles::default();
        let g = generator(0, vec![line.clone(), op(0x4c, 0, &[f(20.), 0, 0])], vec![]);
        let placed = SoundState::born(&set, &g, Some(Vec3::new(5., 0., -5.)), None).placed;
        assert!(placed.unwrap().abs_diff_eq(Vec3::new(5., 0., -1.), 1e-5));
        assert_eq!(SoundState::born(&set, &g, None, None).placed, None);
        // Malformed sets are refused at bake.
        let mut short = vec![0, 0, 0];
        assert!(inline_lines(&mut short, &payload[..0x40]).is_err());
        let bad = line_payload(&[[0., 0., 0., 1.]], &[(0, 1)]);
        assert!(inline_lines(&mut vec![0, 0, 0], &bad).is_err());
        assert!(inline_lines(&mut vec![0, 0], &payload).is_err());
    }

    #[test]
    fn a_born_sound_reports_its_placement_and_follows_the_day() {
        use crate::original_emote_particle::{
            weather, weather::UpdateContext, Launch, Pose, Schedule, SoundEvent,
        };
        use glam::Mat4;
        let payload = line_payload(&[[0., 0., 0., 1.], [10., 0., 0., 1.]], &[(0, 1)]);
        let mut lines = vec![0, 0, 0];
        inline_lines(&mut lines, &payload).unwrap();
        let mut set = Particles::default();
        set.curves.push(CurvePoints {
            points: vec![[0., 0.], [1., 1.]],
        });
        set.generators.push(generator(
            0,
            vec![
                op(0x6b, 0, &lines),
                op(0x4c, 0, &[f(20.), f(2.), 0]),
                op(0x68, 4, &[0, 1, 0]),
            ],
            vec![op(0x43, 4, &[])],
        ));
        assert!(set.validate(1).is_ok());
        let bones = [Mat4::IDENTITY];
        let pose = Pose {
            world: Mat4::IDENTITY,
            bones: &bones,
            size: 1.,
            light: None,
            ground: None,
        };
        let schedule = Schedule {
            launches: vec![Launch {
                at: 0,
                duration: 1,
                generator: 0,
            }],
            stops: Vec::new(),
            handoffs: Vec::new(),
        };
        let context = |day_phase| UpdateContext {
            camera: weather::Camera {
                // The listener (eye) at (4, 0, -6).
                view: Mat4::from_translation(-Vec3::new(4., 0., -6.)),
                distance: 100.,
            },
            day_phase,
            distance: false,
            calendar: [0; 3],
        };
        let mut sim = Simulation::new(1);
        sim.weather_context = Some(context(0.5));
        sim.advance_to(&set, &schedule, 1, &pose);
        let events = sim.drain_sound_events();
        let Some(SoundEvent::Start {
            particle, position, ..
        }) = events.first().copied()
        else {
            panic!("no sound started: {events:?}");
        };
        // The bank of the line nearest the listener: (4, 0, -1).
        assert!(Vec3::from(position).abs_diff_eq(Vec3::new(4., 0., -1.), 1e-5));
        assert_eq!(sim.sound_positions(), vec![(particle, position)]);
        let level = sim.sound_levels()[0].1;
        assert_eq!(level.volume, 64); // 0.5 x 127 = 63.5, to even
        assert_eq!(level.range.unwrap().distance, SoundDistance::Direct);
        // Later in the day the volume follows the curve.
        sim.weather_context = Some(context(1.));
        sim.advance_to(&set, &schedule, 2, &pose);
        assert_eq!(sim.sound_levels()[0].1.volume, 127);
        // Without a time of day it holds.
        sim.weather_context = None;
        sim.advance_to(&set, &schedule, 3, &pose);
        assert_eq!(sim.sound_levels()[0].1.volume, 127);
    }
}
