//! Particle ops of the second (environment) layer of a mesh, the curve-rate
//! u scroll and y turn, and path motion (client behaviour, read from the
//! client's interpreters and written for this engine).
//!
//! * Environment layer. A mesh particle (kinds 0x0B, 0x0C, 0x1F) created
//!   with flag bit 24, and neither bit 20 nor 21, carries a second rotation
//!   and a second colour that drive a reflection-map texture stage over the
//!   mesh: the rotation turns the map, the colour tints it. Init 0x55 sets
//!   both up; init 0x59-0x5B bind curves to the rotation (base = the angle
//!   over pi) and 0x5C-0x5F to the colour (base = the channel over 255);
//!   update 0x35-0x37 write the rotation from those curves (wrapped, times
//!   pi), 0x38-0x3B the colour (times 255), 0x5D the rotation's z from the
//!   raw curve value. The state is kept in [`Layer`]; `ops_i` draws it.
//! * Curve bindings. Init 0x74, 0x77, 0x80, 0x83, 0x85 (and 0x8C, handled
//!   with the day bindings) store a curve and its mode in two registers.
//!   Update 0x54 scrolls the texture's u by the raw curve value a tick,
//!   kept in (-2, 2); update 0x57 turns the rotation's y by the curve value
//!   (taken modulo 2, times pi, wrapped into one turn) a tick.
//! * Path motion. Init 0x54 names a curve and a path (a type-0x3E chunk:
//!   a point count and the points); the bake copies the points into the op
//!   ([`inline_path`]). The particle follows the spline through them,
//!   relative to where it was born: init adds the path's start, and update
//!   0x34 adds the change since the last sample, the path parameter being
//!   the curve's value (taken modulo 1 above 1) or, with no curve, the
//!   particle's time.
use super::{
    bytes, wrap_once, CurvePoints, Generator, Op, Particle, Particles, Section, DT, KIND_MESH,
    REGISTERS,
};
use glam::Vec3;
use std::f32::consts::PI;

/// The environment layer of a mesh particle: its rotation (radians),
/// colour (channels in the main colour's order), map (init 0x55 word 4: an
/// image index + 1 of the visual, set by the bake; 0 none) and flags (word
/// 8; see `ops_i`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Layer {
    pub(super) rotation: Vec3,
    pub(super) colour: [i32; 4],
    pub(super) texture: u32,
    pub(super) flags: u32,
}

/// The most points a path may hold. ENGINE: the client has no bound; the
/// install's paths hold up to 61 points (and a few chunks of thousands,
/// which no generator was seen to name).
pub const MAX_PATH_POINTS: usize = 64;
/// The words of an init 0x54 op as the data holds it: curve, curve name,
/// mode, path, path name.
const PATH_WORDS: usize = 5;
/// The most argument words an init 0x54 op holds after the bake has copied
/// its path in (three per point).
pub const MAX_PATH_ARGS: usize = PATH_WORDS + 3 * MAX_PATH_POINTS;

/// Whether the client builds this create as the mesh class with the
/// environment layer (create flag bit 24 without bits 20 and 21).
pub(super) fn layered(g: &Generator) -> bool {
    KIND_MESH.contains(&g.create.kind)
        && g.create.flags & (1 << 24) != 0
        && g.create.flags & (3 << 20) == 0
}

/// The curve bound at registers `r`, `r + 1` (index + 1, mode) and the base
/// at `r + 2`.
fn bound<'a>(
    set: &'a Particles,
    regs: &[u32; REGISTERS],
    r: usize,
) -> Option<(&'a CurvePoints, u32, f32)> {
    let c = (*regs.get(r)? as usize).checked_sub(1)?;
    Some((
        set.curves.get(c)?,
        *regs.get(r + 1)?,
        f32::from_bits(regs.get(r + 2).copied().unwrap_or(0)),
    ))
}

/// The based curve value, or 0 with no curve.
fn based(set: &Particles, p: &Particle, r: usize) -> f32 {
    bound(set, &p.regs, r).map_or(0., |(c, mode, base)| c.at(mode, Some(base), p.t))
}

/// The raw curve value (the curve's own start), or `None` with no curve.
fn raw(set: &Particles, p: &Particle, r: usize) -> Option<f32> {
    bound(set, &p.regs, r).map(|(c, mode, _)| c.at(mode, None, p.t))
}

