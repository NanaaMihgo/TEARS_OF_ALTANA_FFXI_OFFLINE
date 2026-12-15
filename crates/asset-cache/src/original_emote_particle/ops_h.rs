//! Corrections to existing ops and the rare init ops, read from the
//! client's behaviour (the interpreter's dispatch arms call these).
//!
//! Corrections:
//! - Update 0x56 turns the angle x by the curve read as an angle (the value
//!   modulo 2, times pi, wrapped once), like 0x57 (y) and 0x58 (z).
//! - Updates 0x66, 0x67 and 0x68 set the angle x, y and z to the day curve
//!   read as an angle; updates 0x40-0x42 set the scale to the day curve and
//!   0x6c the position y to its base plus the day curve (the curve starting
//!   from 0). None of these repeats the day by the mode word's count.
//! - Update 0x26 turns its velocity by the rotation of its three angles,
//!   the third about x, the second about y and the first about z, applied
//!   z first (the client passes its words to the rotation builder in reverse
//!   order). The angles are a turn per update, not per frame time.
//! - Updates 0x1e-0x21 (morph weights 1-4) evaluate their curve at the day
//!   phase when bit 4 of the mode word is set, at the fractional part of
//!   the age times the mode's repeat count (bits 5-13) when that is not 0,
//!   and at the age otherwise; the curve starts from the register block's
//!   base word; without a curve the weight is 0.
//! - Emitter 0x17 is emitter 0x04's rate with the curve at the day phase:
//!   it sets the fixed interval and batch the emission adds its random part
//!   and one tick to, and it also acts on a generator's first tick.
//!
//! Rare init ops:
//! - 0x94 gives the generator's first init 0x4E the point list of the
//!   parent particle's generator's first init 0x4E, for this particle and
//!   every later one of the generator (the client writes the shared command).
//! - 0x89 stores its word in register N. When the word is not 0 the client
//!   also reads a point list through it for the next 0x4E/0x4F; no load step
//!   resolves that word (the data holds 0 or a stale pointer), so the engine
//!   keeps the list (ENGINE).
//! - 0x86 is init 0x45 without taking the parent's rotation (the shared arm
//!   in the interpreter).
//! - 0x93 binds a curve and mode in registers N, N+1 and in N+2 marks the
//!   generator's update 0x65; update 0x6A then writes the curve's value into
//!   that 0x65 command. Nothing in the client's particle code reads it back,
//!   so the engine binds the registers and 0x6A changes nothing drawn.
//!
//! Init 0x8E (position at the actor's special point 0x34, oriented by the
//! actor) is left out: the engine does not know where that point is.
use super::*;

/// The client's pi and 2 pi for curve angles.
#[allow(clippy::approx_constant)]
const ANGLE_PI: f32 = 3.141_592;
#[allow(clippy::approx_constant)]
const ANGLE_TAU: f32 = 6.283_184;

/// The countdown a paused emission rate is parked at.
const PAUSED: f32 = 32767.;

/// Marks an init 0x4E word 0 written by init 0x94: the low bits name the
/// generator whose first init 0x4E holds the points.
const COPIED: u32 = 1 << 31;

/// The most points an init 0x4E/0x4F holds inline.
pub const MAX_POINTS: usize = ops_c::MAX_INLINE_POINTS;

/// The most argument words an init 0x4E/0x4F holds (its own three, then
/// x, y, z of each point).
pub const MAX_POINT_ARGS: usize = 3 + 3 * MAX_POINTS;

fn curve_of<'a>(
    set: &'a Particles,
    regs: &[u32; REGISTERS],
    r: usize,
) -> Option<(&'a CurvePoints, u32)> {
    let c = (*regs.get(r)? as usize).checked_sub(1)?;
    Some((set.curves.get(c)?, *regs.get(r + 1)?))
}

/// A curve value read as an angle: modulo 2 (sign kept) times pi, brought
/// once into [-pi, pi].
fn angle(v: f32) -> f32 {
    let a = (v % 2.) * ANGLE_PI;
    let a = if a > ANGLE_PI {
        a - ANGLE_TAU
    } else if a < -ANGLE_PI {
        a + ANGLE_TAU
    } else {
        a
    };
    finite(a)
}

