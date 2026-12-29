//! Update ops 0x01, 0x22, 0x24, 0x2a, 0x2f, 0x30, 0x31, 0x46, 0x55, 0x58,
//! 0x61, 0x66, 0x6b, 0x6d and 0x6e, read from the client's behaviour (the
//! interpreter's dispatch arms call these). Update 0x33, 0x47, 0x60, 0x65
//! and death 0x07 need nothing here: 0x33 keeps the arm it already had,
//! 0x60 keeps the weather screen-flash arms (and `ops_j`'s general flash),
//! and the client skips the others.
//!
//! Conventions shared with the rest of the simulation: one update is one
//! client frame (`DT` sixtieths), `p.t` is the age that update 0x0e sets,
//! a register block holds a curve (index + 1), its mode word and a base
//! value, and the day phase exists on the weather path and wherever the
//! host gives a path view (`ops_j`).
use super::*;

/// The client's angle constants for the day-curve and rate-curve angles
/// (single-precision pi and 2 pi as the client stores them).
#[allow(clippy::approx_constant)]
const ANGLE_PI: f32 = 3.141_592;
#[allow(clippy::approx_constant)]
const ANGLE_TAU: f32 = 6.283_184;

/// The curve and mode word of register block `r`, if it holds a curve.
fn curve_of<'a>(
    set: &'a Particles,
    regs: &[u32; REGISTERS],
    r: usize,
) -> Option<(&'a CurvePoints, u32)> {
    let c = (*regs.get(r)? as usize).checked_sub(1)?;
    Some((set.curves.get(c)?, *regs.get(r + 1)?))
}

/// A curve value read as an angle: the value modulo 2 (sign kept) times
/// pi, brought once into [-pi, pi].
fn angle(v: f32) -> f32 {
    let mut a = (v % 2.) * ANGLE_PI;
    if a > ANGLE_PI {
        a -= ANGLE_TAU;
    }
    if a < -ANGLE_PI {
        a += ANGLE_TAU;
    }
    if a.is_finite() {
        a
    } else {
        0.
    }
}

/// One wrap of an accumulated angle with the pi / 2 pi constants.
fn wrap_pi(a: f32) -> f32 {
    let w = if a > ANGLE_PI {
        a - ANGLE_TAU
    } else if a < -ANGLE_PI {
        a + ANGLE_TAU
    } else {
        a
    };
    if w.is_finite() {
        w
    } else {
        0.
    }
}

fn finite(v: f32) -> f32 {
    if v.is_finite() {
        v
    } else {
        0.
    }
}

/// Update 0x01: the position moves by the op's constant vector each frame.
pub(super) fn constant_motion(p: &mut Particle, op: &Op) {
    p.position += op.v3(0) * DT;
}

/// Update 0x2a: the vertical sway. The position's y moves by the sine of
/// the age (in seconds, times the op's rate, plus its phase) times the
/// amplitude in the register block's second word. Updates 0x29 and 0x2b
/// are the horizontal partners.
pub(super) fn sway_y(p: &mut Particle, op: &Op, r: usize) {
    let amplitude = reg_f(&p.regs, r + 1);
    let age = p.total - p.life;
    let offset = (age * op.f(0) / 60. + op.f(1)).sin() * amplitude * DT;
    p.position.y += finite(offset);
}

/// Update 0x2f: the velocity in register block `r` keeps its speed and
/// turns to point along the particle's own x axis (the particle's angles,
/// applied z first, then y, then x).
pub(super) fn aim_velocity(p: &mut Particle, r: usize) {
    let speed = get_vec(&p.regs, r).length();
    let rotation = Mat3::from_rotation_x(p.rotation.x)
        * Mat3::from_rotation_y(p.rotation.y)
        * Mat3::from_rotation_z(p.rotation.z);
    set_vec(&mut p.regs, r, rotation * Vec3::new(speed, 0., 0.));
}

