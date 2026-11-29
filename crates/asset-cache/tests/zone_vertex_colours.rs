//! re786: owned-data check of the zone meshes' vertex colours (baked
//! shading, SPEC-weather-night-lighting-re734 §1.4, §2.4). Gated on
//! `FFXI_DATA_DIR`; skips cleanly without it.

fn southern_san_doria() -> Option<(Vec<u8>, Vec<u8>, Vec<u8>)> {
    let root = std::path::PathBuf::from(std::env::var_os("FFXI_DATA_DIR")?);
    let tables = formats::ftable::FileTables::open(&root).expect("file tables");
    // Southern San d'Oria: zone 230, file slot 330.
    let r = tables.resolve(330).expect("Southern San d'Oria zone file");
    let bytes = std::fs::read(formats::ftable::FileTables::path_for(&root, &r)).unwrap();
    let literal = std::fs::read(root.join("ROM/0/75.DAT")).unwrap();
    let encoded = std::fs::read(root.join("ROM/0/126.DAT")).unwrap();
    Some((bytes, literal, encoded))
}

#[test]
fn southern_san_doria_carries_baked_shading_and_a_unit_bake_takes_it_back() {
    let Some((bytes, literal, encoded)) = southern_san_doria() else {
        eprintln!("FFXI_DATA_DIR unset; skipped");
        return;
    };
    let (mesh, surface) =
        asset_cache::zone::visual_mesh_with_calibration(&bytes, &literal, &encoded).unwrap();
    // The decode keeps the source colours: a large share of the corners
    // is not neutral, and the shading darkens on average.
    let shaded = mesh.vertices.iter().filter(|v| v.color != [1.; 3]).count();
    assert!(shaded * 5 > mesh.vertices.len(), "{shaded}");
    let mean: f32 =
        mesh.vertices.iter().map(|v| v.color[0]).sum::<f32>() / mesh.vertices.len() as f32;
    assert!((0.85..0.99).contains(&mean), "{mean}");
    assert!(mesh
        .vertices
        .iter()
        .flat_map(|v| v.color)
        .all(|c| (0.0..2.0).contains(&c)));
    // A bundle baked before re786 (unit colours) is recoloured corner for
    // corner; nothing else changes.
    let mut unit = mesh.clone();
    for v in &mut unit.vertices {
        v.color = [1.; 3];
    }
    let baked = (unit, surface.clone());
    let ((back, back_surface), report) =
        asset_cache::zone::recolour_visual(&bytes, &literal, &encoded, &baked).unwrap();
    assert_eq!(back_surface, surface);
    assert_eq!(report.corners, mesh.indices.len());
    assert_eq!(report.shaded, shaded);
    assert_eq!(report.vertices, (mesh.vertices.len(), mesh.vertices.len()));
    assert_eq!(back.indices, mesh.indices);
    assert!(back
        .vertices
        .iter()
        .zip(&mesh.vertices)
        .all(|(a, b)| a.position == b.position && a.normal == b.normal && a.color == b.color));
    // A merged (27K) visual splits where merged corners differ in colour.
    let (merged, merged_surface, _) =
        asset_cache::vertex_merge::merge_identical_vertices(&baked.0, &baked.1).unwrap();
    let ((m, _), r) = asset_cache::zone::recolour_visual(
        &bytes,
        &literal,
        &encoded,
        &(merged.clone(), merged_surface),
    )
    .unwrap();
    assert_eq!(r.vertices.0, merged.vertices.len());
    assert!(r.vertices.1 >= merged.vertices.len());
    for (k, &i) in m.indices.iter().enumerate() {
        assert_eq!(m.vertices[i as usize].color, mesh.vertices[k].color);
    }
    // A visual that is not this zone's decode matches no level.
    let mut other = baked.clone();
    other.0.vertices[0].position[0] += 1.;
    assert!(asset_cache::zone::recolour_visual(&bytes, &literal, &encoded, &other).is_err());
}

/// re867: blended overlay corners carry the MMB vertex alpha as their
/// surface opacity (A / 0x80); opaque corners keep one; a bundle baked
/// before re867 (opacity one) takes it back through `recolour_visual`.
#[test]
fn southern_san_doria_overlays_carry_vertex_alpha_and_an_old_bake_takes_it_back() {
    use engine::surface::{opacity_byte, AlphaMode};
    let Some((bytes, literal, encoded)) = southern_san_doria() else {
        eprintln!("FFXI_DATA_DIR unset; skipped");
        return;
    };
    let (mesh, surface) =
        asset_cache::zone::visual_mesh_with_calibration(&bytes, &literal, &encoded).unwrap();
    assert!(surface
        .vertices
        .iter()
        .filter(|v| v.alpha_mode != AlphaMode::BLEND)
        .all(|v| v.opacity == 1.));
    let blended: Vec<_> = surface
        .vertices
        .iter()
        .filter(|v| v.alpha_mode == AlphaMode::BLEND)
        .collect();
    assert!(!blended.is_empty());
    assert!(blended.iter().all(|v| opacity_byte(v.opacity).is_some()));
    // Some overlay corners are feathered (below 0x80).
    let feathered = blended.iter().filter(|v| v.opacity < 1.).count();
    assert!(feathered > 0, "{} blended corners", blended.len());
    let mut old = surface.clone();
    for v in &mut old.vertices {
        v.opacity = 1.;
    }
    let ((_, back), report) =
        asset_cache::zone::recolour_visual(&bytes, &literal, &encoded, &(mesh.clone(), old))
            .unwrap();
    assert_eq!(back, surface);
    assert_eq!(
        report.feathered,
        surface.vertices.iter().filter(|v| v.opacity != 1.).count()
    );
}
