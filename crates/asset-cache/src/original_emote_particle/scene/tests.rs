//! Synthetic distinguishing history fixtures; actual owned census is separate.
use super::*;
fn word(code: u8, args: &[u32]) -> Op {
    Op {
        code,
        reg: 0,
        args: args.to_vec(),
    }
}
fn fixture() -> (Particles, Vec<SceneModelExtent>) {
    let mut set = sample_particles();
    set.visuals[0].kind = VisualKind::MmbTextured;
    set.visuals[0].name = *b"hk  ";
    let g = &mut set.generators[0];
    g.name = *b"jk06";
    g.anchor = 0;
    g.flags = 0;
    g.scale_factors = [0.; 2];
    g.caster = Point {
        index: 0,
        bone: 0,
        offset: [0.; 3],
        rotation: [0.; 3],
    };
    g.target = g.caster;
    g.interval = [699, 0];
    g.create.flags = 0x4000;
    g.create.kind = 0x0b;
    g.create.life = 90;
    g.create.life_random = 0;
    g.create.position = [620., 0., -660.];
    set.curves = vec![CurvePoints {
        points: vec![[0., 0.], [0.4958334, 0.25999856], [1., 0.]],
    }];
    g.ops = [
        Vec::new(),
        vec![
            word(0x0f, &[0x3f11eb6d, 1f32.to_bits(), 0]),
            word(0x16, &[0x003b077c]),
            word(0x2d, &[0, 1, 0]),
        ],
        vec![
            word(0x2e, &[0x4266c9fe, 0x42af64ff, 0]),
            word(0x0e, &[]),
            word(0x1b, &[]),
        ],
        Vec::new(),
    ];
    let models = vec![SceneModelExtent {
        visual: 0,
        resource: crate::event_effects::Resource {
            provider: 294,
            record: 358832,
            kind: 0x2e,
            name: *b"hk  ",
            folders: vec![*b"effe"],
            sha256: crate::event_effects::sha(HK_SHA).unwrap(),
        },
        bounds: [-0.3, 0.3, -15., -0., -0.000001, -0.],
    }];
    (set, models)
}
fn pose() -> Pose<'static> {
    Pose {
        world: Mat4::IDENTITY,
        bones: &[],
        size: 1.,
        light: None,
        ground: None,
    }
}
fn step(
    sim: &mut Simulation,
    set: &Particles,
    models: &[SceneModelExtent],
    eye: Vec3,
) -> Result<(), String> {
    sim.advance_scene_tick_with_view_between_points(
        set,
        &[],
        &pose(),
        &pose(),
        &[],
        &[],
        SceneEmissionCamera {
            eye: eye.to_array(),
        },
        Mat4::from_translation(-eye),
        models,
    )
}
fn born(set: &Particles, models: &[SceneModelExtent]) -> Simulation {
    let mut sim = Simulation::new(1);
    let slot = sim.launch(set, 0, Some(1.), &pose()).unwrap();
    sim.scene_view_context = Some(ViewContext {
        view: Mat4::IDENTITY,
        models: models.to_vec(),
    });
    sim.emitter(set, slot, &pose(), None);
    sim.scene_view_context = None;
    sim
}

#[test]
fn scene_mesh_distance_uses_authored_header_extent_and_real_birth_alpha() {
    let (mut set, models) = fixture();
    models[0].validate(set.visuals()).unwrap();
    assert!((models[0].radius() - f32::from_bits(0x40f03122)).abs() < 0.000001);
    std::sync::Arc::make_mut(&mut set.visuals[0].layer)
        .mesh
        .vertices[0]
        .position = [9000.; 3];
    assert!(
        (models[0].radius() - 7.5059977).abs() < 0.000001,
        "Extent is not derived from visible vertices"
    );
    let mut sim = born(&set, &models);
    let history = &sim.scene_history[&0];
    assert_eq!(history.q, Vec3::ZERO);
    assert_eq!(history.local.w_axis, glam::Vec4::W);
    assert!((distance(history, models[0].radius()) - 4.278408).abs() < 0.00001);
    assert_eq!(sim.particles[0].colour[3], 0);
    assert!(sim.draws(&set).is_empty());
    step(&mut sim, &set, &models, Vec3::ZERO).unwrap();
    assert_eq!(sim.scene_history[&0].visibility, 1.); // Q0 plus extent is not sprite d0
    assert!(
        sim.particles[0].colour[3] > 0,
        "One actual lifetime/0E/1B service ran"
    );
}

