//! Clean weather-dispatch spec: update-local factors, never stored base alpha.
use super::*;
#[derive(Clone, Copy, Debug)]
pub(crate) struct UpdateContext {
    pub camera: Camera,
    pub day_phase: f32,
    pub distance: bool,
    /// re731: (moon phase 0-11, weekday 0-7, time of day in clock units)
    /// for updates 0x45, 0x4E and 0x4F.
    pub calendar: [u32; 3],
}
pub(super) fn extended(source: &Particles) -> bool {
    source.generators.iter().any(|g| {
        g.ops[2].iter().any(|o| {
            matches!(
                o.code,
                0x3c..=0x3f | 0x2e | 0x45 | 0x4e | 0x4f | 0x53 | 0x60
            )
        }) || g.ops[0].iter().any(|o| o.code == 0x15)
    })
}
pub(in crate::original_emote_particle) fn distance(source: &Particles) -> bool {
    source
        .generators
        .iter()
        .any(|g| g.ops[2].iter().any(|o| o.code == 0x2e))
}
pub(super) fn validate(source: &Particles) -> Result<(), String> {
    for g in &source.generators {
        // re738: 53/60 run live (the host supplies visibility from the
        // scene depth); their operands must have the evidenced shapes.
        for op in &g.ops[2] {
            super::lightning::check_live(op)?;
        }
        // re731: 3F is the shared per-update day-clock factor for any
        // anchor-0 sprite or mesh (SPEC-weather-mmb-dayrgb-and-flash).
        if g.ops[2].iter().any(|op| op.code == 0x3f)
            && !matches!(anchor_type(g.anchor), 0 | 14 | 15)
        {
            return Err("weather3F supports only anchor0 sprite or mesh paths".into());
        }
        if g.ops[1].iter().any(|op| {
            matches!(op.code, 0x60..=0x63)
                && (op.args.len() != 3 || usize::from(op.reg) + 1 >= REGISTERS)
        }) {
            return Err("weather day curve requires a complete two-word descriptor".into());
        }
        for op in &g.ops[2] {
            if op.code != 0x2e {
                continue;
            }
            // re738: anchor 20 (21 without translation) is the
            // environment's area-track matrix, identity when no track
            // runs (the engine runs none), so the anchor-0 rule applies
            // (SPEC-weather-census-re734 §3.3).
            if !matches!(anchor_type(g.anchor), 0 | 20 | 21)
                || g.create.flags & (FLAG_WORLD | (1 << 17)) != 0
                || g.create.flags & 12 != 0
            {
                return Err(
                    "weather2E supports only anchor0 non-bit26/non-bit17/non-bit2 cached spatial graphs"
                        .into(),
                );
            }
            if op.args.len() != 3
                || !f32::from_bits(op.word(0)).is_finite()
                || !f32::from_bits(op.word(1)).is_finite()
                || op.f(0) < 0.
                || op.f(1) < 0.
            {
                return Err("weather2E requires finite nonnegative authored thresholds".into());
            }
        }
    }
    Ok(())
}

