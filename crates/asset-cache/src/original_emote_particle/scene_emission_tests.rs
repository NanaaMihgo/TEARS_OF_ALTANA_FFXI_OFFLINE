//! Synthetic distinguishing tests for the clean ordinary emitter0A contract.
use super::*;
fn source(far: f32, near: f32, interval: [i16; 2]) -> Particles {
    let mut set = sample_particles();
    let g = &mut set.generators[0];
    g.anchor = 0;
    g.flags = 0;
    g.interval = interval;
    g.scale_factors = [0.; 2];
    g.caster = Point {
        index: 0,
        bone: 0,
        offset: [0.; 3],
        rotation: [0.; 3],
    };
    g.target = g.caster;
    g.create.position = [620., 0., -660.];
    g.create.flags = 0;
    g.create.life = 100;
    g.create.life_random = 0;
    g.ops = [
        vec![Op {
            code: 0x0a,
            reg: 0,
            args: vec![far.to_bits(), near.to_bits(), 0],
        }],
        Vec::new(),
        Vec::new(),
        Vec::new(),
    ];
    set
}
fn camera(distance: f32) -> SceneEmissionCamera {
    SceneEmissionCamera {
        eye: [620. + distance, 0., -660.],
    }
}
fn step(
    sim: &mut Simulation,
    set: &Particles,
    commands: &[ActionOp],
    camera: SceneEmissionCamera,
) -> Result<(), String> {
    let bones = [Mat4::IDENTITY];
    let p = Pose {
        world: Mat4::IDENTITY,
        bones: &bones,
        size: 1.,
        light: None,
        ground: None,
    };
    sim.advance_scene_tick_with_camera_between_points(set, commands, &p, &p, &[], &[], camera)
}
fn launch(duration: u16) -> ActionOp {
    ActionOp::Launch {
        generator: 0,
        duration,
    }
}

#[test]
fn scene_emitter_camera_thresholds_use_source_points_and_include_equal_boundaries() {
    for (near, eye, expected) in [
        (0., 90., 1),
        (0., 90.25, 0),
        (0., 0., 1),
        (10., 10., 1),
        (10., 9.75, 0),
    ] {
        let set = source(90., near, [0; 2]);
        let mut sim = Simulation::new(1);
        step(&mut sim, &set, &[launch(1)], camera(eye)).unwrap();
        assert_eq!(sim.next_id, expected);
        assert!(sim.scene_emission_camera.is_none());
    }
    let mut set = source(90., 0., [0; 2]);
    let mut other = set.generators[0].clone();
    other.create.position[0] += 500.;
    set.generators.push(other);
    let mut sim = Simulation::new(1);
    step(
        &mut sim,
        &set,
        &[
            launch(3),
            ActionOp::Launch {
                generator: 1,
                duration: 3,
            },
        ],
        camera(0.),
    )
    .unwrap();
    assert_eq!(
        sim.particles
            .iter()
            .map(|p| p.generator)
            .collect::<Vec<_>>(),
        [0]
    );
    step(&mut sim, &set, &[], camera(500.)).unwrap();
    assert_eq!(
        sim.particles
            .iter()
            .map(|p| p.generator)
            .collect::<Vec<_>>(),
        [0, 1]
    ); // old tail survives
}

#[test]
fn scene_emitter_camera_consumes_culled_intervals_and_age_without_reentry_burst() {
    let set = source(90., 0., [33, 0]);
    let mut sim = Simulation::new(42);
    let initial_rng = sim.rng.0;
    step(&mut sim, &set, &[launch(100)], camera(91.)).unwrap();
    assert_eq!(sim.next_id, 0);
    assert_eq!(sim.instances[0].as_ref().unwrap().countdown, 33.);
    assert_eq!(sim.instances[0].as_ref().unwrap().elapsed, 1.);
    assert_eq!(sim.rng.0, initial_rng);
    for _ in 2..=34 {
        step(&mut sim, &set, &[], camera(0.)).unwrap();
    }
    assert_eq!(sim.next_id, 0);
    assert_eq!(sim.instances[0].as_ref().unwrap().elapsed, 34.);
    let mut retained = sim.clone(); // retained CPU checkpoint, not a disk/Host proof
    step(&mut sim, &set, &[], camera(0.)).unwrap();
    step(&mut retained, &set, &[], camera(0.)).unwrap();
    assert_eq!(sim.next_id, 1);
    assert_eq!(sim.rng.0, retained.rng.0);
    assert_eq!(sim.instances[0].as_ref().unwrap().countdown, 33.);
    for _ in 36..=69 {
        step(&mut sim, &set, &[], camera(91.)).unwrap();
    }
    assert_eq!(sim.next_id, 1);
    assert_eq!(sim.live_particles(), 1);
    step(&mut sim, &set, &[], camera(0.)).unwrap();
    assert_eq!(sim.next_id, 1);
}