/// Updates 0x30 and 0x31: one component (`axis` 0 or 1) of the velocity
/// that the generator's first update 0x02 moves the particle by becomes
/// the base value plus the curve at the particle's age, the curve starting
/// from the base value. Without an update 0x02 nothing changes.
pub(super) fn velocity_curve(
    set: &Particles,
    generator: usize,
    p: &mut Particle,
    r: usize,
    axis: usize,
) {
    let Some(velocity) = set.generators[generator].ops[Section::Update as usize]
        .iter()
        .find(|o| o.code == 0x02)
        .map(|o| usize::from(o.reg))
    else {
        return;
    };
    let base = reg_f(&p.regs, r + 2);
    let value = curve_of(set, &p.regs, r).map_or(0., |(c, mode)| c.at(mode, Some(base), p.t));
    if let Some(word) = p.regs.get_mut(velocity + axis) {
        *word = finite(base + value).to_bits();
    }
}

/// Update 0x55: the texture's v offset scrolls by the curve at the
/// particle's age each frame, kept modulo 2.
pub(super) fn scroll_v(set: &Particles, p: &mut Particle, r: usize) {
    let rate = curve_of(set, &p.regs, r).map_or(0., |(c, mode)| c.at(mode, None, p.t));
    p.uv[1] = finite((p.uv[1] + rate * DT) % 2.);
}

/// Update 0x58: the roll (angle z) turns by the curve at the particle's
/// age read as an angle, then wraps once.
pub(super) fn spin_z(set: &Particles, p: &mut Particle, r: usize) {
    let rate = curve_of(set, &p.regs, r).map_or(0., |(c, mode)| angle(c.at(mode, None, p.t)));
    p.rotation.z = wrap_once(p.rotation.z + rate * DT);
}

/// Updates 0x61 and 0x66 (they read the day phase: weather or a path view): the
/// angle x turns by (0x61) or is set to (0x66) the day curve read as an
/// angle, wrapped once.
pub(super) fn day_angle_x(set: &Particles, p: &mut Particle, r: usize, day: f32, turn: bool) {
    let a = curve_of(set, &p.regs, r).map_or(0., |(c, mode)| angle(c.at(mode, None, day)));
    p.rotation.x = wrap_pi(if turn { p.rotation.x + a * DT } else { a });
}

/// Updates 0x6b and 0x6d (day phase: weather or a path view): the position's x (`axis` 0) or
/// z (`axis` 2) is the base value plus the day curve, the curve starting
/// from 0.
pub(super) fn day_position(set: &Particles, p: &mut Particle, r: usize, day: f32, axis: usize) {
    let value = curve_of(set, &p.regs, r).map_or(0., |(c, mode)| c.at(mode, Some(0.), day));
    p.position[axis] = finite(reg_f(&p.regs, r + 2) + value);
}

/// Update 0x6e: a morph mesh crossfades its first two targets by the
/// particle's distance from the camera. The weight of the first target
/// rises from 0 at `a0` to 1 at `a1`, holds to `a2`, falls to 0 at `a3`,
/// and is 0 outside; the second target takes the rest. `view` is the
/// particle's view-space point; a point behind the camera (or none, off a
/// camera path) leaves the weights alone.
pub(super) fn distance_crossfade(g: &Generator, p: &mut Particle, op: &Op, view: Option<Vec3>) {
    let Some(view) = view else {
        return;
    };
    let d = if view.z > 0. { 0. } else { view.length() };
    if d == 0. || !d.is_finite() || !is_morph_class(g) {
        return;
    }
    let [a0, a1, a2, a3] = [0, 1, 2, 3].map(|i| op.f(i));
    let w = if d < a0 {
        0.
    } else if d < a1 {
        1. - (d - a1) / (a0 - a1)
    } else if d < a2 {
        1.
    } else if d < a3 {
        1. - (d - a2) / (a3 - a2)
    } else {
        0.
    };
    let w = finite(w);
    p.morph[0] = w;
    p.morph[1] = 1. - w;
}

