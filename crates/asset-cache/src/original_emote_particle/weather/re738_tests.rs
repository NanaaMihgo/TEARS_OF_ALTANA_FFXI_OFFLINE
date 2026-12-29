//! re738: strike placement (init 0x3C), kind-0x39 flares, the live 53/60
//! screen flash, emitter 0x15 and the 0x75-family bindings.
use super::*;

fn op(code: u8, reg: u8, args: Vec<u32>) -> Op {
    Op { code, reg, args }
}
fn floats(values: &[f32]) -> Vec<u32> {
    values.iter().map(|v| v.to_bits()).collect()
}
/// One persistent (keep-one) generator of the rain fixture's visual.
fn persistent(name: &[u8; 4], position: [f32; 3], flags: u32, direct: bool) -> Generator {
    let mut g = tests::rain().generators[0].clone();
    g.name = *name;
    g.flags = GEN_KEEP_ONE | if direct { 1 << 12 } else { 0 };
    g.interval = [0, 0];
    g.create.flags = flags;
    g.create.position = position;
    g.create.life = 0;
    g.create.life_random = 0;
    g.ops = [vec![], vec![op(0x16, 0, vec![0x8080_8080])], vec![], vec![]];
    g
}
fn camera_at(eye: Vec3) -> Camera {
    Camera {
        view: Mat4::from_translation(-eye),
        distance: 100.,
    }
}
fn world_of(sim: &WeatherSimulation, generator: usize) -> Vec<Vec3> {
    sim.simulation
        .particles
        .iter()
        .filter(|p| p.generator == generator)
        .map(|p| particle_frame(p, sim.simulation.instance_frame(p)).transform_point3(Vec3::ZERO))
        .collect()
}

#[test]
fn weather_burst_children_take_their_own_frame_unless_create_bit23() {
    for (bit23, expected) in [
        (false, Vec3::new(110., 0., 5.)),
        (true, Vec3::new(210., 0., 5.)),
    ] {
        let mut source = (*tests::rain()).clone();
        let mut parent = persistent(b"kka1", [100., 0., 0.], 0, true);
        // Init 0x3C bursts generator 1 (reference index + 1 in word 1);
        // init 0x8D binds curve 1 / mode 7 into registers 4 and 5.
        parent.ops[1].push(op(0x8d, 4, vec![0, 1, 7]));
        parent.ops[1].push(op(0x3c, 0, vec![0, 2]));
        let mut child = persistent(
            b"kha1",
            [110., 0., 5.],
            if bit23 { FLAG_BONE_COPY } else { 0 },
            false,
        );
        child.create.life = 30;
        child.flags = 0;
        source.generators = vec![parent, child];
        source.curves = vec![CurvePoints {
            points: vec![[0., 1.], [1., 1.]],
        }];
        let mut sim = WeatherSimulation::new(Arc::new(source), &[0], 1).unwrap();
        sim.advance_to_at(2, camera_at(Vec3::ZERO), None, 0.5)
            .unwrap();
        let children = world_of(&sim, 1);
        assert_eq!(children.len(), 1, "bit23 {bit23}");
        assert!(children[0].distance(expected) < 1e-3, "{children:?}");
        let parent = sim
            .simulation
            .particles
            .iter()
            .find(|p| p.generator == 0)
            .unwrap();
        assert_eq!(&parent.regs[4..6], &[1, 7], "0x8D shares 0x75's binding");
    }
}

fn flare_visual() -> Visual {
    let corners = [[-4., -4.], [4., -4.], [4., 4.]];
    let (layer, frames) = flare_layer(&Geometry {
        frames: vec![corners
            .iter()
            .map(|c| ([c[0], c[1], 0.25], 0x5080_8080, [0.5, 0.5], 0))
            .collect()],
        images: vec![white()],
    })
    .unwrap();
    Visual {
        name: *b"lf01",
        kind: VisualKind::Flare,
        frames,
        layer: crate::held::Held::new(layer),
        targets: Vec::new(),
        mmb_sections: Vec::new(),
    }
}

#[test]
fn weather_flare_draws_from_the_sun_anchor_with_the_prepared_alpha() {
    let mut source = (*tests::rain()).clone();
    source.visuals.push(flare_visual());
    let mut g = persistent(b"lf01", [0.; 3], 0x00c0_0001, true);
    g.anchor = 14;
    g.create.kind = KIND_FLARE;
    g.visual = Some(1);
    g.ops[0] = vec![op(0x11, 0, vec![0x3ff])];
    g.ops[1].push(op(
        0x4b,
        0,
        vec![50f32.to_bits(), 0.1f32.to_bits(), 0x0000_3c96],
    ));
    source.generators = vec![g];
    let source = Arc::new(source);
    let eye = Vec3::new(10., -5., 3.);
    let camera = camera_at(eye);
    let mut sim = WeatherSimulation::new(source.clone(), &[0], 1).unwrap();
    sim.advance_to_at(2, camera, None, 0.5).unwrap();
    let (draws, groups) = sim.draws_grouped(camera, 1.).unwrap();
    assert_eq!((draws.len(), groups.len()), (1, 1));
    // Noon: the sun 1000 units overhead (source Y down); alpha 0x80.
    let point = draws[0].matrix.w_axis.truncate();
    assert!(
        point.distance(eye + Vec3::new(0., -1000., 0.)) < 0.5,
        "{point}"
    );
    assert!((draws[0].tint[3] - 128. / 255.).abs() < 1e-6);
    // A weather owner's frame hands the flare to the screen pass.
    let mut frame = crate::weather::runtime::Frame {
        resource: 1,
        selection: None,
        particles: source,
        draws,
        groups,
    };
    let flares = frame.take_flares().unwrap();
    assert_eq!(flares.len(), 1);
    assert!(frame.draws.is_empty() && frame.groups.is_empty());
}

