use super::*;

fn bump_payload(width: u16, height: u16, values: impl Fn(usize, usize) -> u8) -> Vec<u8> {
    let mut b = vec![0; 32];
    b[4..6].copy_from_slice(&width.to_le_bytes());
    b[6..8].copy_from_slice(&height.to_le_bytes());
    b[16..32].copy_from_slice(b"bump    fixture ");
    for y in 0..height as usize {
        for x in 0..width as usize {
            b.push(values(x, y));
        }
    }
    b
}
#[test]
fn apparatus_normal_bytes_keep_wrapping_channel_order_and_truncation() {
    let (_, flat) = normal_image(&bump_payload(4, 4, |_, _| 42)).unwrap();
    assert!(flat
        .pixels
        .as_chunks::<4>()
        .0
        .iter()
        .all(|p| *p == [128, 128, 255, 0]));
    let (_, x) = normal_image(&bump_payload(4, 4, |x, _| x as u8)).unwrap();
    let pixel = |p: &RgbaImage, x: usize, y: usize| {
        p.pixels[(y * p.width as usize + x) * 4..(y * p.width as usize + x) * 4 + 4].to_vec()
    };
    assert_eq!(pixel(&x, 1, 1), [128, 125, 254, 0]);
    assert_eq!(pixel(&x, 0, 1), [128, 131, 254, 0]);
    let (_, y) = normal_image(&bump_payload(4, 4, |_, y| y as u8)).unwrap();
    assert_eq!(pixel(&y, 1, 1), [125, 128, 254, 0]);
    assert!(normal_image(&bump_payload(3, 4, |_, _| 0)).is_err());
    assert!(normal_image(&bump_payload(0, 4, |_, _| 0)).is_err());
    let short = bump_payload(4, 4, |_, _| 0);
    assert!(normal_image(&short[..short.len() - 1]).is_err());
}
fn vertex(position: [f32; 3], normal: [f32; 3], uv: [f32; 2]) -> mmb::MmbVertex {
    mmb::MmbVertex {
        position,
        normal,
        displacement: None,
        color: 0x80808080,
        uv,
    }
}
#[test]
fn apparatus_corner_tangent_uses_only_u_and_preserves_nonunit_and_zero() {
    let mut a = vertex([0., 0., 0.], [0., 0., 1.], [0., 7.]);
    let b = vertex([1., 0., 0.], [0., 0., 1.], [1., -2.]);
    let mut c = vertex([0., 1., 0.], [0., 0., 1.], [0., 9.]);
    assert_eq!(tangent(&a, &b, &c).unwrap(), [-1., 0., 0.]);
    c.uv[1] = 100.;
    assert_eq!(tangent(&a, &b, &c).unwrap(), [-1., 0., 0.]);
    a.normal = [0., 0.6, 0.8];
    assert_eq!(tangent(&a, &b, &c).unwrap(), [-0.8, 0., 0.]);
    let mut b = b;
    b.uv[0] = 0.;
    a.normal = [0., 0., 1.];
    assert_eq!(tangent(&a, &b, &c).unwrap(), [0.; 3]);
    a.normal = [0., 1., 0.];
    assert_eq!(tangent(&a, &b, &c).unwrap(), [-1., 0., 0.]);
}
#[test]
fn apparatus_visual_binding_accepts_only_identical_corner_stream_after_merge() {
    let mut mesh = MeshData::new();
    for _ in 0..2 {
        mesh.push_triangle(
            [0., 0., 0.],
            [1., 0., 0.],
            [0., 1., 0.],
            [0., 0., 1.],
            [1.; 3],
        );
    }
    let surface = MeshSurface {
        repeat: true,
        vertices: vec![
            SurfaceVertex {
                uv: [0.25, 0.75],
                layer: 0,
                alpha_cutoff: 0.,
                alpha_mode: AlphaMode::OPAQUE,
                opacity: 1.,
            };
            6
        ],
        images: vec![RgbaImage {
            width: 1,
            height: 1,
            pixels: vec![10, 20, 30, 40],
        }],
    };
    let original = visual_identity(&mesh, &surface).unwrap();
    let (merged, merged_surface, _) =
        crate::vertex_merge::merge_identical_vertices(&mesh, &surface).unwrap();
    assert_eq!(merged.vertices.len(), 3);
    assert_eq!(original, visual_identity(&merged, &merged_surface).unwrap());
    let mut wrong = merged.clone();
    wrong.indices.swap(0, 1);
    assert_ne!(original, visual_identity(&wrong, &merged_surface).unwrap());
    let mut wrong = merged_surface.clone();
    wrong.images[0].pixels[0] ^= 1;
    assert_ne!(original, visual_identity(&merged, &wrong).unwrap());
    let mut wrong = merged_surface;
    wrong.vertices[0].uv[0] = 0.5;
    assert_ne!(original, visual_identity(&merged, &wrong).unwrap());
}

