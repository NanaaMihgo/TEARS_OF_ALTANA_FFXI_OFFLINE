//! Read-only source trace of a terrain edge; no owned bytes are exported.
//! Reports all vertical triangle hits, irrespective of winding or materials.
use engine::mesh::Bounds;
use glam::{Vec2, Vec3};
#[allow(dead_code)]
#[path = "support/effect_geometry.rs"]
mod effect_geometry;

struct Triangle {
    p: [Vec3; 3],
    source: usize,
    index: usize,
}

fn point([x, y, z]: [f32; 3]) -> Vec3 {
    Vec3::new(x, -y, z)
}

fn height(p: [Vec3; 3], q: Vec2) -> Option<f32> {
    let a = Vec2::new(p[0].x, p[0].z);
    let b = Vec2::new(p[1].x, p[1].z) - a;
    let c = Vec2::new(p[2].x, p[2].z) - a;
    let q = q - a;
    let det = b.perp_dot(c);
    if det.abs() < 1e-7 {
        return None;
    }
    let u = q.perp_dot(c) / det;
    let v = b.perp_dot(q) / det;
    (u >= -1e-5 && v >= -1e-5 && u + v <= 1.00001)
        .then_some(p[0].y + u * (p[1].y - p[0].y) + v * (p[2].y - p[0].y))
}

fn survey(label: &str, triangles: &[Triangle], sources: &[String], q: Vec2, detail_limit: usize) {
    let mut hits = triangles
        .iter()
        .filter_map(|t| height(t.p, q).map(|y| (y, t)))
        .collect::<Vec<_>>();
    hits.sort_by(|(a, _), (b, _)| b.total_cmp(a));
    println!(
        "{label} at {q:?}: hits={} range={:?}..{:?}",
        hits.len(),
        hits.last().map(|(y, _)| y),
        hits.first().map(|(y, _)| y)
    );
    for (y, t) in hits.iter().take(detail_limit) {
        let normal = (t.p[1] - t.p[0]).cross(t.p[2] - t.p[0]).normalize_or_zero();
        println!(
            "  y={y:.6} normal_y={:.3} tri={} {}",
            normal.y, t.index, sources[t.source]
        );
    }
}

fn nearby(bounds: &Bounds, q: Vec2, span: f32) -> bool {
    bounds.min[0] <= q.x + span
        && bounds.max[0] >= q.x - span
        && bounds.min[2] <= q.y + span
        && bounds.max[2] >= q.y - span
}

use effect_geometry::nearest_ancestor_record as nearest_record;

