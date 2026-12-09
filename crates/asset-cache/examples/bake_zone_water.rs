//! re739: coverage-selected program water for catalog areas whose walkable
//! collision floor has no drawn surface.
//!
//! `bake_zone_water <catalog .areas> --out <NEW dir> [--only <name>,...]
//! [--list] [--near-detail] [--solid-rare-cutouts] [--fishing] [--survey]`
//!
//! A catalog row's area column may name the ordinal instead of a `.area`
//! file (`ordinal:<n>`); only the ordinal is read from it.
//!
//! re923 options:
//! - `--fishing`: instead of the undrawn-floor coverage below, a surface is
//!   selected when its program lies in one of the client's water folders
//!   ([`WATER_FOLDERS`]: `umi` sea, `kawa` river, `ike` pond ...) and over
//!   or under at least `MIN_COVER` walkable collision samples within
//!   fishing reach (12 m below the floor to 40 m above it: a quay over the
//!   sea, a sea over its bed). Such zones drew no water at all (Valkurm's
//!   sea, East Ronfaure's river), so the cast check found none and allowed
//!   casting anywhere; the selected surfaces are drawn as ordinary layers
//!   and are the water the cast check needs; one whose look is refused (an
//!   unresolved alpha curve) is kept fully transparent (ENGINE), so casting
//!   there is not refused. A surface the bundle already holds is not added
//!   again.
//! - `--solid-rare-cutouts`: `asset_cache::zone::drop_rare_cutouts` on the
//!   visual (Kamihr Drifts' blue patches).
//! - `--survey`: every flat program surface with its look, size and
//!   coverage is noted (stderr) and nothing is written.
//!
//! The client draws a zone's seas, rivers, ponds and glowing floors with
//! type-5 effect programs (27M: `effe/umi*`, `kawa`, `ike` ...), not with the
//! MZB-placed models the bundle's visual mesh holds, so where the collision
//! floor is such a surface the bundle shows nothing (the "missing floor").
//! For each catalog bundle whose walkable collision has undrawn samples (no
//! drawn surface within 0.5 m, 1 m lattice), every type-5 program of the
//! zone file is tried as a flat placed surface (MMB by unique padded name,
//! nearest ancestor record or group-local record; else its nearest type-31
//! record's groups). A candidate is selected when it lies under (up to 40 m)
//! or just over (1 m, a wading floor) at least `MIN_COVER` undrawn samples:
//! the drawn counterpart the collision floor names. Programs in `weat` folders are left to the weather runtime.
//! Selected surfaces bake as V9 water layers under the 27T (`--gs`) look
//! policy (`support/water_look.rs`); a program without a blend word uses
//! Alpha (own policy, as 27M's Lufaise pond). Identical surfaces bake once.
//! Every other bundle field is carried unchanged and re-checked.
use asset_cache::bundle::ExplorationBundle;
use engine::water::{WaterBlend, WaterLayer};
use formats::effect::Archive;
use std::{
    collections::{BTreeSet, HashSet},
    path::{Path, PathBuf},
};

#[allow(dead_code)]
#[path = "support/drawn_floor.rs"]
mod drawn_floor;
#[allow(dead_code)]
#[path = "support/effect_bake.rs"]
mod effect_bake;
#[allow(dead_code)]
#[path = "support/water_look.rs"]
mod water_look;
#[allow(dead_code)]
#[path = "support/water_seams.rs"]
mod water_seams;
use drawn_floor::{classify, walkable_samples, Class, Drawn};
use effect_bake::effect_geometry;

/// Undrawn walkable samples (1 m² each) a surface must underlie.
const MIN_COVER: usize = 4;
/// Areas with fewer undrawn samples than this, or whose selected surfaces
/// cover fewer, are left byte-identical.
const MIN_UNDRAWN: usize = 16;

/// A surface is a floor's counterpart when it is flat (27M's 0.05 m) or a
/// broad swell: at most 1% of its smaller span and 2 m (Ru'Lude's sea rolls
/// 1.1 m over 1.7 km; waterfalls, clouds and slopes stay out).
fn flat_limit(b: &engine::mesh::Bounds) -> f32 {
    let span = (b.max[0] - b.min[0]).min(b.max[2] - b.min[2]);
    water_look::FLAT_TOLERANCE.max((0.01 * span).min(2.0))
}

