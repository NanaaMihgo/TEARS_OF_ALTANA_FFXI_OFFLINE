//! Explicit owned local casting plane and impact mesh for authored host-phase Stone presentation.
//! No retail spell dispatch, effect generation or source lifecycle is inferred.
use engine::world_effect::{Billboard, BillboardMode, EffectBlend, WorldEffectLayer};
use std::path::Path;
#[allow(dead_code)]
#[path = "support/effect_bake.rs"]
mod effect_bake;
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 5 {
        return Err("add_stone_visuals <input bundle> <relative owned DAT> <hex casting type31 record> <hex impact type31 record> <NEW private output bundle>".into());
    }
    let root = std::path::PathBuf::from(
        std::env::var_os("FFXI_DATA_DIR").ok_or("owned FFXI_DATA_DIR required")?,
    )
    .canonicalize()
    .map_err(|e| e.to_string())?;
    let source = root
        .join(&args[1])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if !source.starts_with(&root) {
        return Err("source outside owned root".into());
    }
    if std::fs::metadata(&source).map_err(|e| e.to_string())?.len() > 8 * 1024 * 1024 {
        return Err("source exceeds 8MiB bound".into());
    }
    let bytes = std::fs::read(source).map_err(|e| e.to_string())?;
    let mut bundle = asset_cache::bundle::ExplorationBundle::read(Path::new(&args[0]))?;
    if bundle.stone_visuals.is_some() {
        return Err("input already has Stone visuals".into());
    }
    let layer = |arg: &str, casting: bool| -> Result<WorldEffectLayer, String> {
        let record = usize::from_str_radix(arg.strip_prefix("0x").unwrap_or(arg), 16)
            .map_err(|e| e.to_string())?;
        let bake = effect_bake::triangle_geometry(
            &bytes,
            effect_bake::TriangleSelection {
                record,
                group: 0,
                first_triangle: 0,
                triangle_count: if casting { 2 } else { 20 },
                uv_units: effect_bake::UvUnits::Normalized,
                divisor: 128.,
            },
        )?;
        if bake.skipped_degenerate != 0 {
            return Err("selected Stone geometry contains degenerate triangles".into());
        }
        let normal = bake.mesh.vertices[0].normal;
        Ok(WorldEffectLayer {
            mesh: bake.mesh,
            surface: bake.surface,
            opacity: bake.opacity,
            tint: [1.; 4],
            blend: if casting {
                EffectBlend::Additive
            } else {
                EffectBlend::Alpha
            },
            unlit: true,
            fog: true,
            billboard: casting.then_some(Billboard {
                pivot: [0.; 3],
                normal,
                mode: BillboardMode::Spherical,
            }),
            animation: Default::default(),
        })
    };
    bundle.stone_visuals = Some(engine::spell_effect::StoneVisuals {
        casting: layer(&args[2], true)?,
        impact: layer(&args[3], false)?,
    });
    let out = Path::new(&args[4]);
    let parent = out
        .parent()
        .ok_or("output needs parent")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if parent.starts_with(&repo) || parent.starts_with(&root) {
        return Err("output must be outside repository and owned installation".into());
    }
    bundle.write(out)?;
    let loaded = asset_cache::bundle::ExplorationBundle::read(out)?;
    if loaded.zone != bundle.zone
        || loaded.terrain != bundle.terrain
        || loaded.visual != bundle.visual
        || loaded.sky != bundle.sky
        || loaded.water != bundle.water
        || loaded.world_effects != bundle.world_effects
        || loaded.cure_visuals != bundle.cure_visuals
        || loaded.stone_visuals != bundle.stone_visuals
        || loaded.font != bundle.font
    {
        return Err("Stone upgrade changed retained cache values".into());
    }
    println!("PASS V13 Stone visual upgrade; zone={:016x}; casting={} impact={}; explicit group0/2 casting triangles/20 impact triangles/normalizedUV/byte128; casting Additive/spherical, impact Alpha/3D; unlit/fog; viewer authors saved host-phase scaling/player or target attachment, source dispatch/material/lifecycle unassigned; no DAT needed at runtime",bundle.zone,args[2],args[3]);
    Ok(())
}
