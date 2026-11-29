//! Explicit research lookup policies. These do not establish a universal
//! effect reference grammar or source lifecycle/placement semantics.
use formats::{effect::Archive, mmb::MmbGeometry};

/// The explicitly supported transform envelope shared by cache baking and
/// source tracing. This does not assign parent, activation or camera context.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlacementEnvelope {
    /// First definition word remains opaque; correlations alone do not assign
    /// a universal geometry-family selector.
    pub definition_word: u32,
    pub reference: [u8; 4],
    pub translation: [f32; 3],
    pub rotation: [f32; 3],
    pub scale: [f32; 3],
}

impl PlacementEnvelope {
    pub fn read(program: &formats::effect::Type5Program<'_>) -> Result<Self, &'static str> {
        let commands = &program.sections[1].commands;
        let single = |header| {
            let mut found = commands.iter().filter(|c| c.opcode() == header as u8);
            let command = found.next().ok_or("missing effect transform")?;
            if command.header != header || found.next().is_some() {
                return Err("unsupported/ambiguous effect transform");
            }
            Ok(command)
        };
        let definition = single(0x0c01)?;
        if commands.first() != Some(definition) || definition.data.len() != 44 {
            return Err("unsupported effect model definition");
        }
        let floats = |bytes: &[u8]| -> Result<[f32; 3], &'static str> {
            if bytes.len() != 12 {
                return Err("bad effect transform span");
            }
            let values = std::array::from_fn(|i| {
                f32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap())
            });
            if values.iter().any(|v| !v.is_finite()) {
                return Err("nonfinite effect transform");
            }
            Ok(values)
        };
        Ok(Self {
            definition_word: u32::from_le_bytes(definition.data[..4].try_into().unwrap()),
            reference: definition.data[8..12].try_into().unwrap(),
            translation: floats(&definition.data[16..28])?,
            rotation: floats(single(0x0409)?.data)?,
            scale: floats(single(0x040f)?.data)?,
        })
    }

    pub fn object(self, id: [u8; 16]) -> formats::mzb::MzbObject {
        formats::mzb::MzbObject {
            id,
            translation: self.translation,
            rotation: self.rotation,
            scale: self.scale,
            extra: [0.; 4],
            refs: Vec::new(),
        }
    }
}

/// Explicit research lookup: nearest matching record in this group/ancestors.
/// This does not infer that all source references use ancestor search.
#[allow(dead_code)]
pub fn nearest_ancestor_record<T>(
    archive: &Archive<'_>,
    records: &[(usize, [u8; 4], T)],
    mut scope: usize,
    reference: [u8; 4],
) -> Result<usize, &'static str> {
    loop {
        let mut found = records.iter().enumerate().filter(|(_, (offset, tag, _))| {
            *tag == reference && archive.record_scope(*offset) == Some(scope)
        });
        if let Some((index, _)) = found.next() {
            return if found.next().is_some() {
                Err("ambiguous nearest ancestor record")
            } else {
                Ok(index)
            };
        }
        match archive.scopes[scope].parent {
            Some(parent) => scope = parent,
            None => return Err("no record in current group or ancestors"),
        }
    }
}

/// Preserve packed words in the converter's expanded triangle vertex order.
/// No channel, scale or material interpretation is applied here.
pub fn placed_color_words(world: &formats::landscape::ZoneWorld) -> Result<Vec<u32>, &'static str> {
    let mut words = Vec::with_capacity(world.triangle_count() * 3);
    for placed in &world.placements {
        let model = world
            .models
            .get(placed.model)
            .ok_or("missing placed model")?;
        let mirrored = placed.object.scale.into_iter().product::<f32>() < 0.;
        for part in model.pieces.iter().flat_map(|p| &p.models) {
            for mut triangle in part.triangles() {
                if mirrored {
                    triangle.swap(1, 2);
                }
                for index in triangle {
                    words.push(
                        part.vertices
                            .get(index as usize)
                            .ok_or("color vertex index out of range")?
                            .color,
                    );
                }
            }
        }
    }
    Ok(words)
}

