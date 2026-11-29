//! Attach an explicitly selected owned sky under caller-selected presentation
//! policies. This is not a source weather dispatcher. Outputs remain private;
//! an existing cache or DAT is never replaced.
use engine::sky::{CurveMode, SkyBlend, SkyColor, SkyLayer};
use formats::effect::Archive;
use std::path::Path;

#[allow(dead_code)]
#[path = "support/effect_bake.rs"]
mod effect_bake;
#[allow(dead_code)]
#[path = "support/sky_material.rs"]
mod sky_material;
use effect_bake::identity;

fn bake_layer(
    bytes: &[u8],
    literal: &[u8],
    encoded: &[u8],
    offset: usize,
    divisor: f32,
    mode: CurveMode,
    blend: SkyBlend,
) -> Result<SkyLayer, String> {
    if !matches!(divisor, 128. | 255.) {
        return Err("byte divisor must be128 or255".into());
    }
    let archive = Archive::parse(bytes).map_err(|e| e.to_string())?;
    let program = archive
        .programs
        .iter()
        .find(|p| p.offset == offset)
        .ok_or("selected program offset not found")?;
    let material = sky_material::SkyMaterial::read(&archive, program)?;
    let (mesh, surface, opacity) = effect_bake::geometry(
        bytes,
        literal,
        encoded,
        &archive,
        program,
        divisor,
        effect_bake::ModelBinding::GroupLocalRecord,
    )?;
    let color = SkyColor {
        constant: material.parameters(0., divisor, sky_material::ColorPolicy::Constant)?,
        tracks: material.curves.map(|points| {
            points
                .into_iter()
                .map(|p| [p.coordinate, p.value])
                .collect()
        }),
        mode,
    };
    let sky = SkyLayer {
        mesh,
        surface,
        opacity,
        color,
        blend,
    };
    sky.validate()?;
    println!("OWN sky presentation program={offset:#x} scope={:#x} material_word={:#x} divisor={divisor} curve_mode={mode:?} blend={blend:?}; camera-XYZ/unlit/no fog/always active/normalized engine clock, source activation and material semantics unassigned",archive.scopes[program.scope].offset,material.material_word);
    Ok(sky)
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
            return Err("sky source must be inside owned root".into());
        }
        let bytes = std::fs::read(source).map_err(|e| e.to_string())?;
        let literal = std::fs::read(root.join("ROM/0/75.DAT")).map_err(|e| e.to_string())?;
        let encoded = std::fs::read(root.join("ROM/0/126.DAT")).map_err(|e| e.to_string())?;
        let archive = Archive::parse(&bytes).map_err(|e| e.to_string())?;
        let mut offsets = vec![];
        for p in &archive.programs {
            if sky_material::SkyMaterial::read(&archive, p).is_err() {
                continue;
            }
            match bake_layer(
                &bytes,
                &literal,
                &encoded,
                p.offset,
                128.,
                CurveMode::Multiply,
                SkyBlend::Alpha,
            ) {
                Ok(_) => offsets.push(format!("0x{:x}", p.offset)),
                Err(e) => println!(
                    "UNSUPPORTED sky candidate offset={:#x} tag={:?}: {e}",
                    p.offset, p.tag
                ),
            }
        }
        println!("SUPPORTED sky presentation offsets={}; discovery does not select activation or weather", offsets.join(","));
        return Ok(());
    }
    if args.len() != 7 {
        return Err("add_sky <input bundle> <relative owned DAT> <hex program offset> <128|255> <replace|multiply> <alpha|additive> <NEW output bundle>".into());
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
        return Err("sky source must be inside owned root".into());
    }
    let bytes = std::fs::read(source).map_err(|e| e.to_string())?;
    let offset = usize::from_str_radix(args[2].strip_prefix("0x").unwrap_or(&args[2]), 16)
        .map_err(|e| e.to_string())?;
    let divisor = args[3].parse::<f32>().map_err(|e| e.to_string())?;
    let mode = match args[4].as_str() {
        "replace" => CurveMode::Replace,
        "multiply" => CurveMode::Multiply,
        _ => return Err("select replace or multiply".into()),
    };
    let blend = match args[5].as_str() {
        "alpha" => SkyBlend::Alpha,
        "additive" => SkyBlend::Additive,
        _ => return Err("select alpha or additive".into()),
    };
    let mut bundle = asset_cache::bundle::ExplorationBundle::read(Path::new(&args[0]))?;
    if bundle.zone != identity(&bytes) {
        return Err("sky source does not match cached world identity".into());
    }
    if bundle.sky.is_some() {
        return Err("input bundle already contains a sky layer".into());
    }
    bundle.sky = Some(bake_layer(
        &bytes,
        &std::fs::read(root.join("ROM/0/75.DAT")).map_err(|e| e.to_string())?,
        &std::fs::read(root.join("ROM/0/126.DAT")).map_err(|e| e.to_string())?,
        offset,
        divisor,
        mode,
        blend,
    )?);
    bundle.write(Path::new(&args[6]))?;
    let loaded = asset_cache::bundle::ExplorationBundle::read(Path::new(&args[6]))?;
    // re924: the new layer is compared in its encoded form. The bundle does
    // not store a sky surface's per-vertex `opacity` (the layer keeps its own
    // opacity list), so a read-back layer carries the default there and a
    // struct comparison failed after every correct write.
    if loaded.zone != bundle.zone
        || loaded.terrain != bundle.terrain
        || loaded.visual != bundle.visual
        || loaded.sky.is_none()
        || loaded.water != bundle.water
        || loaded.encode()? != bundle.encode()?
    {
        return Err("sky upgrade changed cached world or sky data".into());
    }
    println!("sky upgrade verified; zone={:016x}; sky_images={} sky_vertices={}; runtime needs no owned DAT",loaded.zone,loaded.sky.as_ref().unwrap().surface.images.len(),loaded.sky.as_ref().unwrap().mesh.vertices.len());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn owned_sky_baking_retains_scoped_images_tracks_and_byte_policies() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let root = Path::new(&root);
        let bytes = std::fs::read(root.join("ROM/0/125.DAT")).unwrap();
        let literal = std::fs::read(root.join("ROM/0/75.DAT")).unwrap();
        let encoded = std::fs::read(root.join("ROM/0/126.DAT")).unwrap();
        for (offset, count, alpha) in [(0x10cda0, 384, 68. / 128.), (0xeb1f0, 2004, 78. / 128.)] {
            let sky = bake_layer(
                &bytes,
                &literal,
                &encoded,
                offset,
                128.,
                CurveMode::Replace,
                SkyBlend::Alpha,
            )
            .unwrap();
            assert_eq!(sky.mesh.vertices.len(), count);
            assert_eq!(
                sky.surface.images.len(),
                1,
                "unused world images do not enter sky cache"
            );
            assert_eq!(sky.color.constant, [1., 1., 1., alpha]);
            assert_eq!(sky.color.tint(0.5).unwrap()[3], alpha);
            assert!(sky.opacity.iter().all(|v| (0. ..=1.).contains(v)));
            if offset == 0x10cda0 {
                assert!(sky
                    .mesh
                    .vertices
                    .iter()
                    .all(|v| v.color == [178. / 128.; 3]));
                assert!(sky.opacity.iter().all(|v| *v == 1.));
            } else {
                assert!(sky.opacity.iter().any(|v| *v == 0.));
                assert!(sky.opacity.iter().any(|v| *v == 1.));
            }
        }
        assert!(bake_layer(
            &bytes,
            &literal,
            &encoded,
            0x10cda0,
            256.,
            CurveMode::Replace,
            SkyBlend::Alpha
        )
        .is_err());
        assert!(bake_layer(
            &bytes,
            &literal,
            &encoded,
            0x10cda1,
            128.,
            CurveMode::Replace,
            SkyBlend::Alpha
        )
        .is_err());
    }
}
