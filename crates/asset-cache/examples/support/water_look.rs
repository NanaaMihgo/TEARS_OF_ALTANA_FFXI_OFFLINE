//! Water look policies shared by the program-placed water bakes (27M/27T,
//! moved here unchanged from `bake_cop_water` for re739's `bake_zone_water`).
use engine::water::WaterBlend;
use formats::effect::{Archive, Scoped, Type5Program};

/// A placed surface's vertical extent above this is not treated as water.
pub const FLAT_TOLERANCE: f32 = 0.05;
pub const DIVISOR: f32 = 128.;
pub const STEPS_PER_TICK: f32 = 1.;
/// Fixed own sample coordinate for RGB parameter curves.
pub const RGB_CURVE_COORDINATE: f32 = 0.5;

/// Own linear interpolation of normalized curve points at one coordinate.
pub fn sample(points: &[formats::effect::CurvePoint], at: f32) -> f32 {
    let after = points.partition_point(|p| p.coordinate <= at);
    if after == 0 {
        points[0].value
    } else if after == points.len() {
        points[after - 1].value
    } else {
        let (a, b) = (points[after - 1], points[after]);
        if b.coordinate == a.coordinate {
            b.value
        } else {
            a.value + (b.value - a.value) * ((at - a.coordinate) / (b.coordinate - a.coordinate))
        }
    }
}

/// Program material words read under the policies in the module header.
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    pub tint: [f32; 4],
    pub uv_per_tick: [f32; 2],
    pub blend: WaterBlend,
    pub material_word: Option<u32>,
    pub curve_peak: Option<f32>,
    pub rgb_curves: bool,
    pub unapplied_parameter_curves: usize,
}

pub fn exact<'a>(
    commands: &'a [formats::effect::Command<'a>],
    header: u32,
) -> Result<Option<&'a [u8]>, String> {
    let mut found = commands.iter().filter(|c| c.opcode() == header as u8);
    match (found.next(), found.next()) {
        (None, _) => Ok(None),
        (Some(c), None) if c.header == header => Ok(Some(c.data)),
        _ => Err(format!("unsupported/ambiguous command {header:#x}")),
    }
}

pub fn word(data: &[u8]) -> Result<u32, String> {
    Ok(u32::from_le_bytes(
        data.try_into().map_err(|_| "bad word span")?,
    ))
}

pub fn look(
    archive: &Archive<'_>,
    program: &Scoped<Type5Program<'_>>,
    blend_if_absent: Option<WaterBlend>,
) -> Result<Look, String> {
    let commands = &program.data.sections[1].commands;
    let color = word(exact(commands, 0x0216)?.ok_or("missing colour")?)?.to_le_bytes();
    let material_word = exact(commands, 0x021e)?.map(word).transpose()?;
    let blend = match (material_word, blend_if_absent) {
        (Some(0x44), _) => WaterBlend::Alpha,
        (Some(0x48), _) => WaterBlend::Additive,
        // re742: the subtractive and darkening letters (SPEC-effects §7.2;
        // 'b' differs in its alpha source and stays refused).
        (Some(0x41..=0x43), _) => WaterBlend::Subtractive,
        (Some(0x46 | 0x47), _) => WaterBlend::Darken,
        (None, Some(blend)) => blend,
        (Some(other), _) => return Err(format!("unsupported blend word {other:#x}")),
        (None, None) => return Err("missing blend word".into()),
    };
    let references = commands
        .iter()
        .filter(|c| c.opcode() == 0x2d)
        .collect::<Vec<_>>();
    let curve_peak = match references.as_slice() {
        [] => None,
        [c] => {
            // The plain 0x042d form, or (own 27M policy) a flagged 0x2d form
            // with the same 12-byte layout; the flags/trailing word stay opaque.
            let name: [u8; 4] = match c.data {
                [0, 0, 0, 0, a, b, c, d, _, _, _, _] => [*a, *b, *c, *d],
                _ => return Err("unsupported alpha curve binding".into()),
            };
            let points = &archive
                .curve_in_scope(program.scope, name)
                .ok_or("unresolved alpha curve")?
                .data
                .points;
            if points.is_empty() || points.iter().any(|p| !(0. ..=1.).contains(&p.value)) {
                return Err("alpha curve outside unit range".into());
            }
            Some(points.iter().map(|p| p.value).fold(0., f32::max))
        }
        _ => return Err("ambiguous alpha curves".into()),
    };
    let mut rgb = [None; 3];
    for command in commands
        .iter()
        .filter(|c| (0x60..=0x62).contains(&c.opcode()))
    {
        let reference = command
            .parameter_curve_reference()
            .ok_or("opaque RGB parameter curve form")?;
        let points = &archive
            .curve_in_scope(program.scope, reference.name)
            .ok_or("unresolved RGB parameter curve")?
            .data
            .points;
        if points.is_empty() || points.iter().any(|p| !(0. ..=1.).contains(&p.value)) {
            return Err("RGB parameter curve outside unit range".into());
        }
        let slot = &mut rgb[usize::from(command.opcode() - 0x60)];
        if slot.is_some() {
            return Err("ambiguous RGB parameter curves".into());
        }
        *slot = Some(sample(points, RGB_CURVE_COORDINATE));
    }
    let rgb_curves = match rgb {
        [None, None, None] => false,
        [Some(_), Some(_), Some(_)] => true,
        _ => return Err("partial RGB parameter curve set".into()),
    };
    let unapplied_parameter_curves = commands.iter().filter(|c| c.opcode() == 0x63).count();
    let updates = &program.data.sections[2].commands;
    let mut uv_per_tick = [0.; 2];
    for (i, header) in [0x0227, 0x0228].into_iter().enumerate() {
        if let Some(data) = exact(updates, header)? {
            let value = f32::from_bits(word(data)?) * STEPS_PER_TICK;
            if !value.is_finite() || value.abs() > 1. {
                return Err("unsupported UV increment".into());
            }
            uv_per_tick[i] = value;
        }
    }
    let channel = |b: u8| f32::from(b) / DIVISOR;
    let alpha = curve_peak.unwrap_or_else(|| channel(color[3]).min(1.));
    let rgb: [f32; 3] = std::array::from_fn(|i| match rgb[i] {
        Some(value) => value,
        None => channel(color[i]),
    });
    Ok(Look {
        tint: [rgb[0], rgb[1], rgb[2], alpha],
        uv_per_tick,
        blend,
        material_word,
        curve_peak,
        rgb_curves,
        unapplied_parameter_curves,
    })
}

/// 27T: texture alpha on the GS 0x80 = 1.0 scale (doubled, saturating).
pub fn gs_texture_alpha(surface: &mut engine::surface::MeshSurface) {
    for image in &mut surface.images {
        for pixel in image.pixels.as_chunks_mut::<4>().0 {
            pixel[3] = pixel[3].saturating_mul(2);
        }
    }
}