fn effect_trace(
    bytes: &[u8],
    records: &[formats::rom::ChunkHead],
    decoder: &formats::mmb_encoded::Decoder,
    q: Vec2,
    span: f32,
) {
    let archive = formats::effect::Archive::parse(bytes).unwrap();
    let models = decoder.collect(bytes, records).unwrap();
    let mut reasons = std::collections::BTreeMap::<String, usize>::new();
    let mut triangles = Vec::new();
    let mut sources = Vec::new();
    let mut resolved = 0;
    let mut dual = 0;
    for program in &archive.programs {
        let envelope = match effect_geometry::PlacementEnvelope::read(&program.data) {
            Ok(envelope) => envelope,
            Err(reason) => {
                *reasons.entry(reason.into()).or_default() += 1;
                continue;
            }
        };
        let local = effect_geometry::local_record_model(
            &archive,
            &models,
            program.scope,
            envelope.reference,
        );
        let padded = effect_geometry::unique_padded_model(&models, envelope.reference);
        let mut candidates = Vec::new();
        match (local, padded) {
            (Ok(a), Ok(b)) if a == b => candidates.push((a, "both policies")),
            (Ok(a), Ok(b)) => {
                dual += 1;
                candidates.extend([(a, "group-local record"), (b, "unique padded name")]);
            }
            (Ok(a), Err(_)) => candidates.push((a, "group-local record")),
            (Err(_), Ok(b)) => candidates.push((b, "unique padded name")),
            (Err(a), Err(b)) => {
                *reasons
                    .entry(format!("unresolved model: {a}; {b}"))
                    .or_default() += 1;
                continue;
            }
        }
        resolved += 1;
        for (index, policy) in candidates {
            let (model_offset, _, model) = &models[index];
            println!("MMB_BIND program={:#x} program_scope={:#x} model_record={model_offset:#x} policy={policy}", program.offset, archive.scopes[program.scope].offset);
            let object = envelope.object(model.model_name);
            let source = sources.len();
            let description = format!("program={:#x} group={:#x} model_record={model_offset:#x} name={:?} policy={policy}", program.offset, archive.scopes[program.scope].offset, String::from_utf8_lossy(&model.model_name));
            sources.push(description.clone());
            let first = triangles.len();
            let mut bounds = Bounds::empty();
            for part in model.pieces.iter().flat_map(|p| &p.models) {
                for (index, t) in part.triangles().iter().enumerate() {
                    let p = t
                        .map(|v| point(object.transform_point(part.vertices[v as usize].position)));
                    assert!(
                        p.iter().all(|v| v.is_finite()),
                        "nonfinite transformed effect geometry"
                    );
                    for v in p {
                        bounds.extend(v.to_array());
                    }
                    triangles.push(Triangle { p, source, index });
                }
            }
            if !bounds.is_empty() && nearby(&bounds, q, span) {
                println!("near hypothetical effect {description} triangles={} bounds={bounds:?} translation={:?} rotation={:?} scale={:?}", triangles.len()-first, envelope.translation, envelope.rotation, envelope.scale);
            }
        }
    }
    assert_eq!(
        resolved + reasons.values().sum::<usize>(),
        archive.programs.len()
    );
    let mmb_triangles = triangles.len();
    let mmb_placements = sources.len();
    let primitives = formats::effect::collect_type33_geometry(bytes, records).unwrap();
    let mut primitive_programs = 0;
    let mut primitive_groups = 0;
    for program in &archive.programs {
        let Ok(envelope) = effect_geometry::PlacementEnvelope::read(&program.data) else {
            continue;
        };
        let Ok(index) = nearest_record(&archive, &primitives, program.scope, envelope.reference)
        else {
            continue;
        };
        primitive_programs += 1;
        let (offset, _, geometry) = &primitives[index];
        println!("TYPE33_BIND program={:#x} program_scope={:#x} primitive_record={offset:#x} primitive_scope={:#x} reference={:?} groups={} vertices={}; nearest-ancestor hypothesis", program.offset, archive.scopes[program.scope].offset, archive.scopes[archive.record_scope(*offset).unwrap()].offset, String::from_utf8_lossy(&envelope.reference), geometry.groups.len(), geometry.vertex_count());
        let object = envelope.object([b' '; 16]);
        for (group, primitive) in geometry.groups.iter().enumerate() {
            primitive_groups += 1;
            let source = sources.len();
            let description = format!("program={:#x} group={:#x} type33_record={offset:#x} primitive_group={group} image={:?} policy=nearest ancestor record extra_words={:?} (opaque, unapplied)", program.offset, archive.scopes[program.scope].offset, String::from_utf8_lossy(&geometry.image_name), primitive.extra_words);
            sources.push(description.clone());
            let mut bounds = Bounds::empty();
            for (index, vertices) in primitive.vertices.as_chunks::<3>().0.iter().enumerate() {
                let p = vertices.map(|v| point(object.transform_point(v.position)));
                assert!(
                    p.iter().all(|v| v.is_finite()),
                    "nonfinite transformed type33 geometry"
                );
                for v in p {
                    bounds.extend(v.to_array());
                }
                triangles.push(Triangle { p, source, index });
            }
            if !bounds.is_empty() && nearby(&bounds, q, span) {
                println!(
                    "near hypothetical primitive {description} triangles={} bounds={bounds:?}",
                    primitive.vertices.len() / 3
                );
            }
        }
    }
    println!("EFFECT TRACE programs={} resolved_mmb_programs={resolved} dual_policy_differences={dual} mmb_candidate_placements={mmb_placements} triangles={} rejected_mmb={reasons:?}", archive.programs.len(), triangles.len());
    println!("TYPE33 TRACE records={} resolved_programs={primitive_programs} groups={primitive_groups} triangles={}; MMB triangles={mmb_triangles}. Family-specific bindings are independent hypotheses; unresolved MMB counts above are not a count of unresolved type33 references.", primitives.len(), triangles.len()-mmb_triangles);
    for dz in [
        -2., -1., -0.125, 0., 0.125, 0.25, 0.5, 1., 2., 4., 8., 16., 32.,
    ] {
        survey(
            "hypothetical world-placed effect",
            &triangles,
            &sources,
            q + Vec2::new(0., dz),
            if dz == 0. { usize::MAX } else { 6 },
        );
    }
    println!("Effect trace applies only the supported static transform envelope under two MMB and one type33 lookup hypotheses. Camera/billboard/parent/lifecycle and type33 group extra words remain unassigned. Unsupported references and other record families remain open. Hits are not collision or proof of intended ground.");
}