/// An angle from a curve value: modulo 2, times pi, one turn off past pi.
fn angle(v: f32, limit: f32, turn: f32) -> f32 {
    let a = (v % 2.) * PI;
    let a = if a > limit {
        a - turn
    } else if a < -limit {
        a + turn
    } else {
        a
    };
    if a.is_finite() {
        a
    } else {
        0.
    }
}

/// A colour channel from a curve value: negative is 0, otherwise the
/// truncated value kept to its low byte (the client does not clamp at 255).
pub(super) fn channel(v: f32) -> i32 {
    let v = v * 255.;
    if v.is_nan() || v < 0. {
        0
    } else {
        (v as i64 & 0xff) as i32
    }
}

/// Binds the curve in word 1 and the mode in word 2 to registers `r`,
/// `r + 1`, and `base` to `r + 2` when given.
fn bind(op: &Op, regs: &mut [u32; REGISTERS], base: Option<f32>) {
    let r = usize::from(op.reg);
    let words = if base.is_some() { 3 } else { 2 };
    if r + words <= REGISTERS {
        regs[r] = op.word(1);
        regs[r + 1] = op.word(2);
        if let Some(base) = base {
            regs[r + 2] = base.to_bits();
        }
    }
}

/// The init ops of this module. `g` is the particle's generator.
pub(super) fn init(op: &Op, g: &Generator, p: &mut Particle) {
    match op.code {
        0x55 => {
            if layered(g) {
                p.layer.rotation = op.v3(0);
                p.layer.colour = bytes(op.word(7));
                p.layer.texture = op.word(4);
                p.layer.flags = op.word(8);
            }
        }
        code @ 0x59..=0x5b => {
            let base = p.layer.rotation[usize::from(code - 0x59)] / PI;
            bind(op, &mut p.regs, Some(base));
        }
        code @ 0x5c..=0x5f => {
            let base = p.layer.colour[usize::from(code - 0x5c)] as f32 / 255.;
            bind(op, &mut p.regs, Some(base));
        }
        0x74 | 0x77 | 0x80 | 0x83 | 0x85 => bind(op, &mut p.regs, None),
        0x54 => {
            let r = usize::from(op.reg);
            let (Some(points), Some(index)) = (
                path(op),
                g.ops[Section::Init as usize]
                    .iter()
                    .position(|o| std::ptr::eq(o, op)),
            ) else {
                return;
            };
            if r + 7 >= REGISTERS {
                return;
            }
            bind(op, &mut p.regs, None);
            p.regs[r + 7] = index as u32 + 1;
            let start = sample(&points, 0.);
            p.position += start;
            super::set_vec(&mut p.regs, r + 3, start);
        }
        _ => (),
    }
}

/// The update ops of this module.
pub(super) fn update(op: &Op, set: &Particles, p: &mut Particle) {
    let r = usize::from(op.reg);
    match op.code {
        code @ 0x35..=0x37 => {
            let v =
                bound(set, &p.regs, r).map_or(0., |(c, mode, base)| c.at(mode, Some(base), p.t));
            p.layer.rotation[usize::from(code - 0x35)] = wrap_once((v % 2.) * PI);
        }
        code @ 0x38..=0x3b => {
            p.layer.colour[usize::from(code - 0x38)] = channel(based(set, p, r));
        }
        0x5d => {
            if let Some(v) = raw(set, p, r) {
                p.layer.rotation.z = v;
            }
        }
        0x54 => {
            let v = raw(set, p, r).unwrap_or(0.);
            let u = (p.uv[0] + v * DT) % 2.;
            p.uv[0] = if u.is_finite() { u } else { 0. };
        }
        0x57 => {
            let rate = bound(set, &p.regs, r)
                .map_or(0., |(c, mode, _)| angle(c.at(mode, None, p.t), PI, 2. * PI));
            p.rotation.y = wrap_once(p.rotation.y + rate * DT);
        }
        0x34 => {
            let Some(index) = p.regs.get(r + 7).and_then(|i| (*i as usize).checked_sub(1)) else {
                return;
            };
            let Some(points) = set
                .generators
                .get(p.generator)
                .and_then(|g| g.ops[Section::Init as usize].get(index))
                .filter(|o| o.code == 0x54)
                .and_then(path)
            else {
                return;
            };
            let u = match raw(set, p, r) {
                Some(v) if v > 1. => v % 1.,
                Some(v) => v,
                None => p.t,
            };
            let now = sample(&points, u);
            let previous = super::get_vec(&p.regs, r + 3);
            p.position += now - previous;
            super::set_vec(&mut p.regs, r + 3, now);
        }
        _ => (),
    }
}