pub fn local_indexed_image<'a, 'b>(
    archive: &Archive<'_>,
    images: &'a [(usize, [u8; 4], formats::texture::indexed::IndexedImage<'b>)],
    scope: usize,
    name: [u8; 16],
) -> Result<&'a formats::texture::indexed::IndexedImage<'b>, &'static str> {
    let mut matches = images.iter().filter(|(offset, _, image)| {
        image.name == name && archive.record_scope(*offset) == Some(scope)
    });
    let image = &matches.next().ok_or("no group-local indexed image")?.2;
    if matches.next().is_some() {
        return Err("ambiguous group-local indexed image");
    }
    Ok(image)
}

/// Research-only scoped B1 binding. Existing BC layers stay in place. New
/// layers are keyed by scope/name; source alpha bytes are not normalized.
pub fn attach_indexed_images(
    archive: &Archive<'_>,
    images: &[(usize, [u8; 4], formats::texture::indexed::IndexedImage<'_>)],
    world: &formats::landscape::ZoneWorld,
    model_offsets: &[usize],
    surface: &mut engine::surface::MeshSurface,
) -> Result<usize, &'static str> {
    if model_offsets.len() != world.models.len() {
        return Err("model record identity mismatch");
    }
    let expected = world
        .triangle_count()
        .checked_mul(3)
        .ok_or("surface size overflow")?;
    if surface.vertices.len() != expected {
        return Err("surface vertex layout mismatch");
    }
    let mut layers = std::collections::HashMap::new();
    let mut cursor = 0;
    for placed in &world.placements {
        let scope = archive
            .record_scope(model_offsets[placed.model])
            .ok_or("model has no record scope")?;
        for part in world.models[placed.model]
            .pieces
            .iter()
            .flat_map(|p| &p.models)
        {
            let count = part.triangles().len() * 3;
            let found = images.iter().any(|(offset, _, image)| {
                image.name == part.texture_name && archive.record_scope(*offset) == Some(scope)
            });
            if found {
                let image = local_indexed_image(archive, images, scope, part.texture_name)?;
                let layer = if let Some(layer) = layers.get(&(scope, image.name)) {
                    *layer
                } else {
                    let layer =
                        u32::try_from(surface.images.len()).map_err(|_| "image layer overflow")?;
                    surface.images.push(engine::surface::RgbaImage {
                        width: image.width,
                        height: image.height,
                        pixels: image.decode_bgra_bottom_up(),
                    });
                    layers.insert((scope, image.name), layer);
                    layer
                };
                for vertex in &mut surface.vertices[cursor..cursor + count] {
                    vertex.layer = layer;
                }
            }
            cursor += count;
        }
    }
    Ok(layers.len())
}

pub fn local_record_model(
    archive: &Archive<'_>,
    models: &[(usize, [u8; 4], MmbGeometry)],
    scope: usize,
    reference: [u8; 4],
) -> Result<usize, &'static str> {
    let mut matches = models.iter().enumerate().filter(|(_, (offset, tag, _))| {
        *tag == reference && archive.record_scope(*offset) == Some(scope)
    });
    let index = matches.next().ok_or("no group-local model record")?.0;
    if matches.next().is_some() {
        return Err("ambiguous group-local model record");
    }
    Ok(index)
}

