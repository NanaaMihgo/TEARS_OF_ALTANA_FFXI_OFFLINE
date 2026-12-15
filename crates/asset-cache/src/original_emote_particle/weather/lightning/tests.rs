use super::*;
fn parameters53(multiplier: f32) -> Query53 {
    Query53::from_words(&[8f32.to_bits(), multiplier.to_bits()]).unwrap()
}
fn parameters60() -> Flash60 {
    Flash60::from_words(&[
        50f32.to_bits(),
        150f32.to_bits(),
        16384f32.to_bits(),
        65536f32.to_bits(),
        0,
        1,
    ])
    .unwrap()
}
fn prepared() -> PreparedPoint {
    PreparedPoint {
        view: [0., 0., -100.],
        sort: 0.,
        world: [0., 0., -100.],
    }
}
fn camera() -> Camera {
    Camera {
        eye: [0.; 3],
        focal: 1.,
    }
}
fn state() -> ParticleState {
    ParticleState {
        prepared: prepared(),
        colour: [128, 128, 128, 0],
        factor: 1.,
    }
}
fn query(samples: u8, point: PreparedPoint) -> Step {
    Step::Visibility53 {
        parameters: parameters53(1.),
        prepared: point,
        supplied: SuppliedResult::Coverage(Coverage::from_samples(samples).unwrap()),
    }
}
fn flash(point: PreparedPoint, factor: f32) -> [u8; 3] {
    parameters60()
        .contribution(
            ParticleState {
                prepared: point,
                factor,
                ..state()
            },
            camera(),
        )
        .unwrap()
}

#[test]
fn lightning_mask_reads_only_even_pixel_low_byte_bit7_and_honors_pitch() {
    let pitch = 80;
    let mut mask = vec![255; pitch * 16];
    for y in (0..16).step_by(2) {
        for x in (0..16).step_by(2) {
            mask[y * pitch + x * 4] = 127;
        }
    }
    assert_eq!(
        decode_mask(Some((&mask, pitch)), false).unwrap().factor(),
        0.
    );
    mask[0] |= 128;
    let one = decode_mask(Some((&mask, pitch)), false).unwrap();
    assert_eq!(one.native_count(), 4);
    assert_eq!(one.factor(), 1. / 64.);
    for i in 0..32 {
        mask[(i / 8) * 2 * pitch + (i & 7) * 8] |= 128;
    }
    let half = decode_mask(Some((&mask, pitch)), false).unwrap();
    assert_eq!(half.native_count(), 128);
    assert_eq!(half.factor(), 0.5);
    for y in (0..16).step_by(2) {
        for x in (0..16).step_by(2) {
            mask[y * pitch + x * 4] |= 128;
        }
    }
    assert_eq!(
        decode_mask(Some((&mask, pitch)), false).unwrap().factor(),
        1.
    );
    assert_eq!(decode_mask(None, false).unwrap().factor(), 0.);
    assert!(decode_mask(None, true).is_err());
    assert!(decode_mask(Some((&mask, pitch - 1)), false).is_err());
    assert!(decode_mask(Some((&mask[..mask.len() - 1], pitch)), false).is_err());
    assert!(decode_mask(Some((&[], usize::MAX)), false).is_err());
    for count in [1, 3, 255, 257, u16::MAX] {
        assert!(Coverage::from_native_count(count).is_err());
    }
    assert!(Coverage::from_samples(65).is_err());
    for n in 0..=64 {
        assert_eq!(
            Coverage::from_native_count(n * 4).unwrap().factor(),
            f32::from(n) / 64.
        );
    }
}

