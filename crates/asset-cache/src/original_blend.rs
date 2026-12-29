//! Stage S3n: original motion blending, clip timing and lower-garment
//! (part 2) selection for the original-clip presentation path
//! (SPEC-motion-blend §0–§4). The frozen authored-calibration bodies never
//! reach this module.
//!
//! - Time is in 60 Hz ticks. A clip advances `dt × timing × 0.5 × rate`
//!   frames per update, so one cycle at rate 1 lasts `2 × frames / timing`
//!   ticks (`idl0`: 15 frames at 0.25 → 120 ticks) (§0.1).
//! - Each part slot keeps at most three layers. A new layer rises linearly
//!   from 0 to 1 over its blend-in `b` ticks (`b = 0` is one tick); the
//!   previous newest keeps its weight and is removed `b` ticks later; the
//!   oldest is forced to weight 1. Layers mix oldest → newest by weight:
//!   linear translation and scale, quaternion lerp with the short-way sign
//!   fix (renormalised; §6 leaves that LIKELY). There is no easing (§1.1).
//! - Locomotion changes blend over a constant 16 ticks, phase-matched; a
//!   speed change alone keeps the layer (§1.2, §1.3). One-shot clips use
//!   their op 0x05 command's blend-in (word 6) and blend-out (word 7 low 16
//!   bits); the return to locomotion after a finished one-shot uses the
//!   larger of its part-0 / part-1 blend-out, or 4 (§1.3, §2.1).
//! - Op 0x75: word 2 = 0 shows, non-zero hides; with D > 0 the mesh is
//!   hidden at once and, when the flag is 0, shown again after D ticks; a
//!   locomotion change shows main and sub and hides ranged (§4).
//! - Part 2 (skirt/robe bones) plays only when body info byte 9 ≠ 0, from
//!   the same request with the same blend (§3).
use crate::{character::LocalPose, original_playback::Blend};
use formats::motion::Motion;

/// Frames a clip advances per 60 Hz tick at rate 1, per unit of its stored
/// timing (§0.1: `dt × timing × 0.5 × rate`).
pub const FRAMES_PER_TICK: f32 = 0.5;
/// Locomotion change blend (§1.3, constant in the locomotion routine).
pub const LOCOMOTION_BLEND: u16 = 16;
/// Return-to-locomotion blend when no finished layer gives one (§1.3).
pub const RETURN_BLEND: u16 = 4;
/// Layers kept per part slot (§1.1).
pub const MAX_LAYERS: usize = 3;

/// One op 0x05 clip command's timing: the stretch D (word 1 high half; 0 =
/// the clip's own cycle), blend-in (word 6 low half) and blend-out (word 7
/// bits 0-15), all in ticks (§2.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Command {
    pub duration: u16,
    pub blend_in: u16,
    pub blend_out: u16,
}
impl Command {
    pub const fn new(duration: u16, blend_in: u16, blend_out: u16) -> Self {
        Self {
            duration,
            blend_in,
            blend_out,
        }
    }
    /// From the 36 data bytes after an op 0x05 header (words 1-9).
    pub fn from_data(data: &[u8; 36]) -> Self {
        let half = |at: usize| u16::from_le_bytes([data[at], data[at + 1]]);
        Self {
            duration: half(2),
            blend_in: half(20),
            blend_out: half(24),
        }
    }
    /// Loop count (word 7 bits 16-22; 0 = forever).
    pub fn loops(data: &[u8; 36]) -> u8 {
        data[26] & 0x7f
    }
    /// Half mode (word 7 bits 28-31): 0 whole, 1 first half, 2 second half.
    pub fn half_mode(data: &[u8; 36]) -> u8 {
        data[27] >> 4
    }
}