/// The isolated replay candidate admits only the ordinary explicit 53/60
/// pair; the production path above retains its unconditional guard.
pub(super) fn validate_lightning_candidate(source: &Particles) -> Result<(), String> {
    let mut regular = source.clone();
    let mut pairs = 0usize;
    for (original, stripped) in source.generators.iter().zip(&mut regular.generators) {
        let ops = &original.ops[2];
        if ops.iter().any(|o| o.code == 0x01) {
            return Err("candidate cross-generator update chain is unsupported".into());
        }
        let queries: Vec<_> = ops
            .iter()
            .enumerate()
            .filter(|(_, o)| o.code == 0x53)
            .collect();
        let flashes: Vec<_> = ops
            .iter()
            .enumerate()
            .filter(|(_, o)| o.code == 0x60)
            .collect();
        if !queries.is_empty() || !flashes.is_empty() {
            if queries.len() != 1
                || flashes.len() != 1
                || queries[0].0 + 1 != flashes[0].0
                || ops
                    .iter()
                    .enumerate()
                    .any(|(i, o)| o.code == 0x2e && i > queries[0].0)
                || anchor_type(original.anchor) != 0
                || original.create.flags & (FLAG_WORLD | FLAG_BONE_COPY | 4 | 8) != 0
            {
                return Err("unsupported candidate lightning generator/ordering".into());
            }
            let query = super::lightning::Query53::from_words(&queries[0].1.args)?;
            if query.is_boolean() {
                return Err("candidate requires ordinary fractional 53".into());
            }
            super::lightning::Flash60::from_words(&flashes[0].1.args)?;
            pairs += 1;
        }
        stripped.ops[2].retain(|o| !matches!(o.code, 0x53 | 0x60));
    }
    if pairs == 0 {
        return Err("candidate has no ordinary 53/60 pair".into());
    }
    validate(&regular)
}
/// Day RGB overwrites one stored byte. RGB does not use alpha's repeated-cycle
/// mode bits. Native positive values truncate and wrap; negatives floor to0.
pub(in crate::original_emote_particle) fn day_rgb(
    set: &Particles,
    regs: &[u32; REGISTERS],
    r: usize,
    day_phase: f32,
) -> u8 {
    let Some(curve) = regs
        .get(r)
        .and_then(|i| i.checked_sub(1))
        .and_then(|i| set.curves.get(i as usize))
    else {
        return 0;
    };
    let mode = regs.get(r + 1).copied().unwrap_or(0);
    let value = curve.at(mode & 15, None, day_phase) * 255.;
    if !value.is_finite() || value <= 0. {
        0
    } else {
        value.trunc().rem_euclid(256.) as u8
    }
}
pub(in crate::original_emote_particle) fn day_factor(
    set: &Particles,
    regs: &[u32; REGISTERS],
    r: usize,
    day_phase: f32,
) -> f32 {
    let Some(curve) = regs
        .get(r)
        .and_then(|i| i.checked_sub(1))
        .and_then(|i| set.curves.get(i as usize))
    else {
        return 0.;
    };
    let mode = regs.get(r + 1).copied().unwrap_or(0);
    let n = (mode >> 5) & 511;
    let u = if n == 0 {
        day_phase
    } else {
        (day_phase * n as f32).rem_euclid(1.)
    };
    curve.at(mode, None, u)
}
pub(in crate::original_emote_particle) fn view_point(
    p: &Particle,
    frame: Mat4,
    camera: Camera,
) -> Vec3 {
    let parent = particle_frame(p, frame).transform_point3(Vec3::ZERO);
    let rotation = Mat4::from_mat3(Mat3::from_mat4(camera.view));
    if p.flags & 4 != 0 && p.flags & 8 == 0 && p.flags & FLAG_WORLD == 0 {
        rotation.transform_vector3(parent)
    } else {
        camera.view.transform_point3(parent)
    }
}
pub(in crate::original_emote_particle) fn distance_factor(op: &Op, point: Vec3) -> (f32, bool) {
    let d = if point.z > 0. { 0. } else { point.length() };
    let (near, far) = (op.f(0), op.f(1));
    if !d.is_finite() || d == 0. {
        return (0., false);
    }
    if d < 0. || d > far {
        return (0., op.word(2) & 1 != 0);
    }
    // Explicit finite-safe adaptation for equal/inverted source thresholds:
    // preserve operands and use a hard cutoff at the smaller boundary.
    if near >= far {
        return (if d < far { 1. } else { 0. }, false);
    }
    if d < near {
        (1., false)
    } else {
        (1. - (d - near) / (far - near), false)
    }
}

/// re734: update 0x48, a band fade on the same cached distance as 0x2E:
/// 0 below a1 (retiring when word 4 bit 0 is set), rising linearly to 1 at
/// a2, 1 through a3, falling to 0 at a4, 0 from a4 on (retiring when
/// flagged). A zero distance gives 0 (SPEC-weather-census-re734 §3).
pub(in crate::original_emote_particle) fn band_factor(op: &Op, point: Vec3) -> (f32, bool) {
    let d = if point.z > 0. { 0. } else { point.length() };
    let [a1, a2, a3, a4] = [0, 1, 2, 3].map(|i| op.f(i));
    let retire = op.word(4) & 1 != 0;
    if !d.is_finite() || d == 0. {
        return (0., false);
    }
    if d < a1 || d >= a4 {
        return (0., retire);
    }
    let factor = if d < a2 {
        if a2 > a1 {
            (d - a1) / (a2 - a1)
        } else {
            1.
        }
    } else if d <= a3 {
        1.
    } else if a4 > a3 {
        1. - (d - a3) / (a4 - a3)
    } else {
        0.
    };
    (factor.clamp(0., 1.), false)
}

