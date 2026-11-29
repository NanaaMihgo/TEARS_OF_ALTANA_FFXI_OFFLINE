//! The scoped particle-model fallback consumes decoded MMB vertices directly;
//! no MZB lookup, instance placement, landscape light or diagnostic image.
use super::super::Scoped;
use crate::original_emote_particle as px;
use formats::mmb::MmbGeometry;

/// The area237 loader offset is applied after native VIEW preparation/cull,
/// not to source vertices. Keep that currently unused path explicit until the
/// typed model stores and consumes the offset at the evidenced stage.
pub(in crate::original_emote) fn validate_load_offset(
    area: Option<u16>,
    outer_tag: [u8; 4],
) -> Result<(), String> {
    if area.is_none() {
        return Err("weather MMB activation area unavailable".into());
    }
    if area == Some(237) && [*b"awan", *b"brac", *b"col1", *b"sh-u", *b"suim"].contains(&outer_tag)
    {
        return Err("weather MMB area237 special VIEW load offset is not supported".into());
    }
    Ok(())
}

fn owner(scoped: &Scoped<'_>, scope: &[usize]) -> Option<usize> {
    scope.windows(2).find_map(|p| {
        (scoped.records[p[0]].tag == *b"weat"
            && (formats::weather::TAGS.contains(&scoped.records[p[1]].tag)
                || formats::weather::ALTERNATE_TAGS.contains(&scoped.records[p[1]].tag)))
        .then_some(p[1])
    })
}

fn find_where(
    scoped: &Scoped<'_>,
    kind: u32,
    scope: &[usize],
    test: impl Fn(&formats::rom::ChunkHead) -> bool,
) -> Option<usize> {
    let selected = owner(scoped, scope);
    let mut scope = scope.to_vec();
    loop {
        if let Some((i, _)) = scoped.records.iter().enumerate().find(|(i, r)| {
            r.declared & 127 == kind
                && scoped.folders[*i].starts_with(&scope)
                && owner(scoped, &scoped.folders[*i]).is_none_or(|o| Some(o) == selected)
                && test(r)
        }) {
            return Some(i);
        }
        scope.pop()?;
    }
}

/// Same local/ancestor provider search, with no alias into another selected
/// weather folder when the local or common provider lacks this exact name.
pub(in crate::original_emote) fn find(
    scoped: &Scoped<'_>,
    kind: u32,
    name: [u8; 4],
    scope: &[usize],
) -> Option<usize> {
    find_where(scoped, kind, scope, |r| r.tag == name)
}
pub(in crate::original_emote) fn resolve(
    scoped: &Scoped<'_>,
    scope: &[usize],
    system: Option<&Scoped<'_>>,
    name: [u8; 4],
) -> Option<(bool, u32, usize)> {
    for kind in [0x1f, 0x2e] {
        if let Some(m) = find(scoped, kind, name, scope) {
            return Some((false, kind, m));
        }
        if let Some((s, effe)) = system
            .filter(|_| kind == 0x1f)
            .and_then(|s| super::super::system_scope(s).map(|e| (s, e)))
        {
            if let Some(m) = find(s, kind, name, &effe) {
                return Some((true, kind, m));
            }
        }
    }
    None
}
pub(in crate::original_emote) fn image(
    scoped: &Scoped<'_>,
    scope: &[usize],
    name: [u8; 16],
) -> Result<engine::surface::RgbaImage, String> {
    let i = find_where(scoped, 0x20, scope, |r| {
        scoped.bytes.get(r.payload_at() + 1..r.payload_at() + 17) == Some(&name)
    })
    .ok_or("weather MMB exact scoped image unavailable")?;
    crate::original_emote_effect::particle_image(scoped.payload(i)?)
}

