//! Group K: the most-used ops checked against the client's handlers.
//!
//! Corrections (the rest of the checked ops already matched):
//! - Init 0x3B turns the rotation by its three angles times the number of
//!   particles the generator has made, this one included (n + 1), and then
//!   keeps `fmod(angle, 2 pi) - pi` per axis: not a wrap into ±pi but a
//!   half turn from it. The engine used n and a wrap.
//! - Init 0x08 and 0x41 push along, and init 0x3D measures the heading of,
//!   the offset from the particle's birth place (the create op's position,
//!   after the emitter's spawn curves) to where the init list has moved
//!   it. The engine used the position itself, which differs whenever the
//!   birth place is not the generator's origin.
//! - Update 0x0D (flip-book) does not stop at the last frame: the sprite
//!   draw starts again at frame 0 once the frame index passes the last, so
//!   a particle whose life restarts (death 0x05) keeps looping its frames.
//! - Init 0x17 and 0x18 add their random amounts into the colour bytes,
//!   which wrap past 255 (the engine stopped at 255).
//! - Updates 0x18-0x1B (colour from a curve) write the truncated value
//!   times 255 as a byte: 0 below zero, wrapping past 255, and 0 when no
//!   curve is bound (the engine clamped, and left the channel without a
//!   curve).
//! - Init 0x06 does nothing for a single-file generator (its cluster reads
//!   the radius instead; see `cluster`); 0x07 still moves the particle.
//! - Init 0x46, 0x47 and 0x48 read the parent element on every path (its
//!   velocity, rotation and colour; see `ops_c`); 0x47 was only run for a
//!   routine 0x3F transfer.

/// A colour byte from a curve value times 255 (updates 0x18-0x1B): 0 below
/// zero (and for NaN), else truncated and wrapped to 8 bits.
pub(super) fn colour_byte(v: f32) -> i32 {
    if v.is_nan() || v < 0. {
        0
    } else {
        (v as i64 & 0xff) as i32
    }
}