#[test]
fn scene_emitter_camera_finite_duration_expires_while_culled_and_is_not_a_pause() {
    let set = source(90., 0., [33, 0]);
    let mut sim = Simulation::new(42);
    step(&mut sim, &set, &[launch(3)], camera(91.)).unwrap();
    let before = (
        sim.tick,
        sim.rng.0,
        sim.instances[0].as_ref().unwrap().countdown,
    );
    let _ = sim.draws(&set);
    let _ = sim.draws(&set);
    assert_eq!(
        (
            sim.tick,
            sim.rng.0,
            sim.instances[0].as_ref().unwrap().countdown
        ),
        before
    );
    step(&mut sim, &set, &[], camera(91.)).unwrap();
    step(&mut sim, &set, &[], camera(91.)).unwrap();
    assert!(sim.is_idle());
    step(&mut sim, &set, &[], camera(0.)).unwrap();
    assert_eq!(sim.next_id, 0);
}

#[test]
fn scene_emitter_camera_cull_consumes_interval_rng_but_not_particle_birth_rng() {
    let mut set = source(90., 0., [0, 4]);
    set.generators[0].ops[1].push(Op {
        code: 0x10,
        reg: 0,
        args: vec![1f32.to_bits(); 3],
    });
    let mut sim = Simulation::new(42);
    let mut expected = sim.rng.clone();
    let _ = expected.rn(4);
    step(&mut sim, &set, &[launch(100)], camera(91.)).unwrap();
    assert_eq!(sim.rng.0, expected.0);
    assert_eq!(sim.next_id, 0);
    let mut visible = Simulation::new(42);
    step(&mut visible, &set, &[launch(100)], camera(0.)).unwrap();
    assert_ne!(visible.rng.0, expected.0);
    assert_eq!(visible.next_id, 1);
}

#[test]
fn scene_emitter_camera_missing_invalid_and_unproved_contexts_refuse_before_mutation() {
    let set = source(90., 0., [0; 2]);
    let mut sim = Simulation::new(42);
    let bones = [Mat4::IDENTITY];
    let p = Pose {
        world: Mat4::IDENTITY,
        bones: &bones,
        size: 1.,
        light: None,
        ground: None,
    };
    assert!(sim
        .advance_scene_tick_between_points(&set, &[launch(1)], &p, &p, &[], &[])
        .is_err());
    assert!(step(
        &mut sim,
        &set,
        &[launch(1)],
        SceneEmissionCamera {
            eye: [f32::NAN, 0., 0.]
        }
    )
    .is_err());
    // An actor-attached generator cannot play on the world-fixed path.
    let mut wrong = set.clone();
    wrong.generators[0].anchor = 2;
    assert!(step(&mut sim, &wrong, &[launch(1)], camera(0.)).is_err());
    // Other 0A shapes play (ops_j): the release bit, a zero far bound
    // (the default far distance) and a looping life.
    for mode in 1..4 {
        let mut other = set.clone();
        match mode {
            1 => other.generators[0].ops[0][0].args[2] = 1,
            2 => other.generators[0].ops[0][0].args[0] = 0,
            _ => other.generators[0].create.life = 0,
        }
        let mut fresh = Simulation::new(42);
        assert!(step(&mut fresh, &other, &[launch(1)], camera(0.)).is_ok());
    }
    assert_eq!(sim.tick, 0);
    assert!(sim.instances.is_empty());
    assert!(sim.is_idle());
    assert!(sim.scene_emission_camera.is_none());
    let mut inherited = set.clone();
    let mut parent = inherited.generators[0].clone();
    parent.ops[0].clear();
    parent.ops[1].push(Op {
        code: 0x44,
        reg: 0,
        args: vec![0, 1],
    });
    inherited.generators.push(parent);
    assert!(step(&mut sim, &inherited, &[launch(1)], camera(0.)).is_err());
    let translated = Pose {
        world: Mat4::from_translation(Vec3::X),
        ..p
    };
    assert!(sim
        .advance_scene_tick_with_camera_between_points(
            &set,
            &[launch(1)],
            &translated,
            &p,
            &[],
            &[],
            camera(0.)
        )
        .is_err());
}