/// re923: the client's water effect folders, by the start of a path
/// component below the zone prefix (romanised: `umi` sea, `kawa` river,
/// `ike` pond, `mizu` water, `numa` swamp, `izumi` spring, `nami` waves,
/// `taki` waterfall, `onsen` hot spring, `suimen` water surface; `sea`,
/// `river`, `lake`, `water`). ENGINE: only `--fishing` reads these names.
const WATER_FOLDERS: [&str; 18] = [
    "umi", "kawa", "kaw1", "ike", "mizu", "miz", "mz", "numa", "izu", "nami", "taki", "onse",
    "suim", "sea", "rive", "riv", "lake", "wate",
];

fn water_folder(path: &str) -> bool {
    path.split('/')
        .skip(1)
        .any(|part| WATER_FOLDERS.iter().any(|w| part.starts_with(w)))
}

/// re923: how far below a walkable floor a fishing surface may lie (the
/// cast's reach: `play::fishing`'s 12 m) ...
const FISH_BELOW: f32 = 12.0;
/// ... or above it (the floor is under water: a sea bed, a river bed).
const FISH_ABOVE: f32 = 40.0;

fn fishing_reach(h: f32, y: f32) -> bool {
    h >= y - FISH_BELOW && h <= y + FISH_ABOVE
}

struct Candidate {
    offset: usize,
    path: String,
    layer: WaterLayer,
    cover: usize,
}

fn folder(archive: &Archive<'_>, scope: usize) -> String {
    let mut parts = Vec::new();
    let mut at = Some(scope);
    while let Some(s) = at {
        parts.push(
            String::from_utf8_lossy(&archive.scopes[s].tag)
                .trim()
                .to_owned(),
        );
        at = archive.scopes[s].parent;
    }
    parts.reverse();
    parts.join("/")
}

fn layer_of(
    archive: &Archive<'_>,
    program: &formats::effect::Scoped<formats::effect::Type5Program<'_>>,
    geometry: (
        engine::mesh::MeshData,
        engine::surface::MeshSurface,
        Vec<f32>,
    ),
) -> Result<WaterLayer, String> {
    let (mesh, mut surface, opacity) = geometry;
    let bounds = mesh.bounds().ok_or("empty")?;
    if bounds.max[1] - bounds.min[1] > flat_limit(&bounds) {
        return Err("not flat".into());
    }
    let look = water_look::look(archive, program, Some(WaterBlend::Alpha))?;
    water_look::gs_texture_alpha(&mut surface);
    let layer = WaterLayer {
        mesh,
        surface,
        opacity,
        tint: look.tint,
        uv_per_tick: look.uv_per_tick,
        blend: look.blend,
    };
    layer.validate()?;
    Ok(layer)
}

/// re923 (ENGINE): a transparent layer over `geometry` (tint alpha zero:
/// drawn, it reveals what lies under it exactly; `viewer::water`'s test),
/// for the fishing cast check only.
fn fishing_only(
    geometry: (
        engine::mesh::MeshData,
        engine::surface::MeshSurface,
        Vec<f32>,
    ),
) -> Result<WaterLayer, String> {
    let (mesh, mut surface, opacity) = geometry;
    surface.repeat = true;
    for v in &mut surface.vertices {
        v.alpha_mode = engine::surface::AlphaMode::BLEND;
        v.alpha_cutoff = 0.;
    }
    let layer = WaterLayer {
        mesh,
        surface,
        opacity: opacity.iter().map(|o| o.clamp(0., 1.)).collect(),
        tint: [1., 1., 1., 0.],
        uv_per_tick: [0.; 2],
        blend: WaterBlend::Alpha,
    };
    layer.validate()?;
    Ok(layer)
}

