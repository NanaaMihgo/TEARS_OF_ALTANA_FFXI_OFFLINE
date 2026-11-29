use super::*;
use engine::surface::{AlphaMode, RgbaImage, SurfaceVertex};

fn model(area: u16, x: f32) -> SubAreaModel {
    let mut mesh = MeshData::new();
    mesh.push_triangle(
        [x, 0., 0.],
        [x + 1., 0., 0.],
        [x, 1., 0.],
        [0., 0., 1.],
        [1.; 3],
    );
    let vertices = vec![
        SurfaceVertex {
            uv: [0., 0.],
            layer: 0,
            alpha_cutoff: 0.,
            alpha_mode: AlphaMode::OPAQUE,
            opacity: 1.,
        };
        mesh.vertices.len()
    ];
    SubAreaModel {
        area,
        file: formats::event::sub_area_file(area),
        source: [area as u8; 32],
        mesh,
        surface: MeshSurface {
            repeat: true,
            vertices,
            images: vec![RgbaImage {
                width: 1,
                height: 1,
                pixels: vec![255; 4],
            }],
        },
        environment: None,
    }
}

fn stand_in(zone: u16, area: u16) -> StandIns {
    StandIns {
        zone,
        area,
        source: [7; 32],
        objects: vec!["_hos".into()],
        corners: vec![[1., 2., 3.], [4., 5., 6.], [7., 8., 9.]],
    }
}

