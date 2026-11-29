use super::super::*;
use crate::weather::{
    checkpoint::{Checkpoint, Reader, Writer},
    runtime::{Owners, Selection},
};

fn cache() -> Option<crate::weather::Cache> {
    let root = std::env::var_os("FFXI_DATA_DIR")?;
    Some(crate::weather::bake(std::path::Path::new(&root), &[26, 32, 90, 251]).unwrap())
}
fn camera() -> Camera {
    Camera {
        view: Mat4::IDENTITY,
        distance: 1000.,
    }
}

#[test]
// Preserve the clean-spec recovered source literals at their recorded precision.
#[allow(clippy::excessive_precision)]
fn weather_mmb_owned_clouds_keep_day_color_indefinite_identity_camera_basis_and_cold_state() {
    let Some(cache) = cache() else { return };
    let e = &cache.effects[&251][b"rain"];
    assert_eq!(e.direct.len(), 2, "actual cloud roots: {:?}", e.diagnostics);
    assert_eq!(e.particles.visuals.len(), 1);
    let v = &e.particles.visuals[0];
    assert_eq!(v.kind, VisualKind::MmbTextured);
    assert!(!v.layer.fog);
    assert_eq!(v.layer.mesh.vertices.len(), 668 * 3);
    assert_eq!(
        v.mmb_sections
            .iter()
            .map(|s| (s.material, s.end - s.start))
            .collect::<Vec<_>>(),
        vec![(0, 116 * 3), (0x8000, 552 * 3)]
    );
    assert!(crate::weather::normal::Profile::build(&cache, 251)
        .unwrap()
        .precipitation
        .contains(&6));
    let source = Arc::new(e.particles.clone());
    let c = camera();
    let mut sim = WeatherSimulation::new(source.clone(), &e.direct, 9).unwrap();
    sim.advance_to_at(1, c, None, 0.).unwrap();
    assert_eq!(sim.live_particles(), 2);
    let ids = sim
        .simulation
        .particles
        .iter()
        .map(|p| p.id)
        .collect::<Vec<_>>();
    let rng = sim.simulation.rng.0;
    for p in &sim.simulation.particles {
        let first = source.generators[p.generator].name == *b"cld1";
        assert_eq!(
            p.scale,
            Vec3::new(if first { 6. } else { 7. }, 3., if first { 6. } else { 7. })
        );
        assert!((p.rotation.x - 3.1414999961853027).abs() < 1e-6);
        assert_eq!(&p.colour[..3], &[20, 20, 30]);
        assert_eq!(p.colour[3], if first { 78 } else { 38 });
    }
    let before = sim.draws(c, 1.).unwrap();
    assert_eq!(before.len(), 2);
    let raw = Vec3::new(0., -10., 0.);
    let point = before[0].matrix.transform_point3(raw);
    assert!(point.distance(Vec3::new(0.,41.,-0.002779722213745117))<1e-5,"native identity-V fixture must preserve source near-pi, positive scale and raw vertex basis: {point:?}");
    let upright_native = Camera {
        view: Mat4::from_scale(Vec3::new(-1., -1., 1.)),
        ..c
    };
    let upright = sim.draws(upright_native, 1.).unwrap();
    let point = upright_native
        .view
        .transform_point3(upright[0].matrix.transform_point3(raw));
    assert!(
        point.distance(Vec3::new(0., -41., -0.002779722213745117)) < 1e-5,
        "ordinary upright engine view is a different native camera: {point:?}"
    );
    assert_eq!(
        before.iter().map(|d| d.sort).collect::<Vec<_>>(),
        vec![40000., 30000.]
    );
    let eye = Vec3::new(10., -3., 8.);
    let moved = Camera {
        view: Mat4::look_at_rh(eye, Vec3::new(-2., -1., 0.), Vec3::NEG_Y),
        ..c
    };
    let after = sim.draws(moved, 1.).unwrap();
    for (a, b) in before.iter().zip(after) {
        assert!(
            (b.matrix.transform_point3(Vec3::ZERO) - a.matrix.transform_point3(Vec3::ZERO) - eye)
                .length()
                < 1e-4
        );
        for (x, y) in Mat3::from_mat4(a.matrix)
            .to_cols_array()
            .into_iter()
            .zip(Mat3::from_mat4(b.matrix).to_cols_array())
        {
            assert!(
                (x - y).abs() < 1e-4,
                "camera yaw must not recapture mesh orientation"
            );
        }
    }
    let uv = sim.simulation.particles[0].uv;
    sim.advance_to_at(120, c, None, 0.5).unwrap();
    assert_eq!(
        sim.simulation
            .particles
            .iter()
            .map(|p| p.id)
            .collect::<Vec<_>>(),
        ids
    );
    assert_eq!(sim.simulation.rng.0, rng);
    assert_ne!(sim.simulation.particles[0].uv, uv);
    assert!(sim
        .simulation
        .particles
        .iter()
        .all(|p| p.colour[..3] == [158, 158, 163]));
    let mut w = Writer::default();
    sim.encode_state(&mut w).unwrap();
    let mut cold =
        WeatherSimulation::decode_state(&mut Reader::new(&w.0), source.clone(), &e.direct).unwrap();
    assert_eq!(
        sim.draws(moved, 1.).unwrap(),
        cold.draws(moved, 1.).unwrap()
    );
    cold.advance_to_at(120, moved, None, 0.).unwrap();
    let mut paused = Writer::default();
    cold.encode_state(&mut paused).unwrap();
    assert_eq!(w.0, paused.0);
    sim.advance_to_at(121, moved, None, 0.).unwrap();
    cold.advance_to_at(121, moved, None, 0.).unwrap();
    let mut a = Writer::default();
    let mut b = Writer::default();
    sim.encode_state(&mut a).unwrap();
    cold.encode_state(&mut b).unwrap();
    assert_eq!(a.0, b.0);

    let selection = Selection {
        area: 251,
        tag: *b"rain",
        source: e.source,
    };
    let mut owners = Owners::default();
    owners
        .select_at(selection, Some(e), 0, 0, c, None, 0.)
        .unwrap();
    owners.advance_to_at(120, c, None, 0.5).unwrap();
    let checkpoint = Checkpoint {
        owners,
        lighting: Some((251, *b"rain")),
        owner_lighting: vec![(selection, *b"rain")],
        normal: None,
    };
    let bytes = checkpoint.encode(&cache).unwrap();
    assert_eq!(&bytes[8..12], &3u32.to_le_bytes());
    let cold = Checkpoint::decode(&bytes, &cache).unwrap();
    assert_eq!(cold.encode(&cache).unwrap(), bytes);
    assert_eq!(
        cold.owners.frames(moved).unwrap()[0].groups,
        checkpoint.owners.frames(moved).unwrap()[0].groups,
        "cold retains callback admission/ranges as well as draw attributes"
    );
    assert_eq!(
        cold.owners.frames(moved).unwrap()[0].draws,
        checkpoint.owners.frames(moved).unwrap()[0].draws
    );

    // Native preparation combines float factors then writes one alpha byte.
    // Early truncation would yield22 instead of23 for the first cloud.
    let mut controlled = (*source).clone();
    let curve = controlled.curves.len() as u32 + 1;
    controlled.curves.push(CurvePoints {
        points: vec![[0., 0.41], [1., 0.41]],
    });
    for g in &mut controlled.generators {
        g.ops[1].push(Op {
            code: 0x63,
            reg: 6,
            args: vec![0, curve, 0],
        });
        g.ops[2].push(Op {
            code: 0x3f,
            reg: 6,
            args: vec![],
        });
    }
    let mut prepared = WeatherSimulation::new(Arc::new(controlled), &e.direct, 9).unwrap();
    prepared.advance_to_at(1, c, None, 0.5).unwrap();
    let draws = prepared.draws(c, 0.72).unwrap();
    assert_eq!(draws[0].tint[3], 23. / 255.);
    assert_eq!(prepared.simulation.particles[0].colour[3], 78);
}