fn candidates(
    root: &Path,
    bytes: &[u8],
    undrawn: &[[f32; 3]],
    survey: bool,
    fishing: Option<&[[f32; 3]]>,
) -> Result<(Vec<Candidate>, Vec<String>), String> {
    let literal = std::fs::read(root.join("ROM/0/75.DAT")).map_err(|e| e.to_string())?;
    let encoded = std::fs::read(root.join("ROM/0/126.DAT")).map_err(|e| e.to_string())?;
    let records = formats::rom::walk_chunks(bytes).map_err(|e| e.to_string())?;
    let models = if formats::mmb::encoded_records(bytes, &records)
        .map_err(|e| e.to_string())?
        .is_empty()
    {
        formats::mmb::collect_from_container(bytes, &records).map_err(|e| e.to_string())?
    } else {
        formats::mmb_encoded::Decoder::from_containers(&literal, &encoded)
            .map_err(|e| e.to_string())?
            .collect(bytes, &records)
            .map_err(|e| e.to_string())?
    };
    let triangles: Vec<(usize, [u8; 4], ())> = records
        .iter()
        .filter(|r| r.declared & 0x7f == 31)
        .map(|r| (r.offset, r.tag, ()))
        .collect();
    let quads: Vec<(usize, [u8; 4], ())> = records
        .iter()
        .filter(|r| r.declared & 0x7f == 33)
        .map(|r| (r.offset, r.tag, ()))
        .collect();
    let mut out = Vec::new();
    let mut notes = Vec::new();
    for record in records.iter().filter(|r| r.declared & 0x7f == 5) {
        let Ok(archive) = Archive::parse_program(bytes, record.offset) else {
            continue;
        };
        let program = &archive.programs[0];
        let path = format!(
            "{}/{}",
            folder(&archive, program.scope),
            String::from_utf8_lossy(&program.tag)
        );
        // `FFXI_WATER_WEATHER` (research only) also tries them.
        if path.split('/').any(|p| p == "weat") && std::env::var_os("FFXI_WATER_WEATHER").is_none()
        {
            continue;
        }
        let Ok(envelope) = effect_geometry::PlacementEnvelope::read(&program.data) else {
            continue;
        };
        let trace = std::env::var_os("FFXI_WATER_TRACE").is_some();
        let mut errors = Vec::new();
        let mut geometries = Vec::new();
        for binding in [
            effect_bake::ModelBinding::UniquePaddedName,
            effect_bake::ModelBinding::NearestAncestorRecord,
            effect_bake::ModelBinding::GroupLocalRecord,
        ] {
            match effect_bake::geometry_with_models(
                bytes, &records, &models, &archive, program, 128., binding,
            ) {
                Ok(g) => {
                    geometries.push(g);
                    break;
                }
                Err(e) => errors.push(e),
            }
        }
        if geometries.is_empty() {
            if let Ok(i) = effect_geometry::nearest_ancestor_record(
                &archive,
                &triangles,
                program.scope,
                envelope.reference,
            ) {
                let record = triangles[i].0;
                for group in 0..64 {
                    match effect_bake::placed_triangle_geometry(
                        bytes,
                        &archive,
                        program,
                        effect_bake::PlacedTriangleSelection {
                            record,
                            group,
                            divisor: 128.,
                        },
                    ) {
                        Ok(b) => geometries.push((b.mesh, b.surface, b.opacity)),
                        Err(e) if e.contains("group missing") => break,
                        Err(_) => {}
                    }
                }
            }
        }
        // re742: a type-33 (0x21) quad set the program places flat, not as
        // a camera-facing sprite (create flags bit 0 with orientation mode
        // 0 is the billboard, SPEC-effects §3.1). Texel UVs per the loader
        // rule (SPEC-weather-sky-raster-re734 §4.3).
        let billboard =
            envelope.definition_word & 1 != 0 && (envelope.definition_word >> 6) & 7 == 0;
        if geometries.is_empty() && !billboard {
            if let Ok(i) = effect_geometry::nearest_ancestor_record(
                &archive,
                &quads,
                program.scope,
                envelope.reference,
            ) {
                let record = quads[i].0;
                let uv_units = records
                    .iter()
                    .find(|r| r.offset == record)
                    .and_then(|r| bytes.get(r.payload_at()..r.payload_at() + 8))
                    .map_or(effect_bake::UvUnits::Normalized, |h| {
                        if i16::from_le_bytes([h[0], h[1]]) > 0 && h[7] == 0 {
                            effect_bake::UvUnits::Texels
                        } else {
                            effect_bake::UvUnits::Normalized
                        }
                    });
                for group in 0..64 {
                    match effect_bake::primitive_geometry(
                        bytes,
                        &archive,
                        program,
                        effect_bake::PrimitiveSelection {
                            record,
                            group,
                            uv_units,
                            divisor: 128.,
                        },
                    ) {
                        Ok(mut g) => {
                            // A layer repeats its image (UVs within 0..1).
                            g.1.repeat = true;
                            geometries.push(g)
                        }
                        Err(e) if e.contains("group missing") => break,
                        Err(e) => errors.push(e),
                    }
                }
            }
        }
        if trace {
            eprintln!(
                "trace {path} {:#x} ref {:?} at {:?} scale {:?}: {} geometries {errors:?}",
                program.offset,
                String::from_utf8_lossy(&envelope.reference),
                envelope.translation,
                envelope.scale,
                geometries.len()
            );
        }
        for g in geometries {
            let Some(b) = g.0.bounds() else { continue };
            let extent = b.max[1] - b.min[1];
            let mut drawn = Drawn::new();
            drawn.add(&g.0, None, true);
            let mut hits = Vec::new();
            // re923: `--fishing` counts every walkable sample the surface
            // lies over or under within fishing reach, for water folders
            // only; otherwise the undrawn samples it is the drawn floor of.
            let cover = match fishing {
                Some(walkable) => {
                    if !water_folder(&path) {
                        continue;
                    }
                    walkable
                        .iter()
                        .filter(|p| {
                            (b.min[0]..=b.max[0]).contains(&p[0])
                                && (b.min[2]..=b.max[2]).contains(&p[2])
                        })
                        .filter(|p| {
                            drawn.hits(p[0], p[2], &mut hits);
                            hits.iter().any(|h| fishing_reach(h.0, p[1]))
                        })
                        .count()
                }
                None => undrawn
                    .iter()
                    .filter(|p| {
                        drawn.hits(p[0], p[2], &mut hits);
                        hits.iter().any(|h| drawn_floor::water_under(h.0, p[1]))
                    })
                    .count(),
            };
            if survey {
                let look = water_look::look(&archive, program, Some(WaterBlend::Alpha))
                    .map(|l| {
                        format!(
                            "blend {:?} tint {:?} uv/tick {:?}",
                            l.blend, l.tint, l.uv_per_tick
                        )
                    })
                    .unwrap_or_else(|e| format!("look refused: {e}"));
                let area: f32 =
                    g.0.indices
                        .as_chunks::<3>()
                        .0
                        .iter()
                        .map(|t| {
                            let p = t.map(|i| g.0.vertices[i as usize].position);
                            ((p[1][0] - p[0][0]) * (p[2][2] - p[0][2])
                                - (p[2][0] - p[0][0]) * (p[1][2] - p[0][2]))
                                .abs()
                                / 2.
                        })
                        .sum();
                notes.push(format!(
                    "SURVEY {path} {:#x}: {} triangles, area {area:.0}, {look}, y {:.2}..{:.2}, x {:.0}..{:.0}, z {:.0}..{:.0}, covers {cover}",
                    program.offset,
                    g.0.indices.len() / 3,
                    b.min[1],
                    b.max[1],
                    b.min[0],
                    b.max[0],
                    b.min[2],
                    b.max[2]
                ));
            }
            if cover < MIN_COVER {
                continue;
            }
            if extent > flat_limit(&b) {
                notes.push(format!(
                    "{path} {:#x}: covers {cover}, not flat (vertical extent {extent:.2} m over {:.0} x {:.0} m)",
                    program.offset,
                    b.max[0] - b.min[0],
                    b.max[2] - b.min[2]
                ));
                continue;
            }
            // re742: a duplicate is the same layer, look included (re739
            // compared positions only and dropped Selbina's `scol` colour
            // layer, which shares its sea's tiles).
            let fallback = fishing.map(|_| g.clone());
            let chosen = match (layer_of(&archive, program, g), fallback) {
                (Ok(layer), _) => Ok(layer),
                // re923 (ENGINE): with `--fishing`, a water surface whose
                // look the engine does not reproduce (an unresolved alpha
                // curve: Valkurm's shore wash, Rolanberry's lake) is kept as
                // a fully transparent layer, so the cast check knows the
                // water there without drawing a guessed look.
                (Err(e), Some(g)) => fishing_only(g)
                    .map_err(|f| format!("{e}; {f}"))
                    .inspect(|_| {
                        notes.push(format!(
                            "{path} {:#x}: covers {cover}, look refused ({e}): transparent fishing layer",
                            program.offset
                        ))
                    }),
                (Err(e), None) => Err(e),
            };
            match chosen {
                Ok(layer) if out.iter().any(|c: &Candidate| c.layer == layer) => {
                    notes.push(format!("{path} {:#x}: duplicate surface", program.offset))
                }
                Ok(layer) => out.push(Candidate {
                    offset: program.offset,
                    path: path.clone(),
                    layer,
                    cover,
                }),
                Err(e) => notes.push(format!(
                    "{path} {:#x}: covers {cover}, rejected: {e}",
                    program.offset
                )),
            }
        }
    }
    Ok((out, notes))
}

