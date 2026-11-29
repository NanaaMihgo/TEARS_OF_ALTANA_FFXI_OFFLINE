//! Bake an explicit, always-active static subset of Empyreal Paradox's arena
//! effect programs (ROM3/0/35.DAT) into a NEW private candidate bundle.
//!
//! Research policy, not effect execution: every selected program is treated as
//! permanently active; UV steps (0x0227/0x0228), spin (0x040b), 0x0807 and the
//! lifecycle sections are ignored. Models bind through the opt-in
//! nearest-ancestor policy. The constant 0x0216 word becomes the layer tint
//! (little-endian RGBA bytes / 128, alpha saturated), multiplying packed vertex
//! colour (also / 128). Blend is chosen per program below and is a hypothesis;
//! the 0x021e word is printed but not interpreted. Layers are unlit, fogged and
//! two-sided. Terrain (collision), visual landscape, sky and water are copied
//! unchanged; effect layers never provide collision.
//!
//! `--gs-blend` (27Q, candidate r4) instead reads each program's 0x021e word
//! as a PS2 GS ALPHA register (`(A-B)*C>>7 + D`, Sony "GS User's Manual",
//! ALPHA_1/ALPHA_2: A bits 0-1, B 2-3, C 4-5, D 6-7; 0 = Cs, 1 = Cd, 2 = 0;
//! C 0 = As): 0x44 = (Cs-Cd)*As+Cd alpha, 0x48 = Cs*As+Cd additive and
//! 0x42 = Cd-Cs*As subtractive. Additive and subtractive layers draw without
//! fog; texture alpha is on the same 0x80 = 1.0 scale as vertex colour
//! (doubled, saturating); `bnsp` (an emitter adding nothing) is dropped; the
//! UV steps 0x0227/0x0228 (per 60 Hz tick) and the 0x040b Y spin (radians per
//! tick, about the program's own translation) become V14 animation. Within
//! each arena additive layers come first, then darkening layers. All of it is
//! a hypothesis from the hardware documentation and owned bytes, not
//! executed source behaviour.
use engine::world_effect::{EffectBlend, WorldEffectLayer};
use formats::effect::{Archive, Scoped, Type5Program};
use std::path::Path;
#[allow(dead_code)]
#[path = "support/effect_bake.rs"]
mod effect_bake;

const DAT: &str = "ROM3/0/35.DAT";
const DIVISOR: f32 = 128.;

/// One explicit program per arena: group suffix (prefixed by the arena digit),
/// program tag and caller-selected blend. The order is the draw order inside
/// each arena: alpha layers bottom-up, then additive layers.
#[derive(Debug, Clone, Copy)]
struct Pick {
    group: &'static str,
    tag: &'static [u8; 4],
    blend: EffectBlend,
}

const CORE: [Pick; 10] = [
    pick("wor", b"kro4", EffectBlend::Alpha),
    pick("wor", b"kro3", EffectBlend::Alpha),
    pick("wor", b"kro2", EffectBlend::Alpha),
    pick("wor", b"kro1", EffectBlend::Alpha),
    pick("wor", b"wd07", EffectBlend::Alpha),
    pick("epo", b"gru1", EffectBlend::Additive),
    pick("epo", b"gru0", EffectBlend::Additive),
    pick("epo", b"bnsp", EffectBlend::Additive),
    pick("epo", b"1fog", EffectBlend::Additive),
    pick("epo", b"1zro", EffectBlend::Additive),
];

/// Optional large vertex-colour-only layers (`--with-extras`).
const EXTRAS: [Pick; 2] = [
    pick("epo", b"gsco", EffectBlend::Additive),
    pick("epo", b"cly1", EffectBlend::Additive),
];

const fn pick(group: &'static str, tag: &'static [u8; 4], blend: EffectBlend) -> Pick {
    Pick { group, tag, blend }
}

/// The 27Q blend reading of the 0x021e word (see the module notes).
fn gs_blend(word: u32) -> Result<EffectBlend, String> {
    match word {
        0x44 => Ok(EffectBlend::Alpha),
        0x48 => Ok(EffectBlend::Additive),
        0x42 => Ok(EffectBlend::Subtractive),
        other => Err(format!("unsupported GS blend word {other:#x}")),
    }
}