/// The renderer's evidenced unlit persistent cloud/fixed-sea subset. Other
/// lighting, bit28 stages, spatial emitters and lifecycle graphs stay explicit.
pub(in crate::original_emote) fn certify(
    create: &px::Create,
    anchor: u32,
    flags: u32,
    ops: &[Vec<px::Op>; 4],
) -> Result<(), String> {
    px::weather::mmb::certify(create, anchor, flags, ops)
}

pub(in crate::original_emote) fn geometry(
    model: &MmbGeometry,
    image_of: &dyn Fn([u8; 16]) -> Result<engine::surface::RgbaImage, String>,
) -> Result<px::Geometry, String> {
    if model.vertex_format != 1 {
        return Err("weather MMB supports only evidenced vertex layout1".into());
    }
    let mut images = Vec::new();
    let mut names = Vec::new();
    let mut triangles = Vec::new();
    for mesh in model.pieces.iter().flat_map(|piece| &piece.models) {
        // Native fallback submits both these observed sections under the
        // inherited particle blend;8000 does not select landscape OPAQUE.
        // Every other material flag remains outside the certified subset.
        if !matches!(mesh.blend, 0 | 0x8000) {
            return Err(format!(
                "weather MMB material flags {:04x} are not certified",
                mesh.blend
            ));
        }
        let slot = match names.iter().position(|name| *name == mesh.texture_name) {
            Some(i) => i,
            None => {
                if names.len() >= 8 {
                    return Err("weather MMB image capacity exceeded".into());
                }
                let image = if mesh.texture_name == [b' '; 16] {
                    px::white()
                } else {
                    image_of(mesh.texture_name)?
                };
                names.push(mesh.texture_name);
                images.push(image);
                names.len() - 1
            }
        };
        for tri in mesh.triangles() {
            let points = tri.map(|i| {
                mesh.vertices
                    .get(usize::from(i))
                    .map(|v| glam::Vec3::from(v.position))
            });
            let [Some(a), Some(b), Some(c)] = points else {
                return Err("weather MMB vertex index".into());
            };
            if !a.is_finite() || !b.is_finite() || !c.is_finite() {
                return Err("weather MMB nonfinite vertex".into());
            }
            let cross = (b - a).cross(c - a);
            if !cross.is_finite() {
                return Err("weather MMB nonfinite triangle".into());
            }
            if cross.length_squared() == 0. {
                continue;
            }
            if triangles.len() + 3 > px::MAX_VISUAL_TRIANGLES * 3 {
                return Err("weather MMB triangle capacity exceeded".into());
            }
            for index in tri {
                let vertex = mesh
                    .vertices
                    .get(usize::from(index))
                    .ok_or("weather MMB vertex index")?;
                triangles.push((vertex.position, vertex.color, vertex.uv, slot));
            }
        }
    }
    if triangles.is_empty() {
        return Err("weather MMB has no complete triangles".into());
    }
    Ok(px::Geometry {
        frames: vec![triangles],
        images,
    })
}

#[cfg(test)]
pub(in crate::original_emote) fn layer(
    model: &MmbGeometry,
    image_of: &dyn Fn([u8; 16]) -> Result<engine::surface::RgbaImage, String>,
    fog: bool,
) -> Result<
    (
        engine::world_effect::WorldEffectLayer,
        Vec<u32>,
        Vec<px::MmbSection>,
        px::VisualKind,
    ),
    String,
> {
    layer_with_normals(model, image_of, fog, false)
}

/// The authored vertex normals of every corner the layer keeps, in layer
/// order (the same non-degenerate triangle walk as [`geometry`]).
fn authored_normals(model: &MmbGeometry) -> Result<Vec<[f32; 3]>, String> {
    let mut normals = Vec::new();
    for mesh in model.pieces.iter().flat_map(|piece| &piece.models) {
        for tri in mesh.triangles() {
            let vertices = tri.map(|i| mesh.vertices.get(usize::from(i)));
            let [Some(a), Some(b), Some(c)] = vertices else {
                return Err("weather MMB vertex index".into());
            };
            let [pa, pb, pc] = [a, b, c].map(|v| glam::Vec3::from(v.position));
            if (pb - pa).cross(pc - pa).length_squared() == 0. {
                continue;
            }
            for v in [a, b, c] {
                if !v.normal.iter().all(|n| n.is_finite()) {
                    return Err("MMB nonfinite authored normal".into());
                }
                normals.push(v.normal);
            }
        }
    }
    Ok(normals)
}