#[cfg(test)]
mod tests {
    #[test]
    fn re734_band_fade_rises_holds_falls_and_retires_when_flagged() {
        let op = |flag: u32| Op {
            code: 0x48,
            reg: 0,
            args: [10f32, 20., 40., 60.]
                .map(f32::to_bits)
                .into_iter()
                .chain([flag])
                .collect(),
        };
        let at = |d: f32| Vec3::new(0., 0., -d);
        assert_eq!(band_factor(&op(0), at(5.)), (0., false));
        assert_eq!(band_factor(&op(1), at(5.)), (0., true));
        assert_eq!(band_factor(&op(0), at(15.)), (0.5, false));
        assert_eq!(band_factor(&op(0), at(30.)), (1., false));
        assert_eq!(band_factor(&op(0), at(50.)), (0.5, false));
        assert_eq!(band_factor(&op(1), at(60.)), (0., true));
        assert_eq!(band_factor(&op(1), Vec3::ZERO), (0., false));
    }
    use super::*;
    fn camera() -> Camera {
        Camera {
            view: Mat4::IDENTITY,
            distance: 100.,
        }
    }
    // Preserve the clean-spec recovered source literals at their recorded precision.
    #[allow(clippy::excessive_precision)]
    fn day_source() -> Arc<Particles> {
        let mut set = (*super::super::tests::rain()).clone();
        set.curves = vec![
            CurvePoints {
                points: vec![
                    [0., 0.7200002670],
                    [0.4995439947, 0.4599997699],
                    [1., 0.7200002670],
                ],
            },
            CurvePoints {
                points: vec![[0., 0.5], [1., 0.5]],
            },
        ];
        let g = &mut set.generators[0];
        g.flags = (1 << 12) | GEN_KEEP_ONE;
        g.create.flags = FLAG_BILLBOARD;
        g.create.position = [0., 0., -10.];
        g.ops = [
            vec![],
            vec![
                Op {
                    code: 0x63,
                    reg: 0,
                    args: vec![0, 1, 1],
                },
                Op {
                    code: 0x2d,
                    reg: 2,
                    args: vec![0, 2, 0],
                },
            ],
            vec![
                Op {
                    code: 0x0e,
                    reg: 0,
                    args: vec![],
                },
                Op {
                    code: 0x1b,
                    reg: 2,
                    args: vec![],
                },
                Op {
                    code: 0x3f,
                    reg: 0,
                    args: vec![],
                },
                Op {
                    code: 0x50,
                    reg: 0,
                    args: vec![],
                },
            ],
            vec![],
        ];
        Arc::new(set)
    }
    #[test]
    // Preserve the clean-spec recovered source literals at their recorded precision.
    #[allow(clippy::excessive_precision)]
    fn weather_visibility_day_clock_is_independent_of_age_and_does_not_compound() {
        let source = day_source();
        let mut sim = WeatherSimulation::new(source, &[0], 7).unwrap();
        let middle = 0.4995439947;
        sim.advance_to_at(5, camera(), None, middle).unwrap();
        let id = sim.simulation.particles[0].id;
        assert_eq!(
            sim.simulation.particles[0].colour[3], 127,
            "age alpha stays separate from float day factor"
        );
        assert!((sim.simulation.weather_factors[&id] - 0.4599997699).abs() < 1e-7);
        let alpha = sim.draws(camera(), 0.5).unwrap()[0].tint[3];
        assert!((alpha - (127. / 128.) * 0.229999885).abs() < 1e-6);
        let rng = sim.simulation.rng.0;
        sim.advance_to_at(5, camera(), None, 0.).unwrap();
        assert_eq!(
            sim.draws(camera(), 0.5).unwrap()[0].tint[3],
            alpha,
            "same tick holds the previous update's factor"
        );
        sim.advance_to_at(6, camera(), None, 0.).unwrap();
        assert_eq!(sim.simulation.particles[0].id, id);
        assert_eq!(sim.simulation.rng.0, rng);
        assert!((sim.simulation.weather_factors[&id] - 0.7200002670).abs() < 1e-7);
        let mut set = (*day_source()).clone();
        set.curves[0].points = vec![[0., 0.7], [0.5, 0.4], [1., 0.7]];
        let mut regs = [0; REGISTERS];
        regs[0] = 1;
        regs[1] = (2 << 5) | 1;
        assert!((day_factor(&set, &regs, 0, 0.25) - 0.4).abs() < 1e-7);
        regs[0] = 0;
        assert_eq!(day_factor(&set, &regs, 0, 0.25), 0.);
    }
    #[test]
    fn weather_visibility_distance_boundaries_front_test_and_retirement_are_exact() {
        let mut op = Op {
            code: 0x2e,
            reg: 0,
            args: vec![240f32.to_bits(), 250f32.to_bits(), 1],
        };
        for (d, factor, retire) in [
            (239., 1., false),
            (240., 1., false),
            (245., 0.5, false),
            (250., 0., false),
            (251., 0., true),
        ] {
            assert_eq!(
                distance_factor(&op, Vec3::new(0., 0., -d)),
                (factor, retire)
            );
        }
        assert_eq!(distance_factor(&op, Vec3::Z * 245.), (0., false));
        assert_eq!(distance_factor(&op, Vec3::ZERO), (0., false));
        assert_eq!(
            distance_factor(&op, Vec3::new(147., 0., -196.)),
            (0.5, false),
            "uses Euclidean view distance, not abs depth"
        );
        op.args[2] = 0;
        assert_eq!(distance_factor(&op, Vec3::NEG_Z * 251.), (0., false));
        op.args[0] = 500f32.to_bits();
        op.args[1] = 500f32.to_bits();
        assert_eq!(distance_factor(&op, Vec3::NEG_Z * 499.), (1., false));
        assert_eq!(distance_factor(&op, Vec3::NEG_Z * 500.), (0., false));
        let mut source = (*day_source()).clone();
        source.generators[0].ops[2] = vec![Op {
            code: 0x2e,
            reg: 0,
            args: vec![5f32.to_bits(), 15f32.to_bits(), 1],
        }];
        let mut sim = WeatherSimulation::new(Arc::new(source.clone()), &[0], 1).unwrap();
        sim.advance_to_at(1, camera(), None, 0.5).unwrap();
        assert_eq!(
            sim.simulation.weather_factors[&0], 0.,
            "birth reads the constructor-zero view cache"
        );
        let behind = Camera {
            view: Mat4::from_rotation_y(std::f32::consts::PI),
            ..camera()
        };
        sim.advance_to_at(2, behind, None, 0.5).unwrap();
        assert_eq!(
            sim.simulation.weather_factors[&0], 0.5,
            "2E reads previous front point before current behind placement refresh"
        );
        let far = Camera {
            view: Mat4::from_translation(Vec3::NEG_Z * 10.),
            ..camera()
        };
        sim.advance_to_at(3, far, None, 0.5).unwrap();
        assert_eq!(
            sim.simulation.weather_factors[&0], 0.,
            "prior behind point suppresses this update"
        );
        assert!(
            sim.simulation.particles[0].life > 1.,
            "zero accessor does not shorten life"
        );
        assert!(
            sim.simulation.weather_views[&0][2] < 0.,
            "invisible update still refreshes the cache"
        );
        sim.advance_to_at(4, far, None, 0.5).unwrap();
        assert_eq!(sim.simulation.particles[0].life, 1.);
        sim.advance_to_at(5, far, None, 0.5).unwrap();
        assert!(sim.simulation.particles.iter().all(|p| p.id != 0));
        // Single-file bit29 shares one cached parent factor across all K.
        let mut cluster = (*super::super::tests::rain()).clone();
        cluster.generators[0].create.flags = FLAG_BILLBOARD;
        cluster.generators[0].create.position = [0., 0., -10.];
        cluster.generators[0].ops[2] = vec![Op {
            code: 0x2e,
            reg: 0,
            args: vec![5f32.to_bits(), 15f32.to_bits(), 0],
        }];
        let mut shared = WeatherSimulation::new(Arc::new(cluster), &[0], 1).unwrap();
        shared.advance_to_at(1, camera(), None, 0.5).unwrap();
        assert_eq!(shared.retained_quads(), 300);
        assert!(shared.draws(camera(), 1.).unwrap().is_empty());
        shared.advance_to_at(2, camera(), None, 0.5).unwrap();
        let draws = shared.draws(camera(), 1.).unwrap();
        assert_eq!(draws.len(), 300);
        assert!(
            draws.iter().all(|d| d.tint[3] == 0.5),
            "one parent factor applies uniformly to all K centers"
        );
        source.generators[0].create.flags = FLAG_WORLD;
        assert!(
            WeatherSimulation::new(Arc::new(source), &[0], 1).is_err(),
            "unproven bit26 first-update fade must be rejected"
        );
    }
    #[test]
    // Preserve the clean-spec recovered source literals at their recorded precision.
    #[allow(clippy::excessive_precision)]
    fn weather_visibility_extended_cpu_state_preserves_factors_and_rejects_corruption() {
        use crate::weather::checkpoint::{Reader, Writer};
        let source = day_source();
        let mut sim = WeatherSimulation::new(source.clone(), &[0], 17).unwrap();
        sim.advance_to_at(7, camera(), None, 0.4995439947).unwrap();
        let mut bytes = Writer::default();
        sim.encode_state(&mut bytes).unwrap();
        let mut cold =
            WeatherSimulation::decode_state(&mut Reader::new(&bytes.0), source, &[0]).unwrap();
        assert_eq!(
            sim.draws(camera(), 0.5).unwrap(),
            cold.draws(camera(), 0.5).unwrap()
        );
        sim.advance_to_at(12, camera(), None, 0.).unwrap();
        cold.advance_to_at(12, camera(), None, 0.).unwrap();
        let mut a = Writer::default();
        let mut b = Writer::default();
        sim.encode_state(&mut a).unwrap();
        cold.encode_state(&mut b).unwrap();
        assert_eq!(a.0, b.0);
        let mut bad = sim.clone();
        bad.simulation.weather_factors.insert(0, f32::NAN);
        assert!(bad.encode_state(&mut Writer::default()).is_err());
        let mut bad = sim;
        bad.simulation.weather_factors.insert(u32::MAX, 1.);
        assert!(bad.encode_state(&mut Writer::default()).is_err());
        let mut damaged = bytes.0;
        let n = damaged.len();
        damaged[n - 4..].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(
            WeatherSimulation::decode_state(&mut Reader::new(&damaged), day_source(), &[0])
                .is_err()
        );
    }
    #[test]
    // Preserve the clean-spec recovered source literals at their recorded precision.
    #[allow(clippy::excessive_precision)]
    fn weather_visibility_owned_snow_and_spatial_graphs_have_real_resources() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let cache =
            crate::weather::bake(std::path::Path::new(&root), &[54, 57, 105, 122, 206, 252])
                .unwrap();
        for (area, tag, opcode) in [
            (54, *b"snow", 0x3f),
            (57, *b"snow", 0x3f),
            (105, *b"snow", 0x3f),
            (206, *b"bliz", 0x3f),
            (122, *b"rain", 0x2e),
            (252, *b"rain", 0x2e),
        ] {
            let e = &cache.effects[&area][&tag];
            assert!(
                !e.direct.is_empty(),
                "owned{area} decoded graph remains absent: {:?}",
                e.diagnostics
            );
            assert!(
                e.particles
                    .generators
                    .iter()
                    .any(|g| g.ops[2].iter().any(|o| o.code == opcode)),
                "new admission must retain the actual source operator"
            );
            let mut sim =
                WeatherSimulation::new(Arc::new(e.particles.clone()), &e.direct, 1).unwrap();
            sim.advance_to_at(3, camera(), None, 0.4995439947).unwrap();
            let mut w = crate::weather::checkpoint::Writer::default();
            sim.encode_state(&mut w).unwrap();
            WeatherSimulation::decode_state(
                &mut crate::weather::checkpoint::Reader::new(&w.0),
                Arc::new(e.particles.clone()),
                &e.direct,
            )
            .unwrap();
        }
    }
}