/// Spec §1.6 blend values (HumeM; other races use the same routines) for
/// one-shots whose routine command is not cached: (blend-in, blend-out).
pub mod table {
    /// `em0n` emote clips; `em00` (Bow) stretches over D = 152 ticks and
    /// `em02` (Wave) over 148 on every owned body (checked on the data).
    pub const EMOTE: (u16, u16) = (10, 10);
    pub const BOW_TICKS: u16 = 152;
    pub const WAVE_TICKS: u16 = 148;
    /// `res0` rest start, `res2` rest end then back to locomotion.
    pub const REST: (u16, u16) = (10, 20);
    /// `sit0` / `sit2`.
    pub const SIT: (u16, u16) = (10, 10);
    /// `dead`: death clip in, then the corpse loop at tick 116.
    pub const DEATH: u16 = 16;
    pub const CORPSE: u16 = 20;
    /// `stnd` (stand up): blend-in 0 (one tick), blend-out 20.
    pub const STAND: (u16, u16) = (0, 20);
    /// `cast` / `cabk` start.
    pub const CAST: (u16, u16) = (16, 10);
    /// `damg` flinch (overlay fade-out) and `gurd`/`pary` guard/parry.
    pub const FLINCH: (u16, u16) = (1, 24);
    pub const GUARD: (u16, u16) = (1, 16);
    /// Draw/stow (`in 0`/`out0`, class 0) and the first swings (`ati0..2`),
    /// used only by caches baked before the commands were cached.
    pub const DRAW: (u16, u16) = (8, 8);
    pub const SWING: (u16, u16) = (12, 20);
}

/// Blend length in ticks: zero is one tick (§1.1).
pub fn ticks(blend: u16) -> f32 {
    f32::from(blend.max(1))
}

/// §1.3: the larger finished part-0 / part-1 blend-out, else 4.
pub fn return_blend(part0: Option<u16>, part1: Option<u16>) -> u16 {
    match (part0, part1) {
        (None, None) => RETURN_BLEND,
        (a, b) => a.unwrap_or(0).max(b.unwrap_or(0)),
    }
}

/// One cycle of a clip at rate 1, in ticks (§0.1). Written as `2 × (n / t)`
/// so a fraction of it samples exactly as the fraction of `n / t` did.
pub fn cycle_ticks(clip: &Motion) -> f32 {
    2. * (f32::from(clip.frame_count.saturating_sub(1).max(1)) / clip.timing)
}

/// §1.2: the start time (ticks) of a replacing locomotion clip that keeps
/// the old clip's normalised phase, plus the phase it gains over the blend.
pub fn phase_matched(old: &Motion, old_ticks: f32, new: &Motion, rate: f32, blend: u16) -> f32 {
    let old_cycle = cycle_ticks(old);
    let new_cycle = cycle_ticks(new);
    let frames = |c: &Motion| f32::from(c.frame_count.saturating_sub(1).max(1));
    if old_cycle.is_nan() || old_cycle <= 0.001 || !new_cycle.is_finite() || !old_ticks.is_finite()
    {
        return 0.;
    }
    let phase = (old_ticks / old_cycle).rem_euclid(1.);
    // Second term in frames: timing × 0.5 × rate × b × new / old cycle;
    // in the new clip's ticks that is rate × b × new / old cycle.
    let ahead = rate * ticks(blend) * frames(new) / frames(old);
    (phase * new_cycle + ahead).rem_euclid(new_cycle)
}

#[derive(Clone, Debug, PartialEq)]
struct Layer<T> {
    payload: T,
    blend: Blend,
}

