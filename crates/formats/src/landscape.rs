//! Assemble a zone's world-space geometry from its landscape file.
//!
//! A modern `f_*` zone file carries an MZB placement tree (`formats::mzb`) and,
//! in later records, the MMB models it references (`formats::mmb`). This module
//! matches each placement to its model by the shared 16-byte id and exposes the
//! placements together with their model geometry. It does not allocate the
//! transformed vertices itself; callers iterate [`ZoneWorld::placements`] and
//! apply [`mzb::MzbObject::transform_point`].

use std::collections::HashMap;

use crate::error::FormatResult;
use crate::mmb::{self, MmbGeometry};
use crate::mzb::{self, MzbObject};
use crate::rom::{self, ChunkHead};

/// One placement resolved to a model in the same file.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedModel {
    /// Index into [`ZoneWorld::models`].
    pub model: usize,
    pub object: MzbObject,
}

/// Original placement identity, before unresolved model references are omitted.
/// Kept separately so legacy mesh callers need no new fields or cache layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlacementSource {
    pub record_offset: usize,
    pub record_tag: [u8; 4],
    pub ordinal: usize,
}

/// A zone's models plus every placement that resolved to one.
#[derive(Debug, Clone, PartialEq)]
pub struct ZoneWorld {
    /// Unique MMB models found in the file.
    pub models: Vec<MmbGeometry>,
    pub placements: Vec<PlacedModel>,
    /// Placements whose id matched no model in the file.
    pub unmatched: usize,
}

impl ZoneWorld {
    /// Total triangles across every placed model, before or after transforms.
    pub fn triangle_count(&self) -> usize {
        self.placements
            .iter()
            .map(|placed| {
                self.models[placed.model]
                    .pieces
                    .iter()
                    .flat_map(|piece| &piece.models)
                    .map(|model| model.triangles().len())
                    .sum::<usize>()
            })
            .sum()
    }
}

/// Match MZB placements to MMB models carried by the same container.
pub fn assemble(bytes: &[u8], records: &[ChunkHead]) -> FormatResult<ZoneWorld> {
    let mesh_blocks = mmb::collect_from_container(bytes, records)?;
    assemble_with_models(
        bytes,
        records,
        mesh_blocks.into_iter().map(|(_, _, model)| model).collect(),
    )
}

/// Assemble placements against an explicitly decoded set of models.
pub fn assemble_with_models(
    bytes: &[u8],
    records: &[ChunkHead],
    mesh_blocks: Vec<MmbGeometry>,
) -> FormatResult<ZoneWorld> {
    assemble_with_models_and_sources(bytes, records, mesh_blocks).map(|(world, _)| world)
}

/// Resolve the same geometry while retaining a one-to-one source identity for
/// every returned placement. Consumers of placement-specific metadata must use
/// these identities, not an ordinal after unmatched models have been dropped.
pub fn assemble_with_models_and_sources(
    bytes: &[u8],
    records: &[ChunkHead],
    mesh_blocks: Vec<MmbGeometry>,
) -> FormatResult<(ZoneWorld, Vec<PlacementSource>)> {
    let placement_blocks = mzb::collect_from_container(bytes, records)?;
    Ok(join_placements(mesh_blocks, &placement_blocks))
}

fn join_placements(
    mesh_blocks: Vec<MmbGeometry>,
    placement_blocks: &[(usize, [u8; 4], mzb::MzbFile)],
) -> (ZoneWorld, Vec<PlacementSource>) {
    let mut models = Vec::with_capacity(mesh_blocks.len());
    let mut by_name: HashMap<[u8; 16], usize> = HashMap::new();
    for geometry in mesh_blocks {
        // A later model with the same id wins, matching the observed viewer's
        // backward search for duplicate ids.
        by_name.insert(geometry.model_name, models.len());
        models.push(geometry);
    }

    let mut placements = Vec::new();
    let mut sources = Vec::new();
    let mut unmatched = 0;
    for (record_offset, record_tag, mzb) in placement_blocks {
        for (ordinal, object) in mzb.objects.iter().enumerate() {
            match by_name.get(&object.id) {
                Some(&model) => {
                    placements.push(PlacedModel {
                        model,
                        object: object.clone(),
                    });
                    sources.push(PlacementSource {
                        record_offset: *record_offset,
                        record_tag: *record_tag,
                        ordinal,
                    });
                }
                None => unmatched += 1,
            }
        }
    }

    (
        ZoneWorld {
            models,
            placements,
            unmatched,
        },
        sources,
    )
}

/// Convenience wrapper that walks a whole `.DAT` container first.
pub fn assemble_member(bytes: &[u8]) -> FormatResult<ZoneWorld> {
    let records = rom::walk_chunks(bytes)?;
    assemble(bytes, &records)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placement_sources_survive_unmatched_rows_duplicate_models_and_multiple_blocks() {
        let id = *b"actual_model    ";
        let model = MmbGeometry {
            subtype: 5,
            vertex_format: 1,
            texture_reference: [0; 8],
            model_name: id,
            declared_pieces: 0,
            bounds: [0.; 6],
            consumed: 0,
            pieces: vec![],
        };
        let object = MzbObject {
            id,
            translation: [0.; 3],
            rotation: [0.; 3],
            scale: [1.; 3],
            extra: [0.; 4],
            refs: vec![0; 8],
        };
        let mut missing = object.clone();
        missing.id = *b"absent_model    ";
        let block = mzb::MzbFile {
            variant: mzb::MzbVariant::Plain,
            version: 0x1b,
            declared_size: 0,
            object_count: 2,
            object_size: 100,
            seed: Some(0),
            offset_header2: 0,
            offset_loose_tree: 0,
            offset_end_record: 0,
            offset_end_loose_tree: 0,
            objects: vec![missing, object.clone()],
        };
        let mut second = block.clone();
        second.objects = vec![object];
        second.object_count = 1;
        let (world, sources) = join_placements(
            vec![model.clone(), model],
            &[(32, *b"one ", block), (4096, *b"two ", second)],
        );
        assert_eq!(world.unmatched, 1);
        assert_eq!(world.placements.len(), 2);
        assert!(world.placements.iter().all(|p| p.model == 1));
        assert_eq!(
            sources,
            [
                PlacementSource {
                    record_offset: 32,
                    record_tag: *b"one ",
                    ordinal: 1
                },
                PlacementSource {
                    record_offset: 4096,
                    record_tag: *b"two ",
                    ordinal: 0
                },
            ]
        );
    }

    #[test]
    fn real_zone_links_placements_to_models() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let path = std::path::Path::new(&root).join("ROM/0/103.DAT");
        let bytes = std::fs::read(path).unwrap();
        let world = assemble_member(&bytes).unwrap();
        assert!(!world.models.is_empty(), "no models decoded");
        assert!(!world.placements.is_empty(), "no placements resolved");
        assert!(
            world.triangle_count() > 0,
            "placed geometry has no triangles"
        );
        // A model named by a placement is really present.
        let placed = &world.placements[0];
        assert_eq!(
            world.models[placed.model].model_name, placed.object.id,
            "placement id must equal the matched model name"
        );
        // The first `f_te` placement is `ter_mof_st1_m`.
        assert_eq!(placed.object.id_str(), "ter_mof_st1_m");
    }
}
