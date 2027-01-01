//! Target cursor and floating damage numbers over the world, drawn with the
//! owned `menu anc_l` and `menu dmgnum` art from the name-colour cache
//! (`FFXI_UI_NAMECOL`, version 2). Without that cache neither is drawn.
//!
//! Cursor (original): a 2-D flipbook sprite at the target's name anchor,
//! 20 x 32 menu units above it, pointing down; the frame moves every 4 ticks
//! through 6 frames; colour 0xE0808080. While a sub-target is chosen the main
//! cursor sits 10 units higher and a second cursor, tinted by range, marks
//! the sub-target (stage S3j: `PlayState::sub_target_mark`).
//!
//! Damage numbers (original, stage S3k): every action result whose message
//! has a number class (1 damage, 2 recovery, 3 miss) runs the `damv` /
//! `curv` / `misv` scheduler of ROM/0/27.DAT. Scheduler delays are waits
//! after a command, so `damv` starts generator dam0 at tick 0 and dam1 at
//! tick 2 (`misv` starts both at tick 0); each emits one number particle
//! drawn with the `dmgnum` glyphs ("%d" of the value, the ':' glyph for
//! `misv`), centred on the particle. Particle 0 is the number: a squash and
//! stretch pop (width 0 -> 1.42 -> 1, height 0.1 -> 1.32 -> 1), a hop of
//! about 0.09 units that lands and settles, full alpha to tick 29 and gone
//! by tick 48. Particle 1 is a larger copy (1.4 x 1.6) that bursts and fades
//! (red for damage, blue for recovery, purple for a miss). The miss mark is
//! pale green, starts tilted 39 degrees and swings upright. All keyframes
//! are the decoded curves ([`PARTICLES`]). Colour of particle 0 for damage
//! and recovery is the number's own colour, which the original takes from
//! the message's chat-log colour; the engine's log has no colours, so the
//! owned `hpcol` red (damage taken), `ncol` green (recovery) or neutral are
//! used (authored use of owned colours). The anchor joint is unknown: the
//! original name anchor (overhead point) is used, with the particles' decoded
//! start offsets below it. Glyph size is screen width x 0.002344 x the name
//! size factor x the particle scale. The halo's draw mode ('H') is LIKELY
//! additive; it is alpha-blended here, drawn behind the number. The original
//! option (0x13) defaults to 0 = off, so numbers are OFF unless
//! `FFXI_DAMAGE_NUMBERS=1` (or `2`; the original's "numbers only" log mode
//! is not reproduced: the log keeps every line).
//!
//! A weapon skill shows one number, the total of its hits (they resolve on
//! one tick). ENGINE-AUTHORED: it is [`SKILL_SIZE`] times an ordinary
//! number, pale gold when it is yours, and stands above the ordinary ones,
//! so the swing beside it stays readable.
use super::project_point;
use crate::play::PlayState;
use asset_cache::ui_combat::{Glyph, NameColours, CURSOR_FRAMES, CURSOR_H, CURSOR_W, MISS_GLYPH};
use glam::{Mat4, Vec3};
use renderer::overlay::OverlayRenderer;
use world_core::battle::{Kind, Source};

/// Ticks per cursor frame.
pub const CURSOR_TICKS: u64 = 4;
/// Main cursor colour, A R G B (0x80 = neutral colour).
pub const CURSOR_COLOUR: [u8; 4] = [0xe0, 0x80, 0x80, 0x80];
/// Sub-target cursor colours by range, A R G B.
pub const SUB_IN_RANGE: [u8; 4] = [0xe0, 0x40, 0x40, 0xd0];
pub const SUB_RANGE_EDGE: [u8; 4] = [0xe0, 0xd0, 0xd0, 0x40];
pub const SUB_OUT_OF_RANGE: [u8; 4] = [0xe0, 0xd0, 0x40, 0x40];
/// Menu units the main cursor rises while a sub-target cursor is shown.
pub const SUB_TARGET_LIFT: f32 = 10.;
/// At most this many numbers float at once (oldest replaced).
const MAX_NUMBERS: usize = 16;
/// At most this many glyphs per number (the original's limit).
const MAX_GLYPHS: usize = 16;
/// re892: the engine font size at which a digit's drawn height is measured
/// to size the damage numbers to the glyph art's height.
const NUMBER_REFERENCE: f32 = 56.;
/// ENGINE-AUTHORED: a weapon skill's number against an ordinary one, how far
/// above its place it stands (in its own heights: clear of an ordinary number
/// there, both at the height of their pop) and its colour (0x80 = 1.0).
pub const SKILL_SIZE: f32 = 1.25;
const SKILL_LIFT: f32 = 1.2;
const SKILL_COLOUR: [u8; 4] = [0xff, 0x80, 0x73, 0x46];
/// Scheduler length in ticks (every particle has ended by then).
const NUMBER_LIFE: u64 = 60;

/// A decoded curve: (t, value) points ending at t = 1; the first value is
/// replaced by the property's initial value. `ease` selects the per-segment
/// quadratic ease-in-out.
#[derive(Clone, Copy, Debug)]
pub struct Curve {
    pub points: &'static [(f32, f32)],
    pub ease: bool,
}

impl Curve {
    /// The value at `t` (0..1) with `initial` in place of the first point.
    pub fn at(&self, t: f32, initial: f32) -> f32 {
        let value = |i: usize| if i == 0 { initial } else { self.points[i].1 };
        let t = t.clamp(0., 1.);
        let Some(i) = self.points.windows(2).position(|w| t <= w[1].0) else {
            return value(self.points.len() - 1);
        };
        let (t0, t1) = (self.points[i].0, self.points[i + 1].0);
        let (a, b) = (value(i), value(i + 1));
        let u = if t1 > t0 { (t - t0) / (t1 - t0) } else { 1. };
        if !self.ease {
            a + (b - a) * u
        } else if u < 0.5 {
            a + (b - a) * 2. * u * u
        } else {
            b - (b - a) * 2. * (1. - u) * (1. - u)
        }
    }
    /// The largest value the curve reaches (with `initial` first).
    fn max(&self, initial: f32) -> f32 {
        self.points[1..].iter().fold(initial, |m, p| m.max(p.1))
    }
}

const fn linear(points: &'static [(f32, f32)]) -> Curve {
    Curve {
        points,
        ease: false,
    }
}
const fn ease(points: &'static [(f32, f32)]) -> Curve {
    Curve { points, ease: true }
}

/// "*" (the initial value) in a curve's first point.
const INIT: f32 = 0.;
/// The decoded keyframe time 0.318 (not 1 / pi).
#[allow(clippy::approx_constant)]
const T_0318: f32 = 0.318;
const C0PY: Curve = ease(&[
    (0., 0.),
    (0.136, -0.094),
    (0.363, 0.026),
    (0.486, 0.),
    (1., 0.),
]);
const M0PY: Curve = ease(&[
    (0., 0.),
    (0.136, 0.06),
    (0.363, -0.02),
    (0.486, 0.),
    (1., 0.),
]);
const D0SX: Curve = linear(&[
    (0., INIT),
    (0.116, 0.46),
    (0.23, 1.42),
    (0.293, 0.90),
    (0.323, 1.),
    (1., 1.),
]);
const D0SY: Curve = linear(&[
    (0., INIT),
    (0.0914, 1.32),
    (0.195, 0.90),
    (0.278, 1.172),
    (T_0318, 1.),
    (1., 1.),
]);
const C0SX: Curve = linear(&[
    (0., INIT),
    (0.116, 1.40),
    (0.23, 0.5604),
    (0.293, 1.26),
    (0.323, 1.),
    (1., 1.),
]);
const C0SY: Curve = linear(&[
    (0., INIT),
    (0.108, 0.32),
    (0.195, 1.48),
    (0.278, 0.972),
    (T_0318, 1.),
    (1., 1.),
]);
const C0CA: Curve = linear(&[(0., INIT), (0.0671, 0.5), (0.609, 0.5), (1., 0.)]);
const K001: Curve = linear(&[
    (0., INIT),
    (0.122, 2.82),
    (0.383, 1.),
    (0.863, 1.),
    (1., 2.24),
]);
const K002: Curve = linear(&[
    (0., INIT),
    (0.125, 1.35),
    (0.286, 0.88),
    (0.377, 1.),
    (0.838, 1.),
    (1., 0.),
]);
const C1SX: Curve = ease(&[
    (0., INIT),
    (0.164, 2.6),
    (0.408, 1.12),
    (0.863, 1.12),
    (1., 1.12),
]);
const C1SY: Curve = linear(&[
    (0., INIT),
    (0.125, 1.35),
    (0.286, 0.88),
    (0.377, 1.12),
    (0.838, 1.12),
    (1., 0.),
]);
const M1SX: Curve = linear(&[
    (0., INIT),
    (0.139, 1.7),
    (0.383, 1.),
    (0.863, 1.),
    (1., 2.24),
]);
const M1SY: Curve = linear(&[
    (0., INIT),
    (0.1, 1.57),
    (0.286, 0.88),
    (0.377, 1.),
    (0.838, 1.),
    (1., 0.),
]);
const C1CA: Curve = linear(&[
    (0., INIT),
    (0.125, 0.62),
    (0.205, 0.36),
    (0.33, 0.18),
    (0.534, 0.18),
    (1., 0.),
]);
const M1RZ: Curve = linear(&[
    (0., INIT),
    (0.282, -0.04),
    (0.406, 0.01),
    (0.462, 0.),
    (1., 0.),
]);