fn main() {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    assert!(args.len() == 6 || (args.len() == 7 && args[6] == "--effects"), "terrain_trace <relative zone> <literal calibration> <encoded calibration> <x> <z> <span> [--effects]");
    let root = std::path::PathBuf::from(std::env::var_os("FFXI_DATA_DIR").expect("FFXI_DATA_DIR"))
        .canonicalize()
        .unwrap();
    let load = |relative: &str| {
        let path = root.join(relative).canonicalize().unwrap();
        assert!(path.starts_with(&root));
        std::fs::read(path).unwrap()
    };
    let q = Vec2::new(args[3].parse().unwrap(), args[4].parse().unwrap());
    let span: f32 = args[5].parse().unwrap();
    assert!(q.is_finite() && span.is_finite() && (0. ..=128.).contains(&span));
    let bytes = load(&args[0]);
    let records = formats::rom::walk_chunks(&bytes).unwrap();
    let mut collision = Vec::new();
    let mut collision_sources = Vec::new();
    for record in &records {
        let payload = &bytes[record.payload_at()..record.offset + record.region()];
        if !formats::mzb::looks_like_mzb(payload) {
            continue;
        }
        let placement = formats::mzb::parse_mzb(payload).unwrap();
        let terrain = formats::mzb::parse_terrain(payload).unwrap();
        println!(
            "MZB {:?} record=0x{:x} seed={:?} placements={} blocks={} triangles={}",
            String::from_utf8_lossy(&record.tag),
            record.offset,
            placement.seed,
            placement.objects.len(),
            terrain.blocks.len(),
            terrain.triangle_count()
        );
        for (i, block) in terrain.blocks.iter().enumerate() {
            let mut bounds = Bounds::empty();
            for p in &block.vertices {
                bounds.extend(point(*p).to_array());
            }
            let source = collision_sources.len();
            let description = format!("block={i} bounds={bounds:?}");
            if nearby(&bounds, q, span) {
                println!(
                    "near collision {description} triangles={}",
                    block.triangles.len()
                );
            }
            collision_sources.push(description);
            collision.extend(
                block
                    .triangles
                    .iter()
                    .enumerate()
                    .map(|(index, t)| Triangle {
                        p: t.map(|v| point(block.vertices[v as usize])),
                        source,
                        index,
                    }),
            );
        }
    }
    let decoder =
        formats::mmb_encoded::Decoder::from_containers(&load(&args[1]), &load(&args[2])).unwrap();
    let models = decoder.collect(&bytes, &records).unwrap();
    let world = formats::landscape::assemble_with_models(
        &bytes,
        &records,
        models.into_iter().map(|(_, _, m)| m).collect(),
    )
    .unwrap();
    let mut visual = Vec::new();
    let mut visual_sources = Vec::new();
    for (i, placed) in world.placements.iter().enumerate() {
        let model = &world.models[placed.model];
        let mut bounds = Bounds::empty();
        let first = visual.len();
        for (part, m) in model.pieces.iter().flat_map(|p| &p.models).enumerate() {
            let source = visual_sources.len();
            visual_sources.push(format!(
                "placement={i} model={} part={part} image={:?}",
                placed.object.id_str(),
                String::from_utf8_lossy(&m.texture_name)
            ));
            for (index, t) in m.triangles().iter().enumerate() {
                let p = t.map(|v| {
                    point(
                        placed
                            .object
                            .transform_point(m.vertices[v as usize].position),
                    )
                });
                for v in p {
                    bounds.extend(v.to_array());
                }
                visual.push(Triangle { p, source, index });
            }
        }
        if nearby(&bounds, q, span)
            || (visual.len() == first
                && Vec2::new(placed.object.translation[0], placed.object.translation[2])
                    .distance(q)
                    <= span)
        {
            println!("near visual placement={i} model={} bounds={bounds:?} triangles={} translation={:?} rotation={:?} scale={:?} extra={:?} refs={:?}",
                placed.object.id_str(), visual.len()-first, placed.object.translation,
                placed.object.rotation, placed.object.scale, placed.object.extra, placed.object.refs);
            println!(
                "  model format={}/{} declared_pieces={} consumed={} local_bounds={:?}",
                model.subtype,
                model.vertex_format,
                model.declared_pieces,
                model.consumed,
                model.bounds
            );
        }
    }
    println!(
        "decoded collision={} visual={} unmatched={}",
        collision.len(),
        visual.len(),
        world.unmatched
    );
    for dz in [
        -2., -1., -0.125, 0., 0.125, 0.25, 0.5, 1., 2., 4., 8., 16., 32.,
    ] {
        let sample = q + Vec2::new(0., dz);
        survey("collision", &collision, &collision_sources, sample, 6);
        survey("visual", &visual, &visual_sources, sample, 6);
    }
    if args.len() == 7 {
        effect_trace(&bytes, &records, &decoder, q, span);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nearest_ancestor_hypothesis_keeps_siblings_separate_and_rejects_nearest_duplicates() {
        let mut bytes = vec![0; 32];
        let record = |bytes: &mut Vec<u8>, tag: &[u8; 4], kind: u32| {
            bytes.extend_from_slice(tag);
            bytes.extend_from_slice(&(128 | kind).to_le_bytes());
            bytes.extend_from_slice(&[0; 8]);
        };
        record(&mut bytes, b"PARN", 1);
        record(&mut bytes, b"mesh", 7);
        record(&mut bytes, b"CHLD", 1);
        record(&mut bytes, b"mesh", 7);
        record(&mut bytes, b"end\0", 0);
        record(&mut bytes, b"OTHR", 1);
        record(&mut bytes, b"mesh", 7);
        record(&mut bytes, b"end\0", 0);
        record(&mut bytes, b"end\0", 0);
        record(&mut bytes, b"end\0", 0);
        let archive = formats::effect::Archive::parse(&bytes).unwrap();
        let candidates = formats::rom::walk_chunks(&bytes)
            .unwrap()
            .iter()
            .filter(|r| r.tag == *b"mesh")
            .map(|r| (r.offset, r.tag, ()))
            .collect::<Vec<_>>();
        let scope = |tag| archive.scopes.iter().position(|s| s.tag == tag).unwrap();
        assert_eq!(
            nearest_record(&archive, &candidates, scope(*b"CHLD"), *b"mesh"),
            Ok(1)
        );
        assert_eq!(
            nearest_record(&archive, &candidates, scope(*b"OTHR"), *b"mesh"),
            Ok(2)
        );
        assert!(nearest_record(&archive, &candidates, 0, *b"mesh").is_err());
        let mut reduced = candidates.clone();
        reduced.remove(1);
        assert_eq!(
            nearest_record(&archive, &reduced, scope(*b"CHLD"), *b"mesh"),
            Ok(0)
        );
        let mut duplicate = candidates.clone();
        duplicate.push(candidates[1]);
        assert_eq!(
            nearest_record(&archive, &duplicate, scope(*b"CHLD"), *b"mesh"),
            Err("ambiguous nearest ancestor record")
        );
    }
}