#[test]
fn owned_apparatus_surfaces_preserve_actual_materials_joins_and_baseline() {
    let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
        return;
    };
    let root = Path::new(&root).canonicalize().unwrap();
    let cache = bake(&root, BumpPolicy::UncompressedLevelZero).unwrap();
    assert_eq!(
        cache
            .parts
            .iter()
            .map(|p| p.placement)
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        41
    );
    assert!(!cache
        .parts
        .iter()
        .any(|p| [364, 365, 366, 522].contains(&p.placement)));
    for (i, p) in cache.parts.iter().enumerate() {
        let (surface, material) = cache.surface(i).unwrap();
        if model_label(&p.model_name) == b"madouki02" {
            assert!(p.mesh.vertices.iter().all(|v| v.color == [0.6; 3]));
            assert!(p.alpha.iter().all(|a| *a == 128. / 255.));
        }
        if p.base_image.is_none() {
            assert!(matches!(material.stages, TextureStages::NullBypass));
            assert_eq!(p.mesh.indices.len(), 6);
            assert!(p.alpha.iter().all(|a| *a == 128. / 255.));
        }
        if matches!(
            model_label(&p.model_name),
            b"m_jikken_p1" | b"m_jikken_p2" | b"m_jikken_p4"
        ) {
            assert!(p.bump_image.is_none());
        } else {
            assert!(matches!(material.stages, TextureStages::Bump { .. }));
        }
        material.validate(p.mesh(), &surface).unwrap();
    }
    assert_eq!(
        cache
            .parts
            .iter()
            .filter(|p| p.base_image.is_none())
            .count(),
        3
    );
    let komono = cache
        .images
        .iter()
        .find(|i| i.bump && &i.name[8..] == b"komono06")
        .unwrap();
    assert_eq!(&komono.pixels.pixels[..4], &[133, 121, 254, 0]);
    assert_eq!(&komono.pixels.pixels[255 * 4..256 * 4], &[150, 130, 253, 0]);
    let tables = formats::ftable::FileTables::open(&root).unwrap();
    let source = std::fs::read(
        root.join(
            tables
                .resolve(crate::event_effects::OUTER_SLOT as usize)
                .unwrap()
                .relative_path(),
        ),
    )
    .unwrap();
    let literal = std::fs::read(root.join("ROM/0/75.DAT")).unwrap();
    let calibration = std::fs::read(root.join("ROM/0/126.DAT")).unwrap();
    let (mesh, surface) =
        crate::zone::visual_mesh_with_calibration(&source, &literal, &calibration).unwrap();
    let remaining = cache.split_visual(&mesh, &surface).unwrap();
    assert_eq!(
        remaining.indices.len() + cache.parts.iter().map(|p| p.corners.len()).sum::<usize>(),
        mesh.indices.len()
    );
    let (merged, merged_surface, _) =
        crate::vertex_merge::merge_identical_vertices(&mesh, &surface).unwrap();
    let merged_remaining = cache.split_visual(&merged, &merged_surface).unwrap();
    assert_eq!(
        visual_identity(&remaining, &surface).unwrap(),
        visual_identity(&merged_remaining, &merged_surface).unwrap()
    );
    let mut wrong = cache.clone();
    wrong.parts[0].lights[0].as_mut().unwrap().name = *b"fake";
    assert!(wrong.split_visual(&mesh, &surface).is_err());
    let mut wrong = cache.clone();
    wrong.parts.remove(1);
    assert!(wrong.split_visual(&mesh, &surface).is_err());
    let mut wrong = cache.clone();
    wrong.parts[0].model_record += 16;
    assert!(wrong.split_visual(&mesh, &surface).is_err());
    let mut wrong = cache.clone();
    let first = wrong
        .parts
        .iter_mut()
        .find(|p| p.bump_image.is_some())
        .unwrap();
    let bump = first.bump_image.unwrap();
    first.bump_image = Some(
        wrong
            .images
            .iter()
            .enumerate()
            .find(|(i, image)| image.bump && *i != usize::from(bump))
            .unwrap()
            .0 as u16,
    );
    assert!(wrong.split_visual(&mesh, &surface).is_err());
    let mut wrong_surface = surface.clone();
    wrong_surface.images[0].pixels[0] ^= 1;
    assert!(cache.split_visual(&mesh, &wrong_surface).is_err());
    let bytes = cache.encode().unwrap();
    assert_eq!(Cache::decode(&bytes).unwrap(), cache);
    let mut corrupt = bytes.clone();
    corrupt[160] ^= 1;
    assert!(Cache::decode(&corrupt).is_err());
    assert!(Cache::decode(&bytes[..bytes.len() - 1]).is_err());
    let mut scaled = cache.parts[0].clone();
    scaled.source_placement = (Mat4::from_translation(Vec3::new(7., 8., 9.))
        * Mat4::from_scale(Vec3::new(-2., 3., 4.)))
    .to_cols_array_2d();
    let placement = Mat4::from_cols_array_2d(&scaled.source_placement);
    let point = placement.transform_point3(Vec3::new(0., 0., 2.));
    let local = scaled
        .local_light(point.to_array(), 3., [0.25, 0.5, 1.], 4.)
        .unwrap();
    assert_eq!(local.position, [0., 0., 2.]);
    assert_eq!(
        local.contribution([0.; 3], [0., 0., 1.]).unwrap(),
        [0.25, 0.5, 1.]
    );
    let env = scaled
        .local_environment(Environment {
            direction: [0., 0., 4.],
            directional: [1.; 3],
            ambient: [0.; 3],
        })
        .unwrap();
    assert_eq!(env.direction, [0., 0., 1.]);
    if let Some(out) = std::env::var_os("FFXI_SCENE_SURFACE_OUTPUT") {
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&out)
            .unwrap();
        f.write_all(&bytes).unwrap();
        f.sync_all().unwrap();
        eprintln!(
            "PASS owned apparatus sidecar:41 placements,{} parts,18 source images,{} bytes; {:?}",
            cache.parts.len(),
            bytes.len(),
            out
        );
    }
}