#[test]
fn flare_quad_sets_parse_groups_with_their_line_parameter() {
    let mut payload = vec![0u8; 0x18];
    payload[4] = 1;
    payload[5] = 1;
    payload[6] = 1;
    payload[8..12].copy_from_slice(b"lens");
    let mut group = vec![0u8; 20];
    group[2] = 1;
    group[4..8].copy_from_slice(&0.75f32.to_le_bytes());
    payload.extend(group);
    for (x, y) in [
        (-4., -4.),
        (4., -4.),
        (4., 4.),
        (-4., -4.),
        (4., 4.),
        (-4., 4.),
    ] {
        for word in [
            f32::to_bits(x),
            f32::to_bits(y),
            0,
            0x5080_8080,
            0.5f32.to_bits(),
            0.25f32.to_bits(),
        ] {
            payload.extend(word.to_le_bytes());
        }
    }
    let image = |_: [u8; 16]| Ok(white());
    let geometry = flare_geometry(&payload, &image).unwrap();
    assert_eq!(geometry.frames.len(), 1);
    assert_eq!(geometry.frames[0].len(), 6);
    assert_eq!(geometry.frames[0][2].0, [4., 4., 0.75]);
    let (layer, _) = flare_layer(&geometry).unwrap();
    assert!((layer.opacity[0] - 0x50 as f32 / 255.).abs() < 1e-6);
    // The ordinary sprite form (byte 4 zero) is not a flare.
    payload[4] = 0;
    assert!(flare_geometry(&payload, &image).is_err());
}

fn flash_source() -> Arc<Particles> {
    let mut source = (*tests::rain()).clone();
    let mut g = persistent(b"frsh", [0., -75., 0.], 0x0040_0001, true);
    g.ops[1] = vec![op(0x16, 0, vec![0x0080_8080])];
    g.ops[2] = vec![
        op(0x53, 0, floats(&[8., 1.])),
        op(0x60, 0, {
            let mut words = floats(&[50., 150., 4096., 65536., 0.]);
            words.push(1);
            words
        }),
    ];
    source.generators = vec![g];
    Arc::new(source)
}

#[test]
fn weather_live_flash_queues_the_distance_ramped_colour_with_its_cube() {
    // The eye 100 units in front (+Z) of the flash point, looking down -Z.
    let mut sim = WeatherSimulation::new(flash_source(), &[0], 1).unwrap();
    sim.advance_to_at(3, camera_at(Vec3::new(0., -75., 100.)), None, 0.5)
        .unwrap();
    let flashes = sim.screen_flashes();
    assert_eq!(flashes.len(), 1);
    assert_eq!(flashes[0].colour, [128; 3]);
    assert!((flashes[0].distance - 0.5).abs() < 1e-5);
    assert!(Vec3::from(flashes[0].view).distance(Vec3::new(0., 0., -100.)) < 1e-3);
    assert_eq!(flashes[0].radius, 8.);
    assert_eq!(flashes[0].screen, [4096., 65536.]);
    // Behind the view (Q.z > 0) or beyond the far distance: nothing.
    for eye in [Vec3::new(0., -75., -100.), Vec3::new(0., -75., 400.)] {
        let mut sim = WeatherSimulation::new(flash_source(), &[0], 1).unwrap();
        sim.advance_to_at(3, camera_at(eye), None, 0.5).unwrap();
        assert!(sim.screen_flashes().is_empty(), "{eye}");
    }
}

#[test]
fn weather_emitter15_skips_emission_when_its_box_is_behind_the_eye() {
    let emitted = |z: f32| {
        let mut source = (*tests::rain()).clone();
        let g = &mut source.generators[0];
        g.create.position = [0., -35., z];
        g.ops[0].push(op(0x15, 0, floats(&[0., 0., 8., 8., 8., 0.])));
        let mut sim = WeatherSimulation::new(Arc::new(source), &[0], 1).unwrap();
        sim.advance_to_at(4, camera_at(Vec3::ZERO), None, 0.5)
            .unwrap();
        sim.live_particles()
    };
    assert!(emitted(-50.) > 0, "in front of the eye: emits");
    assert_eq!(emitted(50.), 0, "wholly behind the eye: no emission");
}