/// One wrap with the pi / 2 pi constants.
fn wrap_pi(a: f32) -> f32 {
    finite(if a > ANGLE_PI {
        a - ANGLE_TAU
    } else if a < -ANGLE_PI {
        a + ANGLE_TAU
    } else {
        a
    })
}

fn finite(v: f32) -> f32 {
    if v.is_finite() {
        v
    } else {
        0.
    }
}

/// Update 0x56: the angle x turns by the curve at the particle's age read
/// as an angle, then wraps once (0x57 and 0x58 do y and z).
pub(super) fn spin_x(set: &Particles, p: &mut Particle, r: usize) {
    let rate = curve_of(set, &p.regs, r).map_or(0., |(c, mode)| angle(c.at(mode, None, p.t)));
    p.rotation.x = wrap_once(p.rotation.x + rate * DT);
}

/// Updates 0x66-0x68 (weather only): angle `axis` is the day curve read as
/// an angle, wrapped once; 0 without a curve.
pub(super) fn day_angle(set: &Particles, p: &mut Particle, r: usize, day: f32, axis: usize) {
    let a = curve_of(set, &p.regs, r).map_or(0., |(c, mode)| angle(c.at(mode, None, day)));
    p.rotation[axis] = wrap_pi(a);
}

/// Updates 0x40-0x42 (weather only): scale `axis` is the day curve; 0
/// without a curve.
pub(super) fn day_scale(set: &Particles, p: &mut Particle, r: usize, day: f32, axis: usize) {
    let v = curve_of(set, &p.regs, r).map_or(0., |(c, mode)| c.at(mode, None, day));
    p.scale[axis] = finite(v);
}

/// Update 0x26: the velocity in register block `r` turns by the op's three
/// angles (word 2 about x, word 1 about y, word 0 about z; z applied first).
pub(super) fn turn_velocity(p: &mut Particle, op: &Op, r: usize) {
    let m = Mat3::from_rotation_x(op.f(2))
        * Mat3::from_rotation_y(op.f(1))
        * Mat3::from_rotation_z(op.f(0));
    let v = m * get_vec(&p.regs, r);
    if v.is_finite() {
        set_vec(&mut p.regs, r, v);
    }
}

/// Updates 0x1e-0x21: morph weight `k` from the curve in register block
/// `r`. `day` is the day phase where the path has one; a day-driven weight
/// is left alone without it (ENGINE).
pub(super) fn morph_weight(
    set: &Particles,
    p: &mut Particle,
    r: usize,
    k: usize,
    day: Option<f32>,
) {
    let mode = p.regs.get(r + 1).copied().unwrap_or(0);
    let u = if mode & 0x10 != 0 {
        let Some(day) = day else {
            return;
        };
        day
    } else {
        match (mode >> 5) & 0x1ff {
            0 => p.t,
            n => (p.t * n as f32) % 1.,
        }
    };
    let base = reg_f(&p.regs, r + 2);
    let v = curve_of(set, &p.regs, r).map_or(0., |(c, mode)| c.at(mode, Some(base), u));
    if let Some(w) = p.morph.get_mut(k) {
        *w = finite(v);
    }
}

