//! Explicit sky color/material hypotheses, not retail effect execution.
//! Scoped envelopes are retained; channel assignment, interpolation, scales,
//! replacement/multiplication and normalized time are caller-visible policies.
use formats::effect::{Archive, CurvePoint, Scoped, Type5Program};

#[derive(Debug, Clone)]
pub struct SkyMaterial {
    pub constant: [u8; 4],
    pub material_word: u32,
    pub curves: [Vec<CurvePoint>; 3],
    pub curve_offsets: [usize; 3],
    pub curve_names: [[u8; 4]; 3],
}

#[derive(Debug, Clone, Copy)]
pub enum ColorPolicy {
    Constant,
    Replace,
    Multiply,
}

impl SkyMaterial {
    pub fn read(archive: &Archive<'_>, program: &Scoped<Type5Program<'_>>) -> Result<Self, String> {
        let commands = &program.data.sections[1].commands;
        let single = |opcode: u8, header: u32| {
            let mut candidates = commands.iter().filter(|c| c.opcode() == opcode);
            let command = candidates.next().ok_or("missing sky envelope")?;
            if command.header != header || candidates.next().is_some() {
                return Err("unsupported/ambiguous sky envelope");
            }
            Ok(command)
        };
        let constant = single(0x16, 0x0216)?
            .data
            .try_into()
            .map_err(|_| "bad sky constant span")?;
        let material_word = u32::from_le_bytes(
            single(0x1e, 0x021e)?
                .data
                .try_into()
                .map_err(|_| "bad sky material span")?,
        );
        let mut curves: [Vec<CurvePoint>; 3] = std::array::from_fn(|_| Vec::new());
        let mut curve_offsets = [0; 3];
        let mut curve_names = [[0; 4]; 3];
        // These exact envelopes occur together on the inspected Pashhow sky
        // programs. Calling them R/G/B is an explicit preview hypothesis.
        for (i, (opcode, header)) in [(0x60, 0x8460), (0x61, 0x4461), (0x62, 0x0462)]
            .into_iter()
            .enumerate()
        {
            let reference = single(opcode, header)?
                .parameter_curve_reference()
                .ok_or("bad sky curve span")?;
            if reference.leading_word != 0
                || reference.trailing_word != 0
                || reference.name == [0; 4]
            {
                return Err("unsupported/null sky curve binding".into());
            }
            let curve = archive
                .curve_in_scope(program.scope, reference.name)
                .ok_or("unresolved group-local sky curve")?;
            if curve.data.points.iter().any(|p| p.value < 0.) {
                return Err("negative sky value under RGB preview policy".into());
            }
            curves[i] = curve.data.points.clone();
            curve_offsets[i] = curve.offset;
            curve_names[i] = curve.tag;
        }
        Ok(Self {
            constant,
            material_word,
            curves,
            curve_offsets,
            curve_names,
        })
    }

    /// Own right-continuous linear interpolation, preserving duplicate knots.
    /// Curve values are already floats; the divisor applies only to bytes.
    pub fn parameters(
        &self,
        coordinate: f32,
        divisor: f32,
        policy: ColorPolicy,
    ) -> Result<[f32; 4], &'static str> {
        if !coordinate.is_finite()
            || !(0. ..=1.).contains(&coordinate)
            || !matches!(divisor, 128. | 255.)
        {
            return Err("invalid sky coordinate/byte divisor");
        }
        let mut tint = self.constant.map(|v| f32::from(v) / divisor);
        tint[3] = tint[3].min(1.);
        if !matches!(policy, ColorPolicy::Constant) {
            for (i, points) in self.curves.iter().enumerate() {
                let after = points.partition_point(|p| p.coordinate <= coordinate);
                let value = if after == 0 {
                    points[0].value
                } else if after == points.len() {
                    points[after - 1].value
                } else {
                    let (a, b) = (points[after - 1], points[after]);
                    a.value
                        + (b.value - a.value)
                            * ((coordinate - a.coordinate) / (b.coordinate - a.coordinate))
                };
                tint[i] = match policy {
                    ColorPolicy::Replace => value,
                    ColorPolicy::Multiply => tint[i] * value,
                    ColorPolicy::Constant => unreachable!(),
                };
            }
        }
        Ok(tint)
    }
}