#[test]
fn scene_mesh_distance_reads_previous_q_and_l_and_keeps_l_when_invisible() {
    let (set, models) = fixture();
    let mut sim = born(&set, &models);
    step(&mut sim, &set, &models, Vec3::ZERO).unwrap(); // first V1, then far Q
    let old_local = sim.scene_history[&0].local;
    sim.particles[0].scale.x = 2.;
    let near_eye = Vec3::new(620., 0., -680.);
    step(&mut sim, &set, &models, near_eye).unwrap(); // uses prior far Q
    assert_eq!(sim.scene_history[&0].visibility, 0.);
    assert_eq!(sim.scene_history[&0].local, old_local);
    assert_eq!(sim.scene_history[&0].q, Vec3::new(0., 0., 20.)); // positive Z has no veto
    let mut retained = sim.clone(); // retained CPU state, no disk/Host claim
    step(&mut sim, &set, &models, near_eye).unwrap();
    step(&mut retained, &set, &models, near_eye).unwrap();
    assert_eq!(sim.scene_history, retained.scene_history);
    assert_eq!(sim.rng.0, retained.rng.0);
    assert_eq!(sim.scene_history[&0].visibility, 1.);
    assert_ne!(sim.scene_history[&0].local, old_local);
    assert!((sim.scene_history[&0].local.x_axis.x - 2.).abs() < 0.000001);
}

#[test]
fn scene_mesh_distance_quantizes_visibility_once_without_mutating_stored_alpha() {
    let (mut set, models) = fixture();
    set.generators[0].ops[2].truncate(1);
    let mut sim = born(&set, &models);
    sim.particles[0].colour[3] = 129;
    let h = sim.scene_history.get_mut(&0).unwrap();
    let near = f32::from_bits(0x4266c9fe);
    let far = f32::from_bits(0x42af64ff);
    h.q = Vec3::Z
        * ((near + far) * 0.5
            - h.local
                .transform_vector3(Vec3::X * models[0].radius())
                .length());
    step(&mut sim, &set, &models, Vec3::ZERO).unwrap();
    assert!((sim.scene_history[&0].visibility - 0.5).abs() < 0.000001);
    assert_eq!(sim.particles[0].colour[3], 129);
    let draws = sim.draws(&set);
    assert_eq!(draws.len(), 1);
    assert_eq!(draws[0].tint[3], 64. / 255.);
}

#[test]
fn scene_mesh_child_birth_inherits_prepared_point_while_direct_birth_stays_zero() {
    let (mut set, models) = fixture();
    let mut child = set.generators[0].clone();
    child.name = *b"hkf1";
    child.ops[2].clear();
    child.ops[1].push(word(0x45, &[]));
    set.generators.push(child);
    let mut sim = born(&set, &models);
    sim.scene_history.get_mut(&0).unwrap().q = Vec3::new(3., 4., 5.);
    sim.scene_history.get_mut(&0).unwrap().visibility = 0.25;
    sim.scene_view_context = Some(ViewContext {
        view: Mat4::IDENTITY,
        models: models.clone(),
    });
    sim.burst(
        &set,
        1,
        Mat4::IDENTITY,
        &pose(),
        sim.scene_parent(0),
        Vec3::ZERO,
    );
    let slot = sim.launch(&set, 1, Some(1.), &pose()).unwrap();
    sim.emitter(&set, slot, &pose(), None);
    sim.scene_view_context = None;
    assert_eq!(sim.scene_history[&1].q, Vec3::new(3., 4., 5.));
    assert_eq!(sim.scene_history[&1].visibility, 0.25);
    assert_eq!(sim.scene_history[&2].q, Vec3::ZERO);
    assert_eq!(sim.scene_history[&2].visibility, 1.);
}

