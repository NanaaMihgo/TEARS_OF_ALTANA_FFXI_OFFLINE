//! Init ops of the point-light particle that read its parent (client
//! behaviour, read from the client and described in the engine's own
//! words).
//!
//! * **Init 0x7E** copies the parent element's light intensity into the new
//!   light particle; **init 0x7F** copies the parent's light radius. Both
//!   act only on a light particle (kind 0x47) and only when the particle has
//!   a parent element (the particle its generator rides on, or the one whose
//!   death or burst made it); otherwise they do nothing. The scales are not
//!   copied.
//!
//! The client reads the field without checking the parent's class. ENGINE:
//! a parent that is not a light particle has no such field here, and the op
//! then leaves the particle as it is.

use super::{ops_b::Light, Op, Particle};

/// The init ops this module runs.
pub(super) fn init_op(code: u8) -> bool {
    matches!(code, 0x7e | 0x7f)
}

/// Run init 0x7E (intensity) or 0x7F (radius) on the new particle `p`,
/// whose parent element's light is `parent`.
pub(super) fn init(op: &Op, p: &mut Particle, parent: Option<Light>) {
    let (Some(light), Some(parent)) = (&mut p.light, parent) else {
        return;
    };
    match op.code {
        0x7e => light.intensity = parent.intensity,
        0x7f => light.radius = parent.radius,
        _ => (),
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        known, Create, Generator, Launch, Op, Particles, Point, Pose, Schedule, Section,
        Simulation, KIND_LIGHT,
    };
    use glam::Mat4;

    fn op(code: u8, args: &[u32]) -> Op {
        Op {
            code,
            reg: 0,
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
    fn generator(kind: u8, init: Vec<Op>, life: i16) -> Generator {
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
                kind,
                life,
                life_random: 0,
            },
            visual: None,
            wave: None,
            ops: [Vec::new(), init, Vec::new(), Vec::new()],
        }
    }
    /// A root light (radius 4 × 2, intensity 6 × 3, white) carrying a child
    /// generator of `kind` whose init list is `child`.
    fn run(kind: u8, child: Vec<Op>) -> Simulation {
        let mut root = generator(
            KIND_LIGHT,
            vec![
                op(0x16, &[0x80_80_80_80]),
                op(0x58, &f(&[4., 6., 1., 2.])),
                op(0x44, &[0, 2]),
            ],
            20,
        );
        // Update 0x25 runs the child generator's emitter.
        root.ops[2].push(op(0x25, &[]));
        let mut inner = vec![op(0x16, &[0x80_80_80_80]), op(0x58, &f(&[1., 1., 0., 0.]))];
        inner.extend(child);
        let mut child = generator(kind, inner, 10);
        child.interval = [0, 0];
        let set = Particles {
            visuals: Vec::new(),
            curves: Vec::new(),
            generators: vec![root, child],
        };
        assert!(set.validate(1).is_ok(), "set validates");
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
        sim.advance_to(&set, &schedule, 3, &pose);
        sim
    }
    fn child_light(sim: &Simulation) -> Option<(f32, f32)> {
        sim.lights()
            .into_iter()
            .find(|l| l.generator == 1)
            .map(|l| (l.range, l.strength))
    }

    #[test]
    fn module_ops_are_known() {
        for code in [0x7e, 0x7f] {
            assert!(super::init_op(code));
            assert!(known(Section::Init, code), "{code:02x}");
        }
    }

    #[test]
    fn init_7e_7f_copy_the_parent_light_s_intensity_and_radius() {
        // Without the ops the child keeps its own values (range 1, strength 1).
        assert_eq!(child_light(&run(KIND_LIGHT, Vec::new())), Some((1., 1.)));
        // 0x7E: intensity 6 (its own scale 1): strength 6.
        assert_eq!(
            child_light(&run(KIND_LIGHT, vec![op(0x7e, &[])])),
            Some((1., 6.))
        );
        // 0x7F: radius 4 (its own scale 1): range 4.
        assert_eq!(
            child_light(&run(KIND_LIGHT, vec![op(0x7f, &[])])),
            Some((4., 1.))
        );
        // Both; the parent's scales are not copied.
        assert_eq!(
            child_light(&run(KIND_LIGHT, vec![op(0x7e, &[]), op(0x7f, &[])])),
            Some((4., 6.))
        );
        // A child that is not a light takes nothing.
        let sim = run(0x57, vec![op(0x7e, &[]), op(0x7f, &[])]);
        assert!(child_light(&sim).is_none());
        assert!(sim.particles.iter().any(|p| p.generator == 1));
    }

    #[test]
    fn without_a_light_parent_nothing_changes() {
        let mut p = run(KIND_LIGHT, Vec::new())
            .particles
            .into_iter()
            .find(|p| p.generator == 1)
            .unwrap();
        let before = p.light;
        super::init(&op(0x7e, &[]), &mut p, None);
        super::init(&op(0x7f, &[]), &mut p, None);
        assert_eq!(p.light, before);
    }
}