#[test]
fn weather_mmb_owned_fixed_sea_keeps_folder_programs_and_missing_consumers_explicit() {
    let Some(cache) = cache() else { return };
    let mut coral = Vec::new();
    let mut wet = Vec::new();
    for tag in [*b"rain", *b"squl"] {
        let e = &cache.effects[&32][&tag];
        let mut names = e
            .direct
            .iter()
            .map(|i| e.particles.generators[usize::from(*i)].name)
            .collect::<Vec<_>>();
        names.sort();
        // re734: sea1's remaining ops are now run (update 0x48/day
        // bindings), so it is admitted like re731's other bit16 meshes
        // (drawn by the unlit adapter). re738: nam2's emitter 0x15 runs
        // (its behind-the-eye box test), so nam2 joins them.
        let mut expected = vec![*b"brck", *b"weth", *b"cors", *b"cor1", *b"sea1", *b"nam2"];
        expected.sort();
        assert_eq!(names, expected, "{:?}", e.diagnostics);
        assert!(
            !e.diagnostics.iter().any(|s| s.contains("nam2")),
            "emitter 0x15 is admitted"
        );
        let source = Arc::new(e.particles.clone());
        WeatherSimulation::normal_precipitation(source.clone(), &e.direct).unwrap();
        for id in &e.direct {
            let g = &source.generators[usize::from(*id)];
            // re738: nam2 (an emitter-0x15 sprite graph) is not one of the
            // fixed sea meshes this loop pins.
            if g.name == *b"nam2" {
                continue;
            }
            let p = Vec3::from(g.create.position);
            let c = Camera {
                view: Mat4::look_at_rh(p + Vec3::new(0., -5., 10.), p, Vec3::NEG_Y),
                distance: 1000.,
            };
            let mut sim = WeatherSimulation::new(source.clone(), &e.direct, 13).unwrap();
            sim.advance_to_at(1, c, None, 0.5).unwrap();
            // re734: sea1 joins the four; re738: nam2 too, when its
            // emitter-0x15 box is not wholly behind this camera.
            let nam2 = sim
                .simulation
                .particles
                .iter()
                .filter(|p| source.generators[p.generator].name == *b"nam2")
                .count();
            assert_eq!(sim.retained_quads(), 5 + nam2);
            let parent = sim
                .simulation
                .particles
                .iter()
                .find(|p| p.generator == usize::from(*id))
                .unwrap();
            assert_eq!(parent.position, p);
            assert_eq!(
                sim.simulation.weather_factors[&parent.id], 0.,
                "first2E consumes zero prior view cache"
            );
            let identity = parent.id;
            sim.advance_to_at(2, c, None, 0.5).unwrap();
            assert!(sim.simulation.particles.iter().any(|p| p.id == identity));
            let visual = &source.visuals[g.visual.unwrap() as usize];
            assert!(visual.kind.is_mmb());
            if g.name == *b"brck" {
                assert_eq!(visual.kind, VisualKind::MmbUntextured);
            }
            if g.name == *b"cor1" {
                coral.push((g.ops.clone(), visual.layer.clone()));
            }
            if g.name == *b"weth" {
                wet.push(g.ops.clone());
                assert_ne!(g.create.flags & FLAG_DEPTH_WRITE, 0);
            }
        }
    }
    assert_ne!(
        coral[0], coral[1],
        "rain/squl keep their own coral color/day-alpha programs and source vertices"
    );
    assert_ne!(
        wet[0], wet[1],
        "wet-surface scale and resources must remain folder-local"
    );
    // re738: the live 53/60 screen flash admits frsh.
    assert!(
        cache.effects[&26][b"thdr"]
            .direct
            .iter()
            .any(
                |i| cache.effects[&26][b"thdr"].particles.generators[*i as usize].name == *b"frsh"
            ),
        "53 visibility/screen flash runs live"
    );
    let e = &cache.effects[&90][b"rain"];
    let mut names = e
        .direct
        .iter()
        .map(|i| e.particles.generators[usize::from(*i)].name)
        .collect::<Vec<_>>();
    names.sort();
    // re731: the day-colour type1F clouds are admitted beside the rain.
    assert_eq!(
        names,
        vec![*b"cld1", *b"cld2", *b"rai1", *b"rai2"],
        "day-color type1F clouds join the previously admitted rain subset"
    );
    assert!(crate::weather::normal::Profile::build(&cache, 90)
        .unwrap()
        .precipitation
        .contains(&6));
    for name in ["cld1", "cld2"] {
        assert!(!e
            .diagnostics
            .iter()
            .any(|d| d.contains(name) && d.contains("type1F")));
    }
}