/// One number particle of a scheduler (decoded generator data).
#[derive(Clone, Copy, Debug)]
pub struct Particle {
    /// Scheduler tick it is emitted at.
    pub start: u64,
    /// Life in ticks.
    pub life: u64,
    /// Start offset below the anchor (engine Y points down).
    pub y: f32,
    /// Initial scale (x, y).
    pub scale: (f32, f32),
    /// Fixed colour R G B (0x80 = 1.0), or `None` for the number's own.
    pub colour: Option<[u8; 3]>,
    pub rise: Curve,
    pub sx: Curve,
    pub sy: Curve,
    pub alpha: Curve,
    /// Initial z rotation (radians) and its curve (in units of pi).
    pub rot: Option<(f32, Curve)>,
}

/// `damv`/`curv`/`misv` (class 1, 2, 3): particle 0 (the number) and
/// particle 1 (the halo copy).
pub const PARTICLES: [[Particle; 2]; 3] = [
    [
        Particle {
            start: 0,
            life: 48,
            y: 0.33,
            scale: (0., 0.1),
            colour: None,
            rise: C0PY,
            sx: D0SX,
            sy: D0SY,
            alpha: C0CA,
            rot: None,
        },
        Particle {
            start: 2,
            life: 48,
            y: 0.33,
            scale: (1.4, 1.6),
            colour: Some([0x96, 0x26, 0x26]),
            rise: C0PY,
            sx: K001,
            sy: K002,
            alpha: C1CA,
            rot: None,
        },
    ],
    [
        Particle {
            start: 0,
            life: 48,
            y: 0.44,
            scale: (0., 0.1),
            colour: None,
            rise: C0PY,
            sx: C0SX,
            sy: C0SY,
            alpha: C0CA,
            rot: None,
        },
        Particle {
            start: 2,
            life: 48,
            y: 0.44,
            scale: (1.4, 1.6),
            colour: Some([0x26, 0x3c, 0xaa]),
            rise: C0PY,
            sx: C1SX,
            sy: C1SY,
            alpha: C1CA,
            rot: None,
        },
    ],
    [
        Particle {
            start: 0,
            life: 46,
            y: 0.40,
            scale: (0., 0.1),
            colour: Some([0x7a, 0x8c, 0x7a]),
            rise: M0PY,
            sx: D0SX,
            sy: D0SY,
            alpha: C0CA,
            rot: Some((0.681, M1RZ)),
        },
        Particle {
            start: 0,
            life: 48,
            y: 0.398,
            scale: (1.4, 1.7),
            colour: Some([0x46, 0x0f, 0x64]),
            rise: M0PY,
            sx: M1SX,
            sy: M1SY,
            alpha: C1CA,
            rot: Some((0.698, M1RZ)),
        },
    ],
];

/// A particle's state at one tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    /// World units above the anchor (negative = below).
    pub up: f32,
    pub scale: (f32, f32),
    /// Opacity, 0..1: the curve value x 255 is the alpha byte, and 0.5
    /// (0x7F) is already fully opaque in the 0x80 convention.
    pub alpha: f32,
    /// Z rotation in radians.
    pub rot: f32,
}

impl Particle {
    /// The pose at scheduler tick `age`, or `None` before or after its life.
    pub fn pose(&self, age: u64) -> Option<Pose> {
        let a = age.checked_sub(self.start).filter(|a| *a < self.life)?;
        let t = a as f32 / self.life as f32;
        Some(Pose {
            up: -(self.y + self.rise.at(t, 0.)),
            scale: (self.sx.at(t, self.scale.0), self.sy.at(t, self.scale.1)),
            alpha: (self.alpha.at(t, 0.) * 2.).clamp(0., 1.),
            rot: self.rot.map_or(0., |(r, c)| {
                c.at(t, r / std::f32::consts::PI) * std::f32::consts::PI
            }),
        })
    }
    /// The largest scale reached (x, y), for a fixed canvas.
    fn max_scale(&self) -> (f32, f32) {
        (self.sx.max(self.scale.0), self.sy.max(self.scale.1))
    }
}

/// The cursor frame shown at `ticks`.
pub fn cursor_frame(ticks: u64) -> usize {
    (ticks / CURSOR_TICKS % CURSOR_FRAMES as u64) as usize
}

/// Top-left pixel of the main cursor: centred on the anchor, its bottom on
/// it, raised 10 menu units while a sub-target cursor is shown.
pub fn cursor_origin(
    anchor: (f32, f32),
    size: (u32, u32),
    scale: f32,
    sub_target: bool,
) -> (f32, f32) {
    let lift = if sub_target {
        SUB_TARGET_LIFT * scale
    } else {
        0.
    };
    (
        anchor.0 - size.0 as f32 * 0.5,
        anchor.1 - size.1 as f32 - lift,
    )
}

/// The sub-target cursor colour: distance is centre to centre minus both
/// radii; within 0.5 of the range edge is yellow, past it (or at 25 or
/// more) red, else blue.
pub fn sub_target_colour(distance: f32, range: f32) -> [u8; 4] {
    if !distance.is_finite() || distance >= 25. || distance > range + 0.5 {
        SUB_OUT_OF_RANGE
    } else if (distance - range).abs() <= 0.5 {
        SUB_RANGE_EDGE
    } else {
        SUB_IN_RANGE
    }
}

/// The number class of an original battle message: 1 damage, 2 recovery,
/// 3 miss / no effect, 0 none. Lists from the reader spec (partial: they
/// cover every message the engine's events map to).
pub fn number_class(message: u16) -> u8 {
    const DAMAGE: &[u16] = &[
        1, 2, 33, 44, 67, 77, 110, 152, 157, 161, 162, 163, 164, 165, 166, 167, 168, 169, 185, 187,
        196, 197, 223, 225, 226, 227, 228, 229, 252, 264, 265, 274, 275, 281, 288, 289, 290, 291,
        292, 293, 294, 295, 296, 297, 298, 299, 300, 301, 302, 317, 352, 353, 366, 379, 413,
    ];
    const RECOVERY: &[u16] = &[
        7, 24, 25, 26, 102, 103, 122, 132, 224, 238, 263, 276, 306, 318, 367, 373, 382, 383, 384,
        385, 386, 387, 388, 389, 390, 391, 392, 393, 394, 395, 396, 397, 398,
    ];
    const MISS: &[u16] = &[
        14, 15, 30, 31, 32, 63, 69, 70, 75, 76, 85, 86, 114, 137, 139, 153, 156, 158, 188, 189,
        282, 283, 284, 354, 355,
    ];
    if DAMAGE.contains(&message) {
        1
    } else if RECOVERY.contains(&message) {
        2
    } else if MISS.contains(&message) {
        3
    } else {
        0
    }
}

/// Who a number floats over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Over {
    Player,
    Actor(u32),
}

/// A number to show for one battle event: message, value, where, and
/// whether the player is the one taking it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spawn {
    pub message: u16,
    pub value: u32,
    pub over: Over,
    pub incoming: bool,
    /// Whether a weapon skill dealt it.
    pub skill: bool,
}