/// [`layer`], optionally keeping the authored MMB vertex normals (FVF 0x152)
/// instead of the face normals the unlit weather adapter stores. Only the
/// lit event scenery path (SPEC-event-area-mmb-scenery §5.1) asks for them;
/// every other caller keeps its exact previous layer.
pub(in crate::original_emote) fn layer_with_normals(
    model: &MmbGeometry,
    image_of: &dyn Fn([u8; 16]) -> Result<engine::surface::RgbaImage, String>,
    fog: bool,
    normals: bool,
) -> Result<
    (
        engine::world_effect::WorldEffectLayer,
        Vec<u32>,
        Vec<px::MmbSection>,
        px::VisualKind,
    ),
    String,
> {
    let textured = model
        .pieces
        .iter()
        .flat_map(|p| &p.models)
        .map(|m| m.texture_name != [b' '; 16])
        .collect::<Vec<_>>();
    let Some(first) = textured.first().copied() else {
        return Err("weather MMB no sections".into());
    };
    if textured.iter().any(|t| *t != first) {
        return Err(
            "weather MMB mixed textured/untextured sections require separate draw consumers".into(),
        );
    }
    let g = geometry(model, image_of)?;
    let (mut layer, frames) = px::visual_layer(&g, true)?;
    if layer.mesh.vertices.len() != g.frames[0].len() {
        return Err("weather MMB section geometry changed during conversion".into());
    }
    for (i, v) in g.frames[0].iter().enumerate() {
        // Native AARRGGBB, not the generic effect layer's AABBGGRR.
        layer.mesh.vertices[i].color = [16, 8, 0].map(|shift| ((v.1 >> shift) & 255) as f32 / 255.);
        layer.opacity[i] = ((v.1 >> 24) & 255) as f32 / 255.;
    }
    layer.fog = fog;
    if normals {
        let authored = authored_normals(model)?;
        if authored.len() != layer.mesh.vertices.len() {
            return Err("MMB authored normals changed during conversion".into());
        }
        for (vertex, normal) in layer.mesh.vertices.iter_mut().zip(authored) {
            vertex.normal = normal;
        }
    }
    let mut sections = Vec::new();
    let mut start = 0;
    for (piece, p) in model.pieces.iter().enumerate() {
        for (index, m) in p.models.iter().enumerate() {
            let count = m
                .triangles()
                .into_iter()
                .filter(|t| {
                    let [a, b, c] =
                        t.map(|i| glam::Vec3::from(m.vertices[usize::from(i)].position));
                    (b - a).cross(c - a).length_squared() != 0.
                })
                .count() as u32
                * 3;
            sections.push(px::MmbSection {
                piece: piece as u16,
                model: index as u16,
                start,
                end: start + count,
                material: m.blend,
                texture: m.texture_name,
            });
            start += count;
        }
    }
    layer.validate()?;
    Ok((
        layer,
        frames,
        sections,
        if first {
            px::VisualKind::MmbTextured
        } else {
            px::VisualKind::MmbUntextured
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use formats::mmb::{MmbModel, MmbPiece, MmbPrimitive, MmbVertex};
    #[test]
    fn weather_mmb_load_offset_guard_uses_activation_area_and_exact_outer_tag() {
        for tag in [*b"awan", *b"brac", *b"col1", *b"sh-u", *b"suim"] {
            assert!(validate_load_offset(Some(237), tag).is_err());
            assert!(validate_load_offset(Some(32), tag).is_ok());
        }
        for tag in [
            *b"clod", *b"cld_", *b"moon", *b"sta1", *b"sun2", *b"suns", *b"suny", *b"brac",
        ] {
            assert!(validate_load_offset(Some(251), tag).is_ok());
        }
        assert!(validate_load_offset(Some(237), *b"clod").is_ok());
        assert!(validate_load_offset(Some(237), *b"BRAC").is_ok());
        assert!(validate_load_offset(None, *b"clod").is_err());
    }

    fn model() -> MmbGeometry {
        let mesh = |name, shift| MmbModel {
            texture_name: name,
            blend: if shift == 0. { 0 } else { 0x8000 },
            raw_index_count: 3,
            indices: vec![2, 0, 1],
            primitive: MmbPrimitive::TriangleList,
            vertices: [[shift, 0., 0.], [shift + 1., 0., 0.], [shift, 1., 0.]]
                .map(|position| MmbVertex {
                    position,
                    normal: [0., 0., 1.],
                    displacement: None,
                    color: 0x80402010,
                    uv: [position[0] * 0.25, position[1] * 0.5],
                })
                .to_vec(),
        };
        MmbGeometry {
            subtype: 1,
            vertex_format: 1,
            texture_reference: [0; 8],
            model_name: *b"source model    ",
            declared_pieces: 2,
            bounds: [0.; 6],
            consumed: 0,
            pieces: vec![
                MmbPiece {
                    bounds: [0.; 6],
                    declared_faces: 1,
                    models: vec![mesh(*b"texture a       ", 0.)],
                },
                MmbPiece {
                    bounds: [0.; 6],
                    declared_faces: 1,
                    models: vec![mesh(*b"texture b       ", 10.)],
                },
            ],
        }
    }
    #[test]
    fn weather_mmb_keeps_all_pieces_winding_colors_uv_and_exact_images_without_placement() {
        let model = model();
        let geom = geometry(&model, &|name| {
            Ok(engine::surface::RgbaImage {
                width: 1,
                height: 1,
                pixels: vec![name[8], 2, 3, 255],
            })
        })
        .unwrap();
        assert_eq!(geom.frames.len(), 1);
        assert_eq!(geom.frames[0].len(), 6);
        assert_eq!(geom.images.len(), 2);
        assert_ne!(geom.images[0], geom.images[1]);
        // slice::as_chunks requires Rust 1.88; retain workspace MSRV 1.87.
        #[allow(clippy::chunks_exact_to_as_chunks)]
        for (tri, mesh) in geom.frames[0]
            .chunks_exact(3)
            .zip(model.pieces.iter().flat_map(|p| &p.models))
        {
            for (v, i) in tri.iter().zip([2, 0, 1]) {
                assert_eq!(v.0, mesh.vertices[i].position);
                assert_eq!(v.1, mesh.vertices[i].color);
                assert_eq!(v.2, mesh.vertices[i].uv);
            }
        }
        let (layer, frames) = px::visual_layer(&geom, true).unwrap();
        assert_eq!(frames, vec![0, 6]);
        assert_eq!(layer.mesh.vertices[0].color, [0.125, 0.25, 0.5]);
        assert_eq!(layer.opacity, vec![1.; 6]);
        assert!(geometry(&model, &|_| Err("missing exact source image".into())).is_err());
        let mut bad = model.clone();
        bad.vertex_format = 2;
        assert!(geometry(&bad, &|_| Ok(px::white())).is_err());
        bad = model;
        bad.pieces[1].models[0].blend = 0x4000;
        assert!(geometry(&bad, &|_| Ok(px::white()))
            .err()
            .unwrap()
            .contains("4000"));
    }

    fn scope(records: &[([u8; 4], u32, Vec<usize>)]) -> Scoped<'static> {
        Scoped {
            bytes: &[],
            records: records
                .iter()
                .enumerate()
                .map(|(offset, (tag, declared, _))| formats::rom::ChunkHead {
                    offset,
                    tag: *tag,
                    declared: *declared,
                })
                .collect(),
            folders: records.iter().map(|(_, _, p)| p.clone()).collect(),
            programs: vec![],
        }
    }
    #[test]
    fn weather_mmb_model_resolution_prefers_all_1f_providers_and_never_aliases_sibling_weather() {
        let mut own = scope(&[
            (*b"weat", 1, vec![]),
            (*b"rain", 1, vec![0]),
            (*b"squl", 1, vec![0]),
            (*b"clod", 0x2e, vec![0, 2]),
            (*b"clod", 0x2e, vec![0, 1]),
            (*b"clod", 0x1f, vec![0, 1]),
        ]);
        assert_eq!(
            resolve(&own, &[0, 1], None, *b"clod"),
            Some((false, 0x1f, 5))
        );
        own.records[5].tag = *b"miss";
        let system = scope(&[(*b"effe", 1, vec![]), (*b"clod", 0x1f, vec![0])]);
        assert_eq!(
            resolve(&own, &[0, 1], Some(&system), *b"clod"),
            Some((true, 0x1f, 1))
        );
        assert_eq!(
            resolve(&own, &[0, 1], None, *b"clod"),
            Some((false, 0x2e, 4))
        );
        own.records[4].tag = *b"miss";
        assert_eq!(
            resolve(&own, &[0, 1], None, *b"clod"),
            None,
            "squl's clod cannot supply absent rain clod"
        );
        let system_mmb = scope(&[(*b"effe", 1, vec![]), (*b"clod", 0x2e, vec![0])]);
        assert_eq!(
            resolve(&own, &[0, 1], Some(&system_mmb), *b"clod"),
            None,
            "separate system2E provider ancestry is unverified"
        );
        own.records.push(formats::rom::ChunkHead {
            offset: 6,
            tag: *b"clod",
            declared: 0x2e,
        });
        own.folders.push(vec![0]);
        assert_eq!(
            resolve(&own, &[0, 1], None, *b"clod"),
            Some((false, 0x2e, 6)),
            "actual common ancestor remains available"
        );
    }
    #[test]
    fn weather_mmb_owned_calibration_decodes_real_local_models_and_particle_material_sections() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let root = std::path::Path::new(&root);
        let decoder = formats::mmb_encoded::Decoder::from_containers(
            &std::fs::read(root.join("ROM/0/75.DAT")).unwrap(),
            &std::fs::read(root.join("ROM/0/126.DAT")).unwrap(),
        )
        .unwrap();
        let tables = formats::ftable::FileTables::open(root).unwrap();
        for (area, name, tris) in [(32, *b"brac", 8), (32, *b"weat", 48), (251, *b"clod", 668)] {
            let resource = tables.resolve(area + 100).unwrap();
            let bytes =
                std::fs::read(formats::ftable::FileTables::path_for(root, &resource)).unwrap();
            let scoped = Scoped::new(&bytes).unwrap();
            let rain = scoped
                .records
                .iter()
                .enumerate()
                .find_map(|(i, r)| {
                    (r.tag == *b"rain"
                        && r.declared & 127 == 1
                        && scoped.folders[i]
                            .last()
                            .is_some_and(|p| scoped.records[*p].tag == *b"weat"))
                    .then_some(i)
                })
                .expect("actual weat/rain folder, not an event's unrelated rain folder");
            let mut path = scoped.folders[rain].clone();
            path.push(rain);
            let record = find(&scoped, 0x2e, name, &path).unwrap_or_else(|| {
                panic!(
                    "area{area} weather MMB {} absent from selected weat/rain",
                    String::from_utf8_lossy(&name)
                )
            });
            let model = decoder.decode(scoped.payload(record).unwrap()).unwrap().1;
            assert_eq!(
                model
                    .pieces
                    .iter()
                    .flat_map(|p| &p.models)
                    .map(|m| m.triangles().len())
                    .sum::<usize>(),
                tris
            );
            let g = geometry(&model, &|n| image(&scoped, &scoped.folders[record], n)).unwrap();
            assert_eq!(g.frames[0].len(), tris * 3);
            let (layer, _) = px::visual_layer(&g, true).unwrap();
            assert!(layer
                .surface
                .vertices
                .iter()
                .all(|v| v.alpha_mode == engine::surface::AlphaMode::BLEND));
            if area == 251 {
                assert!(
                    layer.opacity.contains(&0.),
                    "real transparent cloud edge sections retained"
                );
                assert!(
                    layer.opacity.contains(&1.),
                    "real opaque vertex sections retained under particle alpha"
                );
                assert_eq!(
                    layer.surface.images.len(),
                    1,
                    "exact shared texture binding, no diagnostic image"
                );
            }
        }
    }

    #[test]
    fn weather_mmb_typed_layer_swaps_channels_once_and_preserves_bounded_section_codec() {
        let m = model();
        let (native_layer, frames, sections, kind) =
            layer(&m, &|_| Ok(px::white()), false).unwrap();
        assert_eq!(kind, px::VisualKind::MmbTextured);
        assert_eq!(
            native_layer.mesh.vertices[0].color,
            [64., 32., 16.].map(|c| c / 255.)
        );
        assert_eq!(native_layer.opacity[0], 128. / 255.);
        assert_eq!(
            sections
                .iter()
                .map(|s| (s.piece, s.model, s.start, s.end, s.material))
                .collect::<Vec<_>>(),
            vec![(0, 0, 0, 3, 0), (1, 0, 3, 6, 0x8000)]
        );
        let mut source = (*px::weather::tests::rain()).clone();
        source.visuals[0] = px::Visual {
            name: *b"test",
            kind,
            frames,
            layer: std::sync::Arc::new(native_layer),
            targets: vec![],
            mmb_sections: sections,
        };
        let g = &mut source.generators[0];
        g.flags = 1 << 12;
        g.create.kind = 0x0b;
        g.create.flags = 0;
        g.create.life = 0;
        g.create.life_random = 0;
        g.ops = Default::default();
        source.validate(1).unwrap();
        let bytes = crate::bundle::encode_action_particles(&source, &[]).unwrap();
        let (cold, schedules) = crate::bundle::decode_action_particles(&bytes).unwrap();
        assert!(schedules.is_empty());
        assert_eq!(cold, source);
        assert_eq!(
            crate::bundle::encode_action_particles(&cold, &[]).unwrap(),
            bytes
        );
        let mut damaged = bytes;
        let name = *b"texture a       ";
        let at = damaged.windows(16).position(|b| b == name).unwrap();
        damaged[at - 2..at].copy_from_slice(&0x4000u16.to_le_bytes());
        assert!(
            crate::bundle::decode_action_particles(&damaged).is_err(),
            "unknown raw material flags reject before exposure"
        );
        let mut bad = source.clone();
        bad.visuals[0].mmb_sections[1].start = 0;
        assert!(bad.validate(1).is_err());
        let mut bad = source.clone();
        bad.visuals[0].kind = px::VisualKind::Mesh;
        assert!(
            bad.validate(1).is_err(),
            "ordinary kind cannot carry typed native MMB metadata"
        );
        let mut untextured = m.clone();
        for m in untextured.pieces.iter_mut().flat_map(|p| &mut p.models) {
            m.texture_name = [b' '; 16];
        }
        assert_eq!(
            layer(
                &untextured,
                &|_| Err("blank must not resolve a texture".into()),
                true
            )
            .unwrap()
            .3,
            px::VisualKind::MmbUntextured
        );
        untextured.pieces[1].models[0].texture_name = *b"texture b       ";
        assert!(layer(&untextured, &|_| Ok(px::white()), true).is_err());
    }
}
