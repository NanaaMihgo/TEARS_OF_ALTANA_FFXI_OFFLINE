//! Research hypotheses only. Linear alpha interpolation, RGB-byte/255 tint,
//! standard alpha blending and UV increments per caller-supplied step are own
//! preview policies, not calibrated retail execution/lifecycle semantics.
use formats::effect::{Archive, Command, CurvePoint, Scoped, Type5Program};

#[derive(Debug, Clone)]
pub struct WaterPreview {
    pub color: [f32; 4],
    pub uv_increment: [f32; 2],
    pub alpha: Option<Vec<CurvePoint>>,
    /// Full unflagged 0x1e word, if present. No source blend mapping is assigned.
    pub material_word: Option<u32>,
}

fn single<'a>(commands: &'a [Command<'a>], header: u32) -> Result<&'a [u8], String> {
    let candidates = commands
        .iter()
        .filter(|c| c.opcode() == header as u8)
        .collect::<Vec<_>>();
    match candidates.as_slice() {
        [c] if c.header == header => Ok(c.data),
        _ => Err(format!("unsupported/ambiguous preview command {header:#x}")),
    }
}

impl WaterPreview {
    pub fn read(archive: &Archive<'_>, program: &Scoped<Type5Program<'_>>) -> Result<Self, String> {
        let commands = &program.data.sections[1].commands;
        let color: [u8; 4] = single(commands, 0x0216)?
            .try_into()
            .map_err(|_| "bad color span")?;
        let color = color.map(|v| f32::from(v) / 255.);
        let material_word = if commands.iter().any(|c| c.opcode() == 0x1e) {
            Some(u32::from_le_bytes(
                single(commands, 0x021e)?
                    .try_into()
                    .map_err(|_| "bad state span")?,
            ))
        } else {
            None
        };
        let references = commands
            .iter()
            .filter(|c| c.opcode() == 0x2d)
            .collect::<Vec<_>>();
        let alpha = match references.as_slice() {
            [] => None,
            [c] => {
                let reference = c.curve_reference().ok_or("opaque curve form")?;
                if reference.leading_word != 0
                    || reference.trailing_word != 1
                    || reference.name == [0; 4]
                {
                    return Err("unsupported/null preview binding".into());
                }
                let points = &archive
                    .curve_in_scope(program.scope, reference.name)
                    .ok_or("unresolved preview curve")?
                    .data
                    .points;
                if points.iter().any(|p| !(0. ..=1.).contains(&p.value)) {
                    return Err("curve outside preview alpha range".into());
                }
                Some(points.clone())
            }
            _ => return Err("ambiguous preview curve bindings".into()),
        };
        let updates = &program.data.sections[2].commands;
        let mut uv_increment = [0.; 2];
        for (i, header) in [0x0227, 0x0228].into_iter().enumerate() {
            uv_increment[i] = f32::from_le_bytes(
                single(updates, header)?
                    .try_into()
                    .map_err(|_| "bad UV span")?,
            );
            if !uv_increment[i].is_finite() {
                return Err("nonfinite preview UV increment".into());
            }
        }
        Ok(Self {
            color,
            uv_increment,
            alpha,
            material_word,
        })
    }

    /// Own right-continuous linear interpolation at a normalized coordinate.
    /// Step counts are explicit and do not assign seconds or retail frame rate.
    pub fn parameters(
        &self,
        phase: f32,
        steps: f32,
        use_curve: bool,
    ) -> Result<([f32; 4], [f32; 2]), String> {
        if !phase.is_finite()
            || !(0. ..=1.).contains(&phase)
            || !steps.is_finite()
            || !(0. ..=1_000_000.).contains(&steps)
        {
            return Err("invalid preview coordinate/step count".into());
        }
        let mut color = self.color;
        if let Some(points) = self.alpha.as_ref().filter(|_| use_curve) {
            let after = points.partition_point(|p| p.coordinate <= phase);
            color[3] = if after == 0 {
                points[0].value
            } else if after == points.len() {
                points[after - 1].value
            } else {
                let (a, b) = (points[after - 1], points[after]);
                a.value
                    + (b.value - a.value) * ((phase - a.coordinate) / (b.coordinate - a.coordinate))
            };
        }
        let uv = self.uv_increment.map(|v| v * steps);
        if uv.iter().any(|v| !v.is_finite()) {
            return Err("preview UV overflow".into());
        }
        Ok((color, uv))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_preview_coordinates_preserve_knots_and_duplicate_sides() {
        let preview = WaterPreview {
            color: [0.3, 0.4, 0.5, 0.25],
            uv_increment: [0.001, -0.002],
            alpha: Some(vec![
                CurvePoint {
                    coordinate: 0.,
                    value: 0.,
                },
                CurvePoint {
                    coordinate: 0.5,
                    value: 0.2,
                },
                CurvePoint {
                    coordinate: 0.5,
                    value: 0.8,
                },
                CurvePoint {
                    coordinate: 1.,
                    value: 0.4,
                },
            ]),
            material_word: None,
        };
        assert_eq!(preview.parameters(0., 0., true).unwrap().0[3], 0.);
        assert_eq!(preview.parameters(0.25, 0., true).unwrap().0[3], 0.1);
        assert_eq!(preview.parameters(0.5, 0., true).unwrap().0[3], 0.8);
        assert!((preview.parameters(0.75, 0., true).unwrap().0[3] - 0.6).abs() < 1e-6);
        assert_eq!(preview.parameters(1., 0., true).unwrap().0[3], 0.4);
        let (color, uv) = preview.parameters(0.5, 100., false).unwrap();
        assert_eq!(color, preview.color);
        assert!((uv[0] - 0.1).abs() < 1e-6 && (uv[1] + 0.2).abs() < 1e-6);
        for (phase, steps) in [
            (f32::NAN, 0.),
            (-0.1, 0.),
            (1.1, 0.),
            (0., -1.),
            (0., f32::INFINITY),
            (0., 1_000_001.),
        ] {
            assert!(preview.parameters(phase, steps, true).is_err());
        }
    }

    #[test]
    fn owned_water_envelopes_join_local_curves_and_reject_null_binding() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let bytes = std::fs::read(std::path::Path::new(&root).join("ROM/0/125.DAT")).unwrap();
        let archive = Archive::parse(&bytes).unwrap();
        for (tag, alpha) in [(*b"md01", 25.), (*b"ike1", 50.)] {
            let program = archive.programs.iter().find(|p| p.tag == tag).unwrap();
            let preview = WaterPreview::read(&archive, program).unwrap();
            assert_eq!(preview.material_word, (tag == *b"md01").then_some(0x44));
            assert_eq!(
                preview.color,
                [88. / 255., 88. / 255., 88. / 255., alpha / 255.]
            );
            assert_eq!(preview.parameters(0., 0., true).unwrap().0[3], 0.);
            assert!((preview.parameters(1., 0., true).unwrap().0[3] - alpha / 255.).abs() < 1e-5);
        }
        let program = archive.programs.iter().find(|p| p.tag == *b"ma04").unwrap();
        assert!(WaterPreview::read(&archive, program).is_err());
        let bytes = std::fs::read(std::path::Path::new(&root).join("ROM/0/126.DAT")).unwrap();
        let archive = Archive::parse(&bytes).unwrap();
        let program = archive.programs.iter().find(|p| p.tag == *b"umi1").unwrap();
        let preview = WaterPreview::read(&archive, program).unwrap();
        assert!(preview.alpha.is_none());
        assert_eq!(preview.material_word, Some(0x44));
        assert_eq!(preview.color, [128. / 255.; 4]);
    }
}