/// Exactly one command with `header` in `section`, as little-endian floats.
fn floats(
    program: &Type5Program<'_>,
    section: usize,
    header: u32,
) -> Result<Option<Vec<f32>>, String> {
    let mut found = program.sections[section]
        .commands
        .iter()
        .filter(|c| c.opcode() == (header & 0xff) as u8);
    let Some(command) = found.next() else {
        return Ok(None);
    };
    if command.header != header || found.next().is_some() || command.data.len() % 4 != 0 {
        return Err(format!("unsupported/ambiguous {header:#06x}"));
    }
    let values = command
        .data
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect::<Vec<_>>();
    if values.iter().any(|v| !v.is_finite()) {
        return Err(format!("nonfinite {header:#06x}"));
    }
    Ok(Some(values))
}

/// 27Q animation: UV steps in section 2 and a pure Y spin in section 1.
fn animation(program: &Type5Program<'_>) -> Result<engine::world_effect::EffectAnimation, String> {
    let step = |header| -> Result<f32, String> {
        match floats(program, 2, header)?.as_deref() {
            None => Ok(0.),
            Some([v]) => Ok(*v),
            Some(_) => Err(format!("bad UV step {header:#06x}")),
        }
    };
    let uv_per_tick = [step(0x0227)?, step(0x0228)?];
    let spin = match floats(program, 1, 0x040b)?.as_deref() {
        None => None,
        Some([0., y, 0.]) if *y != 0. => {
            let definition = &program.sections[1].commands[0];
            if definition.header != 0x0c01 || definition.data.len() != 44 {
                return Err("unsupported definition for spin".into());
            }
            let at = |i: usize| f32::from_le_bytes(definition.data[i..i + 4].try_into().unwrap());
            // Source Y points down; world keeps x/z and negates y.
            Some(engine::world_effect::Spin {
                pivot: [at(16), -at(20), at(24)],
                turns_per_tick: y / std::f32::consts::TAU,
            })
        }
        Some([0., 0., 0.]) => None,
        Some(_) => Err("only a pure Y spin is supported".to_string())?,
    };
    let animation = engine::world_effect::EffectAnimation { uv_per_tick, spin };
    animation.validate()?;
    Ok(animation)
}

fn text(tag: &[u8]) -> String {
    String::from_utf8_lossy(tag).into_owned()
}

/// Exactly one program tagged `tag` directly in group `group` under `effe`.
fn select<'a, 'b>(
    archive: &'b Archive<'a>,
    group: [u8; 4],
    tag: [u8; 4],
) -> Result<&'b Scoped<Type5Program<'a>>, String> {
    let mut found = archive.programs.iter().filter(|p| {
        let scope = &archive.scopes[p.scope];
        p.tag == tag
            && scope.tag == group
            && scope
                .parent
                .is_some_and(|parent| archive.scopes[parent].tag == *b"effe")
    });
    let program = found
        .next()
        .ok_or_else(|| format!("missing {}/{}", text(&group), text(&tag)))?;
    if found.next().is_some() {
        return Err(format!("ambiguous {}/{}", text(&group), text(&tag)));
    }
    Ok(program)
}

/// Single exact command word; absent or repeated forms reject.
fn word(program: &Type5Program<'_>, header: u32) -> Result<u32, String> {
    let commands = &program.sections[1].commands;
    let mut found = commands
        .iter()
        .filter(|c| c.opcode() == (header & 0xff) as u8);
    let command = found.next().ok_or(format!("missing {header:#06x}"))?;
    if command.header != header || found.next().is_some() || command.data.len() != 4 {
        return Err(format!("unsupported/ambiguous {header:#06x}"));
    }
    Ok(u32::from_le_bytes(command.data.try_into().unwrap()))
}

/// Explicit tint hypothesis: LE bytes as RGBA over `DIVISOR`, alpha saturated.
fn tint(constant: u32) -> [f32; 4] {
    let mut tint = constant.to_le_bytes().map(|b| f32::from(b) / DIVISOR);
    tint[3] = tint[3].min(1.);
    tint
}

struct Labeled {
    arena: usize,
    tag: [u8; 4],
    layer: WorldEffectLayer,
}