/// The points an init 0x54 op holds after the bake (word 3 the count, the
/// points after the five data words).
fn path(op: &Op) -> Option<Vec<Vec3>> {
    let count = op.word(3) as usize;
    if !(1..=MAX_PATH_POINTS).contains(&count) || op.args.len() != PATH_WORDS + 3 * count {
        return None;
    }
    Some(
        op.args[PATH_WORDS..]
            .as_chunks::<3>()
            .0
            .iter()
            .map(|w| {
                Vec3::new(
                    f32::from_bits(w[0]),
                    f32::from_bits(w[1]),
                    f32::from_bits(w[2]),
                )
            })
            .collect(),
    )
}

/// Whether a stored op of this module is well formed (init 0x54: its path
/// copied in, finite, and the register block in range; every other op:
/// within the common argument bound).
pub(super) fn valid(section: Section, op: &Op) -> bool {
    if (section, op.code) != (Section::Init, 0x54) {
        return op.args.len() <= super::MAX_ARGS;
    }
    usize::from(op.reg) + 7 < REGISTERS
        && path(op).is_some_and(|points| points.iter().all(|p| p.is_finite()))
}

/// Bake: copies the points of the type-0x3E path `payload` into the init
/// 0x54 op `args` (word 3 = the count, then x, y, z of each point).
pub(crate) fn inline_path(args: &mut Vec<u32>, payload: &[u8]) -> Result<(), String> {
    if args.len() != PATH_WORDS {
        return Err("init54 operand count".into());
    }
    let word = |at: usize| -> Option<u32> {
        Some(u32::from_le_bytes(
            payload.get(at..at + 4)?.try_into().ok()?,
        ))
    };
    let count = word(0).ok_or("path header")? as usize;
    if !(1..=MAX_PATH_POINTS).contains(&count) {
        return Err(format!("path of {count} points"));
    }
    args[3] = count as u32;
    for k in 0..count {
        for axis in 0..3 {
            let v = word(16 + 16 * k + 4 * axis).ok_or("path points")?;
            if !f32::from_bits(v).is_finite() {
                return Err("path point".into());
            }
            args.push(v);
        }
    }
    Ok(())
}