#[cfg(test)]
mod cached_view_tests {
    use super::*;
    use crate::weather::{
        checkpoint::{Checkpoint, Reader, Writer},
        runtime::{Owners, Selection},
        Cache, Effects,
    };
    use std::collections::BTreeMap;
    #[test]
    fn weather_visibility_prior_view_cache_survives_cold_cpu_v3_and_invisible_updates() {
        let mut source = (*super::super::tests::rain()).clone();
        let g = &mut source.generators[0];
        g.create.flags = FLAG_BILLBOARD;
        g.create.position = [0., 0., -10.];
        g.ops[2] = vec![Op {
            code: 0x2e,
            reg: 0,
            args: vec![5f32.to_bits(), 15f32.to_bits(), 0],
        }];
        let mut raw = [0; formats::weather::RECORD_BYTES];
        for at in [0x1c, 0x3c] {
            raw[at..at + 4].copy_from_slice(&100f32.to_le_bytes());
        }
        let effect = Effects {
            source: 1,
            particles: source,
            direct: vec![0],
            diagnostics: vec![],
        };
        let cache = Cache {
            areas: BTreeMap::from([(
                203,
                formats::weather::Area {
                    folders: BTreeMap::from([(
                        *b"rain",
                        vec![formats::weather::Record { minute: 720, raw }],
                    )]),
                },
            )]),
            effects: BTreeMap::from([(203, BTreeMap::from([(*b"rain", effect.clone())]))]),
            ..Default::default()
        };
        let selection = Selection {
            area: 203,
            tag: *b"rain",
            source: 1,
        };
        let camera = Camera {
            view: Mat4::IDENTITY,
            distance: 100.,
        };
        let mut owners = Owners::default();
        owners
            .select_at(selection, Some(&effect), 0, 0, camera, None, 0.5)
            .unwrap();
        owners.advance_to_at(1, camera, None, 0.5).unwrap();
        assert_eq!(owners.retained_quads(), 300);
        assert!(
            owners.frames(camera).unwrap()[0].draws.is_empty(),
            "constructor-zero cache suppresses first update"
        );
        let mut checkpoint = Checkpoint {
            owners,
            lighting: Some((203, *b"rain")),
            owner_lighting: vec![(selection, *b"rain")],
            normal: None,
        };
        let bytes = checkpoint.encode(&cache).unwrap();
        assert_eq!(&bytes[8..12], &3u32.to_le_bytes());
        let mut cold = Checkpoint::decode(&bytes, &cache).unwrap();
        assert_eq!(cold.encode(&cache).unwrap(), bytes);
        let behind = Camera {
            view: Mat4::from_rotation_y(std::f32::consts::PI),
            ..camera
        };
        checkpoint
            .owners
            .advance_to_at(2, behind, None, 0.5)
            .unwrap();
        cold.owners.advance_to_at(2, behind, None, 0.5).unwrap();
        assert_eq!(
            checkpoint.encode(&cache).unwrap(),
            cold.encode(&cache).unwrap()
        );
        assert_eq!(
            cold.owners.frames(behind).unwrap()[0].draws.len(),
            300,
            "prior front cache is retained through cold resume"
        );
        let bytes = cold.encode(&cache).unwrap();
        let mut cold = Checkpoint::decode(&bytes, &cache).unwrap();
        cold.owners.advance_to_at(3, camera, None, 0.5).unwrap();
        assert!(
            cold.owners.frames(camera).unwrap()[0].draws.is_empty(),
            "prior behind cache suppresses despite current front camera"
        );
        let mut cold = Checkpoint::decode(&cold.encode(&cache).unwrap(), &cache).unwrap();
        cold.owners.advance_to_at(4, camera, None, 0.5).unwrap();
        assert_eq!(
            cold.owners.frames(camera).unwrap()[0].draws.len(),
            300,
            "invisible frame refreshed front cache and survives cold resume"
        );
        let profile = crate::weather::normal::Profile::build(&cache, 203).unwrap();
        cold.normal = Some(crate::weather::normal::Stamp {
            area: 203,
            digest: profile.digest,
            tick: 4,
        });
        let normal = cold.encode(&cache).unwrap();
        assert_eq!(
            Checkpoint::decode(&normal, &cache)
                .unwrap()
                .encode(&cache)
                .unwrap(),
            normal,
            "v3 optional normal stamp also roundtrips"
        );
        let mut sim = WeatherSimulation::new(Arc::new(effect.particles), &[0], 1).unwrap();
        sim.advance_to_at(1, camera, None, 0.5).unwrap();
        let mut bad = sim.clone();
        bad.simulation.weather_views.get_mut(&0).unwrap()[0] = f32::NAN;
        assert!(bad.encode_state(&mut Writer::default()).is_err());
        let mut bad = sim.clone();
        bad.simulation.weather_views.clear();
        assert!(bad.encode_state(&mut Writer::default()).is_err());
        let mut encoded = Writer::default();
        sim.encode_state(&mut encoded).unwrap();
        let n = encoded.0.len();
        encoded.0[n - 4..].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(WeatherSimulation::decode_state(
            &mut Reader::new(&encoded.0),
            sim.source.clone(),
            &[0]
        )
        .is_err());
    }
}