fn bake(
    bytes: &[u8],
    literal: &[u8],
    encoded: &[u8],
    picks: &[Pick],
    gs: bool,
) -> Result<Vec<Labeled>, String> {
    let archive = Archive::parse(bytes).map_err(|e| e.to_string())?;
    let mut layers = Vec::new();
    for arena in 1..=3usize {
        for pick in picks {
            let group: [u8; 4] = format!("{arena}{}", pick.group)
                .into_bytes()
                .try_into()
                .map_err(|_| "group tag width")?;
            let program = select(&archive, group, *pick.tag)?;
            let constant = word(&program.data, 0x0216)?;
            let material = word(&program.data, 0x021e)?;
            let (mesh, surface, opacity) = effect_bake::geometry(
                bytes,
                literal,
                encoded,
                &archive,
                program,
                DIVISOR,
                effect_bake::ModelBinding::NearestAncestorRecord,
            )?;
            let mut layer = WorldEffectLayer {
                mesh,
                surface,
                opacity,
                tint: tint(constant),
                blend: pick.blend,
                unlit: true,
                fog: true,
                billboard: None,
                animation: Default::default(),
            };
            if gs {
                layer.blend = gs_blend(material)?;
                layer.fog = layer.blend == EffectBlend::Alpha;
                layer.animation = animation(&program.data)?;
                for image in &mut layer.surface.images {
                    for pixel in image.pixels.as_chunks_mut::<4>().0 {
                        pixel[3] = pixel[3].saturating_mul(2);
                    }
                }
            }
            layer.validate()?;
            let bounds = layer.mesh.bounds().ok_or("empty layer")?;
            let count = layer.mesh.vertices.len() as f32;
            let mean_rgb = layer
                .mesh
                .vertices
                .iter()
                .map(|v| v.color.iter().sum::<f32>() / 3.)
                .sum::<f32>()
                / count;
            let mean_opacity = layer.opacity.iter().sum::<f32>() / count;
            println!(
                "LAYER arena={arena} {}/{} program={:#x} word021e={material:#x} const0216={constant:#010x} tint={:?} blend={:?} fog={} animation={:?} vertices={} images={} vertex_rgb_mean={mean_rgb:.3} vertex_opacity_mean={mean_opacity:.3} bounds={:?}..{:?}",
                text(&group),
                text(pick.tag),
                program.offset,
                layer.tint,
                layer.blend,
                layer.fog,
                layer.animation,
                layer.mesh.vertices.len(),
                layer.surface.images.len(),
                bounds.min,
                bounds.max
            );
            layers.push(Labeled {
                arena,
                tag: *pick.tag,
                layer,
            });
        }
    }
    if gs {
        // Per arena: additive light first, then darkening layers (stable).
        layers.sort_by_key(|l| (l.arena, l.layer.blend == EffectBlend::Subtractive));
    }
    Ok(layers)
}

/// Heights of every non-vertical triangle crossed by the vertical line at x/z.
fn heights(triangles: &[[glam::Vec3; 3]], x: f32, z: f32, mut found: impl FnMut(f32, usize)) {
    for (index, [a, b, c]) in triangles.iter().enumerate() {
        let (min_x, max_x) = (a.x.min(b.x).min(c.x), a.x.max(b.x).max(c.x));
        let (min_z, max_z) = (a.z.min(b.z).min(c.z), a.z.max(b.z).max(c.z));
        if x < min_x || x > max_x || z < min_z || z > max_z {
            continue;
        }
        let det = (b.z - c.z) * (a.x - c.x) + (c.x - b.x) * (a.z - c.z);
        if det.abs() < 1e-9 {
            continue;
        }
        let u = ((b.z - c.z) * (x - c.x) + (c.x - b.x) * (z - c.z)) / det;
        let v = ((c.z - a.z) * (x - c.x) + (a.x - c.x) * (z - c.z)) / det;
        let w = 1. - u - v;
        let eps = -1e-5;
        if u >= eps && v >= eps && w >= eps {
            found(u * a.y + v * b.y + w * c.y, index);
        }
    }
}

fn triangles(mesh: &engine::mesh::MeshData) -> Vec<[glam::Vec3; 3]> {
    mesh.indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|t| t.map(|i| glam::Vec3::from(mesh.vertices[i as usize].position)))
        .collect()
}