/// re924: whether a freshly baked layer is one the bundle already stores.
/// The bundle does not store a water surface's per-vertex `opacity` (the
/// layer keeps its own opacity list; a read layer has the default there), so
/// a plain comparison never matched a stored layer and `--fishing` over a
/// bundle with layers added copies of them (Mhaura's two seas, drawn twice).
fn same_stored_layer(stored: &WaterLayer, baked: &WaterLayer) -> bool {
    stored.mesh == baked.mesh
        && stored.opacity == baked.opacity
        && stored.tint == baked.tint
        && stored.uv_per_tick == baked.uv_per_tick
        && stored.blend == baked.blend
        && stored.surface.repeat == baked.surface.repeat
        && stored.surface.images == baked.surface.images
        && stored.surface.vertices.len() == baked.surface.vertices.len()
        && stored
            .surface
            .vertices
            .iter()
            .zip(&baked.surface.vertices)
            .all(|(a, b)| {
                a.uv == b.uv
                    && a.layer == b.layer
                    && a.alpha_cutoff == b.alpha_cutoff
                    && a.alpha_mode == b.alpha_mode
            })
}

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let (mut catalog, mut out, mut only, mut list) = (None, None, None::<BTreeSet<String>>, false);
    let mut near = false;
    let mut survey = false;
    let mut solid_rare = false;
    let mut fishing = false;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--out" => out = args.next().map(PathBuf::from),
            "--only" => {
                only = Some(
                    args.next()
                        .ok_or("--only")?
                        .split(',')
                        .map(str::to_owned)
                        .collect(),
                )
            }
            "--list" => list = true,
            "--near-detail" => near = true,
            "--survey" => survey = true,
            "--solid-rare-cutouts" => solid_rare = true,
            "--fishing" => fishing = true,
            _ => catalog = Some(PathBuf::from(a)),
        }
    }
    let catalog = catalog.ok_or("catalog")?;
    let out = out.ok_or("--out <NEW dir>")?;
    if out.exists() {
        return Err("output exists; never overwrite a bake".into());
    }
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR")?)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let tables = formats::ftable::FileTables::open(&root).map_err(|e| e.to_string())?;
    let dir = catalog.parent().unwrap().to_path_buf();
    let text = std::fs::read_to_string(&catalog).map_err(|e| e.to_string())?;
    let mut done = HashSet::new();
    let mut report =
        String::from("area\tbundle\tordinal\tnear_detail\tundrawn\tlayers\tcovered\tprograms\n");
    let literal = std::fs::read(root.join("ROM/0/75.DAT")).map_err(|e| e.to_string())?;
    let encoded = std::fs::read(root.join("ROM/0/126.DAT")).map_err(|e| e.to_string())?;
    for line in text.lines().skip(1) {
        let cols: Vec<&str> = line.split('\t').collect();
        if cols.len() < 3 || cols[2] == "-" || !done.insert(cols[1].to_owned()) {
            continue;
        }
        let source = dir.join(cols[1]);
        let name = source
            .file_name()
            .ok_or("bundle name")?
            .to_string_lossy()
            .into_owned();
        if only
            .as_ref()
            .is_some_and(|o| !o.contains(cols[0]) && !o.contains(&name))
        {
            continue;
        }
        // The area's ordinal: its `.area` file's, or `ordinal:<n>` (the
        // builder bakes the populations after their bundles).
        let ordinal = match cols[2].strip_prefix("ordinal:") {
            Some(n) => n.parse::<u16>().map_err(|e| format!("{}: {e}", cols[2]))?,
            None => {
                asset_cache::area::read(&dir.join(cols[2]))?
                    .binding()
                    .area_ordinal
            }
        };
        let mut bundle = ExplorationBundle::read(&source)?;
        let r = tables
            .resolve(formats::ftable::zone_slot(u32::from(ordinal)))
            .ok_or("zone file")?;
        let source = formats::ftable::FileTables::path_for(&root, &r);
        let bytes = std::fs::read(&source).map_err(|e| e.to_string())?;
        // re923: the zone file each bundle was checked against (for the
        // packager's bake records), relative to the data root.
        eprintln!(
            "{name}: source {}",
            source.strip_prefix(&root).unwrap_or(&source).display()
        );
        if effect_bake::zone_key(&source, &bytes) != bundle.zone {
            eprintln!("{name}: zone file identity differs from the bundle; skipped");
            continue;
        }
        // re742: the near level of detail (SPEC-zone-lod-re742), spliced
        // into the baked visual (`zone::splice_near_detail`): only a visual
        // whose mesh is the zone's placed models as decoded now is rebound,
        // under the bundle's own surface policy; any other is left as is.
        let mut rebound = 0;
        if near {
            let spliced = match &bundle.visual {
                Some(baked) => {
                    asset_cache::zone::splice_near_detail(&bytes, &literal, &encoded, baked)
                }
                None => Err("no visual".into()),
            };
            match spliced {
                Err(e) => eprintln!("{name}: {e}; near detail skipped"),
                Ok(None) => {}
                Ok(Some((visual, changed))) => {
                    eprintln!(
                        "{name}: near detail rebinds {changed} placements ({} -> {} triangles)",
                        bundle.visual.as_ref().map_or(0, |v| v.0.indices.len() / 3),
                        visual.0.indices.len() / 3
                    );
                    bundle.visual = Some(visual);
                    rebound = changed;
                }
            }
        }
        // re923: `--solid-rare-cutouts` (`zone::drop_rare_cutouts`, ENGINE
        // policy): a surface image's few cutout faces draw opaque (Kamihr
        // Drifts' rock holed through to the sky).
        let mut solid = 0;
        if solid_rare {
            if let Some((mesh, surface)) = bundle.visual.as_mut() {
                let layers = asset_cache::zone::rare_cutout_layers(mesh, surface);
                solid = asset_cache::zone::drop_rare_cutouts(mesh, surface);
                if solid > 0 {
                    eprintln!(
                        "{name}: {solid} rare cutout triangles drawn opaque (layers {layers:?})"
                    );
                }
            }
        }
        let mut drawn = Drawn::new();
        if let Some((m, s)) = &bundle.visual {
            drawn.add(m, Some(s), false);
        }
        for w in &bundle.water {
            drawn.add(&w.mesh, None, true);
        }
        let mut hits = Vec::new();
        let undrawn: Vec<[f32; 3]> = walkable_samples(&bundle.terrain, 1.)
            .into_iter()
            .filter(|s| {
                let (x, z) = (s.i as f32, s.j as f32);
                matches!(
                    classify(&drawn, x, z, s.y, &mut hits),
                    Class::Hole | Class::Void
                )
            })
            .map(|s| [s.i as f32, s.y, s.j as f32])
            .collect();
        drop(drawn);
        let walkable: Vec<[f32; 3]> = if fishing {
            walkable_samples(&bundle.terrain, 1.)
                .into_iter()
                .map(|s| [s.i as f32, s.y, s.j as f32])
                .collect()
        } else {
            Vec::new()
        };
        let (found, notes) = if undrawn.len() < MIN_UNDRAWN && !survey && !fishing {
            (Vec::new(), Vec::new())
        } else {
            candidates(
                &root,
                &bytes,
                &undrawn,
                survey,
                fishing.then_some(walkable.as_slice()),
            )?
        };
        // re923: a fishing surface the bundle already draws is not added
        // again (re924: compared as stored, see `same_stored_layer`).
        let found: Vec<Candidate> = found
            .into_iter()
            .filter(|c| !bundle.water.iter().any(|w| same_stored_layer(w, &c.layer)))
            .collect();
        for n in &notes {
            eprintln!("{name}: {n}");
        }
        let mut covered = Drawn::new();
        for c in &found {
            covered.add(&c.layer.mesh, None, true);
            eprintln!(
                "{name}: select {} {:#x} covers {} ({} triangles, blend {:?}, tint {:?})",
                c.path,
                c.offset,
                c.cover,
                c.layer.mesh.indices.len() / 3,
                c.layer.blend,
                c.layer.tint
            );
        }
        let now = undrawn
            .iter()
            .filter(|p| {
                covered.hits(p[0], p[2], &mut hits);
                hits.iter().any(|h| drawn_floor::water_under(h.0, p[1]))
            })
            .count();
        // A bundle whose program surfaces cover fewer undrawn samples than
        // the area threshold gains no water layer.
        // re923: a fishing surface stands on its own fishing coverage.
        let found = if now < MIN_UNDRAWN && !fishing {
            Vec::new()
        } else {
            found
        };
        report.push_str(&format!(
            "{}\t{name}\t{ordinal}\t{rebound}\t{}\t{}\t{now}\t{}\n",
            cols[0],
            undrawn.len(),
            found.len(),
            found
                .iter()
                .map(|c| format!("{}@{:#x}", c.path, c.offset))
                .collect::<Vec<_>>()
                .join(",")
        ));
        // Nothing to change: the bundle is left byte-identical.
        if list || survey || (found.is_empty() && rebound == 0 && solid == 0) {
            continue;
        }
        if bundle.water.len() + found.len() > engine::water::MAX_LAYERS {
            eprintln!("{name}: too many water layers; skipped");
            continue;
        }
        // re742: each selected layer's corners welded and T-junctions split
        // (support/water_seams.rs).
        let found: Vec<WaterLayer> = found
            .into_iter()
            .map(|c| {
                let mut layer = c.layer;
                let (mesh, surface, opacity, before) =
                    water_seams::weld(&layer.mesh, &layer.surface, &layer.opacity);
                if before.cracks + before.t_junctions > 0 {
                    eprintln!(
                        "{name}: {} {:#x} welds {} cracks, splits at {} T-junctions",
                        c.path, c.offset, before.cracks, before.t_junctions
                    );
                }
                layer.mesh = mesh;
                layer.surface = surface;
                layer.opacity = opacity;
                layer
            })
            .collect();
        for layer in &found {
            layer.validate()?;
        }
        let (zone, terrain, visual) = (bundle.zone, bundle.terrain.clone(), bundle.visual.clone());
        bundle.water.extend(found);
        let path = out.join(&name);
        bundle.write(&path)?;
        let back = ExplorationBundle::read(&path)?;
        if back.zone != zone || back.terrain != terrain || back.visual != visual {
            return Err(format!("{name}: carried fields changed"));
        }
        eprintln!(
            "{name}: wrote {} water layers, near detail {rebound}, solid cutouts {solid}",
            back.water.len()
        );
    }
    std::fs::write(out.join("water.tsv"), report).map_err(|e| e.to_string())
}

