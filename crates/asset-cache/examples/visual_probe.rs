//! Private, read-only probe (re742): a bundle's visual mesh against the
//! zone file decoded now, over one engine point.
//!
//! `visual_probe <bundle.bin> <zone ordinal> <x> <z> [<lod letter>]`
//!
//! With a LOD letter (`h`, `l`), every placement naming `<stem>_m` (or
//! `<stem>m`) whose `<stem>_<letter>` model exists also draws that sibling,
//! to see what the zone's other levels of detail hold over the point.
use asset_cache::bundle::ExplorationBundle;

fn heights(mesh: &engine::mesh::MeshData, x: f32, z: f32) -> Vec<(f32, bool)> {
    let mut out = Vec::new();
    for t in mesh.indices.as_chunks::<3>().0 {
        let [a, b, c] = t.map(|i| mesh.vertices[i as usize].position);
        let d = (b[2] - c[2]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[2] - c[2]);
        if d.abs() < 1e-9 {
            continue;
        }
        let l0 = ((b[2] - c[2]) * (x - c[0]) + (c[0] - b[0]) * (z - c[2])) / d;
        let l1 = ((c[2] - a[2]) * (x - c[0]) + (a[0] - c[0]) * (z - c[2])) / d;
        let l2 = 1. - l0 - l1;
        if l0 >= 0. && l1 >= 0. && l2 >= 0. {
            let u = [b[0] - a[0], b[2] - a[2]];
            let v = [c[0] - a[0], c[2] - a[2]];
            out.push((
                l0 * a[1] + l1 * b[1] + l2 * c[1],
                u[1] * v[0] - u[0] * v[1] > 0.,
            ));
        }
    }
    out
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let bundle = ExplorationBundle::read(std::path::Path::new(&args[0]))?;
    let zone: usize = args[1].parse().map_err(|_| "ordinal")?;
    let (x, z): (f32, f32) = (
        args[2].parse().map_err(|_| "x")?,
        args[3].parse().map_err(|_| "z")?,
    );
    let root = std::path::PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR")?);
    let tables = formats::ftable::FileTables::open(&root).map_err(|e| e.to_string())?;
    let r = tables.resolve(100 + zone).ok_or("zone file")?;
    let bytes = std::fs::read(formats::ftable::FileTables::path_for(&root, &r))
        .map_err(|e| e.to_string())?;
    let literal = std::fs::read(root.join("ROM/0/75.DAT")).map_err(|e| e.to_string())?;
    let encoded = std::fs::read(root.join("ROM/0/126.DAT")).map_err(|e| e.to_string())?;
    let (now, _) = asset_cache::zone::visual_mesh_with_calibration(&bytes, &literal, &encoded)?;
    let (old, _) = bundle.visual.as_ref().ok_or("no visual")?;
    println!(
        "bundle visual {} tris, decoded now {} tris",
        old.indices.len() / 3,
        now.indices.len() / 3
    );
    println!("bundle over ({x}, {z}): {:?}", heights(old, x, z));
    println!("now    over ({x}, {z}): {:?}", heights(&now, x, z));
    let Some(letter) = args.get(4) else {
        return Ok(());
    };
    let records = formats::rom::walk_chunks(&bytes).map_err(|e| e.to_string())?;
    let models = if formats::mmb::encoded_records(&bytes, &records)
        .map_err(|e| e.to_string())?
        .is_empty()
    {
        formats::mmb::collect_from_container(&bytes, &records).map_err(|e| e.to_string())?
    } else {
        formats::mmb_encoded::Decoder::from_containers(&literal, &encoded)
            .map_err(|e| e.to_string())?
            .collect(&bytes, &records)
            .map_err(|e| e.to_string())?
    };
    let mut world = formats::landscape::assemble_with_models(
        &bytes,
        &records,
        models.into_iter().map(|(_, _, m)| m).collect(),
    )
    .map_err(|e| e.to_string())?;
    let name = |id: &[u8; 16]| String::from_utf8_lossy(id).trim_end().to_owned();
    let by_name: std::collections::HashMap<String, usize> = world
        .models
        .iter()
        .enumerate()
        .map(|(i, m)| (name(&m.model_name), i))
        .collect();
    let mut siblings = Vec::new();
    for p in &world.placements {
        let n = name(&world.models[p.model].model_name);
        let Some(stem) = n.strip_suffix('m') else {
            continue;
        };
        if let Some(&s) = by_name.get(&format!("{stem}{letter}")) {
            let mut q = p.clone();
            q.model = s;
            siblings.push(q);
        }
    }
    println!("{} placements gain a `{letter}` sibling", siblings.len());
    world.placements = siblings;
    let lod = asset_cache::zone::placed_mesh(&world);
    println!("`{letter}` over ({x}, {z}): {:?}", heights(&lod, x, z));
    Ok(())
}