#[test]
fn the_sub_area_cache_round_trips_its_index_models_and_stand_ins() {
    let models = [model(427, 0.), model(428, 5.)];
    let stand_ins = [stand_in(242, 426), stand_in(242, 428)];
    let bytes = encode(&models, &stand_ins).unwrap();
    let cache = SubAreaCache::decode(bytes.clone()).unwrap();
    assert_eq!(cache.models.len(), 2);
    assert_eq!(cache.entry(427).unwrap().file, 527);
    assert_eq!(cache.model(428).unwrap().unwrap(), models[1]);
    assert_eq!(cache.model(427).unwrap().unwrap(), models[0]);
    assert!(cache.model(300).unwrap().is_none());
    assert_eq!(cache.stand_ins(242, 428), Some(&stand_ins[1]));
    assert!(cache.stand_ins(242, 427).is_none());

    // The file form reads only the index until a model is asked for.
    let dir = std::env::temp_dir().join(format!("subarea-cache-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("event.subareas");
    std::fs::write(&path, &bytes).unwrap();
    let opened = SubAreaCache::open(&path).unwrap();
    assert_eq!(opened.models, cache.models);
    assert_eq!(opened.model(427).unwrap().unwrap(), models[0]);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_damaged_or_misordered_sub_area_cache_is_refused() {
    let models = [model(427, 0.)];
    let bytes = encode(&models, &[]).unwrap();
    // A flipped blob byte fails its checksum on load.
    let mut damaged = bytes.clone();
    let last = damaged.len() - 1;
    damaged[last] ^= 1;
    let cache = SubAreaCache::decode(damaged).unwrap();
    assert!(cache.model(427).is_err());
    // Truncation and trailing bytes are refused at open.
    assert!(SubAreaCache::decode(bytes[..bytes.len() - 1].to_vec()).is_err());
    let mut longer = bytes.clone();
    longer.push(0);
    assert!(SubAreaCache::decode(longer).is_err());
    // Another version asks for a rebake.
    let mut old = bytes;
    old[8] = 9;
    assert!(SubAreaCache::decode(old).unwrap_err().contains("rebake"));
    // Encode refuses unordered input.
    assert!(encode(&[model(428, 0.), model(427, 0.)], &[]).is_err());
    assert!(encode(&[], &[stand_in(242, 428), stand_in(242, 426)]).is_err());
}

#[test]
fn a_placement_stands_in_for_the_sub_area_its_fourth_trailing_word_names() {
    let mut object = formats::mzb::MzbObject {
        id: [0; 16],
        translation: [0.; 3],
        rotation: [0.; 3],
        scale: [1.; 3],
        extra: [0.; 4],
        refs: vec![0, 0, 0, 428, 0, 0, 0, 0],
    };
    assert_eq!(stand_in_area(&object), Some(428));
    object.refs[3] = 0;
    assert_eq!(stand_in_area(&object), None);
    object.refs.truncate(2);
    assert_eq!(stand_in_area(&object), None);
}

/// Owned Heavens Tower (zone 242, file 342) and its sub-area 427 (file
/// 527): the area model is a small room inside the zone's own bounds, and
/// the zone has one stand-in each for areas 426 and 428 but none for 427.
#[test]
fn owned_heavens_tower_sub_area_427_bakes_inside_the_zone() {
    let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
        return;
    };
    let root = PathBuf::from(root);
    let tables = formats::ftable::FileTables::open(&root).unwrap();
    let read = |slot: u32| {
        let r = tables.resolve(slot as usize).unwrap();
        std::fs::read(formats::ftable::FileTables::path_for(&root, &r)).unwrap()
    };
    let literal = std::fs::read(root.join("ROM/0/75.DAT")).unwrap();
    let calibration = std::fs::read(root.join("ROM/0/126.DAT")).unwrap();
    let m = bake_model(427, &read(527), &literal, &calibration).unwrap();
    assert_eq!(m.file, 527);
    assert_eq!(m.mesh.indices.len() / 3, 6924);
    let b = m.mesh.bounds().unwrap();
    let zone = crate::zone::terrain_mesh(&read(342))
        .unwrap()
        .bounds()
        .unwrap();
    for i in 0..3 {
        assert!(b.min[i] >= zone.min[i] - 1. && b.max[i] <= zone.max[i] + 1.);
    }
    let s = bake_stand_ins(242, &read(342), &literal, &calibration, &[426, 427, 428]).unwrap();
    assert_eq!(
        s.iter()
            .map(|s| (s.area, s.objects.len()))
            .collect::<Vec<_>>(),
        [(426, 1), (428, 1)]
    );
    assert!(s.iter().all(|s| !s.corners.is_empty()));
    assert!(m.environment.is_none());
}

fn environment(tint: u8) -> Environment {
    let mut raw = [0u8; RECORD_BYTES];
    for at in [0x0c, 0x2c] {
        raw[at..at + 16].fill(tint);
        raw[at + 16..at + 20].copy_from_slice(&100f32.to_le_bytes());
        raw[at + 20..at + 24].copy_from_slice(&10f32.to_le_bytes());
    }
    let mut env = Environment::default();
    env.folders.insert(
        *b"suny",
        vec![Record { minute: 0, raw }, Record { minute: 720, raw }],
    );
    env
}

fn lookup(zone: u16) -> ZoneLookup {
    ZoneLookup {
        zone,
        source: [3; 32],
        boxes: vec![SubAreaBox {
            tag: *b"m6q5",
            area: 427,
            position: [10.6, -21.27, -30.18],
            yaw: 5.981,
            scale: [5., 8., 10.],
        }],
    }
}

#[test]
fn version_two_carries_each_models_environment_and_each_zones_boxes() {
    let mut with_env = model(428, 5.);
    with_env.environment = Some(environment(40));
    let models = [model(427, 0.), with_env];
    let bytes = encode_with(&models, &[stand_in(242, 428)], &[lookup(242)]).unwrap();
    let cache = SubAreaCache::decode(bytes.clone()).unwrap();
    assert_eq!(cache.version, 2);
    assert_eq!(cache.model(428).unwrap().unwrap(), models[1]);
    assert!(cache.model(427).unwrap().unwrap().environment.is_none());
    let l = cache.lookup(242).unwrap();
    assert_eq!(l, &lookup(242));
    // Engine frame: Y up.
    assert_eq!(l.at([10.6, 21.27, -30.18]), Some(427));
    assert_eq!(l.at([10.6, -21.27, -30.18]), None);
    assert!(cache.lookup(230).is_none());
    // A damaged box (a zone line's tag) is refused.
    let at = bytes.windows(4).position(|w| w == b"m6q5").unwrap();
    let mut damaged = bytes;
    damaged[at] = b'z';
    assert!(SubAreaCache::decode(damaged).is_err());
    assert!(encode_with(&[], &[], &[lookup(242), lookup(241)]).is_err());
}

#[test]
fn a_version_one_cache_still_opens_without_environments_or_lookups() {
    let mut v1 = b"FFXISUBA".to_vec();
    v1.extend(1u32.to_le_bytes());
    v1.extend(0u32.to_le_bytes());
    v1.extend(0u32.to_le_bytes());
    let cache = SubAreaCache::decode(v1).unwrap();
    assert_eq!(cache.version, 1);
    assert!(cache.lookups.is_empty() && cache.models.is_empty());
}

/// Owned Heavens Tower (zone 242, file 342): its region chunk holds seven
/// sub-area boxes for areas 425..428, each box's centre names its own area
/// and the tower floor away from them names none. Area 427's file has no
/// `ev10`; Southern San d'Oria's area 328 (file 428) has one with four
/// weathers.
#[test]
fn owned_heavens_tower_lookup_names_its_interiors() {
    let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
        return;
    };
    let root = PathBuf::from(root);
    let tables = formats::ftable::FileTables::open(&root).unwrap();
    let read = |slot: u32| {
        let r = tables.resolve(slot as usize).unwrap();
        std::fs::read(formats::ftable::FileTables::path_for(&root, &r)).unwrap()
    };
    let l = bake_lookup(242, &read(342)).unwrap().unwrap();
    assert_eq!(l.boxes.len(), 7);
    let mut areas: Vec<u16> = l.boxes.iter().map(|b| b.area).collect();
    areas.dedup();
    assert_eq!(areas, [425, 426, 427, 428]);
    for b in &l.boxes {
        let p = [b.position[0], -b.position[1], b.position[2]];
        assert_eq!(l.at(p), Some(b.area), "{:?}", b.tag);
    }
    assert_eq!(l.at([10.6, 21.27, -30.18]), Some(427));
    assert_eq!(l.at([0.0, 0.0, 60.0]), None);
    assert!(bake_lookup(152, &read(252)).unwrap().is_none());
    assert!(bake_environment(&read(527)).unwrap().is_none());
    let env = bake_environment(&read(428)).unwrap().unwrap();
    assert_eq!(
        env.folders.keys().copied().collect::<Vec<_>>(),
        [*b"clod", *b"fine", *b"mist", *b"suny"]
    );
    assert!(env.sample(1, false, 600.).is_ok());
}