#[test]
fn scene_mesh_no_g_45_adds_stored_position_without_decomposing_zero_scale_parent() {
    let (mut set, models) = fixture();
    let mut child = set.generators[0].clone();
    child.name = *b"hkf5";
    child.create.position = [-4.050537, -0.449999, -7.0146484];
    child.ops[2].clear();
    child.ops[1] = vec![
        word(0x45, &[]),
        word(0x09, &[0, 0, 0]),
        word(0x0f, &[0.35f32.to_bits(), 0.37f32.to_bits(), 0]),
        word(0x16, &[0x80808080]),
    ];
    set.generators.push(child);
    // The controlled parent Euler is independent of literal45 addition, just
    // as the actual zeroZ plane cannot collapse the child's nonzero Z offset.
    set.generators[0].ops[1].push(word(
        0x09,
        &[0.3f32.to_bits(), 0.7f32.to_bits(), 1f32.to_bits()],
    ));
    set.generators[0].ops[1].push(word(0x3c, &[0, 2]));
    let mut sim = Simulation::new(1);
    let eye = Vec3::new(620., 0., -660.);
    sim.advance_scene_tick_with_view_between_points(
        &set,
        &[ActionOp::Launch {
            generator: 0,
            duration: 1,
        }],
        &pose(),
        &pose(),
        &[],
        &[],
        SceneEmissionCamera {
            eye: eye.to_array(),
        },
        Mat4::from_translation(-eye),
        &models,
    )
    .unwrap();
    let child = sim.particles.iter().find(|p| p.generator == 1).unwrap();
    assert!((child.position - Vec3::new(615.94946, -0.449999, -667.01465)).length() < 0.0001);
    assert_eq!(child.rotation, Vec3::ZERO);
    assert_eq!(child.scale, Vec3::new(0.35, 0.37, 0.));
    assert!(sim
        .scene_history
        .values()
        .all(|h| h.q.is_finite() && h.local.is_finite()));
    assert_eq!(
        sim.instances[child.instance].as_ref().unwrap().frame,
        Mat4::IDENTITY
    );
    let mut unproved = set.clone();
    unproved.generators[0].ops[1].push(word(0x10, &[1f32.to_bits(); 3]));
    let mut refused = Simulation::new(1);
    assert!(step(&mut refused, &unproved, &models, eye).is_err());
    assert_eq!(refused.tick, 0);
}

#[test]
fn scene_mesh_view_refuses_missing_or_mismatched_history_and_bad_models_atomically() {
    let (set, models) = fixture();
    let mut sim = born(&set, &models);
    let tick = sim.tick;
    assert!(sim
        .advance_scene_tick_with_camera_between_points(
            &set,
            &[],
            &pose(),
            &pose(),
            &[],
            &[],
            SceneEmissionCamera { eye: [0.; 3] }
        )
        .is_err());
    let mut wrong = models.clone();
    wrong[0].resource.sha256[0] ^= 1;
    assert!(step(&mut sim, &set, &wrong, Vec3::ZERO).is_err());
    assert_eq!(sim.tick, tick);
    let saved = sim.scene_history.clone();
    sim.scene_history.clear();
    assert!(step(&mut sim, &set, &models, Vec3::ZERO).is_err());
    assert_eq!(sim.tick, tick);
    sim.scene_history = saved;
    assert!(sim
        .advance_scene_tick_with_view_between_points(
            &set,
            &[],
            &pose(),
            &pose(),
            &[],
            &[],
            SceneEmissionCamera { eye: [1., 0., 0.] },
            Mat4::IDENTITY,
            &models
        )
        .is_err());
    assert_eq!(sim.tick, tick);
    assert!(sim.scene_view_context.is_none());
}

fn draw_fixture() -> (Particles, Simulation) {
    let (set, models) = fixture();
    let mut sim = born(&set, &models);
    sim.particles[0].colour[3] = 128;
    let h = sim.scene_history.get_mut(&0).unwrap();
    h.local = Mat4::from_scale(Vec3::new(2., 3., 0.));
    h.q = Vec3::new(2., 3., -20.);
    (set, sim)
}

fn close(actual: Vec3, expected: Vec3) {
    assert!(
        actual.distance(expected) < 0.00002,
        "actual {actual:?}, expected {expected:?}"
    );
}