pub fn unique_padded_model(
    models: &[(usize, [u8; 4], MmbGeometry)],
    reference: [u8; 4],
) -> Result<usize, &'static str> {
    let mut name = [b' '; 16];
    name[..4].copy_from_slice(&reference);
    let mut matches = models
        .iter()
        .enumerate()
        .filter(|(_, (_, _, m))| m.model_name == name);
    let index = matches.next().ok_or("no unique padded-name model")?.0;
    if matches.next().is_some() {
        return Err("ambiguous padded-name model");
    }
    Ok(index)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn envelope_fixture() -> Vec<u8> {
        let mut bytes = vec![0; 128];
        let mut definition = vec![0; 44];
        definition[..4].copy_from_slice(&0x02440004u32.to_le_bytes());
        definition[8..12].copy_from_slice(b"pond");
        for (i, value) in [100f32, 24., -80.].into_iter().enumerate() {
            definition[16 + i * 4..20 + i * 4].copy_from_slice(&value.to_le_bytes());
        }
        for section in 0..4 {
            let offset = (bytes.len() + 16) as u32;
            bytes[0x70 + section * 4..0x74 + section * 4].copy_from_slice(&offset.to_le_bytes());
            if section == 1 {
                bytes.extend_from_slice(&0x0c01u32.to_le_bytes());
                bytes.extend_from_slice(&definition);
                for (header, values) in [(0x0409u32, [0.2f32, 0.4, 0.1]), (0x040f, [-2., 0.5, 3.])]
                {
                    bytes.extend_from_slice(&header.to_le_bytes());
                    for value in values {
                        bytes.extend_from_slice(&value.to_le_bytes());
                    }
                }
            }
            bytes.extend_from_slice(&0x0100u32.to_le_bytes());
        }
        bytes
    }

    #[test]
    fn placement_envelope_retains_negative_scale_and_rejects_ambiguous_flagged_or_nonfinite_forms()
    {
        let bytes = envelope_fixture();
        let original = formats::effect::parse_type5_program(&bytes).unwrap();
        let envelope = PlacementEnvelope::read(&original).unwrap();
        assert_eq!(envelope.reference, *b"pond");
        assert_eq!(envelope.translation, [100., 24., -80.]);
        assert_eq!(envelope.rotation, [0.2, 0.4, 0.1]);
        assert_eq!(envelope.scale, [-2., 0.5, 3.]);
        assert_eq!(
            envelope.object(*b"pond            ").translation,
            envelope.translation
        );
        for index in 0..3 {
            let mut program = original.clone();
            let duplicate = program.sections[1].commands[index].clone();
            program.sections[1].commands.insert(3, duplicate);
            assert!(PlacementEnvelope::read(&program).is_err());
            let mut program = original.clone();
            program.sections[1].commands[index].header |= 0x4000;
            assert!(PlacementEnvelope::read(&program).is_err());
            let mut program = original.clone();
            program.sections[1].commands.remove(index);
            assert!(PlacementEnvelope::read(&program).is_err());
            let mut program = original.clone();
            let data = program.sections[1].commands[index].data;
            for end in 0..data.len() {
                program.sections[1].commands[index].data = &data[..end];
                assert!(PlacementEnvelope::read(&program).is_err());
            }
        }
        for (index, field) in [(0, 16usize), (1, 0), (2, 0)] {
            for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
                let mut bytes = bytes.clone();
                let at = original.sections[1].commands[index].offset + 4 + field;
                bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
                let program = formats::effect::parse_type5_program(&bytes).unwrap();
                assert!(PlacementEnvelope::read(&program).is_err());
            }
        }
    }

    #[test]
    fn owned_packed_colors_follow_converted_vertices_including_mirrored_winding() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        let load = |p: &str| std::fs::read(root.join(p)).unwrap();
        let bytes = load("ROM/0/125.DAT");
        let decoder = formats::mmb_encoded::Decoder::from_containers(
            &load("ROM/0/75.DAT"),
            &load("ROM/0/126.DAT"),
        )
        .unwrap();
        let models = decoder
            .collect(&bytes, &formats::rom::walk_chunks(&bytes).unwrap())
            .unwrap();
        let model = &models
            .iter()
            .find(|(offset, _, _)| *offset == 0xfb5c0)
            .unwrap()
            .2;
        let world = |scale| formats::landscape::ZoneWorld {
            models: vec![model.clone()],
            placements: vec![formats::landscape::PlacedModel {
                model: 0,
                object: formats::mzb::MzbObject {
                    id: model.model_name,
                    translation: [0.; 3],
                    rotation: [0.; 3],
                    scale,
                    extra: [0.; 4],
                    refs: Vec::new(),
                },
            }],
            unmatched: 0,
        };
        let positive = world([1.; 3]);
        let negative = world([-1., 1., 1.]);
        let a = placed_color_words(&positive).unwrap();
        let b = placed_color_words(&negative).unwrap();
        let (positive_mesh, _) =
            asset_cache::zone::textured_placed_mesh(&bytes, &positive).unwrap();
        let (negative_mesh, _) =
            asset_cache::zone::textured_placed_mesh(&bytes, &negative).unwrap();
        assert_eq!(a.len(), positive_mesh.vertices.len());
        assert_eq!(b.len(), negative_mesh.vertices.len());
        assert_eq!(a.len(), 668 * 3);
        assert!(a.chunks_exact(3).any(|tri| tri[0] >> 24 != tri[1] >> 24));
        for i in (0..a.len()).step_by(3) {
            for (slot, source) in [0, 2, 1].into_iter().enumerate() {
                assert_eq!(b[i + slot], a[i + source]);
                let [x, y, z] = positive_mesh.vertices[i + source].position;
                assert_eq!(negative_mesh.vertices[i + slot].position, [-x, y, z]);
            }
        }
        assert!(positive_mesh.vertices.iter().all(|v| v.color == [1.; 3]));
    }
    // Exercise real duplicate names, forward local references and references
    // whose record tag differs from the model label. No asset bytes are stored.
    #[test]
    fn owned_background_bindings_preserve_groups_and_record_identity() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        let load = |p: &str| std::fs::read(root.join(p)).unwrap();
        let decoder = formats::mmb_encoded::Decoder::from_containers(
            &load("ROM/0/75.DAT"),
            &load("ROM/0/126.DAT"),
        )
        .unwrap();
        let bytes = load("ROM/0/125.DAT");
        let archive = Archive::parse(&bytes).unwrap();
        let models = decoder
            .collect(&bytes, &formats::rom::walk_chunks(&bytes).unwrap())
            .unwrap();
        let resolve = |offset| {
            let program = archive
                .programs
                .iter()
                .find(|p| p.offset == offset)
                .unwrap();
            let definition = &program.data.sections[1].commands[0];
            local_record_model(
                &archive,
                &models,
                program.scope,
                definition.data[8..12].try_into().unwrap(),
            )
            .unwrap()
        };
        let thunder = resolve(0xab3b0);
        let cloud = resolve(0xeb1f0);
        assert_ne!(thunder, cloud);
        assert_eq!(models[thunder].2.model_name, models[cloud].2.model_name);
        assert_eq!(models[thunder].0, 0xbfd40);
        assert_eq!(models[cloud].0, 0xfb5c0);
        assert_eq!(models[resolve(0x13a030)].2.model_name, *b"stardust        ");
        assert_eq!(models[resolve(0x13a180)].2.model_name, *b"star            ");
        assert_eq!(
            unique_padded_model(&models, *b"star"),
            Err("ambiguous padded-name model")
        );
        let program = archive
            .programs
            .iter()
            .find(|p| p.offset == 0xab3b0)
            .unwrap();
        assert!(local_record_model(&archive, &models, 0, *b"clod").is_err());
        let mut duplicates = models.clone();
        duplicates.push(models[thunder].clone());
        assert_eq!(
            local_record_model(&archive, &duplicates, program.scope, *b"clod"),
            Err("ambiguous group-local model record")
        );
        let images = formats::texture::indexed::collect_b1(&bytes).unwrap();
        let lf03 = images
            .iter()
            .filter(|(_, _, image)| image.name == *b"lf03    lf03    ")
            .collect::<Vec<_>>();
        assert_eq!(lf03.len(), 2);
        let a = local_indexed_image(
            &archive,
            &images,
            archive.record_scope(lf03[0].0).unwrap(),
            lf03[0].2.name,
        )
        .unwrap();
        let b = local_indexed_image(
            &archive,
            &images,
            archive.record_scope(lf03[1].0).unwrap(),
            lf03[1].2.name,
        )
        .unwrap();
        assert_ne!(a.decode_bgra_bottom_up(), b.decode_bgra_bottom_up());
        assert!(local_indexed_image(&archive, &images, 0, a.name).is_err());
        let mut duplicate_images = images.clone();
        duplicate_images.push(lf03[0].clone());
        assert!(local_indexed_image(
            &archive,
            &duplicate_images,
            archive.record_scope(lf03[0].0).unwrap(),
            a.name
        )
        .is_err());
    }
}