fn percentile(sorted: &[f32], p: f32) -> f32 {
    if sorted.is_empty() {
        return f32::NAN;
    }
    sorted[((sorted.len() - 1) as f32 * p).round() as usize]
}

/// Projection check over a 0.5 m grid of each arena's 80×80 collision floor.
fn verify(terrain: &engine::mesh::MeshData, layers: &[Labeled]) -> Result<(), String> {
    let collision = triangles(terrain);
    for arena in 1..=3 {
        let arena_layers = layers
            .iter()
            .filter(|l| l.arena == arena)
            .collect::<Vec<_>>();
        let floor_layer = arena_layers
            .iter()
            .find(|l| l.tag == *b"wd07")
            .ok_or("arena without wd07")?;
        // Arena centre from wd07's placed bounds (x/z) and the collision floor.
        let b = floor_layer.layer.mesh.bounds().ok_or("empty wd07")?;
        let (cx, cz) = ((b.min[0] + b.max[0]) / 2., (b.min[2] + b.max[2]) / 2.);
        let cy = b.max[1];
        let band = |t: &[glam::Vec3; 3]| {
            t.iter().all(|p| {
                (p.x - cx).abs() <= 41. && (p.z - cz).abs() <= 41. && (p.y - cy).abs() <= 3.
            })
        };
        let floor = collision
            .iter()
            .copied()
            .filter(|t| band(t))
            .collect::<Vec<_>>();
        let all = arena_layers
            .iter()
            .flat_map(|l| triangles(&l.layer.mesh))
            .collect::<Vec<_>>();
        let disc = triangles(&floor_layer.layer.mesh);
        let (mut points, mut covered6, mut within, mut above) = (0usize, 0usize, 0usize, 0usize);
        let (mut disc_within, mut disc_hit) = (0usize, 0usize);
        let mut offsets = Vec::new();
        let mut disc_offsets = Vec::new();
        let (mut floor_min, mut floor_max) = (f32::INFINITY, f32::NEG_INFINITY);
        for i in 0..160 {
            for j in 0..160 {
                let x = cx - 40. + 0.25 + i as f32 * 0.5;
                let z = cz - 40. + 0.25 + j as f32 * 0.5;
                let mut top = None::<f32>;
                heights(&floor, x, z, |y, _| {
                    top = Some(top.map_or(y, |t| t.max(y)));
                });
                let Some(y) = top else { continue };
                points += 1;
                floor_min = floor_min.min(y);
                floor_max = floor_max.max(y);
                let (mut near6, mut below, mut over) = (false, None::<f32>, false);
                heights(&all, x, z, |h, _| {
                    near6 |= (h - y).abs() <= 6.;
                    if h <= y + 0.01 {
                        below = Some(below.map_or(h, |b| b.max(h)));
                    } else if h <= y + 2. {
                        over = true;
                    }
                });
                covered6 += usize::from(near6);
                above += usize::from(over);
                if let Some(h) = below {
                    let d = y - h;
                    offsets.push(d);
                    within += usize::from(d <= 0.15);
                }
                let mut disc_top = None::<f32>;
                heights(&disc, x, z, |h, _| {
                    if h <= y + 0.01 {
                        disc_top = Some(disc_top.map_or(h, |b| b.max(h)));
                    }
                });
                if let Some(h) = disc_top {
                    disc_hit += 1;
                    disc_offsets.push(y - h);
                    disc_within += usize::from(y - h <= 0.15);
                }
            }
        }
        offsets.sort_by(f32::total_cmp);
        disc_offsets.sort_by(f32::total_cmp);
        let pct = |n: usize| 100. * n as f64 / points.max(1) as f64;
        println!(
            "VERIFY arena={arena} centre=({cx:.1},{cy:.2},{cz:.1}) collision_tris={} floor_points={points} floor_y={floor_min:.3}..{floor_max:.3}",
            floor.len()
        );
        println!(
            "VERIFY arena={arena} all_layers: any_surface_within_6={covered6} ({:.1}%) topmost_below_within_0.15={within} ({:.1}%) with_surface_below={} ({:.1}%) offset_below min/p50/p95/max={:.3}/{:.3}/{:.3}/{:.3} points_with_surface_0.01..2_above_floor={above} ({:.1}%)",
            pct(covered6),
            pct(within),
            offsets.len(),
            pct(offsets.len()),
            percentile(&offsets, 0.),
            percentile(&offsets, 0.5),
            percentile(&offsets, 0.95),
            percentile(&offsets, 1.),
            pct(above)
        );
        println!(
            "VERIFY arena={arena} wd07_only: surface_below={disc_hit} ({:.1}%) within_0.15={disc_within} ({:.1}%) offset min/p50/p95/max={:.3}/{:.3}/{:.3}/{:.3}",
            pct(disc_hit),
            pct(disc_within),
            percentile(&disc_offsets, 0.),
            percentile(&disc_offsets, 0.5),
            percentile(&disc_offsets, 0.95),
            percentile(&disc_offsets, 1.)
        );
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1).collect::<Vec<_>>();
    // Alternative blend hypothesis: every selected layer alpha-blended.
    let all_alpha = if let Some(i) = args.iter().position(|a| a == "--all-alpha") {
        args.remove(i);
        true
    } else {
        false
    };
    let gs = if let Some(i) = args.iter().position(|a| a == "--gs-blend") {
        args.remove(i);
        true
    } else {
        false
    };
    let extras = if let Some(i) = args.iter().position(|a| a == "--with-extras") {
        args.remove(i);
        true
    } else {
        false
    };
    // Diagnostic subset (comma-separated program tags), e.g. --only wd07,gru0.
    let only = if let Some(i) = args.iter().position(|a| a == "--only") {
        if i + 1 >= args.len() {
            return Err("--only needs a tag list".into());
        }
        let list = args.remove(i + 1);
        args.remove(i);
        Some(list.split(',').map(str::to_owned).collect::<Vec<_>>())
    } else {
        None
    };
    if args.len() != 2 {
        return Err("bake_paradox_floors [--gs-blend] [--all-alpha] [--with-extras] [--only TAG,..] <input Paradox bundle without effects> <NEW output bundle>".into());
    }
    if gs && all_alpha {
        return Err("--gs-blend and --all-alpha are exclusive".into());
    }
    let root = std::path::PathBuf::from(
        std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?,
    )
    .canonicalize()
    .map_err(|e| e.to_string())?;
    let bytes = std::fs::read(root.join(DAT)).map_err(|e| e.to_string())?;
    let literal = std::fs::read(root.join("ROM/0/75.DAT")).map_err(|e| e.to_string())?;
    let encoded = std::fs::read(root.join("ROM/0/126.DAT")).map_err(|e| e.to_string())?;
    let input = asset_cache::bundle::ExplorationBundle::read(Path::new(&args[0]))?;
    if input.zone != effect_bake::identity(&bytes) {
        return Err("Paradox source/cache world identity differs".into());
    }
    if !input.world_effects.is_empty() {
        return Err("input already contains world effects".into());
    }
    let out = Path::new(&args[1]);
    if out.exists() {
        return Err("output exists; only NEW bundles are written".into());
    }
    let parent = out
        .parent()
        .ok_or("output needs parent")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if parent.starts_with(&root)
        || (parent.starts_with(&repo) && !parent.starts_with(repo.join("target")))
    {
        return Err("output must be outside the owned installation and repository sources".into());
    }
    let mut picks = CORE.to_vec();
    if extras {
        // Extras are additive and drawn after each arena's core layers.
        picks.extend(EXTRAS);
    }
    if all_alpha {
        for pick in &mut picks {
            pick.blend = EffectBlend::Alpha;
        }
    }
    if gs {
        // bnsp has RGB 0 under its own word and carries emitter commands.
        picks.retain(|p| p.tag != b"bnsp");
    }
    if let Some(only) = &only {
        picks.retain(|p| only.iter().any(|t| t.as_bytes() == p.tag));
        if picks.len() != only.len() {
            return Err("--only names an unselected tag".into());
        }
    }
    let layers = bake(&bytes, &literal, &encoded, &picks, gs)?;
    let vertices = layers
        .iter()
        .map(|l| l.layer.mesh.vertices.len())
        .sum::<usize>();
    if layers.len() > engine::world_effect::MAX_LAYERS {
        return Err("too many world effect layers".into());
    }
    let mut bundle = asset_cache::bundle::ExplorationBundle::read(Path::new(&args[0]))?;
    bundle.world_effects = layers.iter().map(|l| l.layer.clone()).collect();
    bundle.write(out)?;
    let loaded = asset_cache::bundle::ExplorationBundle::read(out)?;
    if loaded.zone != input.zone
        || loaded.terrain != input.terrain
        || loaded.visual != input.visual
        || loaded.sky != input.sky
        || loaded.water != input.water
        // re924: the new layers in their encoded form (a layer surface's
        // per-vertex `opacity` is not stored; see add_sky).
        || loaded.world_effects.len() != bundle.world_effects.len()
        || loaded.encode()? != bundle.encode()?
    {
        return Err("Paradox floor bake changed cached world/presentation data".into());
    }
    println!(
        "Paradox floor bake verified; zone={:016x}; layers={} vertices={vertices}; terrain(collision) triangles {} unchanged; explicit always-active subset ({}), lifecycle ignored, unlit/two-sided; runtime needs no owned DAT",
        loaded.zone,
        loaded.world_effects.len(),
        loaded.terrain.indices.len() / 3,
        if gs {
            "27Q GS blend words, fog off for additive/subtractive, UV scroll and spin"
        } else {
            "26Z caller blend, fogged, UV/spin ignored"
        }
    );
    let relabeled = layers
        .into_iter()
        .zip(loaded.world_effects)
        .map(|(l, layer)| Labeled { layer, ..l })
        .collect::<Vec<_>>();
    if relabeled.iter().any(|l| l.tag == *b"wd07") {
        verify(&loaded.terrain, &relabeled)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gs_blend_words_follow_the_alpha_register_fields() {
        // (A-B)*C + D with A,B,D in {Cs=0, Cd=1, 0=2} and C = As (0).
        let fields = |w: u32| (w & 3, (w >> 2) & 3, (w >> 4) & 3, (w >> 6) & 3);
        assert_eq!(fields(0x44), (0, 1, 0, 1));
        assert_eq!(fields(0x48), (0, 2, 0, 1));
        assert_eq!(fields(0x42), (2, 0, 0, 1));
        assert_eq!(gs_blend(0x44).unwrap(), EffectBlend::Alpha);
        assert_eq!(gs_blend(0x48).unwrap(), EffectBlend::Additive);
        assert_eq!(gs_blend(0x42).unwrap(), EffectBlend::Subtractive);
        for other in [0x41, 0x46, 0x8064, 0] {
            assert!(gs_blend(other).is_err());
        }
    }

    #[test]
    fn tint_policy_is_little_endian_rgba_over_128_with_saturated_alpha() {
        assert_eq!(tint(0x80323232), [50. / 128., 50. / 128., 50. / 128., 1.]);
        assert_eq!(tint(0xff000080), [1., 0., 0., 1.]);
        assert_eq!(tint(0x32443a1e)[3], 50. / 128.);
    }

    #[test]
    fn vertical_heights_interpolate_and_skip_vertical_or_outside_triangles() {
        let tri = [
            glam::Vec3::new(0., 0., 0.),
            glam::Vec3::new(2., 2., 0.),
            glam::Vec3::new(0., 0., 2.),
        ];
        let wall = [
            glam::Vec3::new(0., 0., 0.),
            glam::Vec3::new(0., 5., 0.),
            glam::Vec3::new(0., 0., 5.),
        ];
        let mut found = Vec::new();
        heights(&[tri, wall], 0.5, 0.5, |y, i| found.push((y, i)));
        assert_eq!(found, [(0.5, 0)]);
        found.clear();
        heights(&[tri], 3., 3., |y, i| found.push((y, i)));
        assert!(found.is_empty());
    }

    #[test]
    fn owned_selection_resolves_one_program_per_arena_and_bakes_parent_models() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let root = Path::new(&root);
        let bytes = std::fs::read(root.join(DAT)).unwrap();
        let archive = Archive::parse(&bytes).unwrap();
        for (group, offset) in [
            (*b"1wor", 0x4db2e0),
            (*b"2wor", 0x4e5c80),
            (*b"3wor", 0x4e98a0),
        ] {
            assert_eq!(select(&archive, group, *b"wd07").unwrap().offset, offset);
        }
        assert!(select(&archive, *b"1epo", *b"wd07").is_err());
        let wd07 = select(&archive, *b"1wor", *b"wd07").unwrap();
        assert_eq!(word(&wd07.data, 0x0216).unwrap(), 0x80323232);
        assert_eq!(word(&wd07.data, 0x021e).unwrap(), 0x42);
        assert!(word(&wd07.data, 0x040b).is_err());
        let layers = bake(
            &bytes,
            &std::fs::read(root.join("ROM/0/75.DAT")).unwrap(),
            &std::fs::read(root.join("ROM/0/126.DAT")).unwrap(),
            &CORE,
            false,
        )
        .unwrap();
        assert_eq!(layers.len(), 30);
        // The three arenas are translated copies of one another.
        let first = |arena| {
            layers
                .iter()
                .find(|l| l.arena == arena && l.tag == *b"wd07")
                .unwrap()
                .layer
                .mesh
                .bounds()
                .unwrap()
        };
        let (a, b) = (first(1), first(2));
        for axis in 0..3 {
            let size = |v: &engine::mesh::Bounds| v.max[axis] - v.min[axis];
            assert!((size(&a) - size(&b)).abs() < 1e-3);
        }
    }

    #[test]
    fn owned_gs_policy_reads_blend_words_animation_and_orders_darkening_last() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let root = Path::new(&root);
        let bytes = std::fs::read(root.join(DAT)).unwrap();
        let mut picks = CORE.to_vec();
        picks.retain(|p| p.tag != b"bnsp");
        let layers = bake(
            &bytes,
            &std::fs::read(root.join("ROM/0/75.DAT")).unwrap(),
            &std::fs::read(root.join("ROM/0/126.DAT")).unwrap(),
            &picks,
            true,
        )
        .unwrap();
        assert_eq!(layers.len(), 27);
        for arena in 1..=3 {
            let order = layers
                .iter()
                .filter(|l| l.arena == arena)
                .map(|l| (text(&l.tag), l.layer.blend))
                .collect::<Vec<_>>();
            let expected = [
                ("gru1", EffectBlend::Additive),
                ("gru0", EffectBlend::Additive),
                ("1fog", EffectBlend::Additive),
                ("kro4", EffectBlend::Subtractive),
                ("kro3", EffectBlend::Subtractive),
                ("kro2", EffectBlend::Subtractive),
                ("kro1", EffectBlend::Subtractive),
                ("wd07", EffectBlend::Subtractive),
                ("1zro", EffectBlend::Subtractive),
            ]
            .map(|(t, b)| (t.to_string(), b));
            assert_eq!(order, expected);
        }
        let find = |arena, tag: &[u8; 4]| {
            &layers
                .iter()
                .find(|l| l.arena == arena && l.tag == *tag)
                .unwrap()
                .layer
        };
        assert!(layers.iter().all(|l| !l.layer.fog));
        let wd07 = find(1, b"wd07");
        assert_eq!(wd07.animation.uv_per_tick, [0., -0.0004999997]);
        assert!(wd07.animation.spin.is_none());
        let kro1 = find(1, b"kro1").animation.spin.unwrap();
        assert_eq!(kro1.pivot, [520., 1., 520.]);
        assert!((kro1.turns_per_tick * std::f32::consts::TAU + 0.0004363199).abs() < 1e-9);
        assert_eq!(find(2, b"kro1").animation.spin.unwrap().pivot[0], -520.);
        assert_eq!(find(1, b"gru0").animation.uv_per_tick, [0., -0.0004999973]);
        assert!(find(1, b"1fog").animation.is_static());
        // Texture alpha is doubled onto the 0x80 = 1.0 scale.
        let r3 = bake(
            &bytes,
            &std::fs::read(root.join("ROM/0/75.DAT")).unwrap(),
            &std::fs::read(root.join("ROM/0/126.DAT")).unwrap(),
            &[pick("wor", b"wd07", EffectBlend::Alpha)],
            false,
        )
        .unwrap();
        let before = &r3[0].layer.surface.images[0].pixels;
        let after = &wd07.surface.images[0].pixels;
        assert!(before
            .as_chunks::<4>()
            .0
            .iter()
            .zip(after.as_chunks::<4>().0)
            .all(|(a, b)| a[..3] == b[..3] && b[3] == a[3].saturating_mul(2)));
    }
}
