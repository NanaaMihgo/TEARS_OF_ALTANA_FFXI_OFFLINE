//! Convert a decoded zone landscape file into engine-ready meshes.
//!
//! The modern `f_*` zone files carry their world geometry in the MZB's terrain
//! blocks (`formats::mzb::parse_terrain`): one mesh per object placement,
//! already grouped by the placement transforms. This module flattens those
//! blocks into a single [`MeshData`], baking a simple terrain color so the
//! result is legible before textures exist.

use engine::mesh::{Bounds, MeshData, MeshVertex};
use formats::{landscape, mzb, rom, FormatResult};

/// Build a renderable mesh from the terrain blocks embedded in a zone's MZB.
pub fn terrain_mesh(bytes: &[u8]) -> FormatResult<MeshData> {
    let records = rom::walk_chunks(bytes)?;
    let mut mesh = MeshData::new();
    for record in &records {
        let payload_at = record.payload_at();
        let payload_len = record.region().saturating_sub(0x10);
        let Some(payload) = bytes.get(payload_at..payload_at + payload_len) else {
            continue;
        };
        if record.declared & 0x7f != 28 && !mzb::looks_like_mzb(payload) {
            continue;
        }
        let terrain = mzb::parse_terrain(payload)?;
        append_terrain(&mut mesh, &terrain);
    }
    Ok(mesh)
}

/// Build the full world mesh: MZB terrain plus any in-file MMB models placed by
/// the MZB (only some zones carry the latter). Positions are transformed to
/// world space; normals are recomputed per triangle.
pub fn world_mesh(bytes: &[u8]) -> FormatResult<MeshData> {
    let mut mesh = terrain_mesh(bytes)?;
    let world = landscape::assemble_member(bytes)?;
    mesh.append(&placed_mesh(&world));
    Ok(mesh)
}

/// Visual model presentation kept separate from collision terrain. Texture
/// surfaces are a separate conversion step; this preserves the color diagnostic.
pub fn placed_mesh(world: &landscape::ZoneWorld) -> MeshData {
    let mut mesh = MeshData::new();
    for placed in &world.placements {
        let geometry = &world.models[placed.model];
        for piece in &geometry.pieces {
            for model in &piece.models {
                for mut triangle in model.triangles() {
                    if placed.object.scale.into_iter().product::<f32>() < 0. {
                        triangle.swap(1, 2);
                    }
                    let p = [
                        placed
                            .object
                            .transform_point(model.vertices[triangle[0] as usize].position),
                        placed
                            .object
                            .transform_point(model.vertices[triangle[1] as usize].position),
                        placed
                            .object
                            .transform_point(model.vertices[triangle[2] as usize].position),
                    ];
                    let p = p.map(engine_point);
                    let normal = face_normal(p[0], p[1], p[2]);
                    let color = model_tint(triangle, model);
                    mesh.push_triangle(p[0], p[1], p[2], normal, color);
                }
            }
        }
    }
    mesh
}

/// Source world coordinates use downward Y; the engine uses upward Y.
fn engine_point([x, y, z]: [f32; 3]) -> [f32; 3] {
    [x, -y, z]
}

fn normal_matrix(object: &mzb::MzbObject) -> Result<glam::Mat3, String> {
    let [rx, ry, rz] = object.rotation;
    let matrix = glam::Mat3::from_rotation_z(rz)
        * glam::Mat3::from_rotation_y(ry)
        * glam::Mat3::from_rotation_x(rx)
        * glam::Mat3::from_diagonal(glam::Vec3::from(object.scale));
    if !matrix.is_finite() {
        return Err("nonfinite visual placement".into());
    }
    if matrix.determinant().abs() < 1e-8 {
        // Qufim contains finite [40,40,0] planar placements. Their geometry
        // remains valid, but source normals have no inverse transform. A zero
        // smooth normal selects the transformed face normal in the converter.
        return Ok(glam::Mat3::ZERO);
    }
    Ok(glam::Mat3::from_diagonal(glam::Vec3::new(1., -1., 1.)) * matrix.inverse().transpose())
}

fn append_terrain(mesh: &mut MeshData, terrain: &mzb::MzbTerrain) {
    let mut bounds = Bounds::empty();
    for block in &terrain.blocks {
        for vertex in &block.vertices {
            bounds.extend(engine_point(*vertex));
        }
    }

    for block in &terrain.blocks {
        // Blocks are tiny (a handful of vertices); a linear local cache avoids a
        // hash map per block while still deduplicating (vertex, normal) pairs.
        let mut local: Vec<((u16, u16), u32)> = Vec::new();
        for (triangle, &normal_index) in block.triangles.iter().zip(&block.triangle_normals) {
            let source_normal = engine_point(
                block
                    .normals
                    .get(normal_index as usize)
                    .copied()
                    .unwrap_or([0., 1., 0.]),
            );
            // Some owned placements have unusable normal transforms despite
            // finite world vertices. Derive flat shading from that triangle;
            // collision positions are preserved and still validated separately.
            let fallback_normal = if source_normal.iter().all(|f| f.is_finite()) {
                None
            } else {
                let positions = triangle.map(|index| {
                    engine_point(
                        block
                            .vertices
                            .get(index as usize)
                            .copied()
                            .unwrap_or([0.; 3]),
                    )
                });
                let normal = face_normal(positions[0], positions[1], positions[2]);
                Some(if block.mirrored {
                    normal.map(|n| -n)
                } else {
                    normal
                })
            };
            let mut out = [0u32; 3];
            for (slot, &vertex_index) in triangle.iter().enumerate() {
                let key = (vertex_index, normal_index);
                out[slot] = match local
                    .iter()
                    .find(|(k, _)| fallback_normal.is_none() && *k == key)
                {
                    Some(&(_, index)) => index,
                    None => {
                        let position = block
                            .vertices
                            .get(vertex_index as usize)
                            .copied()
                            .unwrap_or([0.0; 3]);
                        // Source world Y points downward; reflect coordinates
                        // together with finite source or geometric normals.
                        let position = engine_point(position);
                        let normal = fallback_normal.unwrap_or(source_normal);
                        let color = terrain_color(position, normal, &bounds);
                        mesh.vertices.push(MeshVertex::new(position, normal, color));
                        let index = (mesh.vertices.len() - 1) as u32;
                        if fallback_normal.is_none() {
                            local.push((key, index));
                        }
                        index
                    }
                };
            }
            // A reflected placement reverses geometric winding while its
            // transformed source normals retain the intended surface side.
            // Preserve vertex order/values and compensate only this instance.
            if block.mirrored {
                out.swap(1, 2);
            }
            mesh.indices.extend_from_slice(&out);
        }
    }
}