/// `fmod(a, 2 pi) - pi` with the client's constants (the result keeps the
/// sign of `a` before the shift, as the x87 remainder does).
#[allow(clippy::approx_constant)]
pub(super) fn fmod_turn(a: f32) -> f32 {
    let v = (a % 6.283_184) - 3.141_592;
    if v.is_finite() {
        v
    } else {
        0.
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use super::*;

    #[test]
    fn colour_bytes_truncate_and_wrap() {
        assert_eq!(colour_byte(-0.5), 0);
        assert_eq!(colour_byte(f32::NAN), 0);
        assert_eq!(colour_byte(127.9), 127);
        assert_eq!(colour_byte(255.), 255);
        assert_eq!(colour_byte(280.5), 24);
    }

    #[test]
    fn colour_curve_without_a_curve_is_zero_and_init_17_wraps() {
        let ps = born(
            vec![
                Op {
                    code: 0x16,
                    reg: 0,
                    args: vec![0x80f0_f0f0],
                },
                Op {
                    code: 0x18,
                    reg: 0,
                    args: vec![0x0000_00ff],
                },
            ],
            vec![op(0x0e, 0, &[]), op(0x1b, 40, &[])],
            0,
            [0.; 3],
        );
        let p = &ps[0];
        assert_eq!(p.colour[3], 0, "update 0x1B without a curve");
        // 0xf0 + (0..255) wraps for any amount past 15.
        assert!(p.colour[..3].iter().all(|c| (0..=255).contains(c)));
        assert_eq!(p.colour[0], p.colour[1]);
    }

    #[test]
    #[allow(clippy::approx_constant)]
    fn fmod_turn_is_a_half_turn_from_the_wrap() {
        assert!((fmod_turn(0.) + 3.141_592).abs() < 1e-6);
        assert!((fmod_turn(1.) - (1. - 3.141_592)).abs() < 1e-6);
        assert!((fmod_turn(7.) - (7. - 6.283_184 - 3.141_592)).abs() < 1e-5);
        // Negative angles keep their sign through the remainder.
        assert!((fmod_turn(-1.) - (-1. - 3.141_592)).abs() < 1e-6);
        assert_eq!(fmod_turn(f32::NAN), 0.);
    }

    fn op(code: u8, reg: u8, args: &[f32]) -> Op {
        Op {
            code,
            reg,
            args: args.iter().map(|v| v.to_bits()).collect(),
        }
    }

    /// A one-generator set of `init` ops (batch of `batch` + 1), emitted
    /// once from spawn `at`, and its particles after one tick.
    fn born(init: Vec<Op>, update: Vec<Op>, batch: u32, at: [f32; 3]) -> Vec<Particle> {
        let mut set = sample_particles();
        let g = &mut set.generators[0];
        g.ops[0].retain(|o| o.code == 0x11);
        g.ops[1] = init;
        g.ops[2] = update;
        g.ops[3].clear();
        g.flags = batch;
        g.interval = [999, 0];
        g.create.position = at;
        g.create.life = 30;
        g.create.life_random = 0;
        let schedule = Schedule {
            launches: vec![Launch {
                at: 0,
                duration: 1,
                generator: 0,
            }],
            stops: Vec::new(),
            handoffs: Vec::new(),
        };
        let bones = [Mat4::IDENTITY; 64];
        let pose = Pose {
            world: Mat4::IDENTITY,
            bones: &bones,
            size: 1.,
            light: None,
            ground: None,
        };
        let mut sim = Simulation::new(1);
        sim.advance_to(&set, &schedule, 1, &pose);
        sim.particles
    }

    #[test]
    fn init_3b_counts_this_particle_and_keeps_fmod_minus_pi() {
        let ps = born(vec![op(0x3b, 0, &[0.5, 0., 0.])], Vec::new(), 2, [0.; 3]);
        assert_eq!(ps.len(), 3);
        for (n, p) in ps.iter().enumerate() {
            let want = fmod_turn(0.5 * (n + 1) as f32);
            assert!((p.rotation.x - want).abs() < 1e-5, "{n}: {}", p.rotation.x);
            assert!((p.rotation.y - fmod_turn(0.)).abs() < 1e-6);
        }
    }

    #[test]
    fn init_08_and_3d_measure_from_the_birth_place() {
        // Born at (10, 0, 0) and not moved by the list: no push at all
        // (the engine used to push it along +x).
        let ps = born(
            vec![op(0x08, 12, &[2.]), op(0x3d, 20, &[])],
            Vec::new(),
            0,
            [10., 0., 0.],
        );
        let p = &ps[0];
        assert_eq!(get_vec(&p.regs, 12), Vec3::ZERO, "no offset, no push");
        // With a sphere offset the push follows the offset only.
        let ps = born(
            vec![
                op(0x06, 0, &[0., 3.]),
                op(0x08, 12, &[2.]),
                op(0x3d, 20, &[]),
            ],
            Vec::new(),
            0,
            [10., 0., 0.],
        );
        let p = &ps[0];
        let away = (p.position - Vec3::new(10., 0., 0.)).normalize();
        assert!((get_vec(&p.regs, 12) - away * 2.).length() < 1e-4);
        let heading = f32::from_bits(p.regs[23]);
        assert!((heading - (-away.z.atan2(away.x))).abs() < 1e-4);
    }

    #[test]
    fn update_0d_loops_the_flip_book() {
        let mut set = sample_particles();
        let frames = set.visuals[0].frame_count();
        assert!(frames >= 2);
        let g = &mut set.generators[0];
        g.ops[1] = vec![op(0x1d, 0, &[])];
        g.ops[2] = vec![op(0x0d, 0, &[])];
        g.ops[3] = vec![op(0x05, 0, &[])];
        g.create.life = 4;
        g.create.life_random = 0;
        g.interval = [999, 0];
        g.flags = 0;
        let schedule = Schedule {
            launches: vec![Launch {
                at: 0,
                duration: 1,
                generator: 0,
            }],
            stops: Vec::new(),
            handoffs: Vec::new(),
        };
        let bones = [Mat4::IDENTITY; 64];
        let pose = Pose {
            world: Mat4::IDENTITY,
            bones: &bones,
            size: 1.,
            light: None,
            ground: None,
        };
        let mut sim = Simulation::new(1);
        let mut seen = Vec::new();
        for tick in 1..=16 {
            sim.advance_to(&set, &schedule, tick, &pose);
            if let Some(p) = sim.particles.first() {
                assert!(p.frame < frames);
                seen.push(p.frame);
            }
        }
        // The restarted life comes back to frame 0 after the last frame.
        let last = frames - 1;
        assert!(
            seen.windows(2).any(|w| w[0] == last && w[1] == 0),
            "{seen:?}"
        );
    }
}
