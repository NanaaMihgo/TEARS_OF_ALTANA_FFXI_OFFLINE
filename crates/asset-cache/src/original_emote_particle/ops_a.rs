//! Emitter ops 0x04-0x09, 0x12-0x15 (client behaviour).
//!
//! The emitter list runs once per emitter tick before emission. Apart from
//! 0x15, these ops evaluate the curve they name (argument word 1, eased
//! when the low nibble of word 2 is set) at the generator's elapsed
//! fraction and write the value somewhere:
//!
//! - 0x04 sets the emission rate (particles a second): one batch every
//!   `trunc(60 / v)` ticks of `trunc(v / 60) + 1` particles. The curve's
//!   first point takes the generator's own batch field. It does nothing on
//!   the generator's first tick (elapsed fraction 0), and so never for an
//!   endless generator. A value of 0 or less pauses emission.
//! - 0x05-0x09 and 0x12-0x14 overwrite one argument word of the first
//!   initializer with a given opcode: 0x05 the speed of init 0x08; 0x06
//!   and 0x07 the random and fixed radius of init 0x1F; 0x08 and 0x09 its
//!   X and Y tilt (the value in half-turns, wrapped into ±π); 0x12-0x14 the
//!   X, Y and Z of init 0x02. The client writes into the generator's
//!   command list, which every instance of the generator shares and which
//!   outlives the instance, so the engine keeps the written words per
//!   generator for the whole simulation ([`Patches`]). A missing curve
//!   writes 0.
//! - 0x15 skips this tick's emission (and the rest of the emitter list)
//!   when a box about the generator's spawn point (half-extents in words
//!   2-4) is hidden. The client tests the box against the view frustum and
//!   the occlusion query; the engine applies only the "wholly behind the
//!   camera" part, and only where it has a native view (weather and area
//!   effects). ENGINE: without a view the box counts as visible.
//!
//! Emitter 0x16 is inside the client's table but has no case, and 0x5d is
//! past its end: the client skips both (no-ops).
use super::*;
use std::borrow::Cow;

/// Init argument words overwritten by emitter ops, per generator:
/// (generator, init opcode, argument word) -> the written word.
pub(super) type Patches = std::collections::BTreeMap<(usize, u8, u8), u32>;

/// The value of the curve `op` names at `t`; `initial` replaces the first
/// point's value. A missing curve reads 0 (client behaviour).
fn curve_value(op: &Op, set: &Particles, initial: Option<f32>, t: f32) -> f32 {
    op.reference()
        .and_then(|c| set.curves.get(c))
        .map_or(0., |c| c.at(op.word(2), initial, t))
}

/// The countdown the client parks a paused rate at.
const PAUSED: f32 = 32767.;

/// Emitter 0x04: this tick's emission rate as (fixed interval, batch
/// field), or `None` when the op leaves the generator's own rate. Lowers
/// `countdown` to the new interval, or parks it when the rate is paused.
pub(super) fn rate04(
    op: &Op,
    set: &Particles,
    g: &Generator,
    gen_t: f32,
    countdown: &mut f32,
) -> Option<(f32, u32)> {
    if gen_t == 0. {
        return None;
    }
    if op.reference().is_none() {
        *countdown = PAUSED;
        return None;
    }
    let v = curve_value(op, set, Some((g.flags & 0x1ff) as f32), gen_t);
    if v.is_nan() || v <= 0. {
        *countdown = PAUSED;
        return None;
    }
    let interval = (60. / v).trunc().min(PAUSED);
    let count = (v / 60.).trunc();
    // An out-of-range batch truncates to the client's integer
    // "indefinite" value, whose low nine bits are 0.
    let count = if count < 2_147_483_648. {
        count as u32 & 0x1ff
    } else {
        0
    };
    if interval < *countdown {
        *countdown = interval;
    }
    Some((interval, count))
}

/// The particles one emission of `g` makes with batch field `count`
/// ([`Generator::batch`] with the field replaced).
pub(super) fn batch(g: &Generator, count: u32) -> u32 {
    if g.single_file() {
        1
    } else {
        count + 1
    }
}