#[test]
fn scene_mesh_bit14_literal_view_fixtures_preserve_zero_scale_and_unnormalized_basis() {
    let (set, sim) = draw_fixture();
    let vertex = Vec3::new(1., -10., 0.);
    let sqrt3 = 3f32.sqrt();
    let cases = [
        (Mat4::IDENTITY, Vec3::new(4., -27., -20.)),
        (
            Mat4::from_rotation_y(std::f32::consts::FRAC_PI_2),
            Vec3::new(4., -27., -20.),
        ),
        (
            Mat4::from_rotation_x(std::f32::consts::PI / 3.),
            Vec3::new(4., -12., -20. - 15. * sqrt3),
        ),
        (
            Mat4::from_rotation_z(std::f32::consts::PI / 6.),
            Vec3::new(19., 3. - 15. * sqrt3, -20.),
        ),
        (
            Mat4::from_scale(Vec3::new(-1., -1., 1.)),
            Vec3::new(4., 33., -20.),
        ),
    ];
    for (view, expected) in cases {
        let draw = sim.scene_draws(&set, view).unwrap()[0];
        assert_eq!(draw.facing, Facing::Fixed);
        assert_eq!(draw.matrix.determinant(), 0.);
        close((view * draw.matrix).transform_point3(vertex), expected);
    }
    // A14 has dependent columns at this exact, invertible camera matrix.
    // No inverse/decomposition of A14 or zero-Z ownL is permitted.
    let singular_basis_view =
        Mat4::from_cols(glam::Vec4::X, glam::Vec4::Z, -glam::Vec4::Y, glam::Vec4::W);
    let draw = sim.scene_draws(&set, singular_basis_view).unwrap()[0];
    close(
        (singular_basis_view * draw.matrix).transform_point3(vertex),
        Vec3::new(4., 3., -50.),
    );
}

#[test]
fn scene_mesh_bit14_coherent_center_and_raw_vertex_zone_adapter_apply_view_once() {
    let (set, mut sim) = draw_fixture();
    let view = Mat4::from_rotation_y(std::f32::consts::FRAC_PI_2)
        * Mat4::from_translation(Vec3::new(-7., 2., -4.));
    let position = Vec3::new(10., 20., -30.);
    sim.scene_history.get_mut(&0).unwrap().q = view.transform_point3(position);
    let draw = sim.scene_draws(&set, view).unwrap()[0];
    let vertex = Vec3::new(1., -10., 0.);
    let expected = view.transform_point3(position) + Vec3::new(2., -30., 0.);
    close((view * draw.matrix).transform_point3(vertex), expected);
    let f = Mat4::from_scale(Vec3::new(1., -1., 1.));
    let h = Mat4::from_scale(Vec3::new(-1., 1., 1.));
    let engine_view = h * view * f;
    close(
        (engine_view * f * draw.matrix).transform_point3(vertex),
        h.transform_point3(expected),
    );
    // The source-spec's untranslated coherent-center discriminator.
    let view = Mat4::from_rotation_y(std::f32::consts::FRAC_PI_2);
    sim.scene_history.get_mut(&0).unwrap().q = view.transform_point3(position);
    let draw = sim.scene_draws(&set, view).unwrap()[0];
    close(
        (view * draw.matrix).transform_point3(vertex),
        Vec3::new(-28., -10., -10.),
    );
}