/// The numbers of the feed entries `fresh` (host tick, event), in order: the
/// hits of one weapon skill (same tick, same body) are one number, their
/// total, and a miss only when none of them landed.
pub fn numbers<'a>(fresh: impl Iterator<Item = (u64, &'a Kind)>) -> Vec<Spawn> {
    let mut out: Vec<(u64, Spawn)> = Vec::new();
    for (tick, s) in fresh.filter_map(|(tick, kind)| Some((tick, spawn(kind)?))) {
        let same = out.iter_mut().find(|(t, o)| {
            s.skill && o.skill && *t == tick && (o.over, o.incoming) == (s.over, s.incoming)
        });
        match same {
            Some((_, o)) => {
                if s.value > 0 {
                    o.message = s.message;
                }
                o.value += s.value;
            }
            None => out.push((tick, s)),
        }
    }
    out.into_iter().map(|(_, s)| s).collect()
}

/// The original message of an engine event that carries a number (the same
/// ids the battle log writes).
pub fn spawn(kind: &Kind) -> Option<Spawn> {
    let s = match *kind {
        Kind::Hit {
            opponent,
            outgoing,
            amount,
            source,
            ..
        } => {
            let landed = amount > 0;
            let message = match source {
                Source::Strike => [15, 1][usize::from(landed)],
                Source::Ranged => [354, 352][usize::from(landed)],
                Source::FastBlade
                | Source::HeavySwing
                | Source::WaspSting
                | Source::ThousandNeedles
                | Source::Combo
                | Source::WeaponSkill(_)
                | Source::Shadow(_) => [188, 185][usize::from(landed)],
                Source::Real(_) | Source::Lingering(_) | Source::Prototype(_) if landed => 2,
                _ => return None,
            };
            Spawn {
                message,
                value: amount.into(),
                over: if outgoing {
                    Over::Actor(opponent.npc_id())
                } else {
                    Over::Player
                },
                incoming: !outgoing,
                skill: matches!(message, 185 | 188),
            }
        }
        Kind::Healed { amount, source } => Spawn {
            message: if matches!(
                source,
                Source::Real(_) | Source::Lingering(_) | Source::Prototype(_)
            ) {
                7
            } else {
                24
            },
            value: amount.into(),
            over: Over::Player,
            incoming: false,
            skill: false,
        },
        Kind::MagicResisted {
            opponent,
            divisor: 0,
            ..
        } => Spawn {
            message: 85,
            value: 0,
            over: Over::Actor(opponent.npc_id()),
            incoming: false,
            skill: false,
        },
        _ => return None,
    };
    (number_class(s.message) != 0).then_some(s)
}

/// Glyph indices for a number: "%d" of the value, or "Miss!" for class 3.
pub fn glyphs(class: u8, value: u32) -> Vec<usize> {
    if class == 3 {
        return vec![MISS_GLYPH];
    }
    value
        .to_string()
        .bytes()
        .take(MAX_GLYPHS)
        .map(|c| usize::from(c - b'0'))
        .collect()
}

/// Bilinear sample of an RGBA image at texel-space (x, y).
fn sample(rgba: &[u8], size: (usize, usize), x: f32, y: f32) -> [f32; 4] {
    let x = x.clamp(0., (size.0 - 1) as f32);
    let y = y.clamp(0., (size.1 - 1) as f32);
    let (x0, y0) = (x.floor() as usize, y.floor() as usize);
    let (x1, y1) = ((x0 + 1).min(size.0 - 1), (y0 + 1).min(size.1 - 1));
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let at = |x: usize, y: usize, c: usize| f32::from(rgba[(y * size.0 + x) * 4 + c]);
    std::array::from_fn(|c| {
        let top = at(x0, y0, c) * (1. - fx) + at(x1, y0, c) * fx;
        let bottom = at(x0, y1, c) * (1. - fx) + at(x1, y1, c) * fx;
        top * (1. - fy) + bottom * fy
    })
}

/// Draws `src` (texels, 0x80-opaque alpha) scaled into `dst` at `at` with
/// size `out`, modulated by an A R G B colour (0x80 = neutral colour; alpha
/// as a plain 0..255 factor on the doubled texel alpha).
fn blit(
    dst: &mut [u8],
    dst_w: usize,
    src: (&[u8], (usize, usize)),
    at: usize,
    out: (usize, usize),
    argb: [u8; 4],
) {
    let (rgba, size) = src;
    let tint = [argb[1], argb[2], argb[3]].map(|v| f32::from(v) / 128.);
    let alpha = f32::from(argb[0]) / 255.;
    for y in 0..out.1 {
        for x in 0..out.0 {
            let s = sample(
                rgba,
                size,
                (x as f32 + 0.5) * size.0 as f32 / out.0 as f32 - 0.5,
                (y as f32 + 0.5) * size.1 as f32 / out.1 as f32 - 0.5,
            );
            let p = &mut dst[(y * dst_w + at + x) * 4..][..4];
            for c in 0..3 {
                p[c] = (s[c] * tint[c]).round().clamp(0., 255.) as u8;
            }
            p[3] = ((s[3] * 2.).min(255.) * alpha).round().clamp(0., 255.) as u8;
        }
    }
}

/// The cursor frame scaled by `scale`, tinted.
pub fn cursor_pixels(frame: &[u8], scale: f32, argb: [u8; 4]) -> ((u32, u32), Vec<u8>) {
    let w = ((CURSOR_W as f32 * scale).round() as usize).max(1);
    let h = ((CURSOR_H as f32 * scale).round() as usize).max(1);
    let mut out = vec![0; w * h * 4];
    blit(&mut out, w, (frame, (CURSOR_W, CURSOR_H)), 0, (w, h), argb);
    ((w as u32, h as u32), out)
}

/// A number's glyphs laid out left to right at `scale` (pixels per menu unit).
pub fn number_pixels(
    digits: &[Glyph],
    indices: &[usize],
    scale: f32,
    argb: [u8; 4],
) -> Option<((u32, u32), Vec<u8>)> {
    let glyphs: Vec<&Glyph> = indices
        .iter()
        .map(|i| digits.get(*i))
        .collect::<Option<_>>()?;
    // re892: with the engine font chosen the digits are that font drawn at
    // the glyphs' height (sharp at any size), not the scaled glyph art; the
    // miss mark keeps its art.
    if let Some(face) = ui::font::engine_text_face() {
        if indices.iter().all(|i| *i < 10) {
            let text: String = indices
                .iter()
                .map(|i| char::from(b'0' + *i as u8))
                .collect();
            let h = glyphs
                .iter()
                .map(|g| f32::from(g.screen.1))
                .fold(0., f32::max)
                * scale;
            let tint = [argb[1], argb[2], argb[3]].map(|v| f32::from(v) / 128.);
            // The bold text face (the glyph art's digits are bold), sized so
            // a digit's drawn height (with its dark edge) is the art's
            // (re908: the outline font's bold figures).
            let face = face.styled(ui::font::Style::Figure);
            let size = NUMBER_REFERENCE * h
                / ui::font::raster_line(&face, "0", NUMBER_REFERENCE, [1.; 3], 1.)
                    .map_or(NUMBER_REFERENCE, |((_, rh), _)| rh as f32);
            return ui::font::raster_line(&face, &text, size, tint, f32::from(argb[0]) / 255.);
        }
    }
    let size = |g: &Glyph| {
        (
            ((f32::from(g.screen.0) * scale).round() as usize).max(1),
            ((f32::from(g.screen.1) * scale).round() as usize).max(1),
        )
    };
    let w: usize = glyphs.iter().map(|g| size(g).0).sum();
    let h = glyphs.iter().map(|g| size(g).1).max()?;
    let mut out = vec![0; w * h * 4];
    // re894: with the game font the digit art is drawn sharp at its size
    // (its own pixels and edge, ui::font::sharp's pixel look), not scaled
    // bilinearly; art it cannot rebuild keeps the scaled drawing. re913:
    // magnified, rebuilt clean (smooth edges, its own shading) instead.
    let arts: Option<Vec<_>> = glyphs
        .iter()
        .map(|g| ui::font::sharp::pixel_art(usize::from(g.size.0), usize::from(g.size.1), &g.rgba))
        .collect();
    if let Some(arts) = arts {
        let tint = [argb[1], argb[2], argb[3]].map(|v| f32::from(v) / 128.);
        let alpha = f32::from(argb[0]) / 255.;
        let mut x = 0;
        for (g, art) in glyphs.iter().zip(arts) {
            let s = size(g);
            let (x0, y0) = (x as i32, (h - s.1) as i32);
            let (x1, y1) = (x0 + s.0 as i32, y0 + s.1 as i32);
            // The art's 0x80-scale alpha reads as opaque, as drawn before.
            let full = (art.opacity() * 2.).min(1.) / art.opacity().max(1e-3);
            art.draw_clean(
                x0 as f32,
                y0 as f32,
                s.0 as f32,
                s.1 as f32,
                &mut |px, py, cov, ink| {
                    if px < x0 || py < y0 || px >= x1 || py >= y1 {
                        return;
                    }
                    let p = &mut out[(py as usize * w + px as usize) * 4..][..4];
                    let rgb = ink.on([255; 3]);
                    for c in 0..3 {
                        p[c] = (f32::from(rgb[c]) * tint[c]).round().clamp(0., 255.) as u8;
                    }
                    p[3] = ((cov * full).min(1.) * alpha * 255.)
                        .round()
                        .clamp(0., 255.) as u8;
                },
            );
            x += s.0;
        }
        return Some(((w as u32, h as u32), out));
    }
    let mut x = 0;
    for g in glyphs {
        let s = size(g);
        // Glyphs share the bottom line.
        let row = (h - s.1) * w;
        blit(
            &mut out[row * 4..],
            w,
            (&g.rgba, (usize::from(g.size.0), usize::from(g.size.1))),
            x,
            s,
            argb,
        );
        x += s.0;
    }
    Some(((w as u32, h as u32), out))
}