/// One part slot's layers, oldest first (§1.1). The payload is whatever
/// the owner samples a layer's pose from; the newest is the live request.
#[derive(Clone, Debug, PartialEq)]
pub struct Stack<T> {
    layers: Vec<Layer<T>>,
}
impl<T> Stack<T> {
    /// All layers including occluded retiring ones, in service order.
    pub fn snapshot(&self) -> Vec<(&T, crate::original_playback::BlendSnapshot)> {
        self.layers
            .iter()
            .map(|layer| (&layer.payload, layer.blend.snapshot()))
            .collect()
    }
    pub fn from_snapshot(
        layers: Vec<(T, crate::original_playback::BlendSnapshot)>,
    ) -> Result<Self, &'static str> {
        if layers.is_empty()
            || layers.len() > 16
            || layers[0].1.weight != 1.
            || layers
                .iter()
                .any(|(_, blend)| !(0. ..=1.).contains(&blend.weight))
        {
            return Err("invalid original blend stack extent");
        }
        let mut restored = Vec::with_capacity(layers.len());
        for (payload, blend) in layers {
            restored.push(Layer {
                payload,
                blend: Blend::from_snapshot(blend)?,
            });
        }
        Ok(Self { layers: restored })
    }
    /// A settled stack: one layer at full weight.
    pub fn new(payload: T) -> Self {
        let mut blend = Blend::new(1.).expect("unit blend");
        blend.advance(1.).expect("unit blend");
        Self {
            layers: vec![Layer { payload, blend }],
        }
    }
    /// Start a new layer blending in over `blend` ticks.
    pub fn start(&mut self, payload: T, blend: u16) {
        self.start_float(payload, ticks(blend))
            .expect("finite integer blend");
    }
    /// Native scheduler28 supplies a float duration; preserve fractions and
    /// validate it before changing any retained controller.
    pub fn start_float(&mut self, payload: T, duration: f32) -> Result<(), &'static str> {
        let blend = Blend::new(duration)?;
        let b = if duration == 0. { 1. } else { duration };
        if let Some(newest) = self.layers.last_mut() {
            newest.blend.supersede(b).expect("finite blend");
        }
        self.layers.push(Layer { payload, blend });
        let extra = self.layers.len().saturating_sub(MAX_LAYERS);
        for layer in &mut self.layers[..extra] {
            layer.blend.supersede(1.).expect("finite blend");
        }
        self.base();
        Ok(())
    }
    /// Advance every layer's weight and lifetime by `dt` ticks; retired
    /// layers are removed (the newest always stays).
    pub fn advance(&mut self, dt: f32) {
        let dt = if dt.is_finite() { dt.max(0.) } else { 0. };
        let newest = self.layers.len() - 1;
        let mut index = 0;
        self.layers.retain_mut(|layer| {
            let alive = layer.blend.advance(dt).unwrap_or(false);
            index += 1;
            alive || index - 1 == newest
        });
        self.base();
    }
    fn base(&mut self) {
        if let Some(first) = self.layers.first_mut() {
            first.blend.make_base();
        }
    }
    /// The layers that contribute, oldest first, with their weights: a
    /// layer under one already at full weight is skipped.
    pub fn active(&self) -> Vec<(&T, f32)> {
        let from = self
            .layers
            .iter()
            .rposition(|l| l.blend.weight() >= 1.)
            .unwrap_or(0);
        self.layers[from..]
            .iter()
            .enumerate()
            .map(|(i, l)| {
                let w = if i == 0 { 1. } else { l.blend.weight() };
                (&l.payload, w.clamp(0., 1.))
            })
            .collect()
    }
    pub fn len(&self) -> usize {
        self.layers.len()
    }
    pub fn is_empty(&self) -> bool {
        self.layers.is_empty()
    }
    /// Whether only one layer remains at full weight.
    pub fn settled(&self) -> bool {
        self.layers.len() == 1
    }
    pub fn newest(&self) -> &T {
        &self.layers.last().expect("nonempty stack").payload
    }
    pub fn newest_mut(&mut self) -> &mut T {
        &mut self.layers.last_mut().expect("nonempty stack").payload
    }
    /// Every layer below the newest (the retiring ones), oldest first.
    pub fn older_mut(&mut self) -> impl Iterator<Item = &mut T> {
        let n = self.layers.len() - 1;
        self.layers[..n].iter_mut().map(|l| &mut l.payload)
    }
    /// The newest layer's weight (0 → 1 while it blends in).
    pub fn newest_weight(&self) -> f32 {
        if self.layers.len() == 1 {
            1.
        } else {
            self.layers.last().unwrap().blend.weight()
        }
    }
}