/// The client's morph particle class: a morph mesh created without flag
/// bit 20 (with it the client builds another class).
fn is_morph_class(g: &Generator) -> bool {
    g.create.kind == KIND_MORPH && g.create.flags & FLAG_DISTORTION == 0
}

/// Update 0x24 sets the per-class parameter of the particle from a curve.
/// For most kinds the client's setter does nothing, and the ring's
/// parameter is the distortion scalar the renderer does not read (as for
/// init 0x32). A morph created with flag bit 20 keeps a parameter the
/// engine does not model, so the bake refuses the op there.
pub(crate) fn update24_supported(kind: u8, flags: u32) -> bool {
    !(kind == KIND_MORPH && flags & FLAG_DISTORTION != 0)
}

/// Update 0x46: the child generator's frame for an orientation in camera
/// space: the particle's angles (z, then y, then x) under the camera's
/// rotation `camera` (camera to world), at the particle's world position,
/// with the particle's scale.
pub(super) fn camera_child_frame(p: &Particle, world: Mat4, camera: Mat3) -> Mat4 {
    let rotation = camera
        * Mat3::from_rotation_x(p.rotation.x)
        * Mat3::from_rotation_y(p.rotation.y)
        * Mat3::from_rotation_z(p.rotation.z);
    Mat4::from_translation(world.transform_point3(Vec3::ZERO))
        * Mat4::from_mat3(rotation)
        * Mat4::from_scale(p.scale * p.particle_scale)
}

/// The camera-to-world rotation of a view matrix.
pub(super) fn camera_rotation(view: Mat4) -> Mat3 {
    Mat3::from_mat4(view).transpose()
}