/// Draws `src` (straight RGBA) into a `canvas` centred, scaled by `scale`
/// and turned by `rot` radians (clockwise on screen), with a transparent
/// border. re899: the centre is the raster's own centre placed on whole
/// canvas pixels, so at unit scale and upright the drawn image is the
/// raster's texels unchanged (a sharp number stays sharp at rest) whatever
/// the parity of the two sizes.
pub fn transformed(
    src: (&[u8], (usize, usize)),
    canvas: (usize, usize),
    scale: (f32, f32),
    rot: f32,
) -> Vec<u8> {
    let (rgba, size) = src;
    let mut out = vec![0; canvas.0 * canvas.1 * 4];
    if scale.0 <= 1e-4 || scale.1 <= 1e-4 || size.0 == 0 || size.1 == 0 {
        return out;
    }
    let (sin, cos) = rot.sin_cos();
    let (hx, hy) = (size.0 as f32 * 0.5, size.1 as f32 * 0.5);
    // The raster's top-left on a whole pixel (half a pixel up-left of the
    // exact centre when the sizes' parity differs).
    let (ox, oy) = (
        (canvas.0 as isize - size.0 as isize).div_euclid(2) as f32,
        (canvas.1 as isize - size.1 as isize).div_euclid(2) as f32,
    );
    let (cx, cy) = (ox + hx, oy + hy);
    let at = |x: isize, y: isize, c: usize| -> f32 {
        if x < 0 || y < 0 || x >= size.0 as isize || y >= size.1 as isize {
            0.
        } else {
            f32::from(rgba[(y as usize * size.0 + x as usize) * 4 + c])
        }
    };
    for y in 0..canvas.1 {
        for x in 0..canvas.0 {
            let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
            // Inverse rotation, then inverse scale, into source texels.
            let (rx, ry) = (dx * cos + dy * sin, -dx * sin + dy * cos);
            let (sx, sy) = (rx / scale.0 + hx - 0.5, ry / scale.1 + hy - 0.5);
            if sx < -1. || sy < -1. || sx > size.0 as f32 || sy > size.1 as f32 {
                continue;
            }
            let (x0, y0) = (sx.floor() as isize, sy.floor() as isize);
            let (fx, fy) = (sx - x0 as f32, sy - y0 as f32);
            let w = [
                (1. - fx) * (1. - fy),
                fx * (1. - fy),
                (1. - fx) * fy,
                fx * fy,
            ];
            let taps = [(x0, y0), (x0 + 1, y0), (x0, y0 + 1), (x0 + 1, y0 + 1)];
            // Alpha-weighted colour so transparent texels add no dark fringe.
            let alpha: f32 = (0..4).map(|i| at(taps[i].0, taps[i].1, 3) * w[i]).sum();
            if alpha <= 0. {
                continue;
            }
            let p = &mut out[(y * canvas.0 + x) * 4..][..4];
            for (c, v) in p.iter_mut().take(3).enumerate() {
                let sum: f32 = (0..4)
                    .map(|i| at(taps[i].0, taps[i].1, c) * at(taps[i].0, taps[i].1, 3) * w[i])
                    .sum();
                *v = (sum / alpha).round().clamp(0., 255.) as u8;
            }
            p[3] = alpha.round().clamp(0., 255.) as u8;
        }
    }
    out
}

/// The canvas a particle needs over its whole life for a `size` number.
fn canvas(p: &Particle, size: (u32, u32)) -> (usize, usize) {
    let (mx, my) = p.max_scale();
    let (mx, my) = (mx.max(1.), my.max(1.));
    let (w, h) = (size.0 as f32, size.1 as f32);
    let (w, h) = if p.rot.is_some() {
        let d = w.hypot(h) * mx.max(my);
        (d, d)
    } else {
        (w * mx, h * my)
    };
    (w.ceil() as usize + 2, h.ceil() as usize + 2)
}

/// re899: the top-left screen pixel of a number layer's canvas `room`
/// whose raster (`raster`, placed by [`transformed`] on whole canvas pixels)
/// is centred on `at`: the raster's own top-left is rounded to a whole
/// screen pixel, so the number and its halo copy (the same raster size in
/// canvases of other sizes) land on the same pixels, and the sharp texels
/// meet the screen's.
pub fn number_origin(at: (f32, f32), room: (u32, u32), raster: (u32, u32)) -> (f32, f32) {
    let offset =
        |room: u32, raster: u32| (i64::from(room) - i64::from(raster)).div_euclid(2) as f32;
    (
        (at.0 - raster.0 as f32 * 0.5).round() - offset(room.0, raster.0),
        (at.1 - raster.1 as f32 * 0.5).round() - offset(room.1, raster.1),
    )
}

/// The A R G B colour of a number (authored use of owned colours).
fn number_colour(colours: &NameColours, class: u8, incoming: bool, skill: bool) -> [u8; 4] {
    let argb = |c: [u8; 4]| [0xff, c[0], c[1], c[2]];
    match (class, incoming) {
        (1, true) => argb(colours.hp[3]),
        (2, _) => argb(colours.names[4]),
        (1, false) if skill => SKILL_COLOUR,
        _ => [0xff, 0x80, 0x80, 0x80],
    }
}

/// re910: whether a number's halo copy (particle 1) is drawn. The original
/// adds it (LIKELY additive), so its dark edge never shows; alpha-blended
/// here a larger copy of the outline font's number, with its dark ring and
/// shadow, read as a ghost or double image behind the number during the
/// pop (re909's captures). With the outline font the number pops alone
/// (its own squash-and-stretch from large, particle 0); the owned digit
/// art (Classic (game), Classic (smoothed)) keeps the decoded halo.
pub fn halo_drawn() -> bool {
    ui::font::text_mode() != ui::font::TextMode::Outline
}

/// Whether numbers are shown (`FFXI_DAMAGE_NUMBERS` = 1 or 2; off otherwise).
pub fn numbers_enabled() -> bool {
    matches!(
        std::env::var("FFXI_DAMAGE_NUMBERS").as_deref(),
        Ok("1") | Ok("2")
    )
}

/// One drawn particle of a number.
struct Layer {
    overlay: OverlayRenderer,
    /// (scheduler tick, glyph scale bits) of the uploaded pixels.
    key: Option<(u64, u32)>,
    size: (u32, u32),
    /// re899: the size of the raster drawn into it (its number's glyphs).
    raster: (u32, u32),
    visible: bool,
}

struct Number {
    class: u8,
    glyphs: Vec<usize>,
    /// The number's own A R G B colour (used where a particle is neutral).
    colour: [u8; 4],
    over: Over,
    skill: bool,
    born: u64,
    /// Particle 0 (the number) and 1 (the halo copy).
    layers: [Layer; 2],
}