#[test]
fn lightning53_cube_and_supplied_modes_preserve_exact_update_factor_order() {
    let mut frame = Frame::new([0, 0, 0, 128]);
    let mut s = state();
    let trace = frame
        .execute(
            &mut s,
            camera(),
            &[Step::Owner50(0.75), query(32, prepared())],
            prepared(),
        )
        .unwrap();
    assert_eq!(s.factor, 0.375);
    let cube = &trace.requests[0].view_corners;
    for axis in 0..3 {
        let min = cube.iter().map(|c| c[axis]).fold(f32::INFINITY, f32::min);
        let max = cube
            .iter()
            .map(|c| c[axis])
            .fold(f32::NEG_INFINITY, f32::max);
        assert_eq!(
            [min, max],
            if axis == 2 { [-108., -92.] } else { [-8., 8.] }
        );
    }
    assert!(!trace.requests[0].boolean);
    for visible in [false, true] {
        let mut s = state();
        let steps = [
            Step::Owner50(0.75),
            Step::Visibility53 {
                parameters: parameters53(0.),
                prepared: prepared(),
                supplied: SuppliedResult::Boolean(visible),
            },
        ];
        let trace = frame.execute(&mut s, camera(), &steps, prepared()).unwrap();
        assert_eq!(s.factor, if visible { 0.75 } else { 0. });
        assert!(trace.requests[0].boolean);
    }
}

#[test]
fn lightning_prior_zero_view_and_invisible_refresh_are_preserved_without_repair() {
    let mut s = ParticleState {
        prepared: PreparedPoint {
            view: [0.; 3],
            ..prepared()
        },
        ..state()
    };
    let mut frame = Frame::new([0, 0, 0, 128]);
    let steps = [
        Step::Distance2E {
            near: 130.,
            far: 150.,
        },
        query(1, prepared()),
        Step::Flash60(parameters60()),
    ];
    let trace = frame.execute(&mut s, camera(), &steps, prepared()).unwrap();
    assert_eq!(s.factor, 0.);
    assert_eq!(trace.contributions, [[0; 3]]);
    assert_eq!(
        s.prepared,
        prepared(),
        "zero factor still refreshes cached view"
    );
    let retained = s;
    let mut resumed = retained;
    frame.reset([0, 0, 0, 128]);
    let mut other = frame.clone();
    assert_eq!(
        frame.execute(&mut s, camera(), &steps, prepared()),
        other.execute(&mut resumed, camera(), &steps, prepared())
    );
    assert_eq!(s, resumed);
    assert_eq!(s.factor, 1. / 64.);
    assert_eq!(frame.rgba(), [64, 64, 64, 128]);
    // End-of-list refresh still occurs after a zero-coverage query, preserving
    // the distinction between explicit53 preparation and ordinary refresh.
    let post = PreparedPoint {
        view: [2., 3., -90.],
        ..prepared()
    };
    frame
        .execute(&mut s, camera(), &[query(0, prepared())], post)
        .unwrap();
    assert_eq!(s.factor, 0.);
    assert_eq!(s.prepared, post);
}

#[test]
fn lightning60_uses_sort_gate_fresh_world_distance_and_squared_native_focal_radius() {
    assert_eq!(flash(prepared(), 1.), [64; 3]);
    assert_eq!(flash(prepared(), 1. / 64.), [64; 3]);
    assert_eq!(flash(prepared(), 0.), [0; 3]);
    let at = |d: f32| PreparedPoint {
        world: [0., 0., -d],
        ..prepared()
    };
    assert_eq!(flash(at(50.), 1.), [128; 3]);
    assert_eq!(flash(at(150.), 1.), [0; 3]);
    let midpoint = PreparedPoint {
        view: [64., 192., -1.],
        ..at(50.)
    };
    assert_eq!(flash(midpoint, 1.), [64; 3], "64²+192²=40960 midpoint");
    assert_eq!(
        flash(
            PreparedPoint {
                view: [128., 0., 0.],
                ..at(50.)
            },
            1.
        ),
        [128; 3],
        "Q.z0 uses divisor1"
    );
    assert_eq!(
        flash(
            PreparedPoint {
                view: [256., 0., -1.],
                ..at(50.)
            },
            1.
        ),
        [0; 3]
    );
    for sort in [-1., 151.] {
        assert_eq!(flash(PreparedPoint { sort, ..at(50.) }, 1.), [0; 3]);
    }
    assert_eq!(
        flash(
            PreparedPoint {
                view: [0., 0., 1.],
                ..at(50.)
            },
            1.
        ),
        [0; 3]
    );
}