/// Update section commands as the bake stores them: update 0x47, which
/// the client's interpreter skips, keeps no operands (in the data it is
/// longer than any op the engine runs).
pub(crate) fn update_section<'a>(
    section: &formats::effect::Section<'a>,
) -> formats::effect::Section<'a> {
    let mut out = section.clone();
    for c in &mut out.commands {
        if c.opcode() == 0x47 {
            c.data = &[];
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn op(code: u8, reg: u8, args: &[f32]) -> Op {
        Op {
            code,
            reg,
            args: args.iter().map(|v| v.to_bits()).collect(),
        }
    }

    fn visual(kind: VisualKind) -> Visual {
        let g = Geometry {
            frames: vec![vec![
                ([0., 0., 0.], 0x8080_8080, [0., 0.], 0),
                ([1., 0., 0.], 0x8080_8080, [1., 0.], 0),
                ([0., 1., 0.], 0x8080_8080, [0., 1.], 0),
            ]],
            images: vec![white()],
        };
        let (layer, frames) = visual_layer(&g, false).unwrap();
        Visual {
            name: *b"test",
            kind,
            frames,
            layer: crate::held::Held::new(layer),
            targets: Vec::new(),
            mmb_sections: Vec::new(),
        }
    }

    fn generator(update: Vec<Op>) -> Generator {
        let point = Point {
            index: 0,
            bone: 0,
            offset: [0.; 3],
            rotation: [0.; 3],
        };
        Generator {
            name: *b"test",
            anchor: 0x0440_02b1,
            caster: point,
            target: point,
            interval: [999, 0],
            flags: 0,
            scale_factors: [0.; 2],
            create: Create {
                flags: 0,
                position: [0.; 3],
                kind: 0x0b,
                life: 100,
                life_random: 0,
            },
            visual: Some(0),
            wave: None,
            ops: [
                vec![Op {
                    code: 0x11,
                    reg: 0,
                    args: vec![0x3ff],
                }],
                Vec::new(),
                update,
                Vec::new(),
            ],
        }
    }

    fn set(update: Vec<Op>, curves: Vec<CurvePoints>) -> Particles {
        Particles {
            visuals: vec![visual(VisualKind::Mesh)],
            curves,
            generators: vec![generator(update)],
        }
    }

    fn ramp() -> CurvePoints {
        CurvePoints {
            points: vec![[0., 0.], [1., 1.]],
        }
    }

    /// One particle born, its state reset; then one update runs.
    fn run(set: &Particles, prepare: impl Fn(&mut Particle)) -> Particle {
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
        let mut sim = Simulation::new(1);
        sim.advance_to(set, &schedule, 1, &pose);
        let p = &mut sim.particles[0];
        p.position = Vec3::ZERO;
        p.rotation = Vec3::ZERO;
        p.uv = [0.; 2];
        p.regs = [0; REGISTERS];
        p.life = p.total;
        p.t = 0.;
        prepare(p);
        sim.update(set, 0, &pose);
        sim.particles[0].clone()
    }

    #[test]
    fn update01_moves_by_its_constant_and_update51_continues_elsewhere() {
        let s = set(vec![op(0x01, 0, &[0.5, -1., 2.])], Vec::new());
        let p = run(&s, |_| ());
        assert_eq!(p.position, Vec3::new(0.5, -1., 2.));
        assert_eq!(reference(Section::Update, 0x01), Reference::None);
        assert_eq!(reference(Section::Update, 0x51), Reference::Generator);

        // 0x51 runs the other generator's list and drops the rest of its own.
        let mut s = set(
            vec![
                Op {
                    code: 0x51,
                    reg: 0,
                    args: vec![0, 2],
                },
                op(0x01, 0, &[9., 9., 9.]),
            ],
            Vec::new(),
        );
        let mut other = generator(vec![op(0x01, 0, &[0., 3., 0.])]);
        other.name = *b"othr";
        s.generators.push(other);
        let p = run(&s, |_| ());
        assert_eq!(p.position, Vec3::new(0., 3., 0.));
    }

    #[test]
    fn update2a_sways_vertically_with_the_second_amplitude_word() {
        let s = set(vec![op(0x2a, 4, &[60., PI / 2.])], Vec::new());
        let p = run(&s, |p| {
            p.regs[4] = 7f32.to_bits();
            p.regs[5] = 0.25f32.to_bits();
        });
        // Age 0: sin(pi / 2) = 1, times the amplitude in r + 1.
        assert!((p.position - Vec3::new(0., 0.25, 0.)).length() < 1e-6);
    }

    #[test]
    fn update2f_turns_the_velocity_along_the_particle_x_axis() {
        let s = set(vec![op(0x2f, 3, &[])], Vec::new());
        let p = run(&s, |p| {
            p.rotation = Vec3::new(0., 0., PI / 2.);
            set_vec(&mut p.regs, 3, Vec3::new(0., 0., -2.));
        });
        let v = get_vec(&p.regs, 3);
        assert!((v - Vec3::new(0., 2., 0.)).length() < 1e-5, "{v}");
        // Yaw a quarter turn: x maps to -z.
        let p = run(&s, |p| {
            p.rotation = Vec3::new(0., PI / 2., 0.);
            set_vec(&mut p.regs, 3, Vec3::new(3., 4., 0.));
        });
        let v = get_vec(&p.regs, 3);
        assert!((v - Vec3::new(0., 0., -5.)).length() < 1e-5, "{v}");
    }

    #[test]
    fn update30_31_set_the_velocity_of_the_first_update02() {
        let s = set(
            vec![
                op(0x30, 6, &[]),
                op(0x31, 9, &[]),
                op(0x02, 3, &[]),
                op(0x02, 12, &[]),
            ],
            vec![ramp()],
        );
        let p = run(&s, |p| {
            p.t = 0.5;
            // 0x30: curve 1, linear, base 2: 2 + (2 + (1 - 2) * 0.5).
            p.regs[6] = 1;
            p.regs[8] = 2f32.to_bits();
            // 0x31: no curve, base -3.
            p.regs[11] = (-3f32).to_bits();
        });
        // The first 0x02's block took the values, then moved the particle.
        assert_eq!(get_vec(&p.regs, 3), Vec3::new(3.5, -3., 0.));
        assert_eq!(get_vec(&p.regs, 12), Vec3::ZERO);
        assert_eq!(p.position, Vec3::new(3.5, -3., 0.));
        // Without an update 0x02 nothing changes.
        let s = set(vec![op(0x30, 6, &[])], vec![ramp()]);
        let p = run(&s, |p| p.regs[8] = 2f32.to_bits());
        assert_eq!(get_vec(&p.regs, 0), Vec3::ZERO);
    }

    #[test]
    fn update55_scrolls_v_by_the_curve_modulo_two() {
        let s = set(vec![op(0x55, 0, &[])], vec![ramp()]);
        let p = run(&s, |p| {
            p.regs[0] = 1;
            p.t = 0.75;
            p.uv = [0.1, 1.5];
        });
        assert!((p.uv[1] - 0.25).abs() < 1e-6, "{:?}", p.uv);
        assert_eq!(p.uv[0], 0.1);
        let p = run(&s, |p| p.uv = [0., 0.5]);
        assert_eq!(p.uv[1], 0.5, "no curve: no scroll");
    }

    #[test]
    #[allow(clippy::approx_constant)]
    fn update58_rolls_by_the_curve_read_as_an_angle() {
        let s = set(vec![op(0x58, 0, &[])], vec![ramp()]);
        let p = run(&s, |p| {
            p.regs[0] = 1;
            p.t = 0.5;
        });
        assert!((p.rotation.z - ANGLE_PI / 2.).abs() < 1e-6);
        // Past pi the roll wraps once.
        let p = run(&s, |p| {
            p.regs[0] = 1;
            p.t = 0.5;
            p.rotation.z = 3.;
        });
        assert!((p.rotation.z - (3. + ANGLE_PI / 2. - 6.283)).abs() < 1e-5);
        assert!((angle(1.5) + ANGLE_PI / 2.).abs() < 1e-5);
        assert!((angle(2.5) - ANGLE_PI / 2.).abs() < 1e-5);
        assert!((angle(-2.5) + ANGLE_PI / 2.).abs() < 1e-5);
    }

    #[test]
    fn day_ops_change_nothing_off_the_weather_path() {
        let s = set(
            vec![
                op(0x61, 0, &[]),
                op(0x66, 0, &[]),
                op(0x6b, 0, &[]),
                op(0x6d, 0, &[]),
            ],
            vec![ramp()],
        );
        let p = run(&s, |p| {
            p.regs[0] = 1;
            p.regs[2] = 4f32.to_bits();
        });
        assert_eq!((p.position, p.rotation), (Vec3::ZERO, Vec3::ZERO));
    }

    #[test]
    fn day_ops_follow_the_day_curve() {
        let s = set(Vec::new(), vec![ramp()]);
        let mut p = run(&s, |p| {
            p.regs[0] = 1;
            p.regs[2] = 4f32.to_bits();
        });
        day_position(&s, &mut p, 0, 0.25, 0);
        day_position(&s, &mut p, 0, 0.5, 2);
        assert_eq!(p.position, Vec3::new(4.25, 0., 4.5));
        day_angle_x(&s, &mut p, 0, 0.5, false);
        assert!((p.rotation.x - ANGLE_PI / 2.).abs() < 1e-6);
        day_angle_x(&s, &mut p, 0, 0.75, true);
        // pi/2 + 3pi/4 is past pi: one wrap.
        let expected = ANGLE_PI / 2. + 0.75 * ANGLE_PI - ANGLE_TAU;
        assert!((p.rotation.x - expected).abs() < 1e-5);
    }

    #[test]
    fn update6e_crossfades_a_morph_by_camera_distance() {
        let mut g = generator(Vec::new());
        g.create.kind = KIND_MORPH;
        let s = set(Vec::new(), Vec::new());
        let mut p = run(&s, |_| ());
        let o = op(0x6e, 0, &[10., 20., 40., 60.]);
        let at = |d: f32| Some(Vec3::new(0., 0., -d));
        for (d, w) in [(5., 0.), (15., 0.5), (30., 1.), (50., 0.5), (70., 0.)] {
            p.morph = [9.; MAX_MORPH_TARGETS];
            distance_crossfade(&g, &mut p, &o, at(d));
            assert_eq!(p.morph, [w, 1. - w, 9., 9.], "{d}");
        }
        // Behind the camera, without a camera, or not the morph class: kept.
        for view in [Some(Vec3::new(0., 0., 1.)), None] {
            p.morph = [9.; MAX_MORPH_TARGETS];
            distance_crossfade(&g, &mut p, &o, view);
            assert_eq!(p.morph, [9.; MAX_MORPH_TARGETS]);
        }
        g.create.flags = FLAG_DISTORTION;
        distance_crossfade(&g, &mut p, &o, at(30.));
        assert_eq!(p.morph, [9.; MAX_MORPH_TARGETS]);
        assert!(!update24_supported(KIND_MORPH, FLAG_DISTORTION));
        assert!(update24_supported(KIND_MORPH, 0));
        assert!(update24_supported(KIND_RING, FLAG_DISTORTION));
    }

    #[test]
    fn update46_orients_the_child_in_camera_space() {
        let p = run(&set(Vec::new(), Vec::new()), |p| {
            p.rotation = Vec3::new(0., 0., PI / 2.);
        });
        // A camera turned a quarter about y: its x axis is world -z.
        let view = Mat4::from_rotation_y(PI / 2.).inverse();
        let world = Mat4::from_translation(Vec3::new(1., 2., 3.));
        let frame = camera_child_frame(&p, world, camera_rotation(view));
        assert!((frame.transform_point3(Vec3::ZERO) - Vec3::new(1., 2., 3.)).length() < 1e-6);
        // Local x rolls to camera y (world y); local y to camera -x (world z).
        let x = frame.transform_vector3(Vec3::X) / p.scale.x.max(1e-6);
        let y = frame.transform_vector3(Vec3::Y) / p.scale.y.max(1e-6);
        assert!((x.normalize() - Vec3::Y).length() < 1e-5, "{x}");
        assert!((y.normalize() - Vec3::Z).length() < 1e-5, "{y}");
    }

    #[test]
    fn client_noops_and_shared_ops_are_known() {
        for code in [
            0x01, 0x22, 0x24, 0x2a, 0x2f, 0x30, 0x31, 0x33, 0x46, 0x47, 0x51, 0x55, 0x58, 0x60,
            0x61, 0x65, 0x66, 0x6b, 0x6d, 0x6e,
        ] {
            assert!(known(Section::Update, code), "{code:02x}");
        }
        assert!(known(Section::Death, 0x07));
        // 0x6a: see ops_h (it writes only into update 0x65's data).
        assert!(known(Section::Update, 0x6a));
        // 0x22, 0x24, 0x47, 0x60, 0x65 change nothing on a mesh off the
        // weather path.
        let s = set(
            vec![
                op(0x22, 0, &[]),
                op(0x24, 0, &[]),
                op(0x47, 0, &[]),
                op(0x60, 0, &[51., 60., 4096., 65536., 0.]),
                op(0x65, 0, &[]),
            ],
            vec![ramp()],
        );
        let before = run(&set(Vec::new(), vec![ramp()]), |p| p.regs[0] = 1);
        let after = run(&s, |p| p.regs[0] = 1);
        assert_eq!(
            (after.position, after.rotation, after.morph, after.colour),
            (
                before.position,
                before.rotation,
                before.morph,
                before.colour
            )
        );
    }
}