pub struct Marks {
    format: wgpu::TextureFormat,
    cursor: Option<OverlayRenderer>,
    cursor_key: Option<(usize, u32)>,
    cursor_size: (u32, u32),
    cursor_visible: bool,
    sub: Option<OverlayRenderer>,
    sub_key: Option<(usize, u32, [u8; 4])>,
    sub_size: (u32, u32),
    sub_visible: bool,
    numbers: Vec<Number>,
    seen: Option<u64>,
    primed: bool,
    enabled: bool,
    /// `FFXI_DAMAGE_NUMBERS`'s answer, read once.
    environment: bool,
    /// re915: screen pixels the main cursor stands above its anchor (the
    /// target's name height), so it sits on the name, not over it.
    cursor_lift: f32,
}

impl Marks {
    pub fn new(format: wgpu::TextureFormat) -> Self {
        Self {
            format,
            cursor: None,
            cursor_key: None,
            cursor_size: (0, 0),
            cursor_visible: false,
            sub: None,
            sub_key: None,
            sub_size: (0, 0),
            sub_visible: false,
            numbers: Vec::new(),
            seen: None,
            primed: false,
            enabled: numbers_enabled(),
            environment: numbers_enabled(),
            cursor_lift: 0.,
        }
    }
    /// re915: how far above its anchor the main cursor stands (pixels).
    pub fn set_cursor_lift(&mut self, lift: f32) {
        self.cursor_lift = if lift.is_finite() { lift.max(0.) } else { 0. };
    }
    /// re693 Settings: numbers on, off, or following the environment (the
    /// default). Turning them off removes the ones showing.
    pub fn set_numbers(&mut self, setting: viewer::settings::DamageNumbers) {
        let enabled = setting.enabled(self.environment);
        if self.enabled && !enabled {
            self.numbers.clear();
        }
        self.enabled = enabled;
    }

