//! Explicit scoped geometry/image/packed-color baking shared by sky and water.
use engine::surface::{AlphaMode, RgbaImage};
use formats::effect::{Archive, Scoped, Type5Program};
#[allow(dead_code)]
#[path = "effect_geometry.rs"]
pub mod effect_geometry;

pub fn identity(bytes: &[u8]) -> u64 {
    let hash = |bytes: &[u8]| {
        bytes.iter().fold(0xcbf29ce484222325u64, |h, b| {
            (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
        })
    };
    hash(bytes) ^ hash(b"FFXI engine world: upward Y reflection v1")
}

/// The key a zone bundle baked from the file at `path` carries: a verified
/// landscape's committed key on every client, else [`identity`]
/// (`world_core::landscapes::zone_key`).
#[allow(dead_code)]
pub fn zone_key(path: &std::path::Path, bytes: &[u8]) -> u64 {
    world_core::landscapes::zone_key(path, bytes).0
}

pub fn vertex_parameters(word: u32, divisor: f32) -> ([f32; 3], f32) {
    let bytes = word.to_le_bytes();
    (
        [
            f32::from(bytes[0]) / divisor,
            f32::from(bytes[1]) / divisor,
            f32::from(bytes[2]) / divisor,
        ],
        (f32::from(bytes[3]) / divisor).min(1.),
    )
}

#[derive(Debug, Clone, Copy)]
pub enum ModelBinding {
    GroupLocalRecord,
    UniquePaddedName,
    /// Explicit research policy: the nearest group (the program's own group,
    /// then its ancestors) holding exactly one MMB record with the reference
    /// tag. Opt-in per caller; it does not claim a universal source grammar.
    NearestAncestorRecord,
}

fn scoped_image(
    bytes: &[u8],
    records: &[formats::rom::ChunkHead],
    archive: &Archive<'_>,
    scope: usize,
    name: [u8; 16],
) -> Result<RgbaImage, String> {
    image_in_scope(
        bytes,
        records,
        |offset| archive.record_scope(offset),
        scope,
        name,
    )
}

fn image_in_scope(
    bytes: &[u8],
    records: &[formats::rom::ChunkHead],
    record_scope: impl Fn(usize) -> Option<usize>,
    scope: usize,
    name: [u8; 16],
) -> Result<RgbaImage, String> {
    if name == [b' '; 16] {
        return Ok(RgbaImage {
            width: 1,
            height: 1,
            pixels: vec![255; 4],
        });
    }
    let mut found = Vec::new();
    for record in records
        .iter()
        .filter(|r| r.declared & 0x7f == 32 && record_scope(r.offset) == Some(scope))
    {
        let end = record
            .offset
            .checked_add(record.region())
            .ok_or("image extent overflow")?;
        let start = record
            .offset
            .checked_add(formats::rom::RECORD_HEADER_SIZE)
            .ok_or("image offset overflow")?;
        let payload = bytes.get(start..end).ok_or("image outside source")?;
        if payload.get(1..17) == Some(name.as_slice()) {
            found.push(record);
        }
    }
    let [record] = found.as_slice() else {
        return Err("missing/ambiguous group-local effect image".into());
    };
    let payload = &bytes[record.payload_at()..record.offset + record.region()];
    match payload.first() {
        Some(0xb1) => {
            let image = formats::texture::indexed::parse_b1(payload).map_err(|e| e.to_string())?;
            Ok(RgbaImage {
                width: image.width,
                height: image.height,
                pixels: image.decode_bgra_bottom_up(),
            })
        }
        Some(0xa1 | 0x81) => {
            let image = formats::texture::parse(payload).map_err(|e| e.to_string())?;
            Ok(RgbaImage {
                width: image.width,
                height: image.height,
                pixels: image.decode_rgba(),
            })
        }
        _ => Err("unsupported selected effect image".into()),
    }
}

fn reject_ambiguous_mmb_family(
    archive: &Archive<'_>,
    records: &[formats::rom::ChunkHead],
    program: &Scoped<Type5Program<'_>>,
    reference: [u8; 4],
) -> Result<(), String> {
    let primitives = records
        .iter()
        .filter(|r| r.declared & 0x7f == 33)
        .map(|r| (r.offset, r.tag, ()))
        .collect::<Vec<_>>();
    match effect_geometry::nearest_ancestor_record(archive, &primitives, program.scope, reference) {
        Err("no record in current group or ancestors") => Ok(()),
        _ => Err("ambiguous MMB/type33 geometry family; source selector is uncalibrated".into()),
    }
}

#[derive(Debug, Clone, Copy)]
pub enum UvUnits {
    Normalized,
    Texels,
}

#[derive(Debug, Clone, Copy)]
pub struct TriangleSelection {
    pub record: usize,
    pub group: usize,
    /// Explicit source triangle range, not an inferred animation frame.
    pub first_triangle: usize,
    pub triangle_count: usize,
    pub uv_units: UvUnits,
    pub divisor: f32,
}

#[derive(Debug)]
pub struct TriangleBake {
    pub mesh: engine::mesh::MeshData,
    pub surface: engine::surface::MeshSurface,
    pub opacity: Vec<f32>,
    pub skipped_degenerate: usize,
}

/// Local source coordinates reflected to upward Y, without any guessed type5
/// placement/emission. Recomputed face normals avoid uploading source NaNs.
/// Zero-area source triangles are reported and omitted; all-empty rejects.
pub fn triangle_geometry(
    bytes: &[u8],
    selection: TriangleSelection,
) -> Result<TriangleBake, String> {
    if !matches!(selection.divisor, 128. | 255.) {
        return Err("byte divisor must be 128 or 255".into());
    }
    let records = formats::rom::walk_chunks_raw_tags(bytes).map_err(|e| e.to_string())?;
    let scopes = formats::effect::RecordScopes::parse_raw_tags(bytes).map_err(|e| e.to_string())?;
    let record = records
        .iter()
        .find(|r| r.offset == selection.record && r.declared & 0x7f == 31)
        .ok_or("selected type31 record missing")?;
    let geometry = formats::effect::parse_type31_geometry(
        &bytes[record.payload_at()..record.offset + record.region()],
    )
    .map_err(|e| e.to_string())?;
    let group = geometry
        .groups
        .get(selection.group)
        .ok_or("selected type31 group missing")?;
    let end = selection
        .first_triangle
        .checked_add(selection.triangle_count)
        .ok_or("triangle range overflow")?;
    if selection.triangle_count == 0 || end > group.vertices.len() / 3 {
        return Err("selected type31 triangle range outside group".into());
    }
    let scope = scopes
        .record_scope(record.offset)
        .ok_or("type31 scope missing")?;
    let image = if let Some(i) = group.image {
        image_in_scope(
            bytes,
            &records,
            |offset| scopes.record_scope(offset),
            scope,
            geometry.image_names[i],
        )?
    } else {
        RgbaImage {
            width: 1,
            height: 1,
            pixels: vec![255; 4],
        }
    };
    let mut mesh = engine::mesh::MeshData::new();
    let mut surface = engine::surface::MeshSurface {
        repeat: false,
        vertices: Vec::new(),
        images: vec![image],
    };
    let mut opacity = Vec::new();
    let mut skipped_degenerate = 0;
    for source in group.vertices[selection.first_triangle * 3..end * 3]
        .as_chunks::<3>()
        .0
    {
        let points = source.map(|v| {
            let [x, y, z] = v.position;
            glam::Vec3::new(x, -y, z)
        });
        let wide = points.map(|p| p.as_dvec3());
        let cross = (wide[1] - wide[0]).cross(wide[2] - wide[0]);
        if !cross.is_finite() || !cross.length_squared().is_finite() {
            return Err("nonfinite type31 face normal".into());
        }
        if cross.length_squared() == 0. {
            skipped_degenerate += 1;
            continue;
        }
        let normal = cross.normalize().as_vec3();
        for (point, vertex) in points.into_iter().zip(source) {
            let (color, alpha) = vertex_parameters(vertex.color, selection.divisor);
            mesh.indices.push(mesh.vertices.len() as u32);
            mesh.vertices.push(engine::mesh::MeshVertex::new(
                point.to_array(),
                normal.to_array(),
                color,
            ));
            let uv = match selection.uv_units {
                UvUnits::Normalized => vertex.uv,
                UvUnits::Texels => [
                    vertex.uv[0] / surface.images[0].width as f32,
                    vertex.uv[1] / surface.images[0].height as f32,
                ],
            };
            surface.vertices.push(engine::surface::SurfaceVertex {
                uv,
                layer: 0,
                alpha_cutoff: 0.,
                alpha_mode: AlphaMode::BLEND,
                opacity: 1.,
            });
            opacity.push(alpha);
        }
    }
    if mesh.vertices.is_empty() {
        return Err("selected type31 range has no nondegenerate triangles".into());
    }
    println!("OWN explicit type31 record={:#x} scope={:#x} group={} triangle_range={}..{} uv_units={:?} divisor={} vertices={} skipped_degenerate={} image={}x{}; local upward-Y reflection and face normals, no source placement/material/lifecycle interpretation",selection.record,scopes.scopes[scope].offset,selection.group,selection.first_triangle,end,selection.uv_units,selection.divisor,mesh.vertices.len(),skipped_degenerate,surface.images[0].width,surface.images[0].height);
    Ok(TriangleBake {
        mesh,
        surface,
        opacity,
        skipped_degenerate,
    })
}

/// Explicit type-31 record and group placed by one type-5 program (27M).
#[derive(Debug, Clone, Copy)]
pub struct PlacedTriangleSelection {
    pub record: usize,
    pub group: usize,
    pub divisor: f32,
}

/// Place source type-31 vertices with an explicit MZB-convention object,
/// reflect to upward Y and keep packed colour/opacity and repeated UVs.
/// Zero-area triangles are counted and omitted; nonfinite results reject.
/// Source normals are not used (some records hold NaNs); face normals are
/// turned into the upward hemisphere, an own policy for two-sided water so
/// it is lit like the MMB water converted with its source normals.
/// This is a pure conversion: no source lifecycle, material or emission.
pub fn place_triangles(
    vertices: &[formats::effect::Type31Vertex],
    object: &formats::mzb::MzbObject,
    image: RgbaImage,
    divisor: f32,
) -> Result<TriangleBake, String> {
    if !matches!(divisor, 128. | 255.) {
        return Err("byte divisor must be 128 or 255".into());
    }
    if object.scale.into_iter().any(|v| v == 0. || !v.is_finite()) {
        return Err("singular triangle placement".into());
    }
    let (chunks, rest) = vertices.as_chunks::<3>();
    if !rest.is_empty() || chunks.is_empty() {
        return Err("type31 group is not whole triangles".into());
    }
    let mirrored = object.scale.into_iter().product::<f32>() < 0.;
    let mut mesh = engine::mesh::MeshData::new();
    let mut surface = engine::surface::MeshSurface {
        repeat: true,
        vertices: Vec::new(),
        images: vec![image],
    };
    let mut opacity = Vec::new();
    let mut skipped_degenerate = 0;
    for source in chunks {
        let mut source = *source;
        // Same winding convention as primitive_geometry: only a mirrored
        // placement swaps. Face normals follow the resulting winding.
        if mirrored {
            source.swap(1, 2);
        }
        let points = source.map(|v| {
            let [x, y, z] = object.transform_point(v.position);
            glam::DVec3::new(f64::from(x), -f64::from(y), f64::from(z))
        });
        if points.iter().any(|p| !p.is_finite()) {
            return Err("nonfinite placed type31 position".into());
        }
        let cross = (points[1] - points[0]).cross(points[2] - points[0]);
        if !cross.is_finite() {
            return Err("nonfinite placed type31 normal".into());
        }
        if cross.length_squared() == 0. {
            skipped_degenerate += 1;
            continue;
        }
        let mut normal = cross.normalize().as_vec3();
        if normal.y < 0. {
            normal = -normal;
        }
        for (point, vertex) in points.into_iter().zip(source) {
            let (color, alpha) = vertex_parameters(vertex.color, divisor);
            if vertex.uv.iter().any(|v| !v.is_finite()) {
                return Err("nonfinite type31 UV".into());
            }
            mesh.indices.push(mesh.vertices.len() as u32);
            mesh.vertices.push(engine::mesh::MeshVertex::new(
                point.as_vec3().to_array(),
                normal.to_array(),
                color,
            ));
            surface.vertices.push(engine::surface::SurfaceVertex {
                uv: vertex.uv,
                layer: 0,
                alpha_cutoff: 0.,
                alpha_mode: AlphaMode::BLEND,
                opacity: 1.,
            });
            opacity.push(alpha);
        }
    }
    if mesh.vertices.is_empty() {
        return Err("placed type31 group has no nondegenerate triangles".into());
    }
    Ok(TriangleBake {
        mesh,
        surface,
        opacity,
        skipped_degenerate,
    })
}

/// Opt-in 27M policy: one program's explicit type-31 record, which must be
/// the program reference's unique nearest-ancestor type-31 record, with no
/// same-tag MMB or type-33 record in that chain. Images resolve uniquely in
/// the record's own group. The program envelope is the only placement used.
pub fn placed_triangle_geometry(
    bytes: &[u8],
    archive: &Archive<'_>,
    program: &Scoped<Type5Program<'_>>,
    selection: PlacedTriangleSelection,
) -> Result<TriangleBake, String> {
    let envelope = effect_geometry::PlacementEnvelope::read(&program.data)?;
    let records = formats::rom::walk_chunks(bytes).map_err(|e| e.to_string())?;
    let family = |kind: u32| {
        records
            .iter()
            .filter(|r| r.declared & 0x7f == kind)
            .map(|r| (r.offset, r.tag, ()))
            .collect::<Vec<_>>()
    };
    for kind in [33, 46] {
        match effect_geometry::nearest_ancestor_record(
            archive,
            &family(kind),
            program.scope,
            envelope.reference,
        ) {
            Err("no record in current group or ancestors") => {}
            _ => return Err("ambiguous type31/MMB/type33 reference family".into()),
        }
    }
    let triangles = family(31);
    let index = effect_geometry::nearest_ancestor_record(
        archive,
        &triangles,
        program.scope,
        envelope.reference,
    )?;
    if triangles[index].0 != selection.record {
        return Err("selected type31 record is not the nearest unambiguous reference".into());
    }
    let record = records
        .iter()
        .find(|r| r.offset == selection.record)
        .ok_or("selected type31 record missing")?;
    let geometry = formats::effect::parse_type31_geometry(
        &bytes[record.payload_at()..record.offset + record.region()],
    )
    .map_err(|e| e.to_string())?;
    let group = geometry
        .groups
        .get(selection.group)
        .ok_or("selected type31 group missing")?;
    let scope = archive
        .record_scope(record.offset)
        .ok_or("type31 scope missing")?;
    let image = match group.image {
        Some(i) => scoped_image(bytes, &records, archive, scope, geometry.image_names[i])?,
        None => return Err("untextured type31 water group".into()),
    };
    let bake = place_triangles(
        &group.vertices,
        &envelope.object([b' '; 16]),
        image,
        selection.divisor,
    )?;
    println!("OWN placed type31 program={:#x} definition_word={:#x} record={:#x} scope={:#x} group={} divisor={} vertices={} skipped_degenerate={} image={}x{}; program envelope placement only, source lifecycle/emission unassigned",program.offset,envelope.definition_word,selection.record,archive.scopes[scope].offset,selection.group,selection.divisor,bake.mesh.vertices.len(),bake.skipped_degenerate,bake.surface.images[0].width,bake.surface.images[0].height);
    Ok(bake)
}

#[derive(Debug, Clone, Copy)]
pub struct PrimitiveSelection {
    pub record: usize,
    pub group: usize,
    pub uv_units: UvUnits,
    pub divisor: f32,
}

/// Caller-selected facing around the retained source placement origin. No
/// source flag or group word is assigned to a billboard mode by this helper.
pub fn primitive_billboard(
    program: &Scoped<Type5Program<'_>>,
    mesh: &engine::mesh::MeshData,
    mode: engine::world_effect::BillboardMode,
) -> Result<engine::world_effect::Billboard, String> {
    let envelope = effect_geometry::PlacementEnvelope::read(&program.data)?;
    let [x, y, z] = envelope.translation;
    let billboard = engine::world_effect::Billboard {
        pivot: [x, -y, z],
        normal: mesh
            .vertices
            .first()
            .ok_or("empty billboard primitive")?
            .normal,
        mode,
    };
    billboard.validate()?;
    Ok(billboard)
}

/// Explicit family/record/group and UV policy, with source fields preserved.
/// Nonzero extended group words reject until their placement semantics exist.
pub fn primitive_geometry(
    bytes: &[u8],
    archive: &Archive<'_>,
    program: &Scoped<Type5Program<'_>>,
    selection: PrimitiveSelection,
) -> Result<
    (
        engine::mesh::MeshData,
        engine::surface::MeshSurface,
        Vec<f32>,
    ),
    String,
> {
    if !matches!(selection.divisor, 128. | 255.) {
        return Err("byte divisor must be 128 or 255".into());
    }
    let envelope = effect_geometry::PlacementEnvelope::read(&program.data)?;
    let records = formats::rom::walk_chunks(bytes).map_err(|e| e.to_string())?;
    let candidates = records
        .iter()
        .filter(|r| r.declared & 0x7f == 33)
        .map(|r| (r.offset, r.tag, ()))
        .collect::<Vec<_>>();
    let index = effect_geometry::nearest_ancestor_record(
        archive,
        &candidates,
        program.scope,
        envelope.reference,
    )?;
    if candidates[index].0 != selection.record {
        return Err("selected type33 record is not the nearest unambiguous reference".into());
    }
    let record = records
        .iter()
        .find(|r| r.offset == selection.record)
        .ok_or("primitive record missing")?;
    let geometry = formats::effect::parse_type33_geometry(
        &bytes[record.payload_at()..record.offset + record.region()],
    )
    .map_err(|e| e.to_string())?;
    let group = geometry
        .groups
        .get(selection.group)
        .ok_or("selected primitive group missing")?;
    if group.extra_words.is_some_and(|words| words != [0; 4]) {
        return Err("nonzero type33 group words have uncalibrated placement semantics".into());
    }
    let scope = archive
        .record_scope(record.offset)
        .ok_or("primitive scope missing")?;
    let image = scoped_image(bytes, &records, archive, scope, geometry.image_name)?;
    let object = envelope.object([b' '; 16]);
    if object.scale.into_iter().any(|v| v == 0.) {
        return Err("singular primitive placement".into());
    }
    let mut mesh = engine::mesh::MeshData::new();
    let mut surface = engine::surface::MeshSurface {
        repeat: false,
        vertices: Vec::new(),
        images: vec![image],
    };
    let mut opacity = Vec::new();
    for source in group.vertices.as_chunks::<3>().0 {
        let mut source = *source;
        if object.scale.into_iter().product::<f32>() < 0. {
            source.swap(1, 2);
        }
        let points = source.map(|v| {
            let [x, y, z] = object.transform_point(v.position);
            glam::Vec3::new(x, -y, z)
        });
        let normal = (points[1] - points[0])
            .cross(points[2] - points[0])
            .normalize_or_zero();
        if !normal.is_finite()
            || normal.length_squared() < 0.5
            || points.iter().any(|p| !p.is_finite())
        {
            return Err("degenerate/nonfinite primitive placement".into());
        }
        for (point, vertex) in points.into_iter().zip(source) {
            let (color, alpha) = vertex_parameters(vertex.color, selection.divisor);
            mesh.indices.push(mesh.vertices.len() as u32);
            mesh.vertices.push(engine::mesh::MeshVertex::new(
                point.to_array(),
                normal.to_array(),
                color,
            ));
            let uv = match selection.uv_units {
                UvUnits::Normalized => vertex.uv,
                UvUnits::Texels => [
                    vertex.uv[0] / surface.images[0].width as f32,
                    vertex.uv[1] / surface.images[0].height as f32,
                ],
            };
            surface.vertices.push(engine::surface::SurfaceVertex {
                uv,
                layer: 0,
                alpha_cutoff: 0.,
                alpha_mode: AlphaMode::BLEND,
                opacity: 1.,
            });
            opacity.push(alpha);
        }
    }
    println!("OWN explicit type33 program={:#x} definition_word={:#x} record={:#x} scope={:#x} group={} uv_units={:?} divisor={} vertices={} image={}x{}; group extras zero/absent, source family selector/billboard/material/lifecycle unassigned",program.offset,envelope.definition_word,selection.record,archive.scopes[scope].offset,selection.group,selection.uv_units,selection.divisor,mesh.vertices.len(),surface.images[0].width,surface.images[0].height);
    Ok((mesh, surface, opacity))
}

pub fn geometry(
    bytes: &[u8],
    literal: &[u8],
    encoded: &[u8],
    archive: &Archive<'_>,
    program: &Scoped<Type5Program<'_>>,
    divisor: f32,
    binding: ModelBinding,
) -> Result<
    (
        engine::mesh::MeshData,
        engine::surface::MeshSurface,
        Vec<f32>,
    ),
    String,
> {
    if !matches!(divisor, 128. | 255.) {
        return Err("byte divisor must be 128 or 255".into());
    }
    // The original order: the divisor, then an ambiguous family, reject
    // before any model is decoded.
    let records = formats::rom::walk_chunks(bytes).map_err(|e| e.to_string())?;
    let envelope = effect_geometry::PlacementEnvelope::read(&program.data)?;
    reject_ambiguous_mmb_family(archive, &records, program, envelope.reference)?;
    let decoder = formats::mmb_encoded::Decoder::from_containers(literal, encoded)
        .map_err(|e| e.to_string())?;
    let models = decoder
        .collect(bytes, &records)
        .map_err(|e| e.to_string())?;
    geometry_with_models(bytes, &records, &models, archive, program, divisor, binding)
}

/// [`geometry`] over the container's already decoded models (a caller
/// trying many programs of one zone decodes them once).
pub fn geometry_with_models(
    bytes: &[u8],
    records: &[formats::rom::ChunkHead],
    models: &[(usize, [u8; 4], formats::mmb::MmbGeometry)],
    archive: &Archive<'_>,
    program: &Scoped<Type5Program<'_>>,
    divisor: f32,
    binding: ModelBinding,
) -> Result<
    (
        engine::mesh::MeshData,
        engine::surface::MeshSurface,
        Vec<f32>,
    ),
    String,
> {
    if !matches!(divisor, 128. | 255.) {
        return Err("byte divisor must be 128 or 255".into());
    }
    let envelope = effect_geometry::PlacementEnvelope::read(&program.data)?;
    reject_ambiguous_mmb_family(archive, records, program, envelope.reference)?;
    let reference = envelope.reference;
    let index = match binding {
        ModelBinding::GroupLocalRecord => {
            effect_geometry::local_record_model(archive, models, program.scope, reference)?
        }
        ModelBinding::UniquePaddedName => effect_geometry::unique_padded_model(models, reference)?,
        ModelBinding::NearestAncestorRecord => {
            effect_geometry::nearest_ancestor_record(archive, models, program.scope, reference)?
        }
    };
    let model_scope = archive
        .record_scope(models[index].0)
        .ok_or("model scope missing")?;
    println!("OWN effect binding={binding:?} program={:#x} program_scope={:#x} model_record={:#x} model_scope={:#x}",program.offset,archive.scopes[program.scope].offset,models[index].0,archive.scopes[model_scope].offset);
    let model = &models[index].2;
    let triangle_count = model
        .pieces
        .iter()
        .flat_map(|p| &p.models)
        .map(|p| p.triangles().len())
        .sum::<usize>();
    if triangle_count == 0 || triangle_count > engine::water::MAX_VERTICES / 3 {
        return Err("selected effect exceeds geometry bound".into());
    }
    let object = envelope.object(model.model_name);
    // All nonblank images must be unique within this same selected group.
    // Source image bank duplicates or absent images never become white effect.
    let mut images = Vec::new();
    let mut named_images = Vec::new();
    let mut layers = std::collections::HashMap::new();
    let mut part_layers = Vec::new();
    for part in model.pieces.iter().flat_map(|p| &p.models) {
        let name = part.texture_name;
        let layer = if let Some(layer) = layers.get(&name) {
            *layer
        } else {
            let image = scoped_image(bytes, records, archive, model_scope, name)?;
            let layer = u32::try_from(images.len()).map_err(|_| "effect image count")?;
            named_images.push((name, image.clone()));
            images.push(image);
            layers.insert(name, layer);
            layer
        };
        part_layers.push((part.triangles().len() * 3, layer));
    }
    let world = formats::landscape::ZoneWorld {
        models: vec![models[index].2.clone()],
        placements: vec![formats::landscape::PlacedModel { model: 0, object }],
        unmatched: 0,
    };
    let (mut mesh, mut surface) =
        asset_cache::zone::textured_placed_mesh_with_images(&world, named_images)?;
    let words = effect_geometry::placed_color_words(&world)?;
    if mesh.vertices.len() != words.len() {
        return Err("effect packed vertex order mismatch".into());
    }
    let mut cursor = 0;
    for (count, layer) in part_layers {
        let part = surface
            .vertices
            .get_mut(cursor..cursor + count)
            .ok_or("effect material order mismatch")?;
        for vertex in part {
            vertex.layer = layer;
            vertex.alpha_cutoff = 0.;
            vertex.alpha_mode = AlphaMode::BLEND;
        }
        cursor += count;
    }
    if cursor != surface.vertices.len() {
        return Err("incomplete effect material binding".into());
    }
    surface.images = images;
    let mut opacity = Vec::with_capacity(words.len());
    for (vertex, word) in mesh.vertices.iter_mut().zip(words) {
        let (color, alpha) = vertex_parameters(word, divisor);
        vertex.color = color;
        opacity.push(alpha);
    }
    Ok((mesh, surface, opacity))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source_record(bytes: &mut Vec<u8>, tag: [u8; 4], kind: u32, payload: &[u8]) {
        let size = (16 + payload.len()).next_multiple_of(16);
        bytes.extend_from_slice(&tag);
        bytes.extend_from_slice(&(((size as u32) << 3) | kind).to_le_bytes());
        bytes.extend_from_slice(&[0; 8]);
        bytes.extend_from_slice(payload);
        bytes.resize(bytes.len() + size - 16 - payload.len(), 0);
    }

    #[test]
    fn placed_triangles_follow_the_envelope_and_keep_packed_parameters() {
        let vertex = |position: [f32; 3], color: u32, uv: [f32; 2]| formats::effect::Type31Vertex {
            position,
            normal_bits: [0xffc00000; 3],
            color,
            uv,
        };
        let source = [
            vertex([0., 0., 0.], 0x40808080, [0., 0.]),
            vertex([1., 0., 0.], 0x40808080, [15., 0.]),
            vertex([0., 0., 1.], 0x80404040, [0., 15.]),
            // Zero-area triangle: counted and omitted.
            vertex([2., 0., 2.], 0, [0., 0.]),
            vertex([2., 0., 2.], 0, [0., 0.]),
            vertex([2., 0., 2.], 0, [0., 0.]),
        ];
        let object = |scale: [f32; 3]| formats::mzb::MzbObject {
            id: [b' '; 16],
            translation: [420., 0.5, 500.],
            rotation: [0.; 3],
            scale,
            extra: [0.; 4],
            refs: Vec::new(),
        };
        let image = || RgbaImage {
            width: 1,
            height: 1,
            pixels: vec![255; 4],
        };
        let bake = place_triangles(&source, &object([20., 1., 20.]), image(), 128.).unwrap();
        assert_eq!(bake.skipped_degenerate, 1);
        assert_eq!(bake.mesh.vertices.len(), 3);
        assert!(bake.surface.repeat, "water UVs repeat");
        let positions = bake
            .mesh
            .vertices
            .iter()
            .map(|v| v.position)
            .collect::<Vec<_>>();
        assert_eq!(
            positions,
            [[420., -0.5, 500.], [440., -0.5, 500.], [420., -0.5, 520.]]
        );
        assert_eq!(bake.opacity, [0.5, 0.5, 1.]);
        assert_eq!(bake.mesh.vertices[2].color, [0.5; 3]);
        assert_eq!(bake.surface.vertices[1].uv, [15., 0.]);
        assert!(bake
            .surface
            .vertices
            .iter()
            .all(|v| v.alpha_mode == AlphaMode::BLEND && v.alpha_cutoff == 0.));
        let normal = bake.mesh.vertices[0].normal;
        assert_eq!(normal, [0., 1., 0.], "flat water faces up");
        // A mirrored placement swaps winding; the face still faces up.
        let mirrored = place_triangles(&source, &object([-20., 1., 20.]), image(), 128.).unwrap();
        assert_eq!(mirrored.mesh.vertices[0].normal, normal);
        assert_eq!(mirrored.mesh.vertices[1].position, [420., -0.5, 520.]);
        for bad in [
            place_triangles(&source, &object([0., 1., 20.]), image(), 128.),
            place_triangles(&source, &object([20., 1., 20.]), image(), 100.),
            place_triangles(&source[..4], &object([20., 1., 20.]), image(), 128.),
            place_triangles(&source[3..], &object([20., 1., 20.]), image(), 128.),
        ] {
            assert!(bad.is_err());
        }
        let mut nan = source;
        nan[0].position[0] = f32::NAN;
        assert!(place_triangles(&nan, &object([20., 1., 20.]), image(), 128.).is_err());
    }

    #[test]
    fn triangle_conversion_reports_zero_area_and_avoids_nonfinite_source_normals() {
        let mut bytes = vec![0; 32];
        bytes[..4].copy_from_slice(b"own ");
        bytes[4..8].copy_from_slice(&0x101u32.to_le_bytes());
        let mut payload = 6u32.to_le_bytes().to_vec();
        payload.extend_from_slice(&[0, 1]);
        for n in [2u16, 2, 120, 101] {
            payload.extend_from_slice(&n.to_le_bytes());
        }
        for position in [
            [0f32; 3],
            [0.; 3],
            [0.; 3],
            [0., 0., 0.],
            [1., 0., 0.],
            [0., 1., 0.],
        ] {
            for x in position {
                payload.extend_from_slice(&x.to_le_bytes());
            }
            for n in [0xffc00000u32; 3] {
                payload.extend_from_slice(&n.to_le_bytes());
            }
            payload.extend_from_slice(&0x80402080u32.to_le_bytes());
            for x in [-0.5f32, 256.] {
                payload.extend_from_slice(&x.to_le_bytes());
            }
        }
        source_record(&mut bytes, *b"own ", 31, &payload);
        source_record(&mut bytes, *b"end\0", 0, &[]);
        let selection = TriangleSelection {
            record: 32,
            group: 0,
            first_triangle: 0,
            triangle_count: 2,
            uv_units: UvUnits::Normalized,
            divisor: 128.,
        };
        let bake = triangle_geometry(&bytes, selection).unwrap();
        assert_eq!(bake.skipped_degenerate, 1);
        assert_eq!(bake.mesh.vertices.len(), 3);
        assert_eq!(bake.mesh.vertices[2].position, [0., -1., 0.]);
        assert!(bake
            .mesh
            .vertices
            .iter()
            .all(|v| v.normal == [0., 0., -1.] && v.color == [1., 0.25, 0.5]));
        assert_eq!(bake.opacity, [1.; 3]);
        assert!(bake.surface.vertices.iter().all(|v| v.uv == [-0.5, 256.]));
        assert_eq!(bake.surface.images[0].pixels, [255; 4]);
        assert!(triangle_geometry(
            &bytes,
            TriangleSelection {
                triangle_count: 1,
                ..selection
            }
        )
        .unwrap_err()
        .contains("no nondegenerate"));
        for invalid in [
            TriangleSelection {
                first_triangle: usize::MAX,
                ..selection
            },
            TriangleSelection {
                triangle_count: 0,
                ..selection
            },
            TriangleSelection {
                group: 1,
                ..selection
            },
            TriangleSelection {
                record: 33,
                ..selection
            },
            TriangleSelection {
                divisor: f32::NAN,
                ..selection
            },
        ] {
            assert!(triangle_geometry(&bytes, invalid).is_err());
        }
    }

    #[test]
    fn owned_cure_ranges_preserve_mesh_image_opacity_and_reject_ambiguous_image() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let bytes = std::fs::read(std::path::Path::new(&root).join("ROM/10/9.DAT")).unwrap();
        let records = formats::rom::walk_chunks_raw_tags(&bytes).unwrap();
        for (record, total) in [(0x1330, 2), (0x1440, 2), (0x1550, 8)] {
            let source = records.iter().find(|r| r.offset == record).unwrap();
            let geometry = formats::effect::parse_type31_geometry(
                &bytes[source.payload_at()..source.offset + source.region()],
            )
            .unwrap();
            for first_triangle in (0..total).step_by(2) {
                let selection = TriangleSelection {
                    record,
                    group: 0,
                    first_triangle,
                    triangle_count: 2,
                    uv_units: UvUnits::Normalized,
                    divisor: 128.,
                };
                let bake = triangle_geometry(&bytes, selection).unwrap();
                assert_eq!(bake.mesh.vertices.len(), 6);
                assert_eq!(bake.skipped_degenerate, 0);
                for (((v, s), &alpha), raw) in bake
                    .mesh
                    .vertices
                    .iter()
                    .zip(&bake.surface.vertices)
                    .zip(&bake.opacity)
                    .zip(&geometry.groups[0].vertices[first_triangle * 3..first_triangle * 3 + 6])
                {
                    assert_eq!(
                        v.position,
                        [raw.position[0], -raw.position[1], raw.position[2]]
                    );
                    assert_eq!(s.uv, raw.uv);
                    assert_eq!((v.color, alpha), vertex_parameters(raw.color, 128.));
                    assert!(v.normal.iter().all(|n| n.is_finite()));
                }
                let texels = triangle_geometry(
                    &bytes,
                    TriangleSelection {
                        uv_units: UvUnits::Texels,
                        divisor: 255.,
                        ..selection
                    },
                )
                .unwrap();
                let image = &bake.surface.images[0];
                for (a, b) in bake.surface.vertices.iter().zip(&texels.surface.vertices) {
                    assert_eq!(
                        b.uv,
                        [a.uv[0] / image.width as f32, a.uv[1] / image.height as f32]
                    );
                }
                assert_eq!(texels.opacity, vec![128. / 255.; 6]);
            }
        }
        let selection = TriangleSelection {
            record: 0x1330,
            group: 0,
            first_triangle: 0,
            triangle_count: 2,
            uv_units: UvUnits::Normalized,
            divisor: 128.,
        };
        let image = records.iter().find(|r| r.offset == 0x2940).unwrap();
        let image_payload = &bytes[image.payload_at()..image.offset + image.region()];
        let final_record = records.last().unwrap();
        let mut duplicate = bytes[..final_record.offset].to_vec();
        source_record(&mut duplicate, image.tag, 32, image_payload);
        duplicate.extend_from_slice(&bytes[final_record.offset..]);
        assert!(triangle_geometry(&duplicate, selection)
            .unwrap_err()
            .contains("ambiguous"));
        let mut sibling = bytes[..final_record.offset].to_vec();
        // Remove the original name match; a child scope's image is no fallback.
        sibling[image.payload_at() + 1] = b'X';
        source_record(&mut sibling, *b"own1", 1, &[]);
        source_record(&mut sibling, image.tag, 32, image_payload);
        source_record(&mut sibling, *b"end\0", 0, &[]);
        sibling.extend_from_slice(&bytes[final_record.offset..]);
        assert!(triangle_geometry(&sibling, selection)
            .unwrap_err()
            .contains("missing"));
    }

    // Paradox arena programs reference MMB records held by their parent group.
    // Group-local binding must keep rejecting them; the opt-in ancestor policy
    // binds the unique parent record and still rejects ambiguity/unrelated groups.
    #[test]
    fn owned_nearest_ancestor_binding_is_opt_in_unique_and_scoped() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let bytes = std::fs::read(root.join("ROM3/0/35.DAT")).unwrap();
        let literal = std::fs::read(root.join("ROM/0/75.DAT")).unwrap();
        let encoded = std::fs::read(root.join("ROM/0/126.DAT")).unwrap();
        let archive = Archive::parse(&bytes).unwrap();
        let program = |offset| {
            archive
                .programs
                .iter()
                .find(|p| p.offset == offset)
                .unwrap()
        };
        let wd07 = program(0x4db2e0);
        assert_eq!(
            geometry(
                &bytes,
                &literal,
                &encoded,
                &archive,
                wd07,
                128.,
                ModelBinding::GroupLocalRecord
            )
            .unwrap_err(),
            "no group-local model record"
        );
        let (mesh, surface, opacity) = geometry(
            &bytes,
            &literal,
            &encoded,
            &archive,
            wd07,
            128.,
            ModelBinding::NearestAncestorRecord,
        )
        .unwrap();
        assert_eq!(mesh.vertices.len(), 216 * 3);
        assert_eq!(opacity.len(), mesh.vertices.len());
        assert_eq!(surface.images.len(), 1);
        let records = formats::rom::walk_chunks(&bytes).unwrap();
        let decoder = formats::mmb_encoded::Decoder::from_containers(&literal, &encoded).unwrap();
        let models = decoder.collect(&bytes, &records).unwrap();
        let index =
            effect_geometry::nearest_ancestor_record(&archive, &models, wd07.scope, *b"4epo")
                .unwrap();
        assert_eq!(models[index].0, 0x4c05c0);
        assert_ne!(archive.record_scope(models[index].0), Some(wd07.scope));
        assert_eq!(
            archive.scopes[wd07.scope].parent,
            archive.record_scope(models[index].0)
        );
        let mut duplicates = models.clone();
        duplicates.push(models[index].clone());
        assert_eq!(
            effect_geometry::nearest_ancestor_record(&archive, &duplicates, wd07.scope, *b"4epo"),
            Err("ambiguous nearest ancestor record")
        );
        // A sibling top-level group never sees records under d_si/effe.
        assert_eq!(
            effect_geometry::nearest_ancestor_record(
                &archive,
                &models,
                program(0xd0).scope,
                *b"4epo"
            ),
            Err("no record in current group or ancestors")
        );
    }

    #[test]
    fn owned_family_collisions_reject_before_mmb_binding_and_explicit_primitives_preserve_source_data(
    ) {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let bytes = std::fs::read(std::path::Path::new(&root).join("ROM/0/125.DAT")).unwrap();
        let archive = Archive::parse(&bytes).unwrap();
        let program = |offset| {
            archive
                .programs
                .iter()
                .find(|p| p.offset == offset)
                .unwrap()
        };
        for offset in [
            0xc8860, 0xc89a0, 0xc8ae0, 0x1248a0, 0x124a50, 0x187080, 0x187230,
        ] {
            assert_eq!(
                geometry(
                    &bytes,
                    &[],
                    &[],
                    &archive,
                    program(offset),
                    128.,
                    ModelBinding::GroupLocalRecord
                )
                .unwrap_err(),
                "ambiguous MMB/type33 geometry family; source selector is uncalibrated"
            );
        }
        let selection = PrimitiveSelection {
            record: 0x2cee0,
            group: 0,
            uv_units: UvUnits::Normalized,
            divisor: 128.,
        };
        let (mesh, surface, opacity) =
            primitive_geometry(&bytes, &archive, program(0xa87e0), selection).unwrap();
        assert_eq!(mesh.vertices.len(), 6);
        assert_eq!(opacity, vec![1.; 6]);
        assert!(mesh.vertices.iter().all(|v| v.color == [1.; 3]));
        assert_eq!(
            (surface.images[0].width, surface.images[0].height),
            (64, 64)
        );
        assert_eq!(surface.vertices[1].uv, [0.984375, 0.]);
        let (_, texels, _) = primitive_geometry(
            &bytes,
            &archive,
            program(0xa87e0),
            PrimitiveSelection {
                uv_units: UvUnits::Texels,
                ..selection
            },
        )
        .unwrap();
        for (a, b) in surface.vertices.iter().zip(&texels.vertices) {
            assert_eq!(b.uv, a.uv.map(|v| v / 64.));
        }
        assert!(primitive_geometry(
            &bytes,
            &archive,
            program(0xa87e0),
            PrimitiveSelection {
                record: 0x2ce20,
                ..selection
            }
        )
        .is_err());
        assert!(primitive_geometry(
            &bytes,
            &archive,
            program(0xa87e0),
            PrimitiveSelection {
                group: 1,
                ..selection
            }
        )
        .is_err());
        assert!(primitive_geometry(
            &bytes,
            &archive,
            program(0xa87e0),
            PrimitiveSelection {
                divisor: 0.,
                ..selection
            }
        )
        .is_err());
        let (_, moon, _) = primitive_geometry(
            &bytes,
            &archive,
            program(0x124a50),
            PrimitiveSelection {
                record: 0x138ec0,
                uv_units: UvUnits::Texels,
                ..selection
            },
        )
        .unwrap();
        assert!(moon
            .vertices
            .iter()
            .all(|v| v.uv.iter().all(|v| (0. ..=1.).contains(v))));
        assert!(primitive_geometry(
            &bytes,
            &archive,
            program(0x19c810),
            PrimitiveSelection {
                record: 0x1a4da0,
                group: 1,
                ..selection
            }
        )
        .unwrap_err()
        .contains("uncalibrated placement"));
    }
}