#[cfg(test)]
mod flat_tests {
    use super::*;

    #[test]
    fn broad_swells_pass_and_falls_and_clouds_do_not() {
        let b = |w: f32, d: f32| engine::mesh::Bounds {
            min: [0.; 3],
            max: [w, 0., d],
        };
        // 27M's flat tolerance for small pools.
        assert_eq!(flat_limit(&b(4., 4.)), water_look::FLAT_TOLERANCE);
        // Ru'Lude's sea: 1.1 m over 1.7 km passes; 2 m is the cap.
        assert!(flat_limit(&b(1746., 1749.)) >= 1.12);
        assert_eq!(flat_limit(&b(5000., 5000.)), 2.0);
        // Quicksand's 2.1 m over 20 m and a waterfall's 100 m stay out.
        assert!(flat_limit(&b(20., 20.)) < 2.09);
        assert!(flat_limit(&b(28., 22.)) < 99.);
    }

    /// re923: `--fishing` reads the water folders below the zone prefix.
    #[test]
    fn fishing_takes_water_folders_and_leaves_lights_and_markers() {
        for water in [
            "f_ki/effe/umi1/uma3",
            "f_ro/effe/kawa/ka08",
            "f_or/effe/ike1/ike2",
            "f_la/effe/izum/iza1",
            "f_ka/effe/ike_/ikz2",
            "t_sa/effe/wate/w001",
        ] {
            assert!(water_folder(water), "{water}");
        }
        for other in [
            "f_ro/mode/hato/hat2",
            "f_ro/mode/ligh/g_li/gl13",
            "f_la/mode/entr/t001",
            "f_la/effe/niji/nij3",
            // The zone prefix itself is not read: a zone named like water.
            "umi_/effe/ligh/l001",
        ] {
            assert!(!water_folder(other), "{other}");
        }
    }