/// Mix sampled layer poses oldest → newest (§1.1).
pub fn compose(
    poses: impl IntoIterator<Item = (LocalPose, f32)>,
) -> Result<LocalPose, crate::character::CharacterError> {
    let mut out: Option<LocalPose> = None;
    for (pose, weight) in poses {
        out = Some(match out {
            None => pose,
            Some(base) => base.mix_original(&pose, weight)?,
        });
    }
    out.ok_or(crate::character::CharacterError::Invalid(
        "empty original layer stack",
    ))
}

/// Weapon mesh slots of op 0x75 (word 3 low half).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeaponSlot {
    Main = 0,
    Sub = 1,
    Ranged = 2,
}

/// One op 0x75 command (§4): hide flag (word 2), slot (word 3 low), only
/// when engaged (word 3 high) and D (word 1 high, ticks).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Visibility {
    pub hide: bool,
    pub slot: WeaponSlot,
    pub engaged_only: bool,
    pub duration: u16,
}
impl Visibility {
    /// From the 12 data bytes after an op 0x75 header.
    pub fn from_data(data: &[u8]) -> Option<Self> {
        if data.len() != 12 {
            return None;
        }
        let word = |at: usize| u32::from_le_bytes(data[at..at + 4].try_into().unwrap());
        let slot = match word(8) & 0xffff {
            0 => WeaponSlot::Main,
            1 => WeaponSlot::Sub,
            2 => WeaponSlot::Ranged,
            _ => return None,
        };
        Some(Self {
            hide: word(4) != 0,
            slot,
            engaged_only: word(8) >> 16 != 0,
            duration: u16::from_le_bytes([data[2], data[3]]),
        })
    }
}

/// Weapon mesh visibility of main, sub and ranged (§4). Shown by default.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    shown: [bool; 3],
    /// Ticks until a temporary hide (D > 0, flag 0) shows the slot again.
    pending: [Option<f32>; 3],
}
impl Default for Shown {
    fn default() -> Self {
        Self {
            shown: [true; 3],
            pending: [None; 3],
        }
    }
}
impl Shown {
    pub fn snapshot(self) -> ([bool; 3], [Option<f32>; 3]) {
        (self.shown, self.pending)
    }
    pub fn from_snapshot(
        shown: [bool; 3],
        pending: [Option<f32>; 3],
    ) -> Result<Self, &'static str> {
        if pending.iter().flatten().any(|v| !v.is_finite() || *v <= 0.) {
            return Err("invalid visibility timer");
        }
        Ok(Self { shown, pending })
    }
    /// The state a locomotion change leaves: main and sub shown, ranged
    /// hidden.
    pub fn after_locomotion() -> Self {
        let mut shown = Self::default();
        shown.locomotion_change();
        shown
    }
    pub fn shown(&self, slot: WeaponSlot) -> bool {
        self.shown[slot as usize]
    }
    /// After every locomotion change a PC shows main and sub and hides the
    /// ranged slot (§4 polarity evidence).
    pub fn locomotion_change(&mut self) {
        self.shown = [true, true, false];
        self.pending = [None; 3];
    }
    /// Apply one op 0x75; `engaged` is the actor's engaged status.
    pub fn apply(&mut self, op: Visibility, engaged: bool) {
        if op.engaged_only && !engaged {
            return;
        }
        let i = op.slot as usize;
        if op.duration == 0 {
            self.shown[i] = !op.hide;
            self.pending[i] = None;
        } else {
            // Hidden at once; a show flag restores it after D ticks.
            self.shown[i] = false;
            self.pending[i] = (!op.hide).then_some(f32::from(op.duration));
        }
    }
    pub fn advance(&mut self, dt: f32) {
        for i in 0..3 {
            if let Some(left) = &mut self.pending[i] {
                *left -= dt;
                if *left <= 0. {
                    self.shown[i] = true;
                    self.pending[i] = None;
                }
            }
        }
    }
}

