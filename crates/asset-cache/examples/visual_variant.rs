//! Private research probe (re923): a scratch copy of a bundle whose visual
//! changes material, to see in a capture which triangles a screen region
//! belongs to (Kamihr Drifts' blue patches).
//!
//! `visual_variant <in.bin> <NEW out.bin> <layer> <mode>`, mode one of
//! - `opaque`, `blend-opaque`, `cutout-opaque`: the layer's triangles (all,
//!   or only its blended or cutout ones) drawn opaque;
//! - `drop-blend`, `drop-cutout`, `drop-opaque`: those triangles removed;
//! - `red`: the layer's vertex colours red;
//! - `flip`: the layer's image rows reversed;
//! - `two-sided` (layer ignored): every opaque triangle also wound the other
//!   way;
//! - `all-cutout-opaque` (layer ignored): every cutout drawn without it;
//! - `rare-cutout` (layer ignored): `zone::drop_rare_cutouts`.
use asset_cache::bundle::ExplorationBundle;
use engine::surface::AlphaMode;

fn main() -> Result<(), String> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [input, out, layer, mode] = a.as_slice() else {
        return Err("usage".into());
    };
    let out = std::path::Path::new(out);
    if out.exists() {
        return Err("output exists".into());
    }
    let layer: u32 = layer.parse().map_err(|_| "layer")?;
    let mut bundle = ExplorationBundle::read(std::path::Path::new(input))?;
    let (mesh, surface) = bundle.visual.as_mut().ok_or("no visual")?;
    match mode.as_str() {
        "flip" => {
            let image = surface.images.get_mut(layer as usize).ok_or("layer")?;
            let row = image.width as usize * 4;
            image.pixels = image
                .pixels
                .chunks_exact(row)
                .rev()
                .flatten()
                .copied()
                .collect();
            return bundle.write(out);
        }
        "two-sided" => {
            let mut extra = Vec::new();
            for t in mesh.indices.as_chunks::<3>().0 {
                if surface.vertices[t[0] as usize].alpha_mode == AlphaMode::OPAQUE {
                    extra.extend_from_slice(&[t[0], t[2], t[1]]);
                }
            }
            eprintln!("{} triangles mirrored", extra.len() / 3);
            mesh.indices.extend(extra);
            return bundle.write(out);
        }
        "all-cutout-opaque" => {
            let mut n = 0;
            for v in surface.vertices.iter_mut() {
                if v.alpha_mode == AlphaMode::OPAQUE && v.alpha_cutoff > 0. {
                    v.alpha_cutoff = 0.;
                    n += 1;
                }
            }
            eprintln!("{} cutout triangles made opaque", n / 3);
            return bundle.write(out);
        }
        "rare-cutout" => {
            let rare = asset_cache::zone::rare_cutout_layers(mesh, surface);
            let n = asset_cache::zone::drop_rare_cutouts(mesh, surface);
            eprintln!("layers {rare:?}: {n} cutout triangles made opaque");
            return bundle.write(out);
        }
        _ => {}
    }
    let kind = |s: &engine::surface::SurfaceVertex| match (s.alpha_mode, s.alpha_cutoff > 0.) {
        (AlphaMode::BLEND, _) => "blend",
        (_, true) => "cutout",
        _ => "opaque",
    };
    let mut keep = Vec::with_capacity(mesh.indices.len());
    let mut changed = 0;
    for t in mesh.indices.as_chunks::<3>().0 {
        let s = surface.vertices[t[0] as usize];
        if s.layer != layer {
            keep.extend_from_slice(t);
            continue;
        }
        let solid = match mode.as_str() {
            "opaque" => true,
            m => m.strip_suffix("-opaque") == Some(kind(&s)),
        };
        if solid {
            for i in t {
                let v = &mut surface.vertices[*i as usize];
                v.alpha_mode = AlphaMode::OPAQUE;
                v.alpha_cutoff = 0.;
                v.opacity = 1.;
            }
            keep.extend_from_slice(t);
            changed += 1;
        } else if mode == "red" {
            for i in t {
                mesh.vertices[*i as usize].color = [2., 0., 0.];
            }
            keep.extend_from_slice(t);
            changed += 1;
        } else if *mode == format!("drop-{}", kind(&s)) {
            changed += 1;
        } else {
            keep.extend_from_slice(t);
        }
    }
    mesh.indices = keep;
    eprintln!("{changed} triangles changed");
    bundle.write(out)
}