    /// re923: a refused look keeps its water as a transparent, valid layer.
    #[test]
    fn a_fishing_only_layer_is_transparent_and_valid() {
        let mut mesh = engine::mesh::MeshData::new();
        let mut surface = engine::surface::MeshSurface {
            repeat: false,
            vertices: Vec::new(),
            images: vec![engine::surface::RgbaImage {
                width: 1,
                height: 1,
                pixels: vec![40, 80, 120, 255],
            }],
        };
        for p in [[0., 0., 0.], [0., 0., 4.], [4., 0., 0.]] {
            mesh.indices.push(mesh.vertices.len() as u32);
            mesh.vertices
                .push(engine::mesh::MeshVertex::new(p, [0., 1., 0.], [1.; 3]));
            surface.vertices.push(engine::surface::SurfaceVertex {
                uv: [0.; 2],
                layer: 0,
                alpha_cutoff: 0.25,
                alpha_mode: engine::surface::AlphaMode::OPAQUE,
                opacity: 1.,
            });
        }
        let layer = fishing_only((mesh.clone(), surface, vec![1.; 3])).unwrap();
        assert_eq!(layer.tint, [1., 1., 1., 0.]);
        assert_eq!(layer.uv_per_tick, [0.; 2]);
        assert_eq!(layer.mesh, mesh, "the water's geometry is kept");
        assert!(layer.validate().is_ok());
    }