/// Emitter 0x17: the emission rate (particles a second) from the curve at
/// the day phase, as (fixed interval, batch field); `None` keeps the
/// generator's own. Lowers `countdown` to the new interval, or parks it
/// when the curve is missing or the rate is not positive.
pub(super) fn rate17(
    op: &Op,
    set: &Particles,
    day: f32,
    countdown: &mut f32,
) -> Option<(f32, u32)> {
    let Some(curve) = op.reference().and_then(|c| set.curves.get(c)) else {
        *countdown = PAUSED;
        return None;
    };
    let v = curve.at(op.word(2), None, day);
    if v.is_nan() || v <= 0. {
        *countdown = PAUSED;
        return None;
    }
    let interval = (60. / v).trunc().min(PAUSED);
    let count = (v / 60.).trunc();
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

/// Init 0x94, before or after the rest of the list: whether the generator's
/// first 0x94 comes before its first 0x4E (`None` when either is missing,
/// so 0x94 has nothing to do).
pub(super) fn copies_first(g: &Generator) -> Option<bool> {
    let ops = &g.ops[Section::Init as usize];
    let copy = ops.iter().position(|o| o.code == 0x94)?;
    let list = ops.iter().position(|o| o.code == 0x4e)?;
    Some(copy < list)
}

/// Init 0x94: generator `generator`'s first init 0x4E takes the point list
/// of the first init 0x4E of `parent` (the parent particle's generator),
/// kept for the rest of the simulation. Nothing without a parent or when
/// the parent's generator has no 0x4E.
pub(super) fn copy_point_list(
    patches: &mut ops_a::Patches,
    set: &Particles,
    generator: usize,
    parent: Option<usize>,
) {
    let Some(parent) = parent else {
        return;
    };
    let has_list = |g: usize| {
        set.generators
            .get(g)
            .is_some_and(|g| g.ops[Section::Init as usize].iter().any(|o| o.code == 0x4e))
    };
    if !has_list(generator) || !has_list(parent) {
        return;
    }
    // The parent's list may itself be a copy: take what it holds.
    let value = patches
        .get(&(parent, 0x4e, 0))
        .copied()
        .filter(|v| v & COPIED != 0)
        .unwrap_or(COPIED | parent as u32);
    patches.insert((generator, 0x4e, 0), value);
}

/// The op whose points an init 0x4E/0x4F reads: `op` itself, or the first
/// init 0x4E of the generator an init 0x94 copied the list from.
pub(super) fn point_list<'a>(set: &'a Particles, op: &'a Op) -> &'a Op {
    if op.code != 0x4e || op.word(0) & COPIED == 0 {
        return op;
    }
    set.generators
        .get((op.word(0) & !COPIED) as usize)
        .and_then(|g| {
            g.ops[Section::Init as usize]
                .iter()
                .find(|o| o.code == 0x4e)
        })
        .unwrap_or(op)
}

/// Init 0x89 and 0x93 on the new particle `p` of generator `g`.
pub(super) fn init(op: &Op, g: &Generator, p: &mut Particle) {
    let r = usize::from(op.reg);
    match op.code {
        0x89 if r < REGISTERS => p.regs[r] = op.word(0),
        0x93 if r + 2 < REGISTERS => {
            p.regs[r] = op.word(1);
            p.regs[r + 1] = op.word(2);
            p.regs[r + 2] = g.ops[Section::Update as usize]
                .iter()
                .position(|o| o.code == 0x65)
                .map_or(0, |n| n as u32 + 1);
        }
        _ => (),
    }
}

/// Validation of an op of `section`: init 0x4E/0x4F may hold up to
/// [`MAX_POINTS`] points inline; every other op as [`ops_d::valid`].
pub(super) fn valid(section: Section, op: &Op) -> bool {
    if section == Section::Init && matches!(op.code, 0x4e | 0x4f) && op.args.len() > MAX_ARGS {
        let count = op.word(1) as usize;
        return count <= MAX_POINTS
            && op.args.len() == 3 + 3 * count
            && op.args[3..].iter().all(|v| f32::from_bits(*v).is_finite());
    }
    ops_d::valid(section, op)
}

/// Bake init 0x4E/0x4F: as [`ops_c::bake_point_list`], except that an
/// unnamed list of a generator whose init 0x94 copies one in holds no
/// points (`copied`).
pub(crate) fn bake_point_list(
    code: u8,
    args: &mut Vec<u32>,
    payload: Option<&[u8]>,
    single_file: bool,
    copied: bool,
) -> Result<(), String> {
    if copied && code == 0x4e && payload.is_none() && args.len() == 3 && args[1] == 0 {
        if args[2] & 1 != 0 {
            return Err(format!("init {code:02x} attached point list"));
        }
        args[0] = 0;
        return Ok(());
    }
    ops_c::bake_point_list(code, args, payload, single_file)
}

#[cfg(test)]
mod tests {
    use super::super::{Create, Launch, Point, Pose, Schedule, Visual};
    use super::*;

    fn wop(code: u8, reg: u8, args: &[u32]) -> Op {
        Op {
            code,
            reg,
            args: args.to_vec(),
        }
    }

    fn f(v: &[f32]) -> Vec<u32> {
        v.iter().map(|x| x.to_bits()).collect()
    }

    fn point() -> Point {
        Point {
            index: 0,
            bone: 0,
            offset: [0.; 3],
            rotation: [0.; 3],
        }
    }

    fn generator(emitter: Vec<Op>, init: Vec<Op>, update: Vec<Op>) -> Generator {
        Generator {
            name: *b"test",
            anchor: 0x0440_02b1,
            caster: point(),
            target: point(),
            interval: [999, 0],
            flags: 0,
            scale_factors: [0.; 2],
            create: Create {
                flags: 0,
                position: [0.; 3],
                kind: 0x57,
                life: 100,
                life_random: 0,
            },
            visual: None,
            wave: None,
            ops: [emitter, init, update, Vec::new()],
        }
    }

    fn ramp() -> CurvePoints {
        CurvePoints {
            points: vec![[0., 0.], [1., 1.]],
        }
    }

    fn set(generators: Vec<Generator>) -> Particles {
        Particles {
            visuals: Vec::<Visual>::new(),
            curves: vec![ramp()],
            generators,
        }
    }

    fn pose(bones: &[Mat4]) -> Pose<'_> {
        Pose {
            world: Mat4::IDENTITY,
            bones,
            size: 1.,
            light: None,
            ground: None,
        }
    }

    fn launch(generator: u16, duration: u16) -> Schedule {
        Schedule {
            launches: vec![Launch {
                at: 0,
                duration,
                generator,
            }],
            stops: Vec::new(),
            handoffs: Vec::new(),
        }
    }

    /// One particle of generator 0 born, its state reset; then `prepare`
    /// and one update.
    fn run(s: &Particles, prepare: impl Fn(&mut Particle)) -> Particle {
        assert!(s.validate(1).is_ok(), "set validates");
        let bones = [Mat4::IDENTITY];
        let pose = pose(&bones);
        let mut sim = Simulation::new(1);
        sim.advance_to(s, &launch(0, 1), 1, &pose);
        let p = &mut sim.particles[0];
        p.rotation = Vec3::ZERO;
        p.regs = [0; REGISTERS];
        p.morph = [0.; MAX_MORPH_TARGETS];
        p.life = p.total;
        p.t = 0.;
        prepare(p);
        sim.update(s, 0, &pose);
        sim.particles[0].clone()
    }

    #[test]
    fn group_ops_are_known() {
        for code in [0x86, 0x89, 0x93, 0x94] {
            assert!(known(Section::Init, code), "{code:02x}");
        }
        assert!(known(Section::Update, 0x6a));
        assert!(!known(Section::Init, 0x8e));
        assert_eq!(reference(Section::Init, 0x93), Reference::Curve);
    }

    #[test]
    fn update56_turns_x_by_the_curve_read_as_an_angle() {
        let s = set(vec![generator(
            Vec::new(),
            Vec::new(),
            vec![wop(0x56, 0, &[])],
        )]);
        let p = run(&s, |p| {
            p.regs[0] = 1;
            p.t = 0.5;
        });
        assert!(
            (p.rotation.x - ANGLE_PI / 2.).abs() < 1e-6,
            "{}",
            p.rotation.x
        );
        // A value past 1 is an angle past pi: it wraps into [-pi, pi].
        let p = run(&s, |p| {
            p.regs[0] = 1;
            p.regs[1] = 0;
            p.t = 0.5;
            p.rotation.x = 3.;
        });
        // The turn wraps with the 3.1415 / 6.283 step (`wrap_once`).
        let wrapped = 3. + ANGLE_PI / 2. - (ANGLE_TAU - 0.000_184);
        assert!((p.rotation.x - wrapped).abs() < 1e-5);
        // No curve: no turn.
        let p = run(&s, |p| p.t = 0.5);
        assert_eq!(p.rotation.x, 0.);
    }

    #[test]
    fn update26_turns_the_velocity_z_first_by_its_reversed_words() {
        let half = std::f32::consts::FRAC_PI_2;
        // Word 0 about z: x becomes y.
        let s = set(vec![generator(
            Vec::new(),
            Vec::new(),
            vec![wop(0x26, 0, &f(&[half, 0., 0.]))],
        )]);
        let p = run(&s, |p| set_vec(&mut p.regs, 0, Vec3::X));
        assert!((get_vec(&p.regs, 0) - Vec3::Y).length() < 1e-6);
        // Word 2 about x: y becomes z.
        let s = set(vec![generator(
            Vec::new(),
            Vec::new(),
            vec![wop(0x26, 0, &f(&[0., 0., half]))],
        )]);
        let p = run(&s, |p| set_vec(&mut p.regs, 0, Vec3::Y));
        assert!((get_vec(&p.regs, 0) - Vec3::Z).length() < 1e-6);
        // Both: z first (x -> y), then x (y -> z).
        let s = set(vec![generator(
            Vec::new(),
            Vec::new(),
            vec![wop(0x26, 0, &f(&[half, 0., half]))],
        )]);
        let p = run(&s, |p| set_vec(&mut p.regs, 0, Vec3::X));
        assert!((get_vec(&p.regs, 0) - Vec3::Z).length() < 1e-6);
    }

    #[test]
    fn morph_weights_pick_their_input_from_the_mode_word() {
        let s = set(vec![generator(Vec::new(), Vec::new(), Vec::new())]);
        let bones = [Mat4::IDENTITY];
        let mut sim = Simulation::new(1);
        sim.advance_to(&s, &launch(0, 1), 1, &pose(&bones));
        let p = &mut sim.particles[0];
        p.regs = [0; REGISTERS];
        p.regs[0] = 1;
        p.t = 0.75;
        // Plain: the age.
        morph_weight(&s, p, 0, 0, None);
        assert_eq!(p.morph[0], 0.75);
        // Repeat count 2: frac(0.75 * 2).
        p.regs[1] = 2 << 5;
        morph_weight(&s, p, 0, 1, None);
        assert_eq!(p.morph[1], 0.5);
        // Day bit: the day phase; left alone without one.
        p.regs[1] = 0x10;
        morph_weight(&s, p, 0, 2, Some(0.25));
        assert_eq!(p.morph[2], 0.25);
        p.morph[3] = 0.6;
        morph_weight(&s, p, 0, 3, None);
        assert_eq!(p.morph[3], 0.6);
        // The base word is the curve's start: at age 0 the weight is it.
        p.regs[1] = 0;
        p.regs[2] = 0.4f32.to_bits();
        p.t = 0.;
        morph_weight(&s, p, 0, 0, None);
        assert_eq!(p.morph[0], 0.4);
        // No curve: 0.
        p.regs[0] = 0;
        morph_weight(&s, p, 0, 0, None);
        assert_eq!(p.morph[0], 0.);
    }

    #[test]
    fn day_writes_set_angles_and_scales_without_a_repeat() {
        let s = set(vec![generator(Vec::new(), Vec::new(), Vec::new())]);
        let bones = [Mat4::IDENTITY];
        let mut sim = Simulation::new(1);
        sim.advance_to(&s, &launch(0, 1), 1, &pose(&bones));
        let p = &mut sim.particles[0];
        p.regs = [0; REGISTERS];
        p.regs[0] = 1;
        // A repeat count in the mode word does not change the input.
        p.regs[1] = 3 << 5;
        day_angle(&s, p, 0, 0.5, 1);
        day_angle(&s, p, 0, 0.25, 2);
        assert!((p.rotation.y - ANGLE_PI / 2.).abs() < 1e-6);
        assert!((p.rotation.z - ANGLE_PI / 4.).abs() < 1e-6);
        assert_eq!(p.rotation.x, 0.);
        day_scale(&s, p, 0, 0.5, 0);
        assert_eq!(p.scale.x, 0.5);
        p.regs[0] = 0;
        day_angle(&s, p, 0, 0.5, 1);
        day_scale(&s, p, 0, 0.5, 2);
        assert_eq!((p.rotation.y, p.scale.z), (0., 0.));
    }

    #[test]
    fn emitter17_rate_adds_one_tick_and_parks_when_not_positive() {
        let op = wop(0x17, 0, &[0, 1, 0]);
        let s = Particles {
            curves: vec![CurvePoints {
                points: vec![[0., 20.], [1., 20.]],
            }],
            ..set(Vec::new())
        };
        let mut countdown = 100.;
        // 20 a second: every trunc(60 / 20) = 3 ticks, batch field 0.
        assert_eq!(rate17(&op, &s, 0.5, &mut countdown), Some((3., 0)));
        assert_eq!(countdown, 3.);
        let s = Particles {
            curves: vec![CurvePoints {
                points: vec![[0., 0.], [1., 0.]],
            }],
            ..s
        };
        assert_eq!(rate17(&op, &s, 0.5, &mut countdown), None);
        assert_eq!(countdown, PAUSED);
        let mut countdown = 5.;
        assert_eq!(
            rate17(&wop(0x17, 0, &[0, 0, 0]), &s, 0.5, &mut countdown),
            None
        );
        assert_eq!(countdown, PAUSED);
    }

    #[test]
    fn init94_gives_the_child_its_parents_point_list() {
        // Parent (generator 0): a list of one point; it carries child 1
        // and runs its emitter each update (0x25).
        let mut list = vec![0, 1, 0];
        list.extend(f(&[0., 5., 0.]));
        let parent = generator(
            vec![wop(0x11, 0, &[0x3fd])],
            vec![wop(0x4e, 0, &list), wop(0x44, 0, &[0, 2])],
            vec![wop(0x25, 0, &[])],
        );
        // Child: 0x94 then an unnamed list.
        let mut child = generator(
            vec![wop(0x11, 0, &[0x3fd])],
            vec![wop(0x94, 0, &[]), wop(0x4e, 0, &[0, 0, 0])],
            Vec::new(),
        );
        child.interval = [0, 0];
        let s = set(vec![parent, child]);
        let bones = [Mat4::IDENTITY];
        let mut sim = Simulation::new(1);
        sim.advance_to(&s, &launch(0, 1), 3, &pose(&bones));
        let p = sim
            .particles
            .iter()
            .find(|p| p.generator == 1)
            .expect("child particle");
        // The child's position is in its rider's frame: the copied point.
        assert_eq!(p.position, Vec3::new(0., 5., 0.));
        assert_eq!(
            sim.init_patches.get(&(1, 0x4e, 0)).copied(),
            Some(COPIED),
            "kept for the generator"
        );
        // Without a parent nothing is copied and the empty list adds nothing.
        let mut lone = generator(
            Vec::new(),
            vec![wop(0x94, 0, &[]), wop(0x4e, 0, &[0, 0, 0])],
            Vec::new(),
        );
        lone.interval = [0, 0];
        let s = set(vec![lone]);
        let mut sim = Simulation::new(1);
        sim.advance_to(&s, &launch(0, 1), 1, &pose(&bones));
        assert_eq!(sim.particles[0].position, Vec3::ZERO);
        assert!(sim.init_patches.is_empty());
    }

    #[test]
    fn point_lists_longer_than_four_bake_and_validate() {
        let mut payload = vec![0u8; 16];
        payload[0] = 6;
        for k in 0..6 {
            for v in [k as f32, 0., 0., 1.] {
                payload.extend(v.to_le_bytes());
            }
        }
        let mut args = vec![0, u32::from_le_bytes(*b"list"), 0];
        bake_point_list(0x4f, &mut args, Some(&payload), false, false).unwrap();
        assert_eq!(args.len(), 3 + 18);
        assert!(valid(Section::Init, &wop(0x4f, 0, &args)));
        let mut bad = args.clone();
        bad[1] = 5;
        assert!(!valid(Section::Init, &wop(0x4f, 0, &bad)));
        // An unnamed list is refused unless 0x94 fills it.
        assert!(bake_point_list(0x4e, &mut vec![0, 0, 0], None, false, false).is_err());
        let mut args = vec![0, 0, 0];
        bake_point_list(0x4e, &mut args, None, false, true).unwrap();
        assert_eq!(args, [0, 0, 0]);
        // Bit 0 (the actor-matrix turn) is still refused.
        assert!(bake_point_list(0x4e, &mut vec![0, 0, 1], None, false, true).is_err());
    }

    #[test]
    fn init89_and_93_bind_their_registers() {
        let g = generator(
            Vec::new(),
            vec![wop(0x89, 4, &[7]), wop(0x93, 0, &[0, 1, 3])],
            vec![wop(0x6a, 0, &[]), wop(0x65, 0, &[0, 0, 0])],
        );
        let s = set(vec![g]);
        let bones = [Mat4::IDENTITY];
        let mut sim = Simulation::new(1);
        sim.advance_to(&s, &launch(0, 1), 2, &pose(&bones));
        let p = &sim.particles[0];
        assert_eq!(p.regs[4], 7);
        assert_eq!(p.regs[..3], [1, 3, 2]);
        assert_eq!(p.position, Vec3::ZERO, "0x6a draws nothing");
    }
}
