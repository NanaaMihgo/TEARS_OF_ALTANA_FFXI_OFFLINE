//! Evidenced unlit, bit28-clear persistent cloud/fixed-sea root subset.
use super::*;
#[cfg(test)]
mod owned;
/// re731: an anchor-0 type-0B weather mesh whose placement the shared draw
/// path implements (world, camera-centred bit2 without the bit2+bit3 2D
/// overlay, bit17, bit22 sort bias, billboard modes) with any finite or
/// indefinite life. The sun/moon frames (anchors 14/15) stay out.
pub(crate) fn create_supported(create: &Create, anchor: u32) -> bool {
    matches!(anchor_type(anchor), 0 | 14 | 15) && create.kind == 0x0b && create.flags & 12 != 12
}

/// Strictly test-local unrendered VM coverage for two exact owned wez4 MMB
/// signatures. This does not certify their material, raster or live drawing.
#[cfg(any(test, feature = "lightning-owned-probe"))]
// Called before and after conversion, so keep the original decoded fields
// explicit instead of constructing an artificial Generator at either boundary.
#[allow(clippy::too_many_arguments)]
pub(crate) fn owned_vm_test_supported(
    name: [u8; 4],
    model: [u8; 4],
    create: &Create,
    anchor: u32,
    flags: u32,
    interval: [i16; 2],
    ops: &[Vec<Op>; 4],
    converted: bool,
) -> bool {
    if anchor != 0 || create.kind != 0x0b || !ops[0].is_empty() || !ops[3].is_empty() {
        return false;
    }
    match (name, model) {
        (n, m) if n == *b"thdr" && m == *b"ligh" => {
            let exact = |section: usize, expected: &[(u8, u8, &[u32])]| {
                ops[section].len() == expected.len()
                    && ops[section]
                        .iter()
                        .zip(expected)
                        .all(|(op, (code, reg, args))| {
                            op.code == *code
                                && op.reg == *reg
                                && op.args.len() == args.len()
                                && op.args.iter().zip(args.iter()).enumerate().all(
                                    |(i, (actual, expected))| {
                                        // Scoped curve/generator names have already been
                                        // resolved to graph-local indices at this point.
                                        if i == 1 && matches!(*code, 0x2d | 0x3c) {
                                            *actual != 0
                                        } else if *code == 0x16 && i == 0 {
                                            // Conversion swaps packed red/blue after its
                                            // pre-conversion check; simulation validates
                                            // the resulting source again afterward.
                                            *actual
                                                == if converted { 0x786c_6280 } else { 0x7880_626c }
                                        } else {
                                            actual == expected
                                        }
                                    },
                                )
                        })
            };
            flags == 0x4000_0000
                && create.flags == 0x0040_0000
                && create.position == [0.; 3]
                && create.life == 60
                && create.life_random == 300
                && interval == [39, 400]
                && exact(
                    1,
                    &[
                        (0x45, 0, &[]),
                        (
                            0x1f,
                            0,
                            &[
                                1101004800, 1092616192, 1065353216, 1065353216, 1065353216, 0, 0,
                                0, 0, 0, 0,
                            ],
                        ),
                        (0x09, 0, &[0, 0, 0]),
                        (0x0f, 0, &[1065353216, 1065353216, 1065353216]),
                        (0x11, 0, &[1120403456]),
                        (0x12, 3, &[0, 0, 0]),
                        (0x1e, 0, &[72]),
                        (0x16, 0, &[0x7880_626c]),
                        (0x2d, 0, &[0, 4, 1]),
                        (0x3c, 0, &[0, 1]),
                    ],
                )
                && exact(
                    2,
                    &[
                        (0x0e, 0, &[]),
                        (0x08, 3, &[]),
                        (0x50, 0, &[0]),
                        (0x1b, 0, &[]),
                    ],
                )
        }
        (n, m) if n == *b"wez1" && m == *b"1wez" => {
            let exact = |section: usize, expected: &[(u8, u8, &[u32])]| {
                ops[section].len() == expected.len()
                    && ops[section]
                        .iter()
                        .zip(expected)
                        .all(|(op, (code, reg, args))| {
                            op.code == *code
                                && op.reg == *reg
                                && op.args.len() == args.len()
                                && op.args.iter().zip(args.iter()).enumerate().all(
                                    |(i, (actual, expected))| {
                                        if i == 1 && matches!(*code, 0x60..=0x62) {
                                            *actual != 0
                                        } else {
                                            actual == expected
                                        }
                                    },
                                )
                        })
            };
            flags == 0x4000_1000
                && create.flags == 0x1244_1000
                && create.position.map(f32::to_bits) == [3213085376, 3266070704, 3207385259]
                && create.life == 0
                && create.life_random == 0
                && exact(
                    1,
                    &[
                        (0x30, 0, &[1106247680]),
                        (0x09, 0, &[0, 0, 0]),
                        (0x0f, 0, &[1097859072, 1108082688, 1097859072]),
                        (0x1e, 0, &[68]),
                        (0x16, 0, &[0x7880_8080]),
                        (0x60, 4, &[0, 1, 0]),
                        (0x61, 2, &[0, 1, 0]),
                        (0x62, 0, &[0, 1, 0]),
                    ],
                )
                && exact(
                    2,
                    &[
                        (0x0e, 0, &[]),
                        (0x2e, 0, &[1132068864, 1132068864, 0]),
                        (0x50, 0, &[0]),
                        (0x27, 0, &[961656597]),
                        (0x3c, 4, &[]),
                        (0x3d, 2, &[]),
                        (0x3e, 0, &[]),
                    ],
                )
        }
        _ => false,
    }
}
pub(crate) fn certify(
    create: &Create,
    anchor: u32,
    flags: u32,
    ops: &[Vec<Op>; 4],
) -> Result<(), String> {
    if !create_supported(create, anchor) || flags & GEN_SINGLE_FILE != 0 {
        return Err(
            "weather MMB supports only anchor0 one-parent (non-cluster) mesh creation".into(),
        );
    }
    // re731: emitter, init and update operations are the shared particle
    // VM's (validated by `Particles::validate`); only operand shapes the MMB
    // raster consumes directly are still checked here.
    if ops[1].iter().any(|o| {
        o.code == 0x16 && o.args.len() != 1
            // re734: 'D', 'H', 'I' and the reverse-subtract letters 'A',
            // 'B', 'C' (SRCALPHA/ONE, destination minus source) admit.
            // re738: 'd'/'h'/'b' (texture-factor alpha replaced from the
            // high byte; 'd' with the bit-28 colour mode) and 'F'/'G'
            // (ZERO/INVSRCALPHA) admit too; unknown letters stay out
            // (SPEC-weather-census-re734 §4.2).
            || o.code == 0x1e
                && (o.args.len() != 1
                    || o.word(0) > 0xffff
                    || !matches!(
                        o.word(0) & 0xff,
                        0x41..=0x44 | 0x46..=0x49 | 0x62 | 0x64 | 0x68
                    ))
            || matches!(o.code, 0x09 | 0x0f)
                && (o.args.len() != 3 || (0..3).any(|i| !f32::from_bits(o.word(i)).is_finite()))
            || o.code == 0x30 && (o.args.len() != 1 || !f32::from_bits(o.word(0)).is_finite())
            || matches!(o.code, 0x60..=0x63)
                && (o.args.len() != 3 || usize::from(o.reg) + 1 >= REGISTERS)
    }) || ops[2].iter().any(|o| {
        matches!(o.code, 0x27 | 0x28)
            && (o.args.len() != 1 || !f32::from_bits(o.word(0)).is_finite())
            || matches!(o.code, 0x0e | 0x3c..=0x3f) && !o.args.is_empty()
            || o.code == 0x50 && (o.args.len() != 1 || o.word(0) != 0)
            || o.code == 0x2e && (o.args.len() != 3 || o.word(2) != 0)
            || matches!(o.code, 0x3c..=0x3f) && usize::from(o.reg) + 1 >= REGISTERS
    }) {
        return Err("weather MMB raster has an unsupported blend/operand shape".into());
    }
    Ok(())
}

