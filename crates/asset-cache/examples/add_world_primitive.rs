//! Add one explicitly selected static primitive presentation to a private cache.
//! This does not interpret source activation, billboard or effect lifecycle.
use engine::world_effect::{EffectBlend, WorldEffectLayer};
use std::path::Path;
#[allow(dead_code)]
#[path = "support/effect_bake.rs"]
mod effect_bake;

fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if !matches!(args.len(), 9 | 10) {
        return Err("add_world_primitive <input bundle> <relative owned DAT> <hex program> <hex type33 record> <group> <normalized|texels> <128|255> <alpha|additive> [static|vertical|spherical] <NEW private output bundle>".into());
    }
    let root = std::path::PathBuf::from(
        std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?,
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
    let bytes = std::fs::read(source).map_err(|e| e.to_string())?;
    let mut bundle = asset_cache::bundle::ExplorationBundle::read(Path::new(&args[0]))?;
    if bundle.zone != effect_bake::identity(&bytes) {
        return Err("source/cache world identity differs".into());
    }
    if !bundle.world_effects.is_empty() {
        return Err("input already contains world effects".into());
    }
    let hex = |s: &str| {
        usize::from_str_radix(s.strip_prefix("0x").unwrap_or(s), 16).map_err(|e| e.to_string())
    };
    let archive = formats::effect::Archive::parse(&bytes).map_err(|e| e.to_string())?;
    let offset = hex(&args[2])?;
    let program = archive
        .programs
        .iter()
        .find(|p| p.offset == offset)
        .ok_or("selected program missing")?;
    let uv_units = match args[5].as_str() {
        "normalized" => effect_bake::UvUnits::Normalized,
        "texels" => effect_bake::UvUnits::Texels,
        _ => return Err("explicit normalized/texels UV policy required".into()),
    };
    let (mesh, surface, opacity) = effect_bake::primitive_geometry(
        &bytes,
        &archive,
        program,
        effect_bake::PrimitiveSelection {
            record: hex(&args[3])?,
            group: args[4].parse::<usize>().map_err(|e| e.to_string())?,
            uv_units,
            divisor: args[6].parse::<f32>().map_err(|e| e.to_string())?,
        },
    )?;
    let blend = match args[7].as_str() {
        "alpha" => EffectBlend::Alpha,
        "additive" => EffectBlend::Additive,
        _ => return Err("explicit alpha/additive policy required".into()),
    };
    let facing = if args.len() == 10 {
        args[8].as_str()
    } else {
        "static"
    };
    let billboard = match facing {
        "static" => None,
        "vertical" | "spherical" => Some(effect_bake::primitive_billboard(
            program,
            &mesh,
            if facing == "vertical" {
                engine::world_effect::BillboardMode::Vertical
            } else {
                engine::world_effect::BillboardMode::Spherical
            },
        )?),
        _ => return Err("explicit static/vertical/spherical policy required".into()),
    };
    bundle.world_effects.push(WorldEffectLayer {
        mesh,
        surface,
        opacity,
        tint: [1.; 4],
        blend,
        unlit: true,
        fog: true,
        billboard,
        animation: Default::default(),
    });
    let out = Path::new(args.last().unwrap());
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
    {
        return Err("world primitive upgrade changed cached world/presentation data".into());
    }
    println!("World primitive upgrade verified; zone={:016x}; layers={}; facing={facing}; explicit always-active world placement, unlit/scene fog, two-sided; source animation/billboard flags/selector/material/lifecycle unassigned; runtime needs no owned DAT",loaded.zone,loaded.world_effects.len());
    Ok(())
}