#[test]
fn scene_mesh_bit14_oblique_translated_camera_keeps_exact_affine_row() {
    let (set, sim) = draw_fixture();
    // A finite ordinary oblique/translated camera, retaining its f32 input
    // bits. The previous general4x4 cofactor inverse produced homogeneous
    // W=0x3f800001 on the x86_64 SSE path despite this exact affine input.
    let view = Mat4::from_cols_array(
        &[
            0x3f7fb1df, 0xbc37c314, 0x3d429865, 0, 0, 0x3f7926a4, 0x3e6b47d1, 0, 0xbd47f1d3,
            0xbe6b0003, 0x3f78da9b, 0, 0xc422dea0, 0xc312751d, 0x4415281a, 0x3f800000,
        ]
        .map(f32::from_bits),
    );
    assert!(affine(view));
    let before = sim.scene_history.clone();
    let draw = sim.scene_draws(&set, view).unwrap()[0];
    assert!(affine(draw.matrix));
    assert_eq!(draw.matrix.x_axis.w, 0.);
    assert_eq!(draw.matrix.y_axis.w, 0.);
    assert_eq!(draw.matrix.z_axis.w, 0.);
    assert_eq!(draw.matrix.w_axis.w, 1.);
    assert_eq!(draw.matrix.z_axis, glam::Vec4::ZERO); // own L remains singular
    let vertex = Vec3::new(1., -10., 0.);
    let history = &before[&0];
    let local_vertex = history.local.transform_vector3(vertex);
    let expected = history.q
        + Vec3::X * local_vertex.x
        + view.y_axis.truncate() * local_vertex.y
        + Vec3::Z * local_vertex.z;
    let actual = (view * draw.matrix).transform_point3(vertex);
    // Large source-world translation loses a few low bits in the camera
    // roundtrip. This tolerance concerns XYZ arithmetic, never the affine row.
    assert!(
        actual.distance(expected) < 0.0002,
        "{actual:?} != {expected:?}"
    );
    assert_eq!(sim.scene_history, before);
    let mut projective = view;
    projective.w_axis.w = f32::from_bits(0x3f800001);
    assert!(sim.scene_draws(&set, projective).is_err());
    projective = view;
    projective.x_axis.w = f32::from_bits(1);
    assert!(sim.scene_draws(&set, projective).is_err());
}

#[test]
fn scene_mesh_bit14_paused_redraw_uses_retained_local_and_preserves_all_service_state() {
    let (set, mut sim) = draw_fixture();
    // Current mutable scale deliberately differs from the retained prepared L.
    sim.particles[0].scale = Vec3::splat(40.);
    let history = sim.scene_history.clone();
    let (tick, rng, next_id) = (sim.tick, sim.rng.0, sim.next_id);
    let color = sim.particles[0].colour;
    let generic = sim.draws(&set);
    let first = sim.scene_draws(&set, Mat4::IDENTITY).unwrap();
    let pitched = sim.scene_draws(&set, Mat4::from_rotation_x(0.7)).unwrap();
    assert_ne!(first[0].matrix, pitched[0].matrix);
    assert_eq!(first, sim.scene_draws(&set, Mat4::IDENTITY).unwrap());
    assert_eq!(generic, sim.draws(&set), "Generic drawing is unchanged");
    assert_eq!(sim.scene_history, history);
    assert_eq!((sim.tick, sim.rng.0, sim.next_id), (tick, rng, next_id));
    assert_eq!(sim.particles[0].colour, color);
    assert_eq!(sim.particles[0].scale, Vec3::splat(40.));
    assert!(sim.scene_view_context.is_none());
}

#[test]
fn scene_mesh_bit14_refuses_other_flags_subtypes_and_invalid_camera_even_when_hidden() {
    let (set, mut sim) = draw_fixture();
    assert!(sim.scene_draws(&set, Mat4::ZERO).is_err());
    assert!(sim
        .scene_draws(&set, Mat4::from_scale(Vec3::splat(f32::NAN)))
        .is_err());
    let mut perspective = Mat4::IDENTITY;
    perspective.x_axis.w = 0.1;
    assert!(sim.scene_draws(&set, perspective).is_err());
    sim.particles[0].colour[3] = 0;
    for flags in [0x2000, 0x6000, 0x4001] {
        sim.particles[0].flags = flags;
        assert!(sim.scene_draws(&set, Mat4::IDENTITY).is_err());
    }
    sim.particles[0].flags = 0x4000;
    for kind in [0x01, 0x24, 0x47] {
        let mut wrong = set.clone();
        wrong.generators[0].create.kind = kind;
        assert!(sim.scene_draws(&wrong, Mat4::IDENTITY).is_err());
    }
    let mut wrong = set.clone();
    wrong.generators[0].name = *b"fake";
    assert!(sim.scene_draws(&wrong, Mat4::IDENTITY).is_err());
    sim.scene_history.clear();
    assert!(sim.scene_draws(&set, Mat4::IDENTITY).is_err());
}