/// Equivalent finite queue order to native insertion against stored raw keys
/// while clamping only the new search key to[0,512]. Keep overflow admission
/// order, reverse negative admission order and stably sort the ordinary range.
pub(super) fn queue_order(keys: &[f32]) -> Result<Vec<usize>, String> {
    if keys.len() > MAX_WEATHER_QUADS || keys.iter().any(|v| !v.is_finite()) {
        return Err("invalid weather MMB queue extent/key".into());
    }
    let category = |x: f32| {
        if x >= 512. {
            2
        } else if x >= 0. {
            1
        } else {
            0
        }
    };
    let mut order = (0..keys.len()).collect::<Vec<_>>();
    order.sort_by(|a, b| {
        let (ca, cb) = (category(keys[*a]), category(keys[*b]));
        cb.cmp(&ca).then_with(|| match ca {
            2 => a.cmp(b),
            1 => keys[*b].partial_cmp(&keys[*a]).unwrap(),
            _ => b.cmp(a),
        })
    });
    Ok(order)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn weather_mmb_queue_preserves_native_upper_lower_and_boundary_admission_rules() {
        for (keys, expected) in [
            (vec![100., 300., 200.], vec![1, 2, 0]),
            (vec![40000., 30000.], vec![0, 1]),
            (vec![30000., 40000.], vec![0, 1]),
            (vec![100., 30000., 40000.], vec![1, 2, 0]),
            (vec![-2., -3.], vec![1, 0]),
            (vec![-2., -2.], vec![1, 0]),
            (
                vec![512., 40000., 512., 30000., 0., -2., -3., 0.],
                vec![0, 1, 2, 3, 4, 7, 6, 5],
            ),
        ] {
            assert_eq!(queue_order(&keys).unwrap(), expected);
        }
        let mut rng = Rng(0x123456789);
        for _ in 0..128 {
            let palette: [f32; 11] = [
                -30., -2., -2., 0., 1., 100., 300., 512., 513., 30000., 40000.,
            ];
            let keys = (0..64)
                .map(|_| palette[rng.next() as usize % palette.len()])
                .collect::<Vec<_>>();
            let mut reference = Vec::<usize>::new();
            for (i, key) in keys.iter().enumerate() {
                let at = reference
                    .iter()
                    .position(|j| keys[*j] < (*key).clamp(0., 512.))
                    .unwrap_or(reference.len());
                reference.insert(at, i);
            }
            assert_eq!(queue_order(&keys).unwrap(), reference);
        }
        assert!(queue_order(&[f32::NAN]).is_err());
        assert!(queue_order(&vec![0.; MAX_WEATHER_QUADS + 1]).is_err());
    }
    #[test]
    fn weather_mmb_capability_admits_anchor0_and_celestial_meshes_and_rejects_the_rest() {
        let mut g = super::super::tests::rain().generators[0].clone();
        g.flags = 1 << 12;
        g.create.kind = 0x0b;
        g.create.life = 0;
        g.create.life_random = 0;
        g.ops = Default::default();
        // re731: clouds, stars, sun/moon meshes and finite-life bolts.
        for flags in [
            0x02440004, 0x02440000, 0x02001000, 0x00400000, 0x00440004, 0x02440204, 0x02c400c0, 4,
            5, 0,
        ] {
            g.create.flags = flags;
            certify(&g.create, g.anchor, g.flags, &g.ops).unwrap();
        }
        g.create.life = 20;
        g.create.flags = 5;
        certify(&g.create, g.anchor, g.flags, &g.ops).unwrap();
        g.anchor = 14;
        certify(&g.create, g.anchor, g.flags, &g.ops).unwrap();
        // The bit2+bit3 2D overlay, other anchors, other kinds and clusters
        // stay out.
        g.create.flags = 12;
        assert!(certify(&g.create, g.anchor, g.flags, &g.ops).is_err());
        g.create.flags = 4;
        g.anchor = 1;
        assert!(certify(&g.create, g.anchor, g.flags, &g.ops).is_err());
        g.anchor = 0;
        g.create.kind = 0x0e;
        assert!(certify(&g.create, g.anchor, g.flags, &g.ops).is_err());
        g.create.kind = 0x0b;
        g.flags |= GEN_SINGLE_FILE;
        assert!(certify(&g.create, g.anchor, g.flags, &g.ops).is_err());
        g.flags &= !GEN_SINGLE_FILE;
        // Operand shapes the MMB raster consumes directly are still checked.
        for letter in *b"ABCDHI" {
            let mut ok = g.clone();
            ok.ops[1].push(Op {
                code: 0x1e,
                reg: 0,
                args: vec![u32::from(letter)],
            });
            certify(&ok.create, ok.anchor, ok.flags, &ok.ops).unwrap();
        }
        // re738: 'F'/'G' and 'd'/'h'/'b' (with their high byte) admit too.
        for letter in [0x46, 0x47, 0x8064, 0x8068, 0x4062] {
            let mut ok = g.clone();
            ok.ops[1].push(Op {
                code: 0x1e,
                reg: 0,
                args: vec![letter],
            });
            certify(&ok.create, ok.anchor, ok.flags, &ok.ops).unwrap();
        }
        for (section, code, args) in [
            (1, 0x1e, vec![0x45]),
            (1, 0x1e, vec![0x1_0064]),
            (1, 0x16, vec![]),
            (2, 0x50, vec![1]),
        ] {
            let mut bad = g.clone();
            bad.ops[section].push(Op { code, reg: 0, args });
            assert!(certify(&bad.create, bad.anchor, bad.flags, &bad.ops).is_err());
        }
    }
}