/// Part-2 (lower garment) selection (§3). `byte9` is body info byte 9.
pub mod part2 {
    /// Whether part-2 clips play: PC kinds only when byte 9 ≠ 0 (§3.1).
    pub fn plays(byte9: u8) -> bool {
        byte9 != 0
    }
    /// The bank index k = byte 9 − 1 (§3.2).
    pub fn bank(byte9: u8) -> Option<u8> {
        byte9.checked_sub(1).filter(|k| *k <= 1)
    }
    /// The movement part-2 file: MOVE + 3 + k (§3.2).
    pub fn movement_file(movement: u32, byte9: u8) -> Option<u32> {
        bank(byte9).map(|k| movement + 3 + u32::from(k))
    }
    /// The battle part-2 file: the race's battle companion bank k plus the
    /// main class (`companions` = the verified waist A/B bases; §3.2).
    pub fn battle_file(companions: [u16; 2], byte9: u8, class: u8) -> Option<u32> {
        bank(byte9).map(|k| u32::from(companions[usize::from(k)]) + u32::from(class))
    }
    /// The emote companion file for an emote in EMOTE + `index`: the
    /// caller's verified companion base k plus the index (1:1, §3.2).
    pub fn emote_file(companions: [u32; 2], byte9: u8, index: u32) -> Option<u32> {
        bank(byte9).map(|k| companions[usize::from(k)] + index)
    }
    /// Clip tags one request plays (§3.3): `xxx0` legs, `xxx1` upper body
    /// and, when byte 9 ≠ 0, `xxx2` garment, all with one shared blend. A
    /// jump plays `jmp0`, `run1` (at 0.4 × rate) and `jmp2`. Returns
    /// (tag, rate factor) per part.
    pub fn request(family: [u8; 3], byte9: u8) -> Vec<([u8; 4], f32)> {
        let tag = |f: [u8; 3], p: u8| [f[0], f[1], f[2], p];
        let mut out = vec![(tag(family, b'0'), 1.)];
        if family == *b"jmp" {
            out.push((*b"run1", 0.4));
        } else {
            out.push((tag(family, b'1'), 1.));
        }
        if plays(byte9) {
            out.push((tag(family, b'2'), 1.));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use formats::motion::{BoneTracks, Track};

    fn clip(tag: &[u8; 4], frames: u16, timing: f32) -> Motion {
        let track = |v: f32| Track {
            reference: 0,
            constant: v,
            samples: Vec::new(),
        };
        Motion {
            tag: *tag,
            record_offset: 0,
            header_word: 0,
            frame_count: frames + 1,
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

    #[test]
    fn a_cycle_lasts_two_frames_per_timing_in_ticks() {
        // §0.1: idl0 = 15 frames at timing 0.25 → 120 ticks (2 s), not 60.
        assert_eq!(cycle_ticks(&clip(b"idl0", 15, 0.25)), 120.);
        // Op 0x05 stretch: rate = 2 × (frames / timing) / D spans D ticks.
        let c = clip(b"ind0", 36, 0.5);
        let d = 72.;
        let rate = 2. * (36. / 0.5) / d;
        assert_eq!(d * 0.5 * FRAMES_PER_TICK * 2. * rate, 72.);
        assert_eq!(cycle_ticks(&c) / rate, d);
    }

    #[test]
    fn owned_clip_clocks_run_at_sixty_hertz_ticks() {
        // §0.1: the controller advances timing × 0.5 × rate frames per tick;
        // the presentation's period agrees (Galka idl0: 15 frames at 0.25).
        let Some(root) = owned_tests::reference() else {
            return;
        };
        use crate::character::Locomotion;
        use crate::original_playback::{Advance, Clock, Playback};
        let galka = crate::original_avatar::load(
            std::path::Path::new(&root),
            world_core::appearance::Appearance::Galka,
        )
        .unwrap();
        assert_eq!(galka.period(Locomotion::Idle).unwrap(), 120.);
        for state in [Locomotion::Idle, Locomotion::Walk, Locomotion::Run] {
            let ticks = galka.period(state).unwrap();
            let tag = match state {
                Locomotion::Idle => *b"idl0",
                Locomotion::Walk => *b"wlk0",
                _ => *b"run0",
            };
            let clip = galka.clips.iter().find(|c| c.tag == tag).unwrap();
            let mut clock = Clock::new(
                clip,
                Playback {
                    frame: 0.,
                    speed: 1.,
                    loops: 0,
                    length_override: 0.,
                },
            )
            .unwrap();
            let mut wraps = 0;
            for _ in 0..(ticks.round() as usize - 1) {
                if clock.advance(1.).unwrap() == Advance::Wrapped {
                    wraps += 1;
                }
            }
            assert_eq!(wraps, 0, "{state:?}");
            assert_eq!(clock.advance(1.).unwrap(), Advance::Wrapped, "{state:?}");
        }
    }
    #[test]
    fn layers_rise_linearly_retire_after_the_blend_and_keep_three() {
        let mut s = Stack::new('a');
        assert_eq!(s.active(), vec![(&'a', 1.)]);
        s.start('b', 16);
        s.advance(4.);
        let active = s.active();
        assert_eq!(active[0], (&'a', 1.));
        assert_eq!(active[1], (&'b', 0.25));
        s.advance(4.);
        assert_eq!(s.active()[1].1, 0.5);
        // The old layer is removed b ticks after the start.
        s.advance(8.);
        assert!(s.settled());
        assert_eq!(s.active(), vec![(&'b', 1.)]);
        // b = 0 is one tick (a cut).
        s.start('c', 0);
        assert_eq!(s.active()[1].1, 0.);
        s.advance(1.);
        assert_eq!(s.active(), vec![(&'c', 1.)]);
        // Rapid restarts keep at most three layers; the bottom is base.
        s.start('d', 10);
        s.advance(2.);
        s.start('e', 10);
        s.advance(2.);
        s.start('f', 10);
        assert_eq!(s.len(), 4);
        s.advance(1.);
        assert_eq!(s.len(), 3);
        let active = s.active();
        assert_eq!(active[0].1, 1.);
        // The previous newest keeps rising (it was still fading in).
        assert_eq!(*active[1].0, 'e');
        assert!((active[1].1 - 0.3).abs() < 1e-6);
        assert!((active[2].1 - 0.1).abs() < 1e-6);
    }

    #[test]
    fn return_blend_takes_the_larger_blend_out_or_four() {
        assert_eq!(return_blend(Some(8), Some(10)), 10);
        assert_eq!(return_blend(None, Some(20)), 20);
        assert_eq!(return_blend(None, None), 4);
        assert_eq!(ticks(0), 1.);
        assert_eq!(ticks(16), 16.);
    }

    #[test]
    fn locomotion_replacement_keeps_the_footfall_phase() {
        let walk = clip(b"wlk0", 16, 0.5); // 64 ticks
        let run = clip(b"run0", 12, 0.5); // 48 ticks
                                          // A quarter into walk → a quarter into run, plus the blend advance
                                          // rate × b × new/old frames.
        let start = phase_matched(&walk, 16., &run, 1., 16);
        assert!((start - (12. + 16. * 12. / 16.)).abs() < 1e-4);
        // Wraps into the new cycle.
        let start = phase_matched(&walk, 60., &run, 2., 16);
        assert!((0. ..48.).contains(&start));
    }

    #[test]
    fn op_0x05_words_six_and_seven_are_blend_in_and_packed_blend_out() {
        let mut data = [0u8; 36];
        data[2..4].copy_from_slice(&72u16.to_le_bytes());
        data[20..24].copy_from_slice(&8u32.to_le_bytes());
        data[24..28].copy_from_slice(&0x0001_0014u32.to_le_bytes());
        assert_eq!(Command::from_data(&data), Command::new(72, 8, 20));
        assert_eq!(Command::loops(&data), 1);
        data[24..28].copy_from_slice(&0x2001_0000u32.to_le_bytes());
        assert_eq!(Command::from_data(&data).blend_out, 0);
        assert_eq!(Command::half_mode(&data), 2);
        data[24..28].copy_from_slice(&0x003f_000au32.to_le_bytes());
        assert_eq!((Command::loops(&data), Command::half_mode(&data)), (63, 0));
    }

    #[test]
    fn op_0x75_zero_shows_nonzero_hides_and_d_hides_temporarily() {
        let op = |hide: u32, slot: u32, engaged: u32, d: u16| {
            let mut data = vec![0u8; 12];
            data[2..4].copy_from_slice(&d.to_le_bytes());
            data[4..8].copy_from_slice(&hide.to_le_bytes());
            data[8..12].copy_from_slice(&(slot | engaged << 16).to_le_bytes());
            Visibility::from_data(&data).unwrap()
        };
        let mut v = Shown::default();
        v.locomotion_change();
        assert!(v.shown(WeaponSlot::Main) && v.shown(WeaponSlot::Sub));
        assert!(!v.shown(WeaponSlot::Ranged));
        // 0 = show (the handbell `lc11` shows the ranged item).
        v.apply(op(0, 2, 0, 0), false);
        assert!(v.shown(WeaponSlot::Ranged));
        v.apply(op(1, 2, 0, 0), false);
        assert!(!v.shown(WeaponSlot::Ranged));
        // Only while engaged.
        v.apply(op(1, 0, 1, 0), false);
        assert!(v.shown(WeaponSlot::Main));
        v.apply(op(1, 0, 1, 0), true);
        assert!(!v.shown(WeaponSlot::Main));
        // D > 0 with flag 0: hidden now, shown after D ticks.
        v.apply(op(0, 1, 0, 30), false);
        assert!(!v.shown(WeaponSlot::Sub));
        v.advance(29.);
        assert!(!v.shown(WeaponSlot::Sub));
        v.advance(1.);
        assert!(v.shown(WeaponSlot::Sub));
        // D > 0 with a hide flag stays hidden.
        v.apply(op(1, 1, 0, 30), false);
        v.advance(60.);
        assert!(!v.shown(WeaponSlot::Sub));
        assert!(Visibility::from_data(&[0; 12][..]).is_some());
        let mut bad = [0u8; 12];
        bad[8] = 3;
        assert!(Visibility::from_data(&bad).is_none());
    }

    #[test]
    fn part_two_follows_byte_nine_with_the_shared_request() {
        assert_eq!(
            part2::request(*b"idl", 0),
            vec![(*b"idl0", 1.), (*b"idl1", 1.)]
        );
        assert_eq!(
            part2::request(*b"btl", 2),
            vec![(*b"btl0", 1.), (*b"btl1", 1.), (*b"btl2", 1.)]
        );
        assert_eq!(
            part2::request(*b"jmp", 1),
            vec![(*b"jmp0", 1.), (*b"run1", 0.4), (*b"jmp2", 1.)]
        );
        // HumeM: MOVE 7072 → 7075 / 7076; battle 9800 / 9928 + class.
        assert_eq!(part2::movement_file(7072, 1), Some(7075));
        assert_eq!(part2::movement_file(7072, 2), Some(7076));
        assert_eq!(part2::movement_file(7072, 0), None);
        assert_eq!(part2::battle_file([9800, 9928], 1, 4), Some(9804));
        assert_eq!(part2::battle_file([9800, 9928], 2, 4), Some(9932));
        assert_eq!(part2::emote_file([10120, 10184], 2, 3), Some(10187));
        assert_eq!(part2::bank(3), None);
    }
}