    /// re924: a stored layer (surface vertex opacity at its default) is the
    /// same layer as its freshly baked form; other fields still tell apart.
    #[test]
    fn a_stored_layer_matches_its_baked_form() {
        let mut mesh = engine::mesh::MeshData::new();
        let mut surface = engine::surface::MeshSurface {
            repeat: false,
            vertices: Vec::new(),
            images: vec![engine::surface::RgbaImage {
                width: 1,
                height: 1,
                pixels: vec![40, 80, 120, 255],
            }],
        };
        for p in [[0., 0., 0.], [0., 0., 4.], [4., 0., 0.]] {
            mesh.indices.push(mesh.vertices.len() as u32);
            mesh.vertices
                .push(engine::mesh::MeshVertex::new(p, [0., 1., 0.], [1.; 3]));
            surface.vertices.push(engine::surface::SurfaceVertex {
                uv: [0.; 2],
                layer: 0,
                alpha_cutoff: 0.,
                alpha_mode: engine::surface::AlphaMode::OPAQUE,
                opacity: 0.5,
            });
        }
        let baked = fishing_only((mesh, surface, vec![1.; 3])).unwrap();
        let mut stored = baked.clone();
        for v in &mut stored.surface.vertices {
            v.opacity = 1.;
        }
        assert_ne!(stored, baked);
        assert!(same_stored_layer(&stored, &baked));
        let mut other = stored.clone();
        other.surface.vertices[0].uv = [1., 0.];
        assert!(!same_stored_layer(&other, &baked));
        let mut tinted = stored.clone();
        tinted.tint[0] = 0.5;
        assert!(!same_stored_layer(&tinted, &baked));
    }

    /// re923: a fishing surface lies at most 12 m under a walkable floor
    /// (cast from a quay) or up to 40 m over one (a sea over its bed).
    #[test]
    fn fishing_reach_spans_quays_and_sea_beds() {
        assert!(fishing_reach(-3.96, -9.55), "Valkurm's sea over its bed");
        assert!(fishing_reach(-3.66, -4.0), "wading");
        assert!(fishing_reach(0., 11.5), "Lower Jeuno's sea under its quay");
        assert!(!fishing_reach(0., 12.5), "too far below");
        assert!(!fishing_reach(41., 0.), "a cloud layer");
    }
}