#[test]
fn lightning60_reads_preceding_rgb_and_factor_not_later_weather_age_or_alpha() {
    let mut frame = Frame::new([3, 5, 7, 128]);
    let mut s = state();
    let steps = [
        query(1, prepared()),
        Step::Flash60(parameters60()),
        Step::Owner50(0.),
        Step::StoreRgb([0; 3]),
    ];
    let trace = frame.execute(&mut s, camera(), &steps, prepared()).unwrap();
    assert_eq!(trace.contributions, [[64; 3]]);
    assert_eq!(frame.rgba(), [67, 69, 71, 128]);
    assert_eq!(s.colour, [0; 4]);
    assert_eq!(s.factor, 0.);
    let mut s = state();
    let mut reordered = Frame::new([3, 5, 7, 128]);
    reordered
        .execute(
            &mut s,
            camera(),
            &[
                query(1, prepared()),
                Step::Owner50(0.),
                Step::StoreRgb([0; 3]),
                Step::Flash60(parameters60()),
            ],
            prepared(),
        )
        .unwrap();
    assert_eq!(reordered.rgba(), [3, 5, 7, 128]);
    for alpha in [0, 255] {
        let mut s = ParticleState {
            colour: [128, 128, 128, alpha],
            ..state()
        };
        let mut f = Frame::new([0, 0, 0, 128]);
        f.execute(
            &mut s,
            camera(),
            &[Step::Owner50(0.25), Step::Flash60(parameters60())],
            prepared(),
        )
        .unwrap();
        assert_eq!(f.rgba(), [64, 64, 64, 128]);
    }
}

#[test]
fn lightning_frame_saturates_rgb_preserves_base_alpha_and_rebuilds_on_pause() {
    let mut frame = Frame::new([2, 4, 6, 128]);
    let mut s = state();
    let steps = std::array::from_fn::<_, 5, _>(|_| Step::Flash60(parameters60()));
    frame
        .execute(&mut s, camera(), &steps[..2], prepared())
        .unwrap();
    assert_eq!(frame.rgba(), [130, 132, 134, 128]);
    assert_eq!(frame.draw_colour(), Some([130, 132, 134, 255]));
    frame
        .execute(&mut s, camera(), &steps[2..], prepared())
        .unwrap();
    assert_eq!(frame.rgba(), [255, 255, 255, 128]);
    frame.reset([2, 4, 6, 128]);
    frame
        .execute(&mut s, camera(), &steps[..2], prepared())
        .unwrap();
    assert_eq!(frame.rgba(), [130, 132, 134, 128]);
    frame.reset([0, 0, 0, 128]);
    assert_eq!(frame.draw_colour(), None);
    let f = Frame::new([64, 32, 16, 64]);
    assert_eq!(f.draw_colour(), Some([64, 32, 16, 128]));
}

#[test]
fn lightning_invalid_program_and_caps_reject_atomically_and_live_operands_are_checked() {
    let mut frame = Frame::new([1, 2, 3, 128]);
    let mut s = state();
    let before = (frame.clone(), s);
    for steps in [
        vec![Step::Flash60(parameters60()), Step::Owner50(f32::NAN)],
        vec![Step::StoreRgb([1; 3]); MAX_STEPS + 1],
        vec![Step::Visibility53 {
            parameters: parameters53(1.),
            prepared: prepared(),
            supplied: SuppliedResult::Boolean(true),
        }],
    ] {
        assert!(frame.execute(&mut s, camera(), &steps, prepared()).is_err());
        assert_eq!((frame.clone(), s), before);
    }
    assert!(frame
        .execute(
            &mut s,
            Camera {
                focal: f32::NAN,
                ..camera()
            },
            &[],
            prepared()
        )
        .is_err());
    assert!(frame
        .execute(
            &mut s,
            camera(),
            &[],
            PreparedPoint {
                view: [f32::NAN; 3],
                ..prepared()
            }
        )
        .is_err());
    frame.updates = MAX_UPDATES;
    assert!(frame.execute(&mut s, camera(), &[], prepared()).is_err());
    assert!(Query53::from_words(&[]).is_err());
    assert!(Query53::from_words(&[8f32.to_bits(), (-1f32).to_bits()]).is_err());
    let mut words = [
        50f32.to_bits(),
        150f32.to_bits(),
        16384f32.to_bits(),
        65536f32.to_bits(),
        0,
        1,
    ];
    for (index, old) in words.into_iter().enumerate() {
        words[index] = u32::MAX;
        assert!(Flash60::from_words(&words).is_err());
        words[index] = old;
    }
    // re738: 53/60 run live; only their operand shapes are checked.
    let op = |code: u8, args: Vec<u32>| crate::original_emote_particle::Op { code, reg: 0, args };
    assert!(check_live(&op(0x53, vec![8f32.to_bits(), 1f32.to_bits()])).is_ok());
    assert!(check_live(&op(0x53, vec![8f32.to_bits(), (-1f32).to_bits()])).is_err());
    assert!(check_live(&op(0x60, words.to_vec())).is_ok());
    // Other 60s run as the general screen flash.
    assert!(check_live(&op(0x60, vec![0; 5])).is_ok());
    assert!(check_live(&op(0x50, Vec::new())).is_ok());
}