/// Emitters 0x05-0x09, 0x12-0x14: the init opcode and argument word the op
/// writes, and whether the value is an angle.
fn target(code: u8) -> Option<(u8, u8, bool)> {
    Some(match code {
        0x05 => (0x08, 0, false),
        0x06 => (0x1f, 0, false),
        0x07 => (0x1f, 1, false),
        0x08 => (0x1f, 5, true),
        0x09 => (0x1f, 6, true),
        0x12..=0x14 => (0x02, code - 0x12, false),
        _ => return None,
    })
}

/// Emitters 0x05-0x09, 0x12-0x14: write the curve's value into
/// `patches` for generator `generator`.
pub(super) fn patch(patches: &mut Patches, set: &Particles, generator: usize, op: &Op, gen_t: f32) {
    let Some((code, word, angle)) = target(op.code) else {
        return;
    };
    let mut v = curve_value(op, set, None, gen_t);
    if angle {
        v = (v % 2.) * PI;
        if v > PI {
            v -= TAU;
        }
        if v < -PI {
            v += TAU;
        }
    }
    if !v.is_finite() {
        v = 0.;
    }
    patches.insert((generator, code, word), v.to_bits());
}

/// Generator `generator`'s init list with the words emitters have written:
/// each patch goes to the first op of its opcode, when that op has the word.
pub(super) fn patched_init<'a>(
    patches: &Patches,
    generator: usize,
    ops: &'a [Op],
) -> Cow<'a, [Op]> {
    let mut range = patches
        .range((generator, 0, 0)..=(generator, u8::MAX, u8::MAX))
        .peekable();
    if range.peek().is_none() {
        return Cow::Borrowed(ops);
    }
    let mut out = ops.to_vec();
    for (&(_, code, word), &value) in range {
        if let Some(slot) = out
            .iter_mut()
            .find(|o| o.code == code)
            .and_then(|o| o.args.get_mut(usize::from(word)))
        {
            *slot = value;
        }
    }
    Cow::Owned(out)
}