/// The point at `u` of the open spline through `points`: segments in
/// proportion to their lengths (each at least 0.01), ends continued
/// straight, each segment a cubic through its two points shaped by the
/// lengths of its neighbours. ENGINE: a single point is held (the client's
/// reading is undefined there).
pub(super) fn sample(points: &[Vec3], u: f32) -> Vec3 {
    let n = points.len();
    match n {
        0 => return Vec3::ZERO,
        1 => return points[0],
        _ => (),
    }
    let at = |i: isize| -> Vec3 {
        if i < 0 {
            2. * points[0] - points[1]
        } else if i as usize >= n {
            2. * points[n - 1] - points[n - 2]
        } else {
            points[i as usize]
        }
    };
    let lengths: Vec<f32> = points
        .windows(2)
        .map(|w| {
            let l = (w[1] - w[0]).length();
            if l >= 0.01 {
                l
            } else {
                0.01
            }
        })
        .collect();
    let total: f32 = lengths.iter().sum();
    let mut start = 0.;
    let mut found = None;
    for (i, l) in lengths.iter().enumerate() {
        let share = l / total;
        if u <= start + share {
            found = Some((i, (u - start) / share));
            break;
        }
        start += share;
    }
    let (i, t) = found.unwrap_or((n - 2, 1.));
    let h = lengths[i];
    let before = lengths[i.saturating_sub(1)];
    let after = lengths.get(i + 1).copied().unwrap_or(h);
    let a = before / (before + h);
    let b = h / (h + after);
    let (c, d) = (1. - a, 1. - b);
    let rows = [
        [-c * c / a, (c + a * b) / a, (-c - a * b) / d, b * b / d],
        [
            2. * c * c / a,
            (-2. * c - a * b) / a,
            (2. * c - b + 2. * a * b) / d,
            -b * b / d,
        ],
        [-c * c / a, (1. - 2. * a) / a, a, 0.],
        [0., 1., 0., 0.],
    ];
    let powers = [t * t * t, t * t, t, 1.];
    let mut out = Vec3::ZERO;
    for (j, offset) in (-1isize..3).enumerate() {
        let w: f32 = powers.iter().zip(&rows).map(|(t, row)| t * row[j]).sum();
        out += w * at(i as isize + offset);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::{Create, Launch, Point, Pose, Schedule, Simulation, MAX_MORPH_TARGETS};
    use super::*;
    use glam::Mat4;

    fn op(code: u8, reg: u8, args: Vec<u32>) -> Op {
        Op { code, reg, args }
    }

    fn curve(points: &[[f32; 2]]) -> CurvePoints {
        CurvePoints {
            points: points.to_vec(),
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

    fn generator(kind: u8, flags: u32, init: Vec<Op>) -> Generator {
        Generator {
            name: *b"test",
            anchor: 0x0440_02b1,
            caster: point(),
            target: point(),
            interval: [999, 0],
            flags: 0,
            scale_factors: [0.; 2],
            create: Create {
                flags,
                position: [0.; 3],
                kind,
                life: 10,
                life_random: 0,
            },
            visual: None,
            wave: None,
            ops: [vec![op(0x11, 0, vec![0x3ff])], init, Vec::new(), Vec::new()],
        }
    }

    fn particle() -> Particle {
        Particle {
            id: 0,
            instance: 0,
            generator: 0,
            life: 10.,
            total: 10.,
            t: 0.,
            position: Vec3::ZERO,
            rotation: Vec3::ZERO,
            scale: Vec3::ONE,
            colour: [0x80; 4],
            uv: [0.; 2],
            frame: 0,
            frames: 1,
            frame_time: 0.,
            frame_timer: 0.,
            blend: b'H',
            sort: 0.,
            morph: [0.; MAX_MORPH_TARGETS],
            weights: [1., 0., 0., 0.],
            frame_scale: Vec3::ONE,
            particle_scale: Vec3::ONE,
            regs: [0; REGISTERS],
            fixed: None,
            flags: 0,
            previous: None,
            heading: None,
            child: None,
            child_full: false,
            raw_origin: Vec3::ZERO,
            layer: Layer::default(),
            light: None,
        }
    }

    fn path_op(reg: u8, curve: u32, points: &[[f32; 3]]) -> Op {
        let mut args = vec![0, curve, 0, 0, u32::from_le_bytes(*b"path")];
        let mut payload = (points.len() as u32).to_le_bytes().to_vec();
        payload.extend([0; 12]);
        for p in points {
            for v in p {
                payload.extend(v.to_le_bytes());
            }
            payload.extend(1f32.to_le_bytes());
        }
        inline_path(&mut args, &payload).unwrap();
        op(0x54, reg, args)
    }

    #[test]
    fn spline_passes_through_its_points_by_length() {
        let points = [Vec3::ZERO, Vec3::new(1., 0., 0.), Vec3::new(1., 3., 0.)];
        assert_eq!(sample(&points, 0.), Vec3::ZERO);
        // The first segment is a quarter of the length.
        assert!((sample(&points, 0.25) - points[1]).length() < 1e-5);
        assert!((sample(&points, 1.) - points[2]).length() < 1e-5);
        // Past the end holds the last point; before the start continues.
        assert!((sample(&points, 1.5) - points[2]).length() < 1e-5);
        // Straight points stay on their line.
        let line = [Vec3::ZERO, Vec3::X, Vec3::X * 2., Vec3::X * 3.];
        for k in 0..=10 {
            let s = sample(&line, k as f32 / 10.);
            assert!(s.y.abs() < 1e-5 && s.z.abs() < 1e-5);
            assert!((s.x - 0.3 * k as f32).abs() < 1e-4, "{k} {s}");
        }
        // One point is held (ENGINE).
        assert_eq!(sample(&[Vec3::ONE], 0.7), Vec3::ONE);
    }

    #[test]
    fn spline_bends_between_points() {
        let points = [Vec3::ZERO, Vec3::X, Vec3::new(1., 1., 0.)];
        let mid = sample(&points, 0.75);
        // On the second segment, off its chord toward the outside of the turn.
        assert!(mid.y > 0.4 && mid.y < 0.6, "{mid}");
        assert!(mid.x > 1., "{mid}");
    }

    #[test]
    fn path_motion_follows_the_spline_from_birth() {
        let init = path_op(4, 0, &[[0., 0., 0.], [2., 0., 0.], [4., 0., 0.]]);
        let mut g = generator(0x0b, 0, vec![op(0x02, 0, vec![0; 3]), init.clone()]);
        let mut p = particle();
        p.position = Vec3::new(10., 0., 0.);
        init_with(&mut g, &mut p);
        assert_eq!(p.regs[4 + 7], 2);
        assert_eq!(p.position, Vec3::new(10., 0., 0.));
        let set = Particles {
            generators: vec![g],
            ..Default::default()
        };
        let step = op(0x34, 4, vec![]);
        p.t = 0.5;
        update(&step, &set, &mut p);
        assert!((p.position - Vec3::new(12., 0., 0.)).length() < 1e-4);
        p.t = 1.;
        update(&step, &set, &mut p);
        assert!((p.position - Vec3::new(14., 0., 0.)).length() < 1e-4);
    }

    #[test]
    fn path_parameter_comes_from_the_curve() {
        let init = path_op(0, 1, &[[0., 0., 0.], [0., 4., 0.]]);
        let mut g = generator(0x0b, 0, vec![init]);
        let mut p = particle();
        init_with(&mut g, &mut p);
        let set = Particles {
            // 1.25 everywhere: above 1 it is taken modulo 1.
            curves: vec![curve(&[[0., 1.25], [1., 1.25]])],
            generators: vec![g],
            ..Default::default()
        };
        update(&op(0x34, 0, vec![]), &set, &mut p);
        assert!(
            (p.position - Vec3::new(0., 1., 0.)).length() < 1e-4,
            "{}",
            p.position
        );
    }

    fn init_with(g: &mut Generator, p: &mut Particle) {
        let g = &*g;
        for o in &g.ops[Section::Init as usize] {
            init(o, g, p);
        }
    }

    /// The ops run through the simulation's own init and update lists.
    #[test]
    fn simulation_runs_the_path_and_layer_ops() {
        let mut g = generator(
            0x0b,
            1 << 24,
            vec![
                op(0x55, 0, vec![0, 0, 0, 0, 0, 0, 0, 0x0a14_1e28, 0]),
                path_op(4, 0, &[[0., 0., 0.], [0., 0., 3.], [0., 0., 6.]]),
                op(0x5f, 20, vec![0, 1, 0]),
            ],
        );
        g.ops[Section::Update as usize] = vec![
            op(0x0e, 0, vec![]),
            op(0x34, 4, vec![]),
            op(0x3b, 20, vec![]),
        ];
        let set = Particles {
            curves: vec![curve(&[[0., 0.], [1., 0.]])],
            generators: vec![g],
            ..Default::default()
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
        let bones = [Mat4::IDENTITY];
        let pose = Pose {
            world: Mat4::IDENTITY,
            bones: &bones,
            size: 1.,
            light: None,
            ground: None,
        };
        let mut sim = Simulation::new(1);
        sim.advance_to(&set, &schedule, 4, &pose);
        let p = &sim.particles[0];
        assert!(p.t > 0. && p.t < 1., "{}", p.t);
        assert!(
            (p.position - Vec3::new(0., 0., 6. * p.t)).length() < 1e-4,
            "{} at {}",
            p.position,
            p.t
        );
        // The alpha base came from 0x55's colour (0x0a / 255); the curve
        // ends at 0, so the eased value is between.
        assert_eq!(f32::from_bits(p.regs[22]), 10. / 255.);
        assert_eq!(&p.layer.colour[..3], &[0x28, 0x1e, 0x14]);
        assert!(p.layer.colour[3] < 10);
    }

    #[test]
    fn inline_path_refuses_bad_paths() {
        let mut args = vec![0; 5];
        let mut payload = 0u32.to_le_bytes().to_vec();
        payload.extend([0; 12]);
        assert!(inline_path(&mut args, &payload).is_err());
        let mut payload = 2u32.to_le_bytes().to_vec();
        payload.extend([0; 12 + 16]);
        assert!(inline_path(&mut args, &payload).is_err(), "short");
        assert!(inline_path(&mut vec![0; 4], &payload).is_err(), "operands");
        let good = path_op(57, 0, &[[0.; 3], [1.; 3]]);
        assert!(!valid(Section::Init, &good), "registers past the file");
        assert!(valid(Section::Init, &path_op(56, 0, &[[0.; 3], [1.; 3]])));
    }

    #[test]
    fn layer_is_set_up_only_on_the_layered_mesh() {
        let setup = op(0x55, 0, {
            let mut w = vec![0; 9];
            w[1] = 0.5f32.to_bits();
            w[7] = u32::from_le_bytes([10, 20, 30, 40]);
            w
        });
        let g = generator(0x0b, 1 << 24, vec![]);
        let mut p = particle();
        init(&setup, &g, &mut p);
        assert_eq!(p.layer.rotation, Vec3::new(0., 0.5, 0.));
        assert_eq!(p.layer.colour, [10, 20, 30, 40]);
        for (kind, flags) in [(0x0b, 0), (0x0b, (1 << 24) | (1 << 21)), (0x0e, 1 << 24)] {
            let mut p = particle();
            init(&setup, &generator(kind, flags, vec![]), &mut p);
            assert_eq!(p.layer, Layer::default());
        }
    }

    #[test]
    fn layer_rotation_and_colour_follow_their_curves() {
        let g = generator(0x0b, 1 << 24, vec![]);
        let mut p = particle();
        p.layer.rotation = Vec3::new(0., PI / 2., 0.);
        p.layer.colour = [0, 51, 0, 0];
        init(&op(0x5a, 0, vec![0, 1, 0]), &g, &mut p);
        assert_eq!(f32::from_bits(p.regs[2]), 0.5);
        init(&op(0x5d, 3, vec![0, 2, 0]), &g, &mut p);
        assert_eq!(f32::from_bits(p.regs[5]), 0.2);
        let set = Particles {
            curves: vec![curve(&[[0., 0.], [1., 1.5]]), curve(&[[0., 0.], [1., 1.2]])],
            ..Default::default()
        };
        p.t = 1.;
        update(&op(0x36, 0, vec![]), &set, &mut p);
        // 1.5 pi is past pi: one turn back.
        assert!(
            (p.layer.rotation.y + PI / 2.).abs() < 1e-3,
            "{}",
            p.layer.rotation
        );
        update(&op(0x39, 3, vec![]), &set, &mut p);
        // 1.2 * 255 = 306, kept to its low byte.
        assert_eq!(p.layer.colour[1], 306 & 0xff);
        // No curve: rotation and colour go to 0; 0x5D leaves the angle.
        let mut q = particle();
        q.layer.rotation = Vec3::ONE;
        q.layer.colour = [9; 4];
        update(&op(0x35, 10, vec![]), &set, &mut q);
        update(&op(0x3b, 10, vec![]), &set, &mut q);
        update(&op(0x5d, 10, vec![]), &set, &mut q);
        assert_eq!(q.layer.rotation, Vec3::new(0., 1., 1.));
        assert_eq!(q.layer.colour, [9, 9, 9, 0]);
        // 0x5D: the raw curve value, no pi.
        q.regs[10] = 2;
        q.t = 0.5;
        update(&op(0x5d, 10, vec![]), &set, &mut q);
        assert!((q.layer.rotation.z - 0.6).abs() < 1e-5);
    }

    #[test]
    fn curve_rates_scroll_u_and_turn_y() {
        let g = generator(0x0b, 0, vec![]);
        let mut p = particle();
        init(&op(0x74, 2, vec![0, 1, 0]), &g, &mut p);
        init(&op(0x77, 6, vec![0, 2, 0]), &g, &mut p);
        assert_eq!(&p.regs[2..4], &[1, 0]);
        assert_eq!(&p.regs[6..8], &[2, 0]);
        let set = Particles {
            curves: vec![
                curve(&[[0., 0.75], [1., 0.75]]),
                curve(&[[0., 0.5], [1., 0.5]]),
            ],
            ..Default::default()
        };
        let scroll = op(0x54, 2, vec![]);
        update(&scroll, &set, &mut p);
        update(&scroll, &set, &mut p);
        assert_eq!(p.uv[0], 1.5);
        update(&scroll, &set, &mut p);
        assert_eq!(p.uv[0], 0.25, "kept below 2");
        let turn = op(0x57, 6, vec![]);
        update(&turn, &set, &mut p);
        assert!((p.rotation.y - PI / 2.).abs() < 1e-5);
        update(&turn, &set, &mut p);
        update(&turn, &set, &mut p);
        // pi is past 3.1415: one turn back, so the third step lands on
        // -pi / 2.
        assert!((p.rotation.y + PI / 2.).abs() < 1e-3, "{}", p.rotation.y);
        // No curve: no scroll, no turn.
        let mut q = particle();
        update(&op(0x54, 20, vec![]), &set, &mut q);
        update(&op(0x57, 20, vec![]), &set, &mut q);
        assert_eq!((q.uv[0], q.rotation.y), (0., 0.));
    }
}
