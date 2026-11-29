//! re742: owned-data check of the near level of detail (SPEC-zone-lod-re742).
//! Gated on `FFXI_DATA_DIR`; skips cleanly without it.

#[test]
fn al_taieu_draws_its_whole_sea_tiles_from_near() {
    let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
        eprintln!("FFXI_DATA_DIR unset; skipped");
        return;
    };
    let root = std::path::PathBuf::from(root);
    let tables = formats::ftable::FileTables::open(&root).expect("file tables");
    // Al'Taieu: zone 33, file slot 133.
    let r = tables.resolve(133).expect("Al'Taieu zone file");
    let bytes = std::fs::read(formats::ftable::FileTables::path_for(&root, &r)).unwrap();
    let records = formats::rom::walk_chunks(&bytes).unwrap();
    let literal = std::fs::read(root.join("ROM/0/75.DAT")).unwrap();
    let encoded = std::fs::read(root.join("ROM/0/126.DAT")).unwrap();
    let models = if formats::mmb::encoded_records(&bytes, &records)
        .unwrap()
        .is_empty()
    {
        formats::mmb::collect_from_container(&bytes, &records).unwrap()
    } else {
        formats::mmb_encoded::Decoder::from_containers(&literal, &encoded)
            .unwrap()
            .collect(&bytes, &records)
            .unwrap()
    };
    let mut world = formats::landscape::assemble_with_models(
        &bytes,
        &records,
        models.into_iter().map(|(_, _, m)| m).collect(),
    )
    .unwrap();
    let water = |w: &formats::landscape::ZoneWorld, n: &str| {
        w.placements
            .iter()
            .filter(|p| String::from_utf8_lossy(&w.models[p.model].model_name).trim_end() == n)
            .count()
    };
    // The MZB names the middle level; its tile leaves out the cells its
    // island terrain hides from afar.
    assert_eq!(water(&world, "_water_id01_m"), 600);
    assert_eq!(water(&world, "_water_id01_h"), 0);
    let placements = world.placements.len();
    let changed = asset_cache::zone::bind_near_detail(&mut world);
    assert_eq!(changed, 4682);
    assert_eq!(world.placements.len(), placements);
    // From near the client draws the whole 40 x 40 m tile, 200 triangles.
    assert_eq!(water(&world, "_water_id01_h"), 600);
    assert_eq!(water(&world, "_water_id01_m"), 0);
    let name = |m: usize| {
        String::from_utf8_lossy(&world.models[m].model_name)
            .trim_end()
            .to_owned()
    };
    let tile = world
        .placements
        .iter()
        .find(|p| name(p.model) == "_water_id01_h")
        .unwrap()
        .model;
    let triangles: usize = world.models[tile]
        .pieces
        .iter()
        .flat_map(|p| &p.models)
        .map(|m| m.triangles().len())
        .sum();
    assert_eq!(triangles, 200);
}