    /// Places the cursor over `target` (its name anchor), the sub-target
    /// cursor over `sub` (anchor and range colour) and the live numbers.
    /// `anchor` gives a numbered actor's world anchor and name size factor.
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        state: &PlayState,
        art: Option<&NameColours>,
        camera: Mat4,
        screen: (u32, u32),
        ui_scale: f32,
        target: Option<Vec3>,
        sub: Option<(Vec3, [u8; 4])>,
        anchor: &dyn Fn(Over) -> Option<(Vec3, f32)>,
    ) -> Result<(), String> {
        self.cursor_visible = false;
        self.sub_visible = false;
        let ticks = state.clock.ticks();
        let Some(art) = art else {
            for layer in self.numbers.iter_mut().flat_map(|n| &mut n.layers) {
                layer.visible = false;
            }
            return Ok(());
        };
        let frame = cursor_frame(ticks);
        if let Some((head, colour)) = sub {
            // The same anc_l art and frame as the main cursor, range-tinted.
            let key = (frame, ui_scale.to_bits(), colour);
            let overlay = self
                .sub
                .get_or_insert_with(|| OverlayRenderer::new(device, self.format));
            if self.sub_key != Some(key) {
                let (size, pixels) = cursor_pixels(&art.cursor[frame], ui_scale, colour);
                overlay.upload(device, queue, size, &pixels)?;
                self.sub_size = size;
                self.sub_key = Some(key);
            }
            if let Some((x, y)) = project_point(camera, head, screen) {
                overlay.set_origin(cursor_origin((x, y), self.sub_size, ui_scale, false))?;
                self.sub_visible = true;
            }
        }
        if let Some(head) = target {
            let key = (frame, ui_scale.to_bits());
            let overlay = self
                .cursor
                .get_or_insert_with(|| OverlayRenderer::new(device, self.format));
            if self.cursor_key != Some(key) {
                let (size, pixels) = cursor_pixels(&art.cursor[frame], ui_scale, CURSOR_COLOUR);
                overlay.upload(device, queue, size, &pixels)?;
                self.cursor_size = size;
                self.cursor_key = Some(key);
            }
            if let Some((x, y)) = project_point(camera, head, screen) {
                // The main cursor rises 10 units while a sub-target is chosen.
                overlay.set_origin(cursor_origin(
                    (x, y - self.cursor_lift),
                    self.cursor_size,
                    ui_scale,
                    self.sub_visible,
                ))?;
                self.cursor_visible = true;
            }
        }
        self.spawn_numbers(device, state, art);
        for n in &mut self.numbers {
            for layer in &mut n.layers {
                layer.visible = false;
            }
            let age = ticks.saturating_sub(n.born);
            if age >= NUMBER_LIFE {
                continue;
            }
            let Some((point, factor)) = anchor(n.over) else {
                continue;
            };
            // Screen width x 0.002344 per glyph unit x the size factor.
            let size = if n.skill { SKILL_SIZE } else { 1. };
            let px = 0.002344 * screen.0 as f32 * factor * size;
            let particles = &PARTICLES[usize::from(n.class.clamp(1, 3) - 1)];
            let halo = halo_drawn();
            for (index, (p, layer)) in particles.iter().zip(&mut n.layers).enumerate() {
                if index == 1 && !halo {
                    continue;
                }
                let Some(pose) = p.pose(age) else {
                    continue;
                };
                let Some((x, y)) = project_point(camera, point + Vec3::Y * pose.up, screen) else {
                    continue;
                };
                let key = (age, px.to_bits());
                if layer.key != Some(key) {
                    let colour = p.colour.map_or(n.colour, |[r, g, b]| [0xff, r, g, b]);
                    let Some((size, base)) = number_pixels(&art.digits, &n.glyphs, px, colour)
                    else {
                        continue;
                    };
                    let room = canvas(p, size);
                    let pixels = transformed(
                        (&base, (size.0 as usize, size.1 as usize)),
                        room,
                        pose.scale,
                        pose.rot,
                    );
                    let room = (room.0 as u32, room.1 as u32);
                    // re899: the live check's number trace.
                    if crate::camera_trace::number_on() {
                        crate::camera_trace::number(crate::camera_trace::Number {
                            age,
                            layer: index,
                            size: room,
                            scale: pose.scale,
                            rot: pose.rot,
                            alpha: pose.alpha,
                            drawn: &pixels,
                            base: (&base, size),
                        });
                    }
                    layer.overlay.upload(device, queue, room, &pixels)?;
                    layer.size = room;
                    layer.raster = size;
                    layer.key = Some(key);
                }
                let lift = if n.skill {
                    SKILL_LIFT * layer.raster.1 as f32
                } else {
                    0.
                };
                layer
                    .overlay
                    .set_origin(number_origin((x, y - lift), layer.size, layer.raster))?;
                layer.overlay.set_alpha(pose.alpha);
                layer.visible = pose.alpha > 0.;
            }
        }
        Ok(())
    }

    fn spawn_numbers(&mut self, device: &wgpu::Device, state: &PlayState, art: &NameColours) {
        let entries = state.shown_battle();
        let last = entries.back().map(|e| e.sequence);
        // The first observation only records where the feed stands: loading a
        // save or opening the view never replays old numbers. A feed that
        // went backwards (a new session) is re-based without numbers.
        if !std::mem::replace(&mut self.primed, true) {
            self.seen = last;
            return;
        }
        let since = std::mem::replace(&mut self.seen, last);
        if !self.enabled || last.is_none() || since.is_some_and(|s| last < Some(s)) {
            return;
        }
        let fresh = entries
            .iter()
            .filter(|e| since.is_none_or(|s| e.sequence > s))
            .map(|e| (e.tick, &e.kind));
        for s in numbers(fresh) {
            let class = number_class(s.message);
            let glyphs = glyphs(class, s.value);
            if glyphs.iter().any(|g| *g >= art.digits.len()) {
                continue;
            }
            let colour = number_colour(art, class, s.incoming, s.skill);
            let born = state.clock.ticks();
            if self.numbers.len() < MAX_NUMBERS {
                self.numbers.push(Number {
                    class,
                    glyphs,
                    colour,
                    over: s.over,
                    skill: s.skill,
                    born,
                    layers: std::array::from_fn(|_| Layer {
                        overlay: OverlayRenderer::new(device, self.format),
                        key: None,
                        size: (0, 0),
                        raster: (0, 0),
                        visible: false,
                    }),
                });
            } else if let Some(n) = self.numbers.iter_mut().min_by_key(|n| n.born) {
                // The oldest number's slot (and its textures) is reused.
                (n.class, n.glyphs, n.colour, n.over, n.skill, n.born) =
                    (class, glyphs, colour, s.over, s.skill, born);
                for layer in &mut n.layers {
                    layer.key = None;
                    layer.visible = false;
                }
            }
        }
    }

    pub fn overlays(&self) -> impl Iterator<Item = &OverlayRenderer> {
        // Each number's halo copy is drawn behind it.
        self.cursor
            .iter()
            .filter(|_| self.cursor_visible)
            .chain(self.sub.iter().filter(|_| self.sub_visible))
            .chain(self.numbers.iter().flat_map(|n| {
                [&n.layers[1], &n.layers[0]]
                    .into_iter()
                    .filter(|l| l.visible)
                    .map(|l| &l.overlay)
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use world_core::practice::Opponent;

    #[test]
    fn cursor_frames_advance_every_four_ticks_and_loop() {
        assert_eq!(
            (0..28).map(cursor_frame).collect::<Vec<_>>(),
            [0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0, 0, 0, 0]
        );
    }

    #[test]
    fn cursor_sits_above_the_anchor() {
        assert_eq!(
            cursor_origin((100., 200.), (20, 32), 1., false),
            (90., 168.)
        );
        assert_eq!(cursor_origin((100., 200.), (40, 64), 2., true), (80., 116.));
    }

    #[test]
    fn sub_target_tint_follows_range() {
        assert_eq!(sub_target_colour(3., 10.), SUB_IN_RANGE);
        assert_eq!(sub_target_colour(9.6, 10.), SUB_RANGE_EDGE);
        assert_eq!(sub_target_colour(10.5, 10.), SUB_RANGE_EDGE);
        assert_eq!(sub_target_colour(10.6, 10.), SUB_OUT_OF_RANGE);
        assert_eq!(sub_target_colour(25., 30.), SUB_OUT_OF_RANGE);
        assert_eq!(sub_target_colour(f32::NAN, 30.), SUB_OUT_OF_RANGE);
    }

    #[test]
    fn engine_events_take_their_original_number_class() {
        let o = Opponent::Area(0x0100_0001);
        let hit = |outgoing, amount, source| Kind::Hit {
            opponent: o,
            outgoing,
            amount,
            source,
            braced: false,
        };
        let s = spawn(&hit(true, 29, Source::Strike)).unwrap();
        assert_eq!(
            (s.message, s.value, s.over, s.incoming),
            (1, 29, Over::Actor(o.npc_id()), false)
        );
        assert_eq!(number_class(s.message), 1);
        let s = spawn(&hit(false, 4, Source::Strike)).unwrap();
        assert_eq!((s.over, s.incoming), (Over::Player, true));
        let miss = spawn(&hit(true, 0, Source::Strike)).unwrap();
        assert_eq!((miss.message, number_class(miss.message)), (15, 3));
        assert_eq!(glyphs(3, 0), [MISS_GLYPH]);
        assert_eq!(glyphs(1, 1207), [1, 2, 0, 7]);
        assert_eq!(spawn(&hit(true, 0, Source::Ranged)).unwrap().message, 354);
        assert_eq!(
            spawn(&hit(true, 40, Source::FastBlade)).unwrap().message,
            185
        );
        assert!(spawn(&hit(
            true,
            0,
            Source::Real(world_core::spellbook::Spell::Stone)
        ))
        .is_none());
        let heal = spawn(&Kind::Healed {
            amount: 30,
            source: Source::Real(world_core::spellbook::Spell::Cure),
        })
        .unwrap();
        assert_eq!((heal.message, number_class(heal.message)), (7, 2));
        assert!(spawn(&Kind::Stopped(o)).is_none());
        // Critical hits (67), skillchains (288-302) and bursts (252) are
        // class 1 in the original table.
        for id in [67, 196, 252, 288, 302] {
            assert_eq!(number_class(id), 1);
        }
        assert_eq!(number_class(9), 0, "level up has no number");
    }

    #[test]
    fn a_weapon_skill_shows_one_number_of_its_own() {
        use world_core::weapon_skills::Id;
        let foe = Opponent::Area(0x0100_0001);
        let hit = |opponent, amount, source| Kind::Hit {
            opponent,
            outgoing: true,
            amount,
            source,
            braced: false,
        };
        let skill = Source::WeaponSkill(Id::BurningBlade);
        let feed = [
            (9, hit(foe, 12, Source::Strike)),
            (9, hit(foe, 0, skill)),
            (9, hit(foe, 40, skill)),
            (9, hit(foe, 35, skill)),
            (9, hit(Opponent::Area(0x0100_0002), 7, skill)),
            (30, hit(foe, 0, skill)),
        ];
        let shown = numbers(feed.iter().map(|(t, k)| (*t, k)));
        assert_eq!(
            shown
                .iter()
                .map(|s| (s.value, number_class(s.message), s.skill))
                .collect::<Vec<_>>(),
            [(12, 1, false), (75, 1, true), (7, 1, true), (0, 3, true)]
        );
        // At rest and at the height of both pops it clears the number below.
        let pop = PARTICLES[0][0].max_scale().1;
        assert!(SKILL_LIFT * SKILL_SIZE >= (1. + SKILL_SIZE) * 0.5 * pop);
    }

    #[test]
    fn curves_interpolate_from_the_initial_value() {
        // Linear, with "*" replaced by the initial value.
        assert!((C0CA.at(0., 0.) - 0.).abs() < 1e-6);
        assert!((C0CA.at(0.0671 / 2., 0.) - 0.25).abs() < 1e-5);
        assert!((C0CA.at(0.3, 0.) - 0.5).abs() < 1e-6);
        assert!((C0CA.at(1., 0.)).abs() < 1e-6);
        assert!((D0SX.at(0., 0.) - 0.).abs() < 1e-6);
        assert!((K001.at(0., 1.4) - 1.4).abs() < 1e-6);
        // Ease: a + (b - a) 2u^2 below half, b - (b - a) 2(1 - u)^2 above.
        let quarter = C0PY.at(0.136 * 0.25, 0.);
        assert!((quarter - -0.094 * 2. * 0.0625).abs() < 1e-6);
        let three = C0PY.at(0.136 * 0.75, 0.);
        assert!((three - (-0.094 + 0.094 * 2. * 0.0625)).abs() < 1e-6);
        assert!((C0PY.at(0.136, 0.) - -0.094).abs() < 1e-6);
        assert_eq!(C0PY.at(0.8, 0.), 0.);
    }

    #[test]
    fn damage_number_pops_hops_and_fades() {
        let [main, halo] = PARTICLES[0];
        // Main number: alpha full by tick 3, held to tick 29, gone by 48.
        let p = |age| main.pose(age).unwrap();
        assert_eq!(p(0).alpha, 0.);
        assert!(p(2).alpha < 1. && p(4).alpha == 1. && p(29).alpha == 1.);
        assert!(p(38).alpha > 0.4 && p(38).alpha < 0.6);
        assert!(p(47).alpha < 0.06);
        assert!(main.pose(48).is_none());
        // Squash and stretch: width 0 -> 1.42 at tick 11, height 0.1 -> 1.32
        // near tick 4, both 1 by tick 16.
        assert_eq!(p(0).scale, (0., 0.1));
        assert!((p(11).scale.0 - 1.42).abs() < 0.01);
        assert!(p(4).scale.1 > 1.2);
        assert_eq!(p(16).scale, (1., 1.));
        // Starts 0.33 below the anchor, hops about 0.09 up at tick 6.5, dips
        // below rest, settles by tick 24; no continuous rise.
        assert!((p(0).up - -0.33).abs() < 1e-6);
        assert!((p(7).up - -0.33) > 0.085);
        assert!(p(17).up < -0.33);
        assert!((p(24).up - -0.33).abs() < 1e-6 && (p(40).up - -0.33).abs() < 1e-6);
        assert_eq!(p(10).rot, 0.);
        // Red halo from tick 2 to 50: bursts to 2.82 wide, alpha 0.62 (over
        // full), then 0.18 (0.36 opaque), flattening at the end.
        assert!(halo.pose(1).is_none() && halo.pose(50).is_none());
        let h = |age| halo.pose(age).unwrap();
        assert_eq!(h(2).scale, (1.4, 1.6));
        assert_eq!(h(2).alpha, 0.);
        assert!(h(8).scale.0 > 2.7 && h(8).alpha == 1.);
        assert!((h(25).alpha - 0.36).abs() < 1e-5);
        assert!(h(49).scale.1 < 0.15 && h(49).scale.0 > 2.);
        assert_eq!(halo.colour, Some([0x96, 0x26, 0x26]));
        assert_eq!(main.colour, None);
    }

    #[test]
    fn recovery_and_miss_use_their_own_particles() {
        let [cure, blue] = PARTICLES[1];
        assert!((cure.pose(0).unwrap().up - -0.44).abs() < 1e-6);
        assert!((cure.pose(5).unwrap().scale.0 - 1.4 * 5. / (0.116 * 48.)).abs() < 0.01);
        assert_eq!(blue.colour, Some([0x26, 0x3c, 0xaa]));
        let [mark, purple] = PARTICLES[2];
        assert_eq!((mark.start, mark.life, purple.start), (0, 46, 0));
        assert_eq!(mark.colour, Some([0x7a, 0x8c, 0x7a]));
        assert_eq!(purple.colour, Some([0x46, 0x0f, 0x64]));
        // Tilted 39 degrees, swinging past upright to -7, +2, then upright.
        let r = |age| mark.pose(age).unwrap().rot.to_degrees();
        assert!((r(0) - 39.).abs() < 0.1);
        assert!((r(13) - -7.2).abs() < 0.5);
        assert!(r(19) > 1. && r(19) < 2.);
        assert!(r(22).abs() < 0.1 && r(40) == 0.);
        // The miss mark dips down (engine Y down) before settling.
        assert!(mark.pose(6).unwrap().up < -0.40 - 0.05);
        assert!(mark.pose(45).is_some() && mark.pose(46).is_none());
    }

    #[test]
    fn transformed_scales_turns_and_centres() {
        let src = vec![0xffu8; 4 * 4 * 4];
        let out = transformed((&src, (4, 4)), (10, 10), (2., 1.), 0.);
        let a = |x: usize, y: usize| out[(y * 10 + x) * 4 + 3];
        // 8 wide, 4 tall, centred (bilinear fringe of one pixel at the edge).
        assert_eq!((a(5, 5), a(2, 4), a(7, 5)), (0xff, 0xff, 0xff));
        assert_eq!((a(5, 1), a(5, 8)), (0, 0));
        let turned = transformed(
            (&src, (4, 4)),
            (10, 10),
            (2., 1.),
            std::f32::consts::FRAC_PI_2,
        );
        let t = |x: usize, y: usize| turned[(y * 10 + x) * 4 + 3];
        // Turned a quarter: 4 wide, 8 tall.
        assert_eq!((t(5, 2), t(5, 7), t(1, 5), t(8, 5)), (0xff, 0xff, 0, 0));
        assert!(transformed((&src, (4, 4)), (6, 6), (0., 1.), 0.)
            .iter()
            .all(|v| *v == 0));
        let p = PARTICLES[0][1];
        assert_eq!(canvas(&p, (30, 18)), (87, 31));
    }

    /// re899: the number and its halo copy put their (equal) rasters on
    /// the same whole screen pixels, whatever their canvases' sizes.
    #[test]
    fn number_and_halo_rasters_share_screen_pixels() {
        let raster = (41u32, 24u32);
        let [number, halo] = PARTICLES[0];
        let rooms = [canvas(&number, raster), canvas(&halo, raster)];
        assert_ne!(rooms[0].0 % 2, rooms[1].0 % 2, "the case the live run hit");
        for at in [
            (500.0f32, 300.0f32),
            (500.5, 300.5),
            (500.25, 299.75),
            (17.7, 8.49),
        ] {
            let corners: Vec<_> = rooms
                .iter()
                .map(|&(w, h)| {
                    let room = (w as u32, h as u32);
                    let o = number_origin(at, room, raster);
                    let off = (
                        (i64::from(room.0) - i64::from(raster.0)).div_euclid(2) as f32,
                        (i64::from(room.1) - i64::from(raster.1)).div_euclid(2) as f32,
                    );
                    (o.0 + off.0, o.1 + off.1)
                })
                .collect();
            assert_eq!(corners[0], corners[1], "at {at:?}");
            assert_eq!(corners[0], (corners[0].0.round(), corners[0].1.round()));
            // Centred within half a pixel.
            assert!((corners[0].0 + 20.5 - at.0).abs() <= 0.5);
            assert!((corners[0].1 + 12. - at.1).abs() <= 0.5);
        }
    }

    /// re899 (live check: damage numbers in a fight): a number at rest
    /// (unit scale, upright) is its sharp raster's own texels, placed on
    /// whole pixels of its canvas whatever the two sizes' parity. Before,
    /// a canvas an odd number of pixels wider or taller than the raster
    /// centred it half a pixel off and every edge was averaged over two
    /// texels (the live trace saw no rested number unchanged).
    #[test]
    fn rested_number_keeps_its_raster_texels() {
        // An asymmetric raster with hard and soft edges.
        let (w, h) = (7usize, 5usize);
        let raster: Vec<u8> = (0..w * h)
            .flat_map(|i| {
                let a = match (i * 37) % 5 {
                    0 => 0,
                    1 => 255,
                    2 => 128,
                    3 => 255,
                    _ => 40,
                };
                [(i * 11 % 256) as u8, (i * 23 % 256) as u8, 200, a]
            })
            .collect();
        for cw in w..w + 6 {
            for ch in h..h + 6 {
                let out = transformed((&raster, (w, h)), (cw, ch), (1., 1.), 0.);
                assert!(
                    crate::camera_trace::contains_unchanged(&out, (cw, ch), &raster, (w, h)),
                    "canvas {cw}x{ch} blurred the {w}x{h} raster"
                );
            }
        }
        // The particles' own canvases, at the sizes the live check drew.
        for p in PARTICLES.iter().flatten().filter(|p| p.rot.is_none()) {
            for size in [(40u32, 24u32), (41, 24), (40, 25), (57, 33), (76, 45)] {
                let room = canvas(p, size);
                let base = vec![255u8; size.0 as usize * size.1 as usize * 4];
                let out = transformed(
                    (&base, (size.0 as usize, size.1 as usize)),
                    room,
                    (1., 1.),
                    0.,
                );
                assert!(crate::camera_trace::contains_unchanged(
                    &out,
                    room,
                    &base,
                    (size.0 as usize, size.1 as usize)
                ));
            }
        }
    }

    /// re912: a private review sheet of the damage and heal numbers with the
    /// outline font, Figure style Upright (top row) and Italic (bottom row),
    /// at 1920 and 2560 wide. Needs `FFXI_UI_NAMECOL`, `FFXI_UI_GAME_FONT`
    /// and an exclusive output file `FFXI_RE912_NUMBERS` (a PPM outside the
    /// repository); run alone (it switches the process's font and figures).
    #[test]
    #[ignore = "Requires the owned name colours and font caches and an exclusive output"]
    fn damage_numbers_figure_style_sheet() {
        let path = |v: &str| std::path::PathBuf::from(std::env::var_os(v).expect(v));
        let art = asset_cache::ui_combat::read_colours(&path("FFXI_UI_NAMECOL")).unwrap();
        ui::font::Face::from_bytes(std::fs::read(path("FFXI_UI_GAME_FONT")).unwrap()).unwrap();
        let out = path("FFXI_RE912_NUMBERS");
        assert!(!out.exists());
        ui::font::use_text_mode(ui::font::TextMode::Outline);
        let (w, h) = (1320usize, 200usize);
        let mut sheet = vec![[60u8, 70, 60]; w * h];
        let mut y = 8;
        for italic in [false, true] {
            ui::font::outline::use_italic_figures(italic);
            let mut x = 8;
            for (screen, value, colour) in [
                (1920., 1226u32, [0xff, 0x80, 0x80, 0x80]),
                (1920., 87, [0xff, 0x40, 0x80, 0x40]),
                (2560., 1226, [0xff, 0x80, 0x80, 0x80]),
                (2560., 87, [0xff, 0x40, 0x80, 0x40]),
                (2560., 4079, [0xff, 0xd0, 0x40, 0x40]),
            ] {
                let px = 0.002344 * screen;
                let ((nw, nh), rgba) =
                    number_pixels(&art.digits, &glyphs(1, value), px, colour).unwrap();
                for (i, p) in rgba.as_chunks::<4>().0.iter().enumerate() {
                    let (ix, iy) = (x + i % nw as usize, y + i / nw as usize);
                    if ix >= w || iy >= h {
                        continue;
                    }
                    let a = f32::from(p[3]) / 255.;
                    let q = &mut sheet[iy * w + ix];
                    for k in 0..3 {
                        q[k] = (f32::from(q[k]) * (1. - a) + f32::from(p[k]) * a).round() as u8;
                    }
                }
                x += nw as usize + 32;
                assert!(nh > 0);
            }
            y += 96;
        }
        ui::font::outline::use_italic_figures(false);
        ui::font::use_engine_font(false);
        let mut ppm = format!("P6 {w} {h} 255\n").into_bytes();
        for p in sheet {
            ppm.extend(p);
        }
        std::fs::write(out, ppm).unwrap();
    }

    /// re892: a private review sheet of the damage numbers as drawn at
    /// 1280x720, 1920x1080 (re900) and 2560x1440 (the glyph scale follows
    /// the screen width),
    /// from the owned glyph art and, with the engine font chosen, from the
    /// sharp font. Needs `FFXI_UI_NAMECOL`, `FFXI_UI_GAME_FONT` and an
    /// exclusive output file `FFXI_RE892_NUMBERS` (a PPM outside the
    /// repository); run alone (it switches the process's font).
    #[test]
    #[ignore = "Requires the owned name colours and font caches and an exclusive output"]
    fn damage_numbers_review_sheet() {
        let path = |v: &str| std::path::PathBuf::from(std::env::var_os(v).expect(v));
        let art = asset_cache::ui_combat::read_colours(&path("FFXI_UI_NAMECOL")).unwrap();
        ui::font::Face::from_bytes(std::fs::read(path("FFXI_UI_GAME_FONT")).unwrap()).unwrap();
        let out = path("FFXI_RE892_NUMBERS");
        assert!(!out.exists());
        // re908: the three Text font choices (Classic (game), Classic
        // (smoothed), Engine (sharp): the outline font), up to 3840 wide.
        let (w, h) = (1500usize, 520usize);
        let mut sheet = vec![[60u8, 70, 60]; w * h];
        let mut y = 4;
        for mode in [
            ui::font::TextMode::Game,
            ui::font::TextMode::Smoothed,
            ui::font::TextMode::Outline,
        ] {
            ui::font::use_text_mode(mode);
            let mut x = 4;
            for (screen, value) in [
                (1280., 1234u32),
                (1920., 1234),
                (2560., 1234),
                (3840., 1234),
                (2560., 87),
            ] {
                let px = 0.002344 * screen;
                let colour = [0xff, 0xd0, 0x40, 0x40];
                let ((nw, nh), rgba) =
                    number_pixels(&art.digits, &glyphs(1, value), px, colour).unwrap();
                for (i, p) in rgba.as_chunks::<4>().0.iter().enumerate() {
                    let (ix, iy) = (x + i % nw as usize, y + i / nw as usize);
                    if ix >= w || iy >= h {
                        continue;
                    }
                    let a = f32::from(p[3]) / 255.;
                    let q = &mut sheet[iy * w + ix];
                    for k in 0..3 {
                        q[k] = (f32::from(q[k]) * (1. - a) + f32::from(p[k]) * a).round() as u8;
                    }
                }
                x += nw as usize + 24;
                assert!(nh > 0);
            }
            y += 170;
        }
        ui::font::use_engine_font(false);
        let mut ppm = format!("P6 {w} {h} 255\n").into_bytes();
        for p in sheet {
            ppm.extend(p);
        }
        std::fs::write(out, ppm).unwrap();
    }

    /// re910: the pop of one damage number at 1920 wide, tick by tick, as
    /// the viewer composes it (the halo copy behind, each layer at its
    /// pose's alpha and origin; the rise is left out): the top row with the
    /// halo (re909), the second as drawn now ([`halo_drawn`]), in the
    /// outline font. `FFXI_RE910_POP` names the exclusive output (PPM).
    #[test]
    #[ignore = "Requires the owned name colours and font caches and an exclusive output"]
    fn damage_number_pop_sheet() {
        let path = |v: &str| std::path::PathBuf::from(std::env::var_os(v).expect(v));
        let art = asset_cache::ui_combat::read_colours(&path("FFXI_UI_NAMECOL")).unwrap();
        ui::font::Face::from_bytes(std::fs::read(path("FFXI_UI_GAME_FONT")).unwrap()).unwrap();
        let out = path("FFXI_RE910_POP");
        assert!(!out.exists());
        ui::font::use_text_mode(ui::font::TextMode::Outline);
        let ages = [2u64, 3, 4, 6, 8, 10, 30];
        let cell = (240usize, 150usize);
        let (w, h) = (cell.0 * ages.len(), cell.1 * 2);
        let mut sheet = vec![[60u8, 70, 60]; w * h];
        let px = 0.002344 * 1920.;
        let colour = [0xff, 0xfe, 0x68, 0x68];
        let particles = &PARTICLES[0];
        for (row, halo) in [true, false].into_iter().enumerate() {
            for (col, &age) in ages.iter().enumerate() {
                let centre = (
                    (col * cell.0 + cell.0 / 2) as f32,
                    (row * cell.1 + cell.1 / 2) as f32,
                );
                for index in [1usize, 0] {
                    if index == 1 && !halo {
                        continue;
                    }
                    let p = &particles[index];
                    let Some(pose) = p.pose(age) else {
                        continue;
                    };
                    let colour = p.colour.map_or(colour, |[r, g, b]| [0xff, r, g, b]);
                    let ((nw, nh), base) =
                        number_pixels(&art.digits, &glyphs(1, 42), px, colour).unwrap();
                    let room = canvas(p, (nw, nh));
                    let drawn = transformed(
                        (&base, (nw as usize, nh as usize)),
                        room,
                        pose.scale,
                        pose.rot,
                    );
                    let (ox, oy) = number_origin(centre, (room.0 as u32, room.1 as u32), (nw, nh));
                    for (i, q) in drawn.as_chunks::<4>().0.iter().enumerate() {
                        let (ix, iy) = (
                            ox as i64 + (i % room.0) as i64,
                            oy as i64 + (i / room.0) as i64,
                        );
                        let in_cell = ix >= (col * cell.0) as i64
                            && ix < ((col + 1) * cell.0) as i64
                            && iy >= (row * cell.1) as i64
                            && iy < ((row + 1) * cell.1) as i64;
                        if !in_cell {
                            continue;
                        }
                        let a = f32::from(q[3]) / 255. * pose.alpha.min(1.);
                        let s = &mut sheet[iy as usize * w + ix as usize];
                        for k in 0..3 {
                            s[k] = (f32::from(s[k]) * (1. - a) + f32::from(q[k]) * a).round() as u8;
                        }
                    }
                }
            }
        }
        ui::font::use_engine_font(false);
        let mut ppm = format!("P6 {w} {h} 255\n").into_bytes();
        for p in sheet {
            ppm.extend(p);
        }
        std::fs::write(out, ppm).unwrap();
    }

    #[test]
    fn pixels_scale_tint_and_lay_out() {
        let frame = vec![0x80u8; CURSOR_W * CURSOR_H * 4];
        let (size, px) = cursor_pixels(&frame, 1., CURSOR_COLOUR);
        assert_eq!(size, (20, 32));
        // Neutral colour keeps the texel; 0x80 alpha doubles to opaque x 0xE0.
        assert_eq!(&px[..4], &[0x80, 0x80, 0x80, 0xe0]);
        let (size, px) = cursor_pixels(&frame, 1., SUB_OUT_OF_RANGE);
        assert_eq!(size, (20, 32));
        assert_eq!(&px[..4], &[0xd0, 0x40, 0x40, 0xe0]);
        assert_eq!(cursor_pixels(&frame, 2., CURSOR_COLOUR).0, (40, 64));
        let digits: Vec<Glyph> = (0..22)
            .map(|i| Glyph {
                screen: if i == MISS_GLYPH { (34, 15) } else { (10, 18) },
                size: (2, 2),
                rgba: vec![0x40; 16],
            })
            .collect();
        let ((w, h), px) = number_pixels(&digits, &[1, 2], 1.5, [0xff, 0x80, 0x80, 0x80]).unwrap();
        assert_eq!((w, h), (30, 27));
        assert_eq!(px.len(), 30 * 27 * 4);
        // re894: the grey digit art is drawn sharp in the pixel look (its
        // texels' colour, 0x80 alpha read as opaque x the colour's 0x80);
        // a glyph's inside is solid.
        let at = (13 * 30 + 7) * 4;
        assert_eq!(&px[at..at + 4], &[0x40, 0x40, 0x40, 0x80]);
        assert!(number_pixels(&digits, &[22], 1., [0xff; 4]).is_none());
    }
}