/// Emitter 0x15: whether its box (half-extents words 2-4 about the
/// generator's spawn point) lies wholly behind the camera of `view`. A
/// camera-centred generator (create flags bit 2 without bit 3, not
/// world-fixed) has its box about the eye.
pub(super) fn box_hidden(op: &Op, g: &Generator, frame: Mat4, spawn: Vec3, view: Mat4) -> bool {
    let half = Vec3::new(op.f(2), op.f(3), op.f(4)).abs();
    let mut centre = frame.transform_point3(spawn);
    if g.create.flags & 12 == 4 && g.create.flags & FLAG_WORLD == 0 {
        centre += view.inverse().transform_point3(Vec3::ZERO);
    }
    (0..8).all(|i| {
        let corner = centre
            + half
                * Vec3::new(
                    if i & 1 == 0 { -1. } else { 1. },
                    if i & 2 == 0 { -1. } else { 1. },
                    if i & 4 == 0 { -1. } else { 1. },
                );
        view.transform_point3(corner).z >= 0.
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn op(code: u8, args: &[u32]) -> Op {
        Op {
            code,
            reg: 0,
            args: args.to_vec(),
        }
    }
    fn f(v: f32) -> u32 {
        v.to_bits()
    }
    /// A mesh generator with emission interval `interval`, batch field
    /// `flags`, life 50 and the given emitter and init lists.
    fn generator(emitter: Vec<Op>, init: Vec<Op>, interval: i16, flags: u32) -> Generator {
        let point = Point {
            index: 0,
            bone: 0,
            offset: [0.; 3],
            rotation: [0.; 3],
        };
        Generator {
            name: *b"opsa",
            anchor: 0,
            caster: point,
            target: point,
            interval: [interval, 0],
            flags,
            scale_factors: [0.; 2],
            create: Create {
                flags: 0,
                position: [0.; 3],
                kind: 0x0b,
                life: 50,
                life_random: 0,
            },
            visual: None,
            wave: None,
            ops: [emitter, init, Vec::new(), Vec::new()],
        }
    }
    /// One generator and curves: curve 0 is `points`.
    fn set(g: Generator, points: Vec<[f32; 2]>) -> Particles {
        Particles {
            visuals: Vec::new(),
            curves: vec![CurvePoints { points }],
            generators: vec![g],
        }
    }
    fn run(set: &Particles, duration: u16, ticks: u32) -> Simulation {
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
                duration,
                generator: 0,
            }],
            stops: Vec::new(),
            handoffs: Vec::new(),
        };
        let mut sim = Simulation::new(1);
        sim.advance_to(set, &schedule, ticks, &pose);
        sim
    }

    #[test]
    fn emitter04_sets_the_rate_after_the_first_tick() {
        // 120 a second from just after the start: every tick, batches of
        // trunc(120 / 60) + 1 = 3. The own interval (1000 ticks) runs the
        // first tick only.
        let points = vec![[0., 0.], [0.001, 120.], [1., 120.]];
        let s = set(
            generator(vec![op(0x04, &[0, 1, 0, 0])], Vec::new(), 999, 0),
            points,
        );
        let sim = run(&s, 100, 3);
        assert_eq!(sim.next_id, 1 + 3 + 3);
        // 30 a second: one particle every trunc(60 / 30) + 1 = 3 ticks.
        let points = vec![[0., 0.], [0.001, 30.], [1., 30.]];
        let s = set(
            generator(vec![op(0x04, &[0, 1, 0, 0])], Vec::new(), 999, 0),
            points,
        );
        let sim = run(&s, 100, 8);
        // Tick 0 (own rate); tick 1 lowers the countdown to 2, so ticks 3
        // and 6.
        assert_eq!(sim.next_id, 3);
        // A rate of 0 or less pauses emission after the first tick.
        let s = set(
            generator(vec![op(0x04, &[0, 1, 0, 0])], Vec::new(), 0, 0),
            vec![[0., -5.], [1., -5.]],
        );
        assert_eq!(run(&s, 100, 20).next_id, 1);
        // Without the op the same generator emits every tick.
        let s = set(generator(Vec::new(), Vec::new(), 0, 0), Vec::new());
        assert_eq!(run(&s, 100, 20).next_id, 20);
    }

    #[test]
    fn emitter04_curve_starts_at_the_batch_field_and_is_inert_at_zero() {
        let s = set(
            generator(vec![op(0x04, &[0, 1, 0, 0])], Vec::new(), 0, 6),
            vec![[0., 1000.], [1., 0.]],
        );
        let g = &s.generators[0];
        let o = &g.ops[0][0];
        let mut countdown = 50.;
        assert_eq!(rate04(o, &s, g, 0., &mut countdown), None);
        assert_eq!(countdown, 50., "elapsed fraction 0: no effect");
        // The first point takes the batch field (6), not 1000: at t = 0.5
        // the value is 3, so trunc(60 / 3) = 20 and batch field 0.
        assert_eq!(rate04(o, &s, g, 0.5, &mut countdown), Some((20., 0)));
        assert_eq!(countdown, 20.);
        assert_eq!(batch(g, 0), 1);
        // A missing curve parks the countdown.
        let none = op(0x04, &[0, 0, 0, 0]);
        assert_eq!(rate04(&none, &s, g, 0.5, &mut countdown), None);
        assert_eq!(countdown, PAUSED);
    }

    #[test]
    fn emitters_write_init_words_seen_by_later_births() {
        // 0x12-0x14 write init 0x02's X, Y and Z; 0x13 has no curve (0).
        let s = set(
            generator(
                vec![
                    op(0x12, &[0, 1, 0]),
                    op(0x13, &[0, 0, 0]),
                    op(0x14, &[0, 1, 0]),
                ],
                vec![op(0x02, &[f(1.), f(2.), f(3.)])],
                0,
                0,
            ),
            vec![[0., 5.], [1., 5.]],
        );
        let sim = run(&s, 100, 1);
        let p = &sim.particles[0];
        assert_eq!(p.regs[..3], [f(5.), f(0.), f(5.)]);
        // The words stay with the generator, not the instance.
        let init = patched_init(&sim.init_patches, 0, &s.generators[0].ops[1]);
        assert_eq!(init[0].args, [f(5.), f(0.), f(5.)]);
        let other = patched_init(&sim.init_patches, 1, &s.generators[0].ops[1]);
        assert!(matches!(other, Cow::Borrowed(_)));
    }

    #[test]
    fn emitters_05_to_09_target_init_08_and_1f() {
        let s = set(
            generator(Vec::new(), Vec::new(), 0, 0),
            vec![[0., 1.5], [1., 1.5]],
        );
        let mut patches = Patches::new();
        for code in 0x05..=0x09 {
            patch(&mut patches, &s, 0, &op(code, &[0, 1, 0]), 0.5);
        }
        let init = vec![
            op(0x08, &[f(9.)]),
            op(0x1f, &[f(9.); 11]),
            op(0x1f, &[f(9.); 11]),
            op(0x02, &[f(9.)]),
        ];
        let out = patched_init(&patches, 0, &init);
        assert_eq!(out[0].args, [f(1.5)]);
        let angle = f32::from_bits(out[1].args[5]);
        assert!(
            (angle + PI / 2.).abs() < 1e-5,
            "1.5 half-turns wrap to -pi/2"
        );
        assert_eq!(out[1].args[6], out[1].args[5]);
        assert_eq!(out[1].args[..2], [f(1.5), f(1.5)]);
        assert_eq!(out[1].args[2..5], [f(9.); 3]);
        assert_eq!(out[2].args, init[2].args, "only the first 0x1F");
        assert_eq!(out[3].args, init[3].args);
        // An op too short for the word is left alone.
        let short = vec![op(0x1f, &[f(9.)])];
        assert_eq!(patched_init(&patches, 0, &short)[0].args, [f(1.5)]);
    }

    #[test]
    fn emitter15_hides_only_boxes_wholly_behind_the_view() {
        let g = generator(Vec::new(), Vec::new(), 0, 0);
        let o = op(0x15, &[0, 0, f(8.), f(8.), f(8.), 0]);
        // Identity view: the camera looks down -Z.
        let at = |z: f32| Vec3::new(0., 0., z);
        assert!(!box_hidden(
            &o,
            &g,
            Mat4::IDENTITY,
            at(-50.),
            Mat4::IDENTITY
        ));
        assert!(
            !box_hidden(&o, &g, Mat4::IDENTITY, at(5.), Mat4::IDENTITY),
            "straddles"
        );
        assert!(box_hidden(&o, &g, Mat4::IDENTITY, at(50.), Mat4::IDENTITY));
        // The instance frame moves the box.
        let frame = Mat4::from_translation(at(-100.));
        assert!(!box_hidden(&o, &g, frame, at(50.), Mat4::IDENTITY));
        // A camera-centred generator's box is about the eye.
        let mut centred = g.clone();
        centred.create.flags = 4;
        // The eye at z = -100.
        let view = Mat4::from_translation(at(100.));
        assert!(!box_hidden(&o, &centred, Mat4::IDENTITY, at(-50.), view));
        assert!(box_hidden(&o, &g, Mat4::IDENTITY, at(-50.), view));
    }

    #[test]
    fn emitter15_without_a_view_emits_and_16_5d_do_nothing() {
        let o = op(0x15, &[0, 0, f(8.), f(8.), f(8.), 0]);
        for e in [vec![o], vec![op(0x16, &[])], vec![op(0x5d, &[])]] {
            assert!(known(Section::Emitter, e[0].code));
            let s = set(generator(e, Vec::new(), 0, 0), Vec::new());
            assert_eq!(run(&s, 100, 20).next_id, 20);
        }
    }
}