/// Own little-endian low-three-byte RGB policy, with a separately saturated
/// high-byte opacity. Source channel order and scale remain hypotheses.
pub fn vertex_parameters(word: u32, divisor: f32) -> ([f32; 3], f32) {
    assert!(matches!(divisor, 128. | 255.));
    let bytes = word.to_le_bytes();
    (
        std::array::from_fn(|i| f32::from(bytes[i]) / divisor),
        (f32::from(bytes[3]) / divisor).min(1.),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_knots_and_float_curves_keep_separate_byte_and_property_policies() {
        let points = [(0., 0.1), (0.5, 0.3), (0.5, 0.7), (1., 2.)]
            .map(|(coordinate, value)| CurvePoint { coordinate, value });
        let material = SkyMaterial {
            constant: [128, 64, 255, 200],
            material_word: 0x44,
            curves: std::array::from_fn(|_| points.to_vec()),
            curve_offsets: [0; 3],
            curve_names: [*b"red_", *b"grn_", *b"blu_"],
        };
        assert_eq!(
            material
                .parameters(0.5, 128., ColorPolicy::Replace)
                .unwrap(),
            [0.7, 0.7, 0.7, 1.]
        );
        assert_eq!(
            material.parameters(1., 128., ColorPolicy::Replace).unwrap(),
            [2., 2., 2., 1.]
        );
        let tint = material
            .parameters(0.25, 255., ColorPolicy::Multiply)
            .unwrap();
        for (actual, expected) in
            tint.into_iter()
                .zip([0.2 * 128. / 255., 0.2 * 64. / 255., 0.2, 200. / 255.])
        {
            assert!((actual - expected).abs() < 1e-6);
        }
        let constant = material
            .parameters(0.75, 128., ColorPolicy::Constant)
            .unwrap();
        assert_eq!(constant, [1., 0.5, 255. / 128., 1.]);
        for (coordinate, divisor) in [
            (f32::NAN, 128.),
            (-0.1, 128.),
            (1.1, 255.),
            (0., 0.),
            (0., 256.),
            (0., f32::INFINITY),
        ] {
            assert!(material
                .parameters(coordinate, divisor, ColorPolicy::Replace)
                .is_err());
        }
        assert_eq!(
            vertex_parameters(0x80402010, 128.),
            ([0.125, 0.25, 0.5], 1.)
        );
        assert_eq!(vertex_parameters(0xff804020, 128.), ([0.25, 0.5, 1.], 1.));
    }

    #[test]
    fn owned_weather_bindings_sample_distinct_local_values_and_reject_opaque_envelopes() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let bytes = std::fs::read(std::path::Path::new(&root).join("ROM/0/125.DAT")).unwrap();
        let archive = Archive::parse(&bytes).unwrap();
        let read = |offset| {
            let program = archive
                .programs
                .iter()
                .find(|p| p.offset == offset)
                .unwrap();
            SkyMaterial::read(&archive, program).unwrap()
        };
        let (thunder, cloud, fine) = (read(0xab3b0), read(0xeb1f0), read(0x10cda0));
        assert_eq!(cloud.constant, [128, 128, 128, 78]);
        assert_eq!(fine.constant, [128, 128, 128, 68]);
        for material in [&thunder, &cloud, &fine] {
            assert_eq!(material.material_word, 0x44);
            assert_eq!(material.curve_names, [*b"kcr1", *b"kcg1", *b"kcb1"]);
            for coordinate in [0., 0.25, 0.5, 0.75, 1.] {
                assert_eq!(
                    material.parameters(coordinate, 128., ColorPolicy::Replace),
                    material.parameters(coordinate, 128., ColorPolicy::Multiply)
                );
            }
        }
        assert_ne!(thunder.curve_offsets, cloud.curve_offsets);
        for (material, expected) in [
            (&thunder, [0.65851814, 0.67999953, 0.69999945]),
            (&cloud, [0.81614804, 0.8199994, 0.81999934]),
            (&fine, [0.274615, 0.27999958, 0.2799988]),
        ] {
            let tint = material
                .parameters(0.5, 128., ColorPolicy::Replace)
                .unwrap();
            for (value, expected) in tint[..3].iter().zip(expected) {
                assert!((value - expected).abs() < 1e-4, "{tint:?}");
            }
        }
        let source = archive
            .programs
            .iter()
            .find(|p| p.offset == 0xeb1f0)
            .unwrap();
        for header in [0x8460, 0x4461, 0x0462, 0x0216, 0x021e] {
            let mut program = source.clone();
            let commands = &mut program.data.sections[1].commands;
            let index = commands.iter().position(|c| c.header == header).unwrap();
            commands.push(commands[index].clone());
            assert!(SkyMaterial::read(&archive, &program).is_err());
            program.data.sections[1].commands.pop();
            program.data.sections[1].commands[index].header |= 0x2000;
            assert!(SkyMaterial::read(&archive, &program).is_err());
        }
        let mut program = source.clone();
        let command = program.data.sections[1]
            .commands
            .iter_mut()
            .find(|c| c.header == 0x8460)
            .unwrap();
        command.data = &[0; 12];
        assert!(SkyMaterial::read(&archive, &program).is_err());
        let mut program = source.clone();
        program.scope = 0;
        assert!(SkyMaterial::read(&archive, &program).is_err());
    }
}
