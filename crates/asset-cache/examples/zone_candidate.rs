//! Read-only audit of a selected owned zone before promoting it to a playable bundle.
fn main() {
    let root = std::path::PathBuf::from(std::env::var_os("FFXI_DATA_DIR").expect("FFXI_DATA_DIR"));
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    assert!(
        matches!(args.len(), 1 | 3),
        "zone_candidate <relative zone DAT> [<literal calibration DAT> <encoded calibration DAT>]"
    );
    let root = root.canonicalize().unwrap();
    let load = |relative: &str| {
        let path = root.join(relative).canonicalize().unwrap();
        assert!(path.starts_with(&root));
        std::fs::read(path).unwrap()
    };
    let bytes = load(&args[0]);
    let terrain = asset_cache::zone::terrain_mesh(&bytes).unwrap();
    for (name, field) in [("position", 0), ("normal", 1), ("color", 2)] {
        let bad: Vec<_> = terrain
            .vertices
            .iter()
            .enumerate()
            .filter(|(_, v)| {
                match field {
                    0 => &v.position,
                    1 => &v.normal,
                    _ => &v.color,
                }
                .iter()
                .any(|f| !f.is_finite())
            })
            .collect();
        println!(
            "{name}: invalid {} of {}",
            bad.len(),
            terrain.vertices.len()
        );
        for (i, v) in bad.iter().take(3) {
            println!("  {i} {v:?}");
        }
    }
    println!(
        "collision triangles {} bounds {:?}",
        terrain.triangle_count(),
        terrain.bounds()
    );
    let records = formats::rom::walk_chunks(&bytes).unwrap();
    for (offset, _, block) in formats::mzb::collect_from_container(&bytes, &records).unwrap() {
        for (index, object) in block.objects.iter().enumerate() {
            let scale = glam::Vec3::from(object.scale);
            if !scale.is_finite() || scale.element_product().abs() < 1e-8 {
                println!("singular-or-small-scale placement mzb={offset:#x} index={index} id={:?} position={:?} rotation={:?} scale={:?}",String::from_utf8_lossy(&object.id),object.translation,object.rotation,object.scale);
            }
        }
    }
    let models = if args.len() == 3 {
        formats::mmb_encoded::Decoder::from_containers(&load(&args[1]), &load(&args[2]))
            .unwrap()
            .collect(&bytes, &records)
            .unwrap()
    } else {
        formats::mmb::collect_from_container(&bytes, &records).unwrap()
    };
    let mut types = std::collections::BTreeMap::<u32, (usize, usize)>::new();
    for record in &records {
        let entry = types.entry(record.declared & 0x7f).or_default();
        entry.0 += 1;
        entry.1 += record.region();
    }
    println!("record types count/bytes={types:?}");
    let world = formats::landscape::assemble_with_models(
        &bytes,
        &records,
        models.into_iter().map(|(_, _, model)| model).collect(),
    )
    .unwrap();
    println!(
        "models={} placed_triangles={}",
        world.models.len(),
        world.triangle_count()
    );
    for model in &world.models {
        let triangles = model
            .pieces
            .iter()
            .flat_map(|p| &p.models)
            .map(|m| m.triangles().len())
            .sum::<usize>();
        let placed = world
            .placements
            .iter()
            .filter(|p| p.object.id == model.model_name)
            .count();
        if triangles == 0 {
            println!(
                "empty model={:?} pieces={} placements={placed}",
                String::from_utf8_lossy(&model.model_name),
                model.pieces.len()
            );
        } else if placed == 0 {
            let mut bounds = engine::mesh::Bounds::empty();
            for vertex in model
                .pieces
                .iter()
                .flat_map(|p| &p.models)
                .flat_map(|m| &m.vertices)
            {
                bounds.extend(vertex.position);
            }
            println!(
                "unplaced model={:?} triangles={triangles} bounds={bounds:?}",
                String::from_utf8_lossy(&model.model_name)
            );
        }
    }
    let images: std::collections::BTreeSet<_> = formats::texture::textures(&bytes)
        .unwrap()
        .into_iter()
        .map(|t| t.name)
        .collect();
    println!(
        "images={} placements={} unmatched={}",
        images.len(),
        world.placements.len(),
        world.unmatched
    );
    let mut missing = std::collections::BTreeSet::new();
    for placement in &world.placements {
        for model in world.models[placement.model]
            .pieces
            .iter()
            .flat_map(|p| &p.models)
        {
            if model.texture_name != [b' '; 16] && !images.contains(&model.texture_name) {
                missing.insert(model.texture_name);
            }
        }
    }
    for name in &missing {
        println!("missing {:?}", String::from_utf8_lossy(name));
    }
    println!("missing nonblank images {}", missing.len());
}