fn face_normal(a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> [f32; 3] {
    let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let n = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if len > 1.0e-6 {
        [n[0] / len, n[1] / len, n[2] / len]
    } else {
        [0.0, 1.0, 0.0]
    }
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

/// Grass on flat ground, rock on steep faces, lighter with altitude.
fn terrain_color(position: [f32; 3], normal: [f32; 3], bounds: &Bounds) -> [f32; 3] {
    const GRASS: [f32; 3] = [0.24, 0.42, 0.20];
    const ROCK: [f32; 3] = [0.40, 0.38, 0.34];
    const SNOW: [f32; 3] = [0.62, 0.62, 0.60];

    let up = normal[1].clamp(0.0, 1.0);
    let slope = up * up;
    let height = if bounds.max[1] > bounds.min[1] {
        ((position[1] - bounds.min[1]) / (bounds.max[1] - bounds.min[1])).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let base = mix(ROCK, GRASS, slope);
    mix(base, SNOW, (height * height * 0.7).clamp(0.0, 1.0))
}

/// re786: an MMB vertex colour as the engine's vertex colour factor.
///
/// The colour is a packed D3DCOLOR (A in bits 24-31, R 16-23, G 8-15, B
/// 0-7; SPEC-weather-night-lighting-re734 §1.4). The client lights it as
/// the diffuse and ambient material and doubles the stage-0 product
/// (MODULATE2X), so 0x80 is neutral: the factor is byte / 128 (0x80 = 1,
/// 0xff = 1.99), the engine's unit colour for a neutral vertex. Alpha is
/// not carried (the visual has no vertex alpha).
pub fn vertex_colour(packed: u32) -> [f32; 3] {
    [16, 8, 0].map(|shift| ((packed >> shift) & 0xff) as f32 / 128.)
}

/// Equal positions, normals and indices (colours not compared).
fn same_geometry(a: &MeshData, b: &MeshData) -> bool {
    a.indices == b.indices
        && a.vertices.len() == b.vertices.len()
        && a.vertices
            .iter()
            .zip(&b.vertices)
            .all(|(a, b)| a.position == b.position && a.normal == b.normal)
}

/// What [`recolour_visual`] did.
#[derive(Clone, Debug, PartialEq)]
pub struct Recolour {
    /// The level of detail whose decode the baked visual matches:
    /// `"near"` (re742's rebound bundles and any zone without detail
    /// families) or `"plain"`.
    pub level: &'static str,
    /// Corners (indices) of the visual.
    pub corners: usize,
    /// Vertices before and after (a merged visual is re-merged with the
    /// colours; corners that merged under unit colours may split).
    pub vertices: (usize, usize),
    /// Corners whose colour is not neutral (any channel other than 0x80).
    pub shaded: usize,
    /// Mean colour factor over the corners.
    pub mean: [f32; 3],
    /// Corners whose baked normal differs from the decode's (kept as baked).
    pub normals_differ: usize,
    /// re867: corners whose opacity is not one (blended overlay corners take
    /// the decode's vertex alpha, [`engine::surface::zone_vertex_opacity`]).
    pub feathered: usize,
    /// Decode corners the bake does not hold (whole triangles, in order;
    /// 0 for a bake that is the decode).
    pub skipped: usize,
}

/// re786: `baked` with the zone's MMB vertex colours ([`vertex_colour`]);
/// re867: and its blended overlay corners with the decode's vertex alpha
/// (their surface opacity), so a bundle baked before re867 takes it back.
///
/// The baked visual must be this zone's placed models as decoded now, at the
/// near level of detail ([`bind_near_detail`]; re742's rebakes) or the
/// plain one, corner for corner: every corner's position equal to the
/// decode's bit for bit, or the decode's triangles in order with whole
/// triangles left out (an older bake that dropped some). Everything but the colours (and the blended corners' opacity) is kept: positions,
/// normals, indices, surface vertices and images. A merged visual (27K,
/// indices not one per corner) is expanded and merged again with the
/// colours, so corners that merged under unit colours split where their
/// colours differ. Errors when no level matches.
pub fn recolour_visual(
    bytes: &[u8],
    literal: &[u8],
    encoded: &[u8],
    baked: &Visual,
) -> Result<(Visual, Recolour), String> {
    use engine::surface::AlphaMode;
    let plain_world = visual_world(bytes, literal, encoded)?;
    let mut near_world = plain_world.clone();
    let rebound = bind_near_detail(&mut near_world);
    let mut levels = vec![("near", near_world)];
    if rebound > 0 {
        levels.push(("plain", plain_world));
    }
    let (mesh, surface) = baked;
    let identity = mesh
        .indices
        .iter()
        .enumerate()
        .all(|(k, i)| *i as usize == k);
    let mut tried = Vec::new();
    for (level, world) in levels {
        // Positions and colours only: no image is decoded.
        let (decoded, decoded_surface) = textured_placed_mesh_with_images(&world, Vec::new())?;
        let n = mesh.indices.len();
        let dn = decoded.indices.len();
        let same = |k: usize, d: usize| {
            decoded.vertices[d].position.map(f32::to_bits)
                == mesh.vertices[mesh.indices[k] as usize]
                    .position
                    .map(f32::to_bits)
        };
        // Corner k of the bake is corner source[k] of the decode: the same
        // corner, or (a bake that left out whole triangles) the
        // decode's triangles in order with the missing ones skipped.
        let source: Option<Vec<usize>> = if dn == n {
            (0..n).all(|k| same(k, k)).then(|| (0..n).collect())
        } else if dn > n {
            let mut out = Vec::with_capacity(n);
            let mut d = 0;
            for t in 0..n / 3 {
                while d + 3 <= dn && !(0..3).all(|c| same(3 * t + c, d + c)) {
                    d += 3;
                }
                if d + 3 > dn {
                    break;
                }
                out.extend(d..d + 3);
                d += 3;
            }
            (out.len() == n).then_some(out)
        } else {
            None
        };
        let Some(source) = source else {
            tried.push(format!("{level}: {dn} corners, positions differ"));
            continue;
        };
        let mut out = MeshData::new();
        let mut out_surface = engine::surface::MeshSurface {
            repeat: surface.repeat,
            vertices: Vec::with_capacity(mesh.indices.len()),
            images: Vec::new(),
        };
        let mut normals_differ = 0;
        let mut feathered = 0;
        let (mut shaded, mut sum) = (0usize, [0f64; 3]);
        for (k, &i) in mesh.indices.iter().enumerate() {
            let mut v = mesh.vertices[i as usize];
            let colour = decoded.vertices[source[k]].color;
            if decoded.vertices[source[k]].normal != v.normal {
                normals_differ += 1;
            }
            if colour != [1.; 3] {
                shaded += 1;
            }
            for (s, c) in sum.iter_mut().zip(colour) {
                *s += f64::from(c);
            }
            v.color = colour;
            out.vertices.push(v);
            // re867: a blended corner takes the decode's vertex alpha too.
            let mut s = surface.vertices[i as usize];
            let d = decoded_surface.vertices[source[k]];
            if s.alpha_mode == AlphaMode::BLEND && d.alpha_mode == AlphaMode::BLEND {
                s.opacity = d.opacity;
            }
            if s.opacity != 1. {
                feathered += 1;
            }
            out_surface.vertices.push(s);
        }
        out.indices = (0..out.vertices.len() as u32).collect();
        let corners = mesh.indices.len();
        let (out, out_surface) = if identity {
            (out, out_surface)
        } else {
            let (m, s, _) = crate::vertex_merge::merge_identical_vertices(&out, &out_surface)?;
            (m, s)
        };
        let out_surface = engine::surface::MeshSurface {
            images: surface.images.clone(),
            ..out_surface
        };
        let n = corners.max(1) as f64;
        let report = Recolour {
            level,
            corners,
            vertices: (mesh.vertices.len(), out.vertices.len()),
            shaded,
            mean: sum.map(|s| (s / n) as f32),
            normals_differ,
            feathered,
            skipped: dn - corners,
        };
        return Ok(((out, out_surface), report));
    }
    Err(format!(
        "baked visual ({} corners) matches no level of detail of the zone's decode ({})",
        mesh.indices.len(),
        tried.join(", ")
    ))
}

fn model_tint(triangle: [u16; 3], model: &formats::mmb::MmbModel) -> [f32; 3] {
    let packed = model
        .vertices
        .get(triangle[0] as usize)
        .map(|vertex| vertex.color)
        .unwrap_or(0xffff_ffff);
    // The packed color is only a hint (channel order unconfirmed); fall back to
    // a neutral stone tint when it looks degenerate.
    let r = ((packed >> 16) & 0xff) as f32 / 255.0;
    let g = ((packed >> 8) & 0xff) as f32 / 255.0;
    let b = (packed & 0xff) as f32 / 255.0;
    if r + g + b < 0.05 {
        [0.55, 0.52, 0.48]
    } else {
        [r, g, b]
    }
}

/// Decode visual models using an owned literal calibration container. Collision
/// remains available independently through `terrain_mesh`.
pub fn decoded_visual_mesh(
    bytes: &[u8],
    reference: &[u8],
) -> Result<(MeshData, engine::surface::MeshSurface), String> {
    visual_mesh_with_calibration(bytes, reference, bytes)
}

/// Decode a selected zone using a separately validated owned calibration pair.
/// Literal-only geometry does not need calibration; encoded zones may have a
/// different sun mesh and cannot be assumed to match the literal reference.
pub fn visual_mesh_with_calibration(
    bytes: &[u8],
    literal: &[u8],
    encoded: &[u8],
) -> Result<(MeshData, engine::surface::MeshSurface), String> {
    textured_placed_mesh(bytes, &visual_world(bytes, literal, encoded)?)
}

/// The model the client draws for a placement seen from near (re742,
/// SPEC-zone-lod-re742): a placement whose id ends (last character above a
/// space) in `h`, `m` or `l` names a family of up to three detail levels,
/// the id with that character replaced. The client binds three slots per
/// placement: near takes the `h` level, else `m`, else `l`; middle takes
/// `m`, else `h`, else `l`; far takes `l`, else `m`, else `h`. It draws the
/// near slot while the camera is within the placement's first distance
/// (MZB object float 13, `extra[1]`), the middle slot out to the larger of
/// floats 13 and 14, and the far slot beyond. Other ids bind their own
/// model in every slot. `None`: no model of the family exists.
pub fn near_detail_model(
    by_name: &std::collections::HashMap<[u8; 16], usize>,
    id: [u8; 16],
) -> Option<usize> {
    let last = id.iter().rposition(|b| *b > 0x20);
    match last {
        Some(at) if at > 0 && matches!(id[at], b'h' | b'm' | b'l') => {
            let variant = |c: u8| {
                let mut name = id;
                name[at] = c;
                by_name.get(&name).copied()
            };
            variant(b'h')
                .or_else(|| variant(b'm'))
                .or_else(|| variant(b'l'))
        }
        _ => by_name.get(&id).copied(),
    }
}

/// Rebind every placement to the model the client draws from near
/// ([`near_detail_model`]): a static scene seen from the player's place
/// needs the near level (Al'Taieu's sea: its `_water_id01_m` middle level
/// leaves out the cells its hills hide from afar; the near `_h` tile is
/// whole). Returns how many placements changed model. Lookup by id keeps
/// the join's rule (a later model with the same id wins).
pub fn bind_near_detail(world: &mut landscape::ZoneWorld) -> usize {
    let mut by_name = std::collections::HashMap::new();
    for (i, m) in world.models.iter().enumerate() {
        by_name.insert(m.model_name, i);
    }
    let mut changed = 0;
    for k in 0..world.placements.len() {
        let id = world.placements[k].object.id;
        if let Some(model) = near_detail_model(&by_name, id) {
            if model != world.placements[k].model {
                world.placements[k].model = model;
                changed += 1;
            }
        }
    }
    changed
}

/// A textured visual: the mesh and its surface.
pub type Visual = (MeshData, engine::surface::MeshSurface);

/// Triangles each placement contributes, in [`textured_placed_mesh`] order.
fn placement_triangles(world: &landscape::ZoneWorld) -> Vec<usize> {
    world
        .placements
        .iter()
        .map(|p| {
            world.models[p.model]
                .pieces
                .iter()
                .flat_map(|piece| &piece.models)
                .map(|m| m.triangles().len())
                .sum()
        })
        .collect()
}

/// A baked visual with every placement rebound to its near level of detail
/// ([`bind_near_detail`]), spliced into `baked` so nothing else changes.
///
/// `baked` must be this zone's placed models exactly as decoded now
/// (mesh identical; `None` otherwise). Placements that keep their model keep
/// their baked triangles and surface vertices verbatim. A rebound
/// placement's triangles come from the decode; their image, alpha cutoff
/// and alpha mode follow the policy `baked` itself applied to the same
/// (image, cutoff, mode) of the decode (older bakes differ from the current
/// rule, e.g. no cutoff on 0x2000 ground), and only an image or a
/// combination the bundle never used takes the current rule (a new image is
/// appended to the bank). Returns the visual and how many placements
/// changed model; `Ok(None)` when none does.
pub fn splice_near_detail(
    bytes: &[u8],
    literal: &[u8],
    encoded: &[u8],
    baked: &Visual,
) -> Result<Option<(Visual, usize)>, String> {
    use engine::surface::{AlphaMode, SurfaceVertex};
    let plain_world = visual_world(bytes, literal, encoded)?;
    let (plain, plain_surface) = textured_placed_mesh(bytes, &plain_world)?;
    if !same_geometry(&plain, &baked.0) || plain_surface.vertices.len() != baked.1.vertices.len() {
        return Err("baked visual is not the zone's placed models as decoded now".into());
    }
    let mut near_world = plain_world.clone();
    let changed = bind_near_detail(&mut near_world);
    if changed == 0 {
        return Ok(None);
    }
    let unit_colours = baked.0.vertices.iter().all(|v| v.color == [1.; 3]);
    let (near, near_surface) = textured_placed_mesh(bytes, &near_world)?;
    let same_image = |a: &engine::surface::RgbaImage, b: &engine::surface::RgbaImage| {
        a.width == b.width && a.height == b.height && a.pixels == b.pixels
    };
    // The bundle's policy: decode (image, cutoff, mode) -> baked (layer,
    // cutoff, mode), learned vertex by vertex from the identical mesh.
    type Key = (u32, u32, u32);
    let key = |v: &SurfaceVertex| (v.layer, v.alpha_cutoff.to_bits(), v.alpha_mode.encoded());
    let mut policy: std::collections::HashMap<Key, (u32, f32, AlphaMode)> =
        std::collections::HashMap::new();
    for (p, b) in plain_surface.vertices.iter().zip(&baked.1.vertices) {
        let to = (b.layer, b.alpha_cutoff, b.alpha_mode);
        match policy.insert(key(p), to) {
            Some(prev) if prev != to => {
                return Err("baked surface policy is not a function of the decode".into())
            }
            _ => {}
        }
        if p.uv != b.uv {
            return Err("baked UVs differ from the decode".into());
        }
    }
    let mut images = baked.1.images.clone();
    // Near decode layer -> plain decode layer (same pixels), when any.
    let plain_layer = |layer: u32| -> Option<u32> {
        let image = near_surface.images.get(layer as usize)?;
        plain_surface
            .images
            .iter()
            .position(|i| same_image(i, image))
            .map(|i| i as u32)
    };
    let plain_counts = placement_triangles(&plain_world);
    let near_counts = placement_triangles(&near_world);
    let mut mesh = MeshData::new();
    let mut vertices = Vec::with_capacity(baked.1.vertices.len());
    let (mut at_plain, mut at_near) = (0usize, 0usize);
    for (k, placed) in near_world.placements.iter().enumerate() {
        let (np, nn) = (plain_counts[k] * 3, near_counts[k] * 3);
        if placed.model == plain_world.placements[k].model {
            for v in at_plain..at_plain + np {
                mesh.vertices.push(baked.0.vertices[v]);
                vertices.push(baked.1.vertices[v]);
            }
        } else {
            for v in at_near..at_near + nn {
                let mut s = near_surface.vertices[v];
                let mapped = plain_layer(s.layer).and_then(|l| {
                    policy
                        .get(&(l, s.alpha_cutoff.to_bits(), s.alpha_mode.encoded()))
                        .copied()
                });
                match mapped {
                    Some((layer, cutoff, mode)) => {
                        s.layer = layer;
                        s.alpha_cutoff = cutoff;
                        s.alpha_mode = mode;
                    }
                    None => {
                        let image = &near_surface.images[s.layer as usize];
                        s.layer = match images.iter().position(|i| same_image(i, image)) {
                            Some(i) => i as u32,
                            None => {
                                images.push(image.clone());
                                (images.len() - 1) as u32
                            }
                        };
                    }
                }
                // re786: the decode carries vertex colours; a bundle
                // baked with unit colours keeps them (re742's splice).
                let mut corner = near.vertices[v];
                if unit_colours {
                    corner.color = [1.; 3];
                }
                mesh.vertices.push(corner);
                vertices.push(s);
            }
        }
        at_plain += np;
        at_near += nn;
    }
    if at_plain != baked.0.vertices.len() || at_near != near.vertices.len() {
        return Err("placement triangle ranges do not cover the meshes".into());
    }
    mesh.indices = (0..mesh.vertices.len() as u32).collect();
    if baked.0.indices != (0..baked.0.vertices.len() as u32).collect::<Vec<_>>() {
        return Err("baked visual is not one vertex per corner".into());
    }
    Ok(Some((
        (
            mesh,
            engine::surface::MeshSurface {
                repeat: baked.1.repeat,
                vertices,
                images,
            },
        ),
        changed,
    )))
}

/// The zone's drawn geometry without textures, in the engine frame, with the
/// given sub-areas drawn as the client draws a loaded one (`event_subareas`):
/// the zone's placed models less those areas' stand-in placements, plus each
/// area file's own model (`(area, file bytes)`), which needs no placement.
/// With no sub-area it is the zone's placed models as
/// `visual_mesh_with_calibration` draws them. The client loads one sub-area
/// at a time; the interiors are disjoint, so drawing several at once shows
/// each room as it looks with its own area loaded. For checks of a drawn shape
/// the collision does not carry (re710: the shop counters stand in the shops'
/// sub-area models).
pub fn drawn_mesh(
    bytes: &[u8],
    literal: &[u8],
    encoded: &[u8],
    sub_areas: &[(u16, &[u8])],
) -> Result<MeshData, String> {
    let mut world = visual_world(bytes, literal, encoded)?;
    world.placements.retain(|p| {
        crate::event_subareas::stand_in_area(&p.object)
            .is_none_or(|a| !sub_areas.iter().any(|(s, _)| *s == a))
    });
    let mut mesh = placed_mesh(&world);
    for (_, file) in sub_areas {
        mesh.append(&placed_mesh(&visual_world(file, literal, encoded)?));
    }
    Ok(mesh)
}

/// A sub-area file's own drawn model in the engine frame (world
/// coordinates: the model needs no placement), untextured.
pub fn sub_area_model(file: &[u8], literal: &[u8], encoded: &[u8]) -> Result<MeshData, String> {
    Ok(placed_mesh(&visual_world(file, literal, encoded)?))
}

/// The sub-area the client has loaded while a customer stands at a shop
/// (re710): the first of the zone's sub-area models (`(area, drawn floor
/// world)`) whose own drawn floor lies under both the shopkeeper and the
/// customer, within 0.3 m of their feet: the shop interior they stand in,
/// which the client loads as the player walks in through its box. None: the
/// zone's own model alone.
pub fn shop_sub_area(
    models: &[(u16, world_core::collision::CollisionWorld)],
    keeper: glam::Vec3,
    customer: glam::Vec3,
) -> Option<u16> {
    let floor = |w: &world_core::collision::CollisionWorld, p: glam::Vec3| {
        w.ground(glam::Vec2::new(p.x, p.z), p.y + 0.3)
            .is_some_and(|g| (g.height - p.y).abs() <= 0.3)
    };
    models
        .iter()
        .find(|(_, w)| floor(w, keeper) && floor(w, customer))
        .map(|(a, _)| *a)
}

/// The sub-area the client has loaded while the player stands at `feet`
/// (re718), by the client's own follow rule (SPEC-event-host-state §6.3): the
/// first sub-area box holding the player names it (area 0: none loaded);
/// outside every box the slot keeps the last box's area. So for a spot in no
/// box, the floor around it is walked (0.5 m cells, the player controller's
/// faces and steps: normal.y >= 0.65, rises up to 0.5 m and drops up to 1 m,
/// walked backwards) without entering a box; when that floor is closed (fewer
/// than `limit` cells) and every box at its edge names one area, the player
/// can only have come in through that area's box, and it is loaded there.
/// `None`: not decided by the boxes (open floor, or edges naming several
/// areas). `Some(None)`: the zone's own model alone.
pub fn entered_sub_area(
    boxes: &[formats::sub_area::SubAreaBox],
    world: &world_core::collision::CollisionWorld,
    feet: glam::Vec3,
    limit: usize,
) -> Option<Option<u16>> {
    use glam::{Vec2, Vec3};
    let named = |a: u16| (a != 0).then_some(a);
    if let Some(a) = formats::sub_area::lookup(boxes, feet.to_array()) {
        return Some(named(a));
    }
    let key = |p: Vec2| ((p.x * 2.).round() as i32, (p.y * 2.).round() as i32);
    let start = Vec2::new((feet.x * 2.).round() / 2., (feet.z * 2.).round() / 2.);
    let mut seen = std::collections::HashSet::from([key(start)]);
    let mut todo = std::collections::VecDeque::from([(start, feet.y)]);
    let mut edge = std::collections::BTreeSet::new();
    while let Some((p, h)) = todo.pop_front() {
        if seen.len() >= limit {
            return None;
        }
        for n in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
            let q = p + n * 0.5;
            if seen.contains(&key(q)) {
                continue;
            }
            let Some(g) = world.ground(q, h + 1.0) else {
                continue;
            };
            let at = Vec3::new(q.x, g.height, q.y);
            if g.height < h - 0.5 || g.normal.y < 0.65 || !world.can_stand(at, 0.3) {
                continue;
            }
            seen.insert(key(q));
            if let Some(a) = formats::sub_area::lookup(boxes, at.to_array()) {
                edge.insert(a);
                continue;
            }
            todo.push_back((q, g.height));
        }
    }
    match edge.iter().collect::<Vec<_>>().as_slice() {
        [a] => Some(named(**a)),
        // Closed floor with no box at all: the slot is whatever the zone-in
        // loaded; not decided here.
        _ => None,
    }
}

fn visual_world(
    bytes: &[u8],
    literal: &[u8],
    encoded: &[u8],
) -> Result<landscape::ZoneWorld, String> {
    let records = rom::walk_chunks(bytes).map_err(|e| e.to_string())?;
    let models = if formats::mmb::encoded_records(bytes, &records)
        .map_err(|e| e.to_string())?
        .is_empty()
    {
        formats::mmb::collect_from_container(bytes, &records)
            .map_err(|e| e.to_string())?
            .into_iter()
            .map(|(_, _, model)| model)
            .collect::<Vec<_>>()
    } else {
        let decoder = formats::mmb_encoded::Decoder::from_containers(literal, encoded)
            .map_err(|e| e.to_string())?;
        decoder
            .collect(bytes, &records)
            .map_err(|e| e.to_string())?
            .into_iter()
            .map(|(_, _, model)| model)
            .collect::<Vec<_>>()
    };
    let world =
        landscape::assemble_with_models(bytes, &records, models).map_err(|e| e.to_string())?;
    if world.unmatched != 0 {
        return Err(format!("{} unresolved visual placements", world.unmatched));
    }
    Ok(world)
}

/// Textured visual geometry. Exact image ids; development repeat/cutout policy;
/// unavailable or unsupported sky/weather images remain a white diagnostic layer.
pub fn textured_placed_mesh(
    bytes: &[u8],
    world: &landscape::ZoneWorld,
) -> Result<(MeshData, engine::surface::MeshSurface), String> {
    use engine::surface::RgbaImage;
    let used = placed_texture_names(world);
    let mut textures: Vec<_> = formats::texture::textures(bytes)
        .map_err(|e| e.to_string())?
        .into_iter()
        .filter(|texture| used.contains(&texture.name))
        .map(|texture| {
            (
                texture.name,
                RgbaImage {
                    width: texture.width,
                    height: texture.height,
                    pixels: texture.decode_rgba(),
                },
            )
        })
        .collect();
    // re915: a placed model can name an indexed (B1) image, which the BC
    // reader skips: Kamihr Drifts' (ROM9/0/14) rock and ground snow
    // "model   snow    " drew as the white diagnostic layer, so its
    // surfaces showed bare faceted shading. A name the BC images already
    // give keeps that image.
    textures.extend(b1_images(bytes, &used, &textures)?);
    textured_placed_mesh_with_images(world, textures)
}

/// re923: at most this share of an image's non-blended triangles may carry
/// the cutout for the zone to keep it ([`drop_rare_cutouts`]).
pub const RARE_CUTOUT_SHARE: f64 = 0.05;

/// re923 (ENGINE policy, not a retail material definition): the image
/// layers a zone draws cutout on at most
/// [`RARE_CUTOUT_SHARE`] of their non-blended triangles. Such an image is a
/// surface image (rock, snow) whose alpha is a blend mask, not foliage
/// whose alpha is its outline: Kamihr Drifts (ROM9/0/14) draws its rock
/// images (alpha 0 over 46% and 74% of their texels) opaque on 86,556 and
/// 171,594 triangles and cutout on 375 and 2,835, and those cutout faces
/// were holed through to the sky (the flat blue patches on its upper
/// slopes, once re915's snow overlays over them stopped being the opaque
/// white diagnostic image). West Ronfaure's leaves (99% cutout), its grass
/// ground (21%) and Beaucedine's and Jugner's foliage keep their cutout.
///
/// Opt-in per bake (`bake_zone_water --solid-rare-cutouts`), not part of the
/// raw zone conversion: 110 of v135's 188 bundles hold such layers, and only
/// a rebake that asks for the policy changes.
pub fn rare_cutout_layers(
    mesh: &MeshData,
    surface: &engine::surface::MeshSurface,
) -> std::collections::BTreeSet<u32> {
    use engine::surface::AlphaMode;
    let mut counts = std::collections::BTreeMap::<u32, (usize, usize)>::new();
    for t in mesh.indices.as_chunks::<3>().0 {
        let Some(s) = surface.vertices.get(t[0] as usize) else {
            continue;
        };
        if s.alpha_mode == AlphaMode::OPAQUE {
            let e = counts.entry(s.layer).or_default();
            if s.alpha_cutoff > 0. {
                e.0 += 1;
            } else {
                e.1 += 1;
            }
        }
    }
    counts
        .into_iter()
        .filter(|(_, (cut, solid))| {
            *cut > 0 && (*cut as f64) <= RARE_CUTOUT_SHARE * (cut + solid) as f64
        })
        .map(|(layer, _)| layer)
        .collect()
}

/// re923: the cutout dropped on [`rare_cutout_layers`]' triangles. Returns
/// how many triangles changed.
pub fn drop_rare_cutouts(mesh: &MeshData, surface: &mut engine::surface::MeshSurface) -> usize {
    use engine::surface::AlphaMode;
    let rare = rare_cutout_layers(mesh, surface);
    if rare.is_empty() {
        return 0;
    }
    let mut changed = 0;
    for t in mesh.indices.as_chunks::<3>().0 {
        let mut any = false;
        for i in t {
            if let Some(s) = surface.vertices.get_mut(*i as usize) {
                if s.alpha_mode == AlphaMode::OPAQUE
                    && s.alpha_cutoff > 0.
                    && rare.contains(&s.layer)
                {
                    s.alpha_cutoff = 0.;
                    any = true;
                }
            }
        }
        changed += usize::from(any);
    }
    changed
}

/// re915: the zone's B1 indexed images named by `used` and not among
/// `have`, decoded with the same BGRA/bottom-up policy as the 81 images'
/// indexed prefix ([`formats::texture::indexed`]).
fn b1_images(
    bytes: &[u8],
    used: &std::collections::BTreeSet<[u8; 16]>,
    have: &[([u8; 16], engine::surface::RgbaImage)],
) -> Result<Vec<([u8; 16], engine::surface::RgbaImage)>, String> {
    // Only a B1 record whose name a placement uses is read; others (effect
    // and weather images, some in descriptors the reader does not accept)
    // are left alone, as before.
    let mut images = Vec::new();
    for record in formats::rom::walk_chunks(bytes).map_err(|e| e.to_string())? {
        let payload = &bytes[record.payload_at()..record.offset + record.region()];
        let named = payload
            .get(1..17)
            .and_then(|n| <[u8; 16]>::try_from(n).ok())
            .filter(|n| used.contains(n) && !have.iter().any(|(h, _)| h == n));
        if record.declared & 0x7f == 0x20 && payload.first() == Some(&0xb1) && named.is_some() {
            // One the reader does not accept stays the white diagnostic
            // layer it was.
            match formats::texture::indexed::parse_b1(payload) {
                Ok(image) => images.push(image),
                Err(e) => log::warn!(
                    "world B1 image {:?} not read: {e}",
                    String::from_utf8_lossy(&payload[1..17])
                ),
            }
        }
    }
    Ok(images
        .into_iter()
        .map(|image| {
            (
                image.name,
                engine::surface::RgbaImage {
                    width: image.width,
                    height: image.height,
                    pixels: image.decode_bgra_bottom_up(),
                },
            )
        })
        .collect())
}

fn placed_texture_names(world: &landscape::ZoneWorld) -> std::collections::BTreeSet<[u8; 16]> {
    world
        .placements
        .iter()
        .flat_map(|placed| {
            world.models[placed.model]
                .pieces
                .iter()
                .flat_map(|piece| &piece.models)
                .map(|model| model.texture_name)
        })
        .collect()
}

/// Whether a zone model is drawn with the client's alpha test (as
/// `scene_surfaces` draws it): its name begins with `_`. The clear texels of
/// foliage and of a flower field's overlay are holes. Every other model is
/// solid, whatever its image's alpha: there the alpha is a shine mask, clear
/// over most of Port Windurst's paving, and its 0x2000 word only says that
/// the piece is drawn from both sides. Taking that word for a cutout holed
/// such ground through to the lower floor or the sky.
fn alpha_tested(model: &formats::mmb::MmbGeometry) -> bool {
    model.model_name[0] == b'_'
}

/// Convert placements using only the caller's resolved images. This lets scoped
/// effect bakers retain record identity without decoding the global image bank.
/// Missing nonblank images retain the ordinary diagnostic behavior; callers
/// requiring complete bindings must resolve/check every part before conversion.
pub fn textured_placed_mesh_with_images(
    world: &landscape::ZoneWorld,
    textures: Vec<([u8; 16], engine::surface::RgbaImage)>,
) -> Result<(MeshData, engine::surface::MeshSurface), String> {
    use engine::surface::{MeshSurface, RgbaImage, SurfaceVertex};
    let mut images = vec![RgbaImage {
        width: 1,
        height: 1,
        pixels: vec![255; 4],
    }];
    let mut layers = std::collections::HashMap::<[u8; 16], u32>::new();
    let used = placed_texture_names(world);
    for (name, image) in textures {
        // Unreferenced weather/effect images can reuse an identifier with
        // different pixels. They do not belong in this placed-geometry bank.
        if !used.contains(&name) {
            continue;
        }
        if let Some(&layer) = layers.get(&name) {
            let existing = &images[layer as usize];
            if existing.width != image.width
                || existing.height != image.height
                || existing.pixels != image.pixels
            {
                return Err(format!(
                    "conflicting placed-world texture id {:?}",
                    String::from_utf8_lossy(&name)
                ));
            }
            continue;
        }
        layers.insert(name, images.len() as u32);
        images.push(image);
    }
    // ENGINE: a two-sided piece of a model without the alpha test is cut out
    // all the same when it draws an image an alpha-tested model of the zone
    // draws: the middle detail level of a few trees (Giddeus, Konschtat).
    let outlines: std::collections::BTreeSet<_> = world
        .models
        .iter()
        .filter(|m| alpha_tested(m))
        .flat_map(|m| m.pieces.iter().flat_map(|p| &p.models))
        .map(|m| m.texture_name)
        .collect();
    let mut mesh = MeshData::new();
    let mut vertices = Vec::new();
    let mut missing = std::collections::BTreeSet::new();
    for placed in &world.placements {
        let normals = normal_matrix(&placed.object)?;
        let mirrored = placed.object.scale.into_iter().product::<f32>() < 0.;
        let alpha_test = alpha_tested(&world.models[placed.model]);
        for model in world.models[placed.model]
            .pieces
            .iter()
            .flat_map(|p| &p.models)
        {
            let layer = layers.get(&model.texture_name).copied().unwrap_or_else(|| {
                if model.texture_name != [b' '; 16] {
                    missing.insert(model.texture_name);
                }
                0
            });
            let two_sided = model.blend & 0x2000 != 0;
            let cutout = if alpha_test {
                two_sided || model.blend & 0x8000 == 0
            } else {
                two_sided && outlines.contains(&model.texture_name)
            };
            for mut tri in model.triangles() {
                if mirrored {
                    tri.swap(1, 2);
                }
                let positions = tri.map(|i| {
                    engine_point(
                        placed
                            .object
                            .transform_point(model.vertices[i as usize].position),
                    )
                });
                let normal = face_normal(positions[0], positions[1], positions[2]);
                for (slot, index) in tri.into_iter().enumerate() {
                    let v = &model.vertices[index as usize];
                    if !positions[slot].iter().chain(&v.uv).all(|f| f.is_finite()) {
                        return Err("nonfinite world vertex/UV".into());
                    }
                    let id = u32::try_from(mesh.vertices.len())
                        .map_err(|_| "world mesh exceeds index range")?;
                    let smooth = (normals * glam::Vec3::from(v.normal)).normalize_or_zero();
                    let normal = if smooth.length_squared() > 0. {
                        smooth.to_array()
                    } else {
                        normal
                    };
                    mesh.vertices.push(MeshVertex::new(
                        positions[slot],
                        normal,
                        vertex_colour(v.color),
                    ));
                    mesh.indices.push(id);
                    // Foliage has visible alpha 119/136. A development
                    // threshold below both preserves coverage; 0x8000
                    // coplanar overlays have observed zero-alpha texels.
                    // Straight alpha is our development policy, not a retail definition.
                    // re867: a blended overlay carries its vertex alpha
                    // (D3DCOLOR bits 24-31 over 0x80: the client's
                    // MODULATE4X of texel and vertex alpha), so feathered
                    // edges (0x00, 0x3f) fade; other geometry keeps one.
                    let blended = model.blend & 0x8000 != 0;
                    vertices.push(SurfaceVertex {
                        uv: v.uv,
                        layer,
                        alpha_cutoff: if cutout { 0.25 } else { 0.0 },
                        alpha_mode: if blended {
                            engine::surface::AlphaMode::BLEND
                        } else {
                            engine::surface::AlphaMode::OPAQUE
                        },
                        opacity: if blended {
                            engine::surface::zone_vertex_opacity((v.color >> 24) as u8)
                        } else {
                            1.
                        },
                    });
                }
            }
        }
    }
    for name in missing {
        log::warn!(
            "world image unavailable: {:?}",
            String::from_utf8_lossy(&name)
        );
    }
    Ok((
        mesh,
        MeshSurface {
            repeat: true,
            vertices,
            images,
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// re923: `n` triangles of `layer` in `mode` with `cutoff`.
    fn tris(
        mesh: &mut MeshData,
        surface: &mut engine::surface::MeshSurface,
        layer: u32,
        n: usize,
        mode: engine::surface::AlphaMode,
        cutoff: f32,
    ) {
        for _ in 0..n * 3 {
            mesh.indices.push(mesh.vertices.len() as u32);
            mesh.vertices
                .push(MeshVertex::new([0.; 3], [0., 1., 0.], [1.; 3]));
            surface.vertices.push(engine::surface::SurfaceVertex {
                uv: [0.; 2],
                layer,
                alpha_cutoff: cutoff,
                alpha_mode: mode,
                opacity: 1.,
            });
        }
    }

    #[test]
    fn rare_cutouts_on_surface_images_draw_opaque_and_foliage_keeps_them() {
        use engine::surface::{AlphaMode, MeshSurface};
        let (o, b) = (AlphaMode::OPAQUE, AlphaMode::BLEND);
        let mut mesh = MeshData::new();
        let mut surface = MeshSurface {
            repeat: true,
            vertices: Vec::new(),
            images: Vec::new(),
        };
        // 1: rock, cutout on 2 of 100 (Kamihr's rock); 2: foliage, all
        // cutout; 3: grass ground, cutout on 21 of 100 (Ronfaure's);
        // 4: cutout on exactly 5 of 100 (the share, inclusive); 5: opaque
        // only; 6: cutout on 1, blended on 99 (blended triangles do not
        // count, so 1 of 1 is cutout: kept).
        tris(&mut mesh, &mut surface, 1, 98, o, 0.);
        tris(&mut mesh, &mut surface, 1, 2, o, 0.25);
        tris(&mut mesh, &mut surface, 2, 50, o, 0.25);
        tris(&mut mesh, &mut surface, 3, 79, o, 0.);
        tris(&mut mesh, &mut surface, 3, 21, o, 0.25);
        tris(&mut mesh, &mut surface, 4, 95, o, 0.);
        tris(&mut mesh, &mut surface, 4, 5, o, 0.25);
        tris(&mut mesh, &mut surface, 5, 10, o, 0.);
        tris(&mut mesh, &mut surface, 6, 99, b, 0.);
        tris(&mut mesh, &mut surface, 6, 1, o, 0.25);
        assert_eq!(
            rare_cutout_layers(&mesh, &surface),
            std::collections::BTreeSet::from([1, 4])
        );
        let before = surface.clone();
        assert_eq!(drop_rare_cutouts(&mesh, &mut surface), 7);
        for (a, b) in before.vertices.iter().zip(&surface.vertices) {
            let dropped = [1, 4].contains(&a.layer) && a.alpha_cutoff > 0.;
            assert_eq!(b.alpha_cutoff, if dropped { 0. } else { a.alpha_cutoff });
            assert_eq!(
                (a.layer, a.alpha_mode, a.uv, a.opacity),
                (b.layer, b.alpha_mode, b.uv, b.opacity)
            );
        }
        // Once dropped, nothing is rare any more.
        assert_eq!(drop_rare_cutouts(&mesh, &mut surface), 0);
    }

    #[test]
    fn vertex_colour_is_the_d3dcolor_rgb_over_128() {
        // re786: A in bits 24-31 is not carried; 0x80 is neutral.
        assert_eq!(vertex_colour(0xff80_8080), [1.; 3]);
        assert_eq!(vertex_colour(0x0080_8080), [1.; 3]);
        assert_eq!(vertex_colour(0x80ff_4000), [255. / 128., 0.5, 0.]);
        assert_eq!(vertex_colour(0x8000_0040), [0., 0., 0.5]);
    }

    #[test]
    fn near_detail_takes_the_h_level_then_m_then_l_and_keeps_other_ids() {
        let id = |s: &str| {
            let mut name = [b' '; 16];
            name[..s.len()].copy_from_slice(s.as_bytes());
            name
        };
        let by_name: std::collections::HashMap<[u8; 16], usize> = [
            ("_water_id01_m", 0),
            ("_water_id01_h", 1),
            ("hill_m", 2),
            ("hill_l", 3),
            ("rock_l", 4),
            ("gate", 5),
            ("m", 6),
            ("mh", 7),
        ]
        .into_iter()
        .map(|(n, i)| (id(n), i))
        .collect();
        // A middle-level id draws its near `h` sibling from near.
        assert_eq!(near_detail_model(&by_name, id("_water_id01_m")), Some(1));
        assert_eq!(near_detail_model(&by_name, id("_water_id01_l")), Some(1));
        // No `h`: the `m` level; no `h` or `m`: the `l` level.
        assert_eq!(near_detail_model(&by_name, id("hill_l")), Some(2));
        assert_eq!(near_detail_model(&by_name, id("rock_m")), Some(4));
        // Other last characters, and a one-character id, bind their own model.
        assert_eq!(near_detail_model(&by_name, id("gate")), Some(5));
        assert_eq!(near_detail_model(&by_name, id("m")), Some(6));
        assert_eq!(near_detail_model(&by_name, id("mx")), None);
        // Trailing NULs pad like spaces.
        let mut nul = id("hill_l");
        nul[6..].fill(0);
        assert_eq!(
            near_detail_model(&by_name, nul),
            None,
            "NUL-padded ids name other models"
        );
    }

    #[test]
    fn placed_texture_bank_ignores_unused_conflicts_and_rejects_used_conflicts() {
        use engine::surface::RgbaImage;
        use formats::{
            landscape::{PlacedModel, ZoneWorld},
            mmb::{MmbGeometry, MmbModel, MmbPiece, MmbPrimitive},
        };
        let used = [b'U'; 16];
        let unused = [b'N'; 16];
        let image = |red| RgbaImage {
            width: 1,
            height: 1,
            pixels: vec![red, 0, 0, 255],
        };
        let world = ZoneWorld {
            models: vec![MmbGeometry {
                subtype: 1,
                vertex_format: 1,
                texture_reference: [0; 8],
                model_name: [0; 16],
                declared_pieces: 1,
                bounds: [0.; 6],
                consumed: 0,
                pieces: vec![MmbPiece {
                    bounds: [0.; 6],
                    declared_faces: 0,
                    models: vec![MmbModel {
                        texture_name: used,
                        blend: 0,
                        vertices: vec![],
                        raw_index_count: 0,
                        indices: vec![],
                        primitive: MmbPrimitive::TriangleList,
                    }],
                }],
            }],
            placements: vec![PlacedModel {
                model: 0,
                object: mzb::MzbObject {
                    id: [0; 16],
                    translation: [0.; 3],
                    rotation: [0.; 3],
                    scale: [1.; 3],
                    extra: [0.; 4],
                    refs: vec![],
                },
            }],
            unmatched: 0,
        };
        let (_, surface) = textured_placed_mesh_with_images(
            &world,
            vec![(unused, image(1)), (used, image(2)), (unused, image(3))],
        )
        .unwrap();
        assert_eq!(surface.images.len(), 2);
        assert_eq!(surface.images[1].pixels, image(2).pixels);
        assert!(
            textured_placed_mesh_with_images(&world, vec![(used, image(1)), (used, image(3))])
                .is_err()
        );
    }

    /// Port Windurst's paving: a two-sided piece (0x2000) of a plain model
    /// is solid however clear its image is; the same word on foliage (a `_`
    /// name), and on a plain model that draws a foliage image, is a cutout.
    #[test]
    fn only_alpha_tested_models_and_their_images_are_cut_out() {
        use engine::surface::RgbaImage;
        use formats::{
            landscape::{PlacedModel, ZoneWorld},
            mmb::{MmbGeometry, MmbModel, MmbPiece, MmbPrimitive, MmbVertex},
        };
        let (paving, leaves) = ([b'P'; 16], [b'L'; 16]);
        let corner = |x: f32, z: f32| MmbVertex {
            position: [x, 0., z],
            normal: [0., -1., 0.],
            displacement: None,
            color: 0x8080_8080,
            uv: [x, z],
        };
        let model = |name: &[u8], texture_name, blend| {
            let mut model_name = [b' '; 16];
            model_name[..name.len()].copy_from_slice(name);
            MmbGeometry {
                subtype: 1,
                vertex_format: 1,
                texture_reference: [0; 8],
                model_name,
                declared_pieces: 1,
                bounds: [0.; 6],
                consumed: 0,
                pieces: vec![MmbPiece {
                    bounds: [0.; 6],
                    declared_faces: 1,
                    models: vec![MmbModel {
                        texture_name,
                        blend,
                        vertices: vec![corner(0., 0.), corner(1., 0.), corner(0., 1.)],
                        raw_index_count: 3,
                        indices: vec![0, 1, 2],
                        primitive: MmbPrimitive::TriangleList,
                    }],
                }],
            }
        };
        let models = vec![
            model(b"wi_clif", paving, 0x2000),
            model(b"_win_w01", leaves, 0x2000),
            model(b"_win_m01", leaves, 0),
            model(b"gid_w01_m", leaves, 0x2000),
            model(b"wi_clif", paving, 0xa000),
        ];
        let world = ZoneWorld {
            placements: (0..models.len())
                .map(|model| PlacedModel {
                    model,
                    object: mzb::MzbObject {
                        id: [0; 16],
                        translation: [0.; 3],
                        rotation: [0.; 3],
                        scale: [1.; 3],
                        extra: [0.; 4],
                        refs: vec![],
                    },
                })
                .collect(),
            models,
            unmatched: 0,
        };
        let image = RgbaImage {
            width: 1,
            height: 1,
            pixels: vec![90, 90, 90, 0],
        };
        let (_, surface) = textured_placed_mesh_with_images(
            &world,
            vec![(paving, image.clone()), (leaves, image)],
        )
        .unwrap();
        let cut: Vec<bool> = surface
            .vertices
            .chunks(3)
            .map(|t| t[0].alpha_cutoff > 0.)
            .collect();
        assert_eq!(cut, [false, true, true, true, false]);
    }

    #[test]
    fn damaged_classified_mzb_does_not_bake_as_missing_terrain() {
        let mut b = vec![0u8; 80];
        b[..4].copy_from_slice(b"f_t0");
        b[4..8].copy_from_slice(&0x101u32.to_le_bytes());
        b[32..36].copy_from_slice(b"mzb0");
        b[36..40].copy_from_slice(&(384u32 | 28).to_le_bytes());
        assert!(terrain_mesh(&b).is_err());
    }

    #[test]
    fn unusable_normal_transform_uses_geometry_without_replacing_positions() {
        let terrain = mzb::MzbTerrain {
            blocks: vec![mzb::MzbTerrainBlock {
                vertices: vec![[0., 0., 0.], [1., 0., 0.], [0., 0., 1.], [0., 1., 0.]],
                normals: vec![[f32::NAN; 3]],
                mirrored: false,
                triangles: vec![[0, 1, 2], [0, 3, 1]],
                triangle_normals: vec![0, 0],
                kinds: vec![0; 2],
                section: None,
            }],
        };
        let mut mesh = MeshData::new();
        append_terrain(&mut mesh, &terrain);
        assert_eq!(mesh.triangle_count(), 2);
        assert_eq!(mesh.vertices.len(), 6);
        assert!(mesh.vertices.iter().all(|v| v
            .normal
            .iter()
            .chain(&v.color)
            .all(|f| f.is_finite())));
        assert_ne!(mesh.vertices[0].normal, mesh.vertices[3].normal);
        assert_eq!(mesh.vertices[4].position, [0., -1., 0.]);
        let mut invalid = terrain;
        invalid.blocks[0].vertices[0][0] = f32::NAN;
        let mut mesh = MeshData::new();
        append_terrain(&mut mesh, &invalid);
        assert!(!mesh.vertices[0].position[0].is_finite());
    }
    #[test]
    fn owned_qufim_planar_placements_keep_geometry_and_finite_face_normals() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let bytes = std::fs::read(root.join("ROM/0/58.DAT")).unwrap();
        let literal = std::fs::read(root.join("ROM/0/75.DAT")).unwrap();
        let encoded = std::fs::read(root.join("ROM/0/126.DAT")).unwrap();
        let records = rom::walk_chunks(&bytes).unwrap();
        let decoder = formats::mmb_encoded::Decoder::from_containers(&literal, &encoded).unwrap();
        let world = landscape::assemble_with_models(
            &bytes,
            &records,
            decoder
                .collect(&bytes, &records)
                .unwrap()
                .into_iter()
                .map(|(_, _, m)| m)
                .collect(),
        )
        .unwrap();
        assert_eq!(world.unmatched, 0);
        assert_eq!(
            world
                .placements
                .iter()
                .filter(|p| p.object.scale == [40., 40., 0.])
                .count(),
            11
        );
        let (mesh, surface) = textured_placed_mesh(&bytes, &world).unwrap();
        assert_eq!(mesh.triangle_count(), world.triangle_count());
        assert!(mesh.vertices.iter().all(|v| v
            .position
            .iter()
            .chain(&v.normal)
            .all(|f| f.is_finite())));
        assert_eq!(surface.vertices.len(), mesh.vertices.len());
        assert!(surface
            .vertices
            .iter()
            .all(|v| (v.layer as usize) < surface.images.len()));
    }
    #[test]
    fn owned_literal_zone118_resolves_indexed_bc_images_and_finite_terrain() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let bytes = std::fs::read(std::path::Path::new(&root).join("ROM/0/118.DAT")).unwrap();
        let terrain = terrain_mesh(&bytes).unwrap();
        assert_eq!(terrain.triangle_count(), 50258);
        assert!(terrain.vertices.iter().all(|v| v
            .position
            .iter()
            .chain(&v.normal)
            .chain(&v.color)
            .all(|f| f.is_finite())));
        let (mesh, surface) = visual_mesh_with_calibration(&bytes, &[], &[]).unwrap();
        assert_eq!(mesh.triangle_count(), 113494);
        assert!(
            surface.images.len() <= 17,
            "Only placed geometry images are retained"
        );
        let names: std::collections::HashSet<_> = formats::texture::textures(&bytes)
            .unwrap()
            .into_iter()
            .map(|t| t.name)
            .collect();
        let world = landscape::assemble_member(&bytes).unwrap();
        assert_eq!(world.unmatched, 0);
        for placed in &world.placements {
            for model in world.models[placed.model]
                .pieces
                .iter()
                .flat_map(|p| &p.models)
            {
                assert!(model.texture_name == [b' '; 16] || names.contains(&model.texture_name));
            }
        }
    }
    #[test]
    fn source_vertical_axis_and_normals_convert_together() {
        let terrain = mzb::MzbTerrain {
            blocks: vec![mzb::MzbTerrainBlock {
                vertices: vec![[0., -3., 0.], [0., -3., 1.], [1., -3., 0.]],
                normals: vec![[0., -1., 0.]],
                mirrored: false,
                triangles: vec![[0, 1, 2]],
                triangle_normals: vec![0],
                kinds: vec![0],
                section: None,
            }],
        };
        let mut mesh = MeshData::new();
        append_terrain(&mut mesh, &terrain);
        for v in &mesh.vertices {
            assert_eq!(v.position[1], 3.);
            assert_eq!(v.normal, [0., 1., 0.]);
        }
        let object = mzb::MzbObject {
            id: [b' '; 16],
            translation: [2., -3., 4.],
            rotation: [0.2, -0.7, 0.4],
            scale: [2., 0.5, -3.],
            extra: [0.; 4],
            refs: vec![],
        };
        let normal = normal_matrix(&object).unwrap();
        let local_normal = glam::Vec3::new(1., 1., 1.).normalize();
        let tangent = glam::Vec3::new(1., -1., 0.);
        let origin = glam::Vec3::from(engine_point(object.transform_point([0.; 3])));
        let placed_tangent =
            glam::Vec3::from(engine_point(object.transform_point(tangent.to_array()))) - origin;
        let placed_normal = (normal * local_normal).normalize();
        assert!(
            placed_normal.dot(placed_tangent).abs() < 1e-5,
            "nonuniform mirrored placement broke normal orthogonality"
        );
        let mut singular = object;
        singular.scale[1] = 0.;
        assert!(normal_matrix(&singular).is_ok());
    }
    #[test]
    fn mirrored_terrain_reorders_indices_preserves_vertices_and_keeps_ceiling_solid() {
        let block = |y: f32, ceiling: bool| mzb::MzbTerrainBlock {
            vertices: vec![[0., -y, 0.], [0., -y, 4.], [-4., -y, 0.], [-4., -y, 4.]],
            normals: vec![if ceiling { [0., 1., 0.] } else { [0., -1., 0.] }],
            mirrored: true,
            triangles: if ceiling {
                vec![[0, 2, 1], [1, 2, 3]]
            } else {
                vec![[0, 1, 2], [1, 3, 2]]
            },
            triangle_normals: vec![0, 0],
            kinds: vec![0; 2],
            section: None,
        };
        let terrain = mzb::MzbTerrain {
            blocks: vec![block(0., false), block(1.6, true)],
        };
        let mut corrected = MeshData::new();
        append_terrain(&mut corrected, &terrain);
        let mut previous = terrain.clone();
        for b in &mut previous.blocks {
            b.mirrored = false;
        }
        let mut old = MeshData::new();
        append_terrain(&mut old, &previous);
        assert_eq!(corrected.vertices, old.vertices);
        for (new, old) in corrected
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .zip(old.indices.as_chunks::<3>().0.iter())
        {
            assert_eq!(*new, [old[0], old[2], old[1]]);
        }
        let world = world_core::collision::CollisionWorld::new(
            corrected
                .indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| t.map(|i| corrected.vertices[i as usize].position)),
        );
        let xz = glam::Vec2::new(-1., 1.);
        assert_eq!(world.ground(xz, 2.).unwrap().height, 0.);
        assert!(!world.can_stand(glam::Vec3::new(-1., 0., 1.), 0.3));
        let mut floor = MeshData::new();
        append_terrain(
            &mut floor,
            &mzb::MzbTerrain {
                blocks: vec![block(0., false)],
            },
        );
        let world = world_core::collision::CollisionWorld::new(
            floor
                .indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| t.map(|i| floor.vertices[i as usize].position)),
        );
        let mut player = world_core::collision::Player::new(glam::Vec3::new(-1., 0., 1.));
        player.tick(&world, glam::Vec2::Y, std::f32::consts::PI, 0.1);
        assert_eq!(player.motion, world_core::falling::Motion::Grounded);
        assert!(player.position.z > 1.3);
    }
    #[test]
    fn owned_pashhow_mirrored_floor_supports_walking_across_placement_seam() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let bytes = std::fs::read(std::path::PathBuf::from(root).join("ROM/0/125.DAT")).unwrap();
        let mesh = terrain_mesh(&bytes).unwrap();
        let world = world_core::collision::CollisionWorld::new(
            mesh.indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
        );
        let hit = world.ground(glam::Vec2::new(461., 519.), -24.).unwrap();
        assert!((hit.height + 25.).abs() < 0.001);
        assert!(hit.normal.y > 0.98);
        let start = world.ground(glam::Vec2::new(461., 520.5), -24.).unwrap();
        let mut player =
            world_core::collision::Player::new(glam::Vec3::new(461., start.height, 520.5));
        for _ in 0..5 {
            player.tick(&world, glam::Vec2::Y, 0., 0.1);
            assert_eq!(player.motion, world_core::falling::Motion::Grounded);
        }
        assert!(player.position.z < 519.);
    }

    /// Port Bastok's authored spawn (`port-bastok.area-plan`) stands on a
    /// stair whose slabs float over the floor; the body walks off it in
    /// every direction the stair opens to (before the floating-step rule
    /// it stopped within 0.3 m going west or south).
    #[test]
    fn owned_port_bastok_spawn_stair_lets_the_body_walk_off() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let bytes = std::fs::read(std::path::PathBuf::from(root).join("ROM/1/36.DAT")).unwrap();
        let mesh = terrain_mesh(&bytes).unwrap();
        let world = world_core::collision::CollisionWorld::new(
            mesh.indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
        );
        let spawn = glam::Vec3::new(140., -8.272103, -2.01);
        assert!(world.can_stand(spawn, 0.3));
        // Camera yaw: forward is -X at a quarter turn, -Z at none.
        use glam::Vec3Swizzles;
        for yaw in [std::f32::consts::FRAC_PI_2, 0., std::f32::consts::FRAC_PI_4] {
            let mut player = world_core::collision::Player::new(spawn);
            for _ in 0..120 {
                player.tick(&world, glam::Vec2::Y, yaw, 1. / 60.);
            }
            assert_eq!(player.motion, world_core::falling::Motion::Grounded);
            assert!(
                player.position.xz().distance(spawn.xz()) > 5.,
                "yaw {yaw}: {:?}",
                player.position
            );
        }
    }

    /// The foot of every two-step stair in an area's terrain, found at run
    /// time: a standing pose from which the ground ahead (along a world
    /// axis, 0.05 m apart, on a 0.5 m grid) is flat to a rise of 0.1-0.5
    /// within 0.6 m, a tread at least 0.2 m deep, a second such rise and
    /// 0.2 m of tread on top, the same 0.6 m to either side, with room for
    /// the body above the stair all the way (so no wall or object stands
    /// on it). Each is the foot, the direction up and the top pose.
    fn two_step_stairs(
        world: &world_core::collision::CollisionWorld,
    ) -> Vec<(glam::Vec3, glam::Vec2, glam::Vec3)> {
        use glam::{Vec2, Vec3, Vec3Swizzles};
        let profile = |from: Vec3, dir: Vec2| -> Option<Vec<f32>> {
            let mut last = from.y;
            (1..=32)
                .map(|k| {
                    let g = world.ground(from.xz() + dir * (k as f32 * 0.05), last + 0.5)?;
                    ((g.height - last).abs() <= 0.5).then(|| {
                        last = g.height;
                        last
                    })
                })
                .collect()
        };
        let mut out = Vec::new();
        let Some((lo, hi)) = world.walkable_bounds() else {
            return out;
        };
        let (nx, nz) = (
            ((hi.x - lo.x) / 0.5) as usize,
            ((hi.y - lo.y) / 0.5) as usize,
        );
        for (i, j) in (0..=nx).flat_map(|i| (0..=nz).map(move |j| (i, j))) {
            let xz = lo + Vec2::new(i as f32, j as f32) * 0.5;
            let mut ceiling = f32::MAX;
            while let Some(g) = world.ground(xz, ceiling) {
                ceiling = g.height - 1.8;
                let start = Vec3::new(xz.x, g.height, xz.y);
                for dir in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
                    let near = [0.3, 0.6, 0.9].iter().any(|&s| {
                        world
                            .ground(xz + dir * s, start.y + 0.5)
                            .is_some_and(|g| (0.08..=0.5).contains(&(g.height - start.y)))
                    });
                    let Some(centre) = near.then(|| profile(start, dir)).flatten() else {
                        continue;
                    };
                    let rise = |from: usize, y: f32| {
                        let k = (from..centre.len()).find(|&k| (centre[k] - y).abs() > 0.02)?;
                        (0.1..=0.5)
                            .contains(&(centre[k] - y))
                            .then_some((k, centre[k]))
                    };
                    let Some((k1, y1)) = rise(0, start.y).filter(|r| r.0 <= 12) else {
                        continue;
                    };
                    let Some((k2, y2)) = rise(k1, y1).filter(|r| r.0 - k1 >= 4) else {
                        continue;
                    };
                    let n = k2 + 4;
                    if n > centre.len()
                        || centre[k2..n].iter().any(|h| (h - y2).abs() > 0.02)
                        || !world.can_stand(start, 0.3)
                    {
                        continue;
                    }
                    let side = dir.perp() * 0.6;
                    let wide = [side, -side].iter().all(|&s| {
                        let f = start + Vec3::new(s.x, 0., s.y);
                        world
                            .ground(f.xz(), f.y + 0.01)
                            .is_some_and(|g| (g.height - f.y).abs() < 0.02)
                            && profile(f, dir).is_some_and(|p| {
                                (p[n - 1] - y2).abs() < 0.03
                                    && p[..n]
                                        .iter()
                                        .all(|&h| h >= start.y - 0.02 && h <= y2 + 0.03)
                            })
                    });
                    let clear = (0..n).step_by(2).all(|k| {
                        let at = xz + dir * (k as f32 * 0.05);
                        world.can_stand(Vec3::new(at.x, centre[k] + 0.6, at.y), 0.3)
                    });
                    if wide && clear {
                        let top = xz + dir * (n as f32 * 0.05);
                        out.push((start, dir, Vec3::new(top.x, y2, top.y)));
                    }
                }
            }
        }
        out
    }

    /// Bastok Markets' block stairs: risers sunk a few millimetres under
    /// the tread before them, which neither riser rule makes steps, once
    /// stopped the body at their foot (testers' "invisible wall" at the
    /// thicker stairs). The player's body walks up and down every
    /// two-step stair of the area's terrain (found at run time), at the
    /// original's 60 Hz frame.
    #[test]
    fn owned_bastok_markets_stairs_climb_and_descend() {
        let Some(root) = owned_tests::install() else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        let tables = formats::ftable::FileTables::open(&root).unwrap();
        let file = tables.resolve(formats::ftable::zone_slot(235)).unwrap();
        let bytes = std::fs::read(formats::ftable::FileTables::path_for(&root, &file)).unwrap();
        let mesh = terrain_mesh(&bytes).unwrap();
        let world = world_core::collision::CollisionWorld::new(
            mesh.indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
        );
        let stairs = two_step_stairs(&world);
        assert!(stairs.len() > 100, "{} stairs", stairs.len());
        let walk = |from: glam::Vec3, dir: glam::Vec2| {
            let yaw = (-dir.x).atan2(-dir.y);
            let mut p = world_core::collision::Player::new(from);
            let (mut low, mut high) = (from.y, from.y);
            for _ in 0..60 {
                p.tick_with_stride(&world, glam::Vec2::Y, (yaw, 1.), 1. / 60., &[]);
                low = low.min(p.position.y);
                high = high.max(p.position.y);
            }
            (low, high)
        };
        let stuck: Vec<_> = stairs
            .iter()
            .filter(|&&(foot, dir, top)| {
                walk(foot, dir).1 < top.y - 0.01
                    || (world.can_stand(top, 0.3) && walk(top, -dir).0 > foot.y + 0.01)
            })
            .collect();
        assert!(
            stuck.is_empty(),
            "{} of {}: {:?}",
            stuck.len(),
            stairs.len(),
            &stuck[..stuck.len().min(5)]
        );
    }

    #[test]
    fn real_zone_terrain_becomes_a_mesh() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let path = std::path::Path::new(&root).join("ROM/0/126.DAT");
        let bytes = std::fs::read(path).unwrap();
        let mesh = terrain_mesh(&bytes).unwrap();
        assert!(
            mesh.triangle_count() > 400_000,
            "terrain regressed to {} triangles",
            mesh.triangle_count()
        );
        let bounds = mesh.bounds().unwrap();
        assert!(bounds.max[1] > bounds.min[1], "terrain is flat");
        for index in &mesh.indices {
            assert!((*index as usize) < mesh.vertices.len());
        }
    }

    #[test]
    fn owned_second_encoded_zone_uses_separate_calibration_pair() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let source = std::fs::read(root.join("ROM/0/125.DAT")).unwrap();
        let literal = std::fs::read(root.join("ROM/0/75.DAT")).unwrap();
        let calibration = std::fs::read(root.join("ROM/0/126.DAT")).unwrap();
        // This zone's sun differs; it is not a valid byte-identical calibration pair.
        assert!(formats::mmb_encoded::Decoder::from_containers(&literal, &source).is_err());
        let (mesh, surface) =
            visual_mesh_with_calibration(&source, &literal, &calibration).unwrap();
        assert_eq!(mesh.triangle_count(), 714_977);
        assert_eq!(terrain_mesh(&source).unwrap().triangle_count(), 328_815);
        assert_eq!(surface.vertices.len(), mesh.vertices.len());
        assert_eq!(
            mesh.indices
                .as_chunks::<3>()
                .0
                .iter()
                .filter(|tri| surface.vertices[tri[0] as usize].alpha_mode
                    == engine::surface::AlphaMode::BLEND)
                .count(),
            67_604,
            "owned placed transparent triangle census"
        );
        assert!(surface.images.len() > 1);
        assert!(surface
            .vertices
            .iter()
            .all(|v| (v.layer as usize) < surface.images.len()));
        assert!(surface.vertices.iter().any(|v| v.layer > 0));
        let names: std::collections::HashSet<_> = formats::texture::textures(&source)
            .unwrap()
            .into_iter()
            .map(|texture| texture.name)
            .collect();
        let records = rom::walk_chunks(&source).unwrap();
        let decoder =
            formats::mmb_encoded::Decoder::from_containers(&literal, &calibration).unwrap();
        let models = decoder
            .collect(&source, &records)
            .unwrap()
            .into_iter()
            .map(|(_, _, model)| model)
            .collect();
        let world = landscape::assemble_with_models(&source, &records, models).unwrap();
        assert_eq!(world.unmatched, 0);
        let used: std::collections::HashSet<_> = world.placements.iter().map(|p| p.model).collect();
        for index in used {
            for geometry in world.models[index].pieces.iter().flat_map(|p| &p.models) {
                assert!(
                    geometry.texture_name == [b' '; 16] || names.contains(&geometry.texture_name),
                    "placed material must resolve to an exact owned image id: {:?}",
                    geometry.texture_name
                );
            }
        }
    }

    #[test]
    fn real_self_contained_zone_builds_world_mesh() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let path = std::path::Path::new(&root).join("ROM/0/103.DAT");
        let bytes = std::fs::read(path).unwrap();
        let mesh = world_mesh(&bytes).unwrap();
        assert!(!mesh.is_empty(), "f_te world mesh is empty");
        // Literal-only containers need no encoded sun calibration pair.
        let (visual, surface) = decoded_visual_mesh(&bytes, &[]).unwrap();
        assert_eq!(visual.triangle_count(), 452_953);
        assert_eq!(surface.vertices.len(), visual.vertices.len());
        assert_eq!(
            surface.images.len(),
            1,
            "literal test zone has no in-file A1 images"
        );
        assert!(surface
            .vertices
            .iter()
            .all(|v| (v.layer as usize) < surface.images.len()));
        assert_eq!(terrain_mesh(&bytes).unwrap().triangle_count(), 225_231);
        for index in &mesh.indices {
            assert!((*index as usize) < mesh.vertices.len());
        }
    }
}