#[test]
fn lightning_owned_frsh_parameters_graph_and_rgb_opcode_order_and_live_admission() {
    let Some(root) = owned_tests::reference() else {
        return;
    };
    let root = std::path::Path::new(&root);
    let tables = formats::ftable::FileTables::open(root).unwrap();
    let bytes = std::fs::read(formats::ftable::FileTables::path_for(
        root,
        &tables.resolve(126).unwrap(),
    ))
    .unwrap();
    let scoped = crate::original_emote::Scoped::new(&bytes).unwrap();
    let record = scoped
        .records
        .iter()
        .enumerate()
        .find_map(|(i, r)| {
            let tags = scoped.folders[i]
                .iter()
                .map(|j| scoped.records[*j].tag)
                .collect::<Vec<_>>();
            (r.tag == *b"frsh"
                && r.declared & 127 == 5
                && tags.windows(3).any(|a| a == [*b"weat", *b"thdr", *b"wez4"]))
            .then_some(i)
        })
        .expect("actual weat/thdr/wez4/frsh, not a same-name alias");
    let program = formats::effect::parse_type5_program(scoped.payload(record).unwrap()).unwrap();
    let (create, _) =
        crate::original_emote_particle::create(program.sections[1].commands[0].data).unwrap();
    assert_eq!(create.flags(), 0x00400001);
    assert_eq!(create.position(), [0., -75., 0.]);
    assert_eq!(create.kind(), 0x0e);
    assert_eq!(create.life(), 25);
    assert_eq!(create.life_random(), 10);
    let colour = program.sections[1]
        .commands
        .iter()
        .find(|c| c.opcode() == 0x16)
        .unwrap();
    assert_eq!(words(colour.data), [0x00808080]);
    let child = scoped.find(5, *b"thdr", &scoped.folders[record]).unwrap();
    assert!(program.sections[1]
        .commands
        .iter()
        .any(|c| c.opcode() == 0x3c && c.data.get(4..8) == Some(b"thdr")));
    let child_program =
        formats::effect::parse_type5_program(scoped.payload(child).unwrap()).unwrap();
    assert!(scoped
        .find(0x2e, *b"ligh", &scoped.folders[child])
        .is_some());
    assert!(child_program.sections[1]
        .commands
        .iter()
        .any(|c| c.opcode() == 0x3c && c.data.get(4..8) == Some(b"se01")));
    let sound = scoped.find(5, *b"se01", &scoped.folders[child]).unwrap();
    let sound_program =
        formats::effect::parse_type5_program(scoped.payload(sound).unwrap()).unwrap();
    assert_eq!(
        crate::original_emote_particle::create(sound_program.sections[1].commands[0].data)
            .unwrap()
            .0
            .kind(),
        crate::original_emote_particle::KIND_SOUND
    );
    let update = &program.sections[2].commands;
    assert_eq!(
        update
            .iter()
            .map(|c| c.opcode())
            .filter(|op| matches!(op, 0x2e | 0x53 | 0x60 | 0x50 | 0x18..=0x1a))
            .collect::<Vec<_>>(),
        [0x2e, 0x53, 0x60, 0x50, 0x18, 0x19, 0x1a]
    );
    let q = Query53::from_words(&words(
        update.iter().find(|c| c.opcode() == 0x53).unwrap().data,
    ))
    .unwrap();
    let f = Flash60::from_words(&words(
        update.iter().find(|c| c.opcode() == 0x60).unwrap().data,
    ))
    .unwrap();
    assert_eq!(q, parameters53(1.));
    assert_eq!(f.distance, [50., 150.]);
    assert_eq!(f.screen_squared, [4096., 65536.]);
    let mut rgb = [128u8; 3];
    let mut steps = Vec::new();
    let point = PreparedPoint {
        world: create.position(),
        ..prepared()
    };
    for command in update {
        match command.opcode() {
            0x2e => {
                let args = words(command.data);
                assert_eq!(args.len(), 3);
                assert_eq!(args[2], 0);
                steps.push(Step::Distance2E {
                    near: f32::from_bits(args[0]),
                    far: f32::from_bits(args[1]),
                });
            }
            0x53 => steps.push(Step::Visibility53 {
                parameters: q,
                prepared: point,
                supplied: SuppliedResult::Coverage(Coverage::from_samples(1).unwrap()),
            }),
            0x60 => steps.push(Step::Flash60(f)),
            0x50 => steps.push(Step::Owner50(0.25)),
            op @ 0x18..=0x1a => {
                let channel = usize::from(op - 0x18);
                let init = program.sections[1]
                    .commands
                    .iter()
                    .find(|c| c.opcode() == 0x2a + channel as u8)
                    .unwrap();
                let args = words(init.data);
                let name = args[1].to_le_bytes();
                assert_eq!(name, [b'f', b'r', b's', b'0' + channel as u8]);
                let curve = scoped.find(0x19, name, &scoped.folders[record]).unwrap();
                let curve = crate::original_emote_particle::CurvePoints {
                    points: crate::original_emote_effect::curve_points(
                        scoped.payload(curve).unwrap(),
                    )
                    .unwrap(),
                };
                rgb[channel] =
                    (curve.at(args[2], Some(128. / 255.), 0.5) * 255.).clamp(0., 255.) as u8;
                steps.push(Step::StoreRgb(rgb));
            }
            0 | 0x0d..=0x0e => (),
            op => panic!("owned frsh unexpectedly added an unadapted opcode{op:02x}"),
        }
    }
    let mut s = ParticleState {
        prepared: point,
        ..state()
    };
    let mut frame = Frame::new([0, 0, 0, 128]);
    let trace = frame
        .execute(
            &mut s,
            Camera {
                eye: [0., -75., 100.],
                focal: 1.,
            },
            &steps,
            point,
        )
        .unwrap();
    assert_eq!(
        trace.contributions,
        [[64; 3]],
        "60 sees initialRGB before later age writes and fractional owner50"
    );
    assert_eq!(s.colour, [rgb[0], rgb[1], rgb[2], 0]);
    assert!(rgb[0] < 128);
    assert_eq!(s.factor, 1. / 256.);
    // re738: the live 53/60 pair admits frsh as a direct thdr generator;
    // the host supplies its visibility from the scene depth.
    let cache = crate::weather::bake(root, &[26]).unwrap();
    let thdr = &cache.effects[&26][b"thdr"];
    assert!(thdr.diagnostics.iter().all(|d| !d.contains("frsh")));
    assert!(thdr
        .direct
        .iter()
        .any(|i| thdr.particles.generators()[usize::from(*i)].name() == *b"frsh"));
}
fn words(data: &[u8]) -> Vec<u32> {
    assert_eq!(data.len() & 3, 0);
    // slice::as_chunks requires Rust 1.88; retain workspace MSRV 1.87.
    #[allow(clippy::chunks_exact_to_as_chunks)]
    data.chunks_exact(4)
        .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
        .collect()
}
