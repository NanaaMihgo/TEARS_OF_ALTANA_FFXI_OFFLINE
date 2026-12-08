//! Bake explicitly selected pond presentation into an existing private cache.
//! Selected alpha coordinates and UV steps/second are own policies. Retail
//! source timing, activation, material words and water collision stay unassigned.
use engine::water::{WaterBlend, WaterLayer};
use formats::effect::Archive;
use std::path::Path;

#[allow(dead_code)]
#[path = "support/effect_bake.rs"]
mod effect_bake;
#[allow(dead_code)]
#[path = "support/water_preview.rs"]
mod water_preview;

#[derive(Clone, Copy)]
struct Policy {
    divisor: f32,
    alpha_coordinate: f32,
    steps_per_second: f32,
    blend: WaterBlend,
}

fn bake_layer(
    bytes: &[u8],
    literal: &[u8],
    encoded: &[u8],
    offset: usize,
    policy: Policy,
) -> Result<WaterLayer, String> {
    let Policy {
        divisor,
        alpha_coordinate,
        steps_per_second,
        blend,
    } = policy;
    if !matches!(divisor, 128. | 255.)
        || !steps_per_second.is_finite()
        || !(0. ..=1000.).contains(&steps_per_second)
    {
        return Err("select byte divisor 128/255 and finite UV steps/second in 0..1000".into());
    }
    let archive = Archive::parse_program(bytes, offset).map_err(|e| e.to_string())?;
    let program = archive
        .programs
        .iter()
        .find(|p| p.offset == offset)
        .ok_or("selected water program offset not found")?;
    let material = water_preview::WaterPreview::read(&archive, program)?;
    let (mut tint, _) = material.parameters(alpha_coordinate, 0., true)?;
    // Float curve alpha stays in its unit range; only constant RGB changes
    // divisor. The preview's no-curve constant alpha uses the selected divisor.
    for value in &mut tint[..3] {
        *value *= 255. / divisor;
    }
    if material.alpha.is_none() {
        tint[3] = (tint[3] * (255. / divisor)).min(1.);
    }
    let (mesh, surface, opacity) = effect_bake::geometry(
        bytes,
        literal,
        encoded,
        &archive,
        program,
        divisor,
        effect_bake::ModelBinding::UniquePaddedName,
    )?;
    let bounds = mesh.bounds().ok_or("empty water geometry")?;
    if bounds.max[1] - bounds.min[1] > 0.0001 {
        return Err("selected water is not a horizontal placed surface".into());
    }
    let layer = WaterLayer {
        mesh,
        surface,
        opacity,
        tint,
        // Current host simulation advances at 60 Hz. This rate is explicitly
        // chosen by the caller, not inferred from opaque source duration fields.
        uv_per_tick: material.uv_increment.map(|v| v * (steps_per_second / 60.)),
        blend,
    };
    layer.validate()?;
    println!("OWN water program={offset:#x} scope={:#x} vertices={} images={} bounds={bounds:?} source_material_word={:?} divisor={divisor} alpha_coordinate={alpha_coordinate} steps_per_second={steps_per_second} tint={:?} UV/tick={:?} blend={blend:?}; world anchored, always active, scene lighting/fog; source lifecycle/collision unassigned",archive.scopes[program.scope].offset,layer.mesh.vertices.len(),layer.surface.images.len(),material.material_word,layer.tint,layer.uv_per_tick);
    Ok(layer)
}

fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() == 2 && args[0] == "--list-supported" {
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
            return Err("water source must be inside owned root".into());
        }
        let bytes = std::fs::read(source).map_err(|e| e.to_string())?;
        let literal = std::fs::read(root.join("ROM/0/75.DAT")).map_err(|e| e.to_string())?;
        let encoded = std::fs::read(root.join("ROM/0/126.DAT")).map_err(|e| e.to_string())?;
        let mut offsets = Vec::new();
        for record in formats::rom::walk_chunks(&bytes)
            .map_err(|e| e.to_string())?
            .iter()
            .filter(|r| r.declared & 0x7f == 5)
        {
            let Ok(archive) = Archive::parse_program(&bytes, record.offset) else {
                continue;
            };
            let program = &archive.programs[0];
            if water_preview::WaterPreview::read(&archive, program).is_err() {
                continue;
            }
            match bake_layer(
                &bytes,
                &literal,
                &encoded,
                program.offset,
                Policy {
                    divisor: 128.,
                    alpha_coordinate: 1.,
                    steps_per_second: 60.,
                    blend: WaterBlend::Alpha,
                },
            ) {
                Ok(_) => offsets.push(format!("0x{:x}", program.offset)),
                Err(error) => println!(
                    "UNSUPPORTED candidate offset={:#x} tag={:?}: {error}",
                    program.offset, program.tag
                ),
            }
        }
        println!("SUPPORTED presentation offsets={}; discovery does not select source activation/lifecycle",offsets.join(","));
        return Ok(());
    }
    if args.len() != 8 {
        return Err("add_water <input bundle> <relative owned DAT> <comma-separated hex program offsets> <128|255> <alpha coordinate 0..1> <UV steps/second 0..1000> <alpha|additive> <NEW output bundle>".into());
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
        return Err("water source must be inside owned root".into());
    }
    let bytes = std::fs::read(&source).map_err(|e| e.to_string())?;
    let offsets = args[2]
        .split(',')
        .map(|v| {
            usize::from_str_radix(v.strip_prefix("0x").unwrap_or(v), 16).map_err(|e| e.to_string())
        })
        .collect::<Result<Vec<_>, _>>()?;
    if offsets.is_empty()
        || offsets.len() > engine::water::MAX_LAYERS
        || offsets
            .iter()
            .copied()
            .collect::<std::collections::HashSet<_>>()
            .len()
            != offsets.len()
    {
        return Err("select 1..256 distinct program offsets".into());
    }
    let divisor = args[3].parse::<f32>().map_err(|e| e.to_string())?;
    let coordinate = args[4].parse::<f32>().map_err(|e| e.to_string())?;
    let steps_per_second = args[5].parse::<f32>().map_err(|e| e.to_string())?;
    let blend = match args[6].as_str() {
        "alpha" => WaterBlend::Alpha,
        "additive" => WaterBlend::Additive,
        _ => return Err("select alpha or additive".into()),
    };
    let mut bundle = asset_cache::bundle::ExplorationBundle::read(Path::new(&args[0]))?;
    if bundle.zone != effect_bake::zone_key(&source, &bytes) {
        return Err("water source does not match cached world identity".into());
    }
    if !bundle.water.is_empty() {
        return Err("input bundle already contains water".into());
    }
    let literal = std::fs::read(root.join("ROM/0/75.DAT")).map_err(|e| e.to_string())?;
    let encoded = std::fs::read(root.join("ROM/0/126.DAT")).map_err(|e| e.to_string())?;
    for offset in offsets {
        bundle.water.push(bake_layer(
            &bytes,
            &literal,
            &encoded,
            offset,
            Policy {
                divisor,
                alpha_coordinate: coordinate,
                steps_per_second,
                blend,
            },
        )?);
    }
    bundle.write(Path::new(&args[7]))?;
    let loaded = asset_cache::bundle::ExplorationBundle::read(Path::new(&args[7]))?;
    if loaded.zone != bundle.zone
        || loaded.terrain != bundle.terrain
        || loaded.visual != bundle.visual
        || loaded.sky != bundle.sky
        // The new layers in their encoded form: a water surface's per-vertex
        // `opacity` is not stored (see add_sky), so a read-back layer has the
        // default there and a struct comparison failed after a correct write.
        || loaded.water.len() != bundle.water.len()
        || loaded.encode()? != bundle.encode()?
    {
        return Err("water upgrade changed cached world/sky/water data".into());
    }
    println!(
        "V9 water upgrade verified; zone={:016x}; layers={}; runtime needs no owned DAT",
        loaded.zone,
        loaded.water.len()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn owned_ponds_retain_scoped_images_positions_and_explicit_parameters() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = Path::new(&root);
        let bytes = std::fs::read(root.join("ROM/0/125.DAT")).unwrap();
        let literal = std::fs::read(root.join("ROM/0/75.DAT")).unwrap();
        let encoded = std::fs::read(root.join("ROM/0/126.DAT")).unwrap();
        for (offset, count, height, alpha) in [
            (0x9d960, 957, -25.828651, 0.19608016),
            (0x9f060, 123, -24.900005, 0.098040104),
        ] {
            let water = bake_layer(
                &bytes,
                &literal,
                &encoded,
                offset,
                Policy {
                    divisor: 255.,
                    alpha_coordinate: 1.,
                    steps_per_second: 60.,
                    blend: WaterBlend::Alpha,
                },
            )
            .unwrap();
            assert_eq!(water.mesh.vertices.len(), count);
            assert_eq!(
                water.surface.images.len(),
                1,
                "prune unrelated world images"
            );
            assert!(water
                .mesh
                .vertices
                .iter()
                .all(|v| (v.position[1] - height).abs() < 1e-5));
            assert!((water.tint[3] - alpha).abs() < 1e-6);
            let static_water = bake_layer(
                &bytes,
                &literal,
                &encoded,
                offset,
                Policy {
                    divisor: 128.,
                    alpha_coordinate: 0.,
                    steps_per_second: 0.,
                    blend: WaterBlend::Additive,
                },
            )
            .unwrap();
            assert_eq!(static_water.tint[3], 0.);
            assert_eq!(static_water.uv_per_tick, [0.; 2]);
            assert_eq!(water.mesh.indices, static_water.mesh.indices);
        }
        for offset in [0x9d961, 0x10cda0] {
            assert!(bake_layer(
                &bytes,
                &literal,
                &encoded,
                offset,
                Policy {
                    divisor: 255.,
                    alpha_coordinate: 1.,
                    steps_per_second: 60.,
                    blend: WaterBlend::Alpha
                }
            )
            .is_err());
        }
        assert!(bake_layer(
            &bytes,
            &literal,
            &encoded,
            0x9d960,
            Policy {
                divisor: 255.,
                alpha_coordinate: f32::NAN,
                steps_per_second: 60.,
                blend: WaterBlend::Alpha
            }
        )
        .is_err());
    }
}
