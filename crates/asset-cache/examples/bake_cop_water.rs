//! Checkpoint 27M: opt-in water bake for three Chains of Promathia zones
//! (Lufaise Meadows, Misareaux Coast, Bibiki Bay) into a NEW private bundle.
//!
//! The owned zone DATs place their water with type-5 effect programs, as the
//! verified Pashhow/East Altepa ponds do (`add_water`). Each zone's program
//! selection below is explicit and fixed; nothing is discovered at bake time.
//! Own presentation policies, not retail execution:
//! - colour bytes /128; blend word 0x44 = Alpha, 0x48 = Additive, any other
//!   word rejects; a missing word rejects unless the pick names an own blend
//!   (only the Lufaise pond);
//! - an alpha curve (0x2d, any flag form with a resolvable name) is sampled
//!   at its peak value (the steady plateau of the fade-in/hold/fade-out
//!   envelope); without a curve the colour byte is used;
//! - where all three RGB parameter curves (0x60-0x62) exist, they replace the
//!   constant RGB, sampled at the fixed coordinate 0.5 and used directly as
//!   channel multipliers; a partial set rejects;
//! - UV increments (0x0227/0x0228, absent = 0) per 60 Hz simulation tick;
//! - always active, world anchored, scene lit/fogged; the 0x63 parameter
//!   curve, lifecycle, spin/drift and emission are not executed.
//!
//! Water is visual only: terrain (collision), visuals, sky and every other
//! bundle field are carried unchanged and re-checked after writing.
//! `--stage` builds a NEW cop-working stage from its predecessor with only the
//! staged zones' bundles replaced by checked candidates.
//!
//! `--gs` (checkpoint 27T, candidate r2) changes one rule, still an own
//! hypothesis rather than retail execution: texture alpha is on the PS2 GS
//! 0x80 = 1.0 scale, like vertex and constant colour (Sony "GS User's
//! Manual", TEX0 TFX MODULATE `Av = At*Af >> 7`), so it is doubled,
//! saturating, as in 27Q's Paradox re-bake. Every owned water texture here
//! centres on alpha 0x80; untextured layers (a white 0xff image) are
//! unchanged. Reading the 0x021e word as the GS ALPHA register
//! (`(A-B)*C>>7 + D`) gives 0x44 = alpha and 0x48 = additive, which 27M
//! already used, so no blend changes. Two other readings were tried and
//! rejected after captures (27T notes): leaving the RGB curves unapplied, as
//! the verified East Altepa water does, turns the Lufaise pond milky white;
//! the alpha-curve peak stays, since for the rising curves `add_water`
//! samples at coordinate 1 the peak is that sample, and these envelopes fade
//! back to 0 by coordinate 1.
//! `--stage-gs` builds a NEW stage from the 27M-era predecessor (cop-working
//! r20) whose water was baked with the 27M rules.
use engine::water::{WaterBlend, WaterLayer};
use formats::effect::Archive;
use std::path::Path;

#[allow(dead_code)]
#[path = "support/effect_bake.rs"]
mod effect_bake;

#[allow(dead_code)]
#[path = "support/water_look.rs"]
mod water_look;
use water_look::*;

/// Presentation rules. `M27` reproduces the 27M bundles (cop-working-r15 to
/// r20) byte for byte; `Gs` adds the 27T texture-alpha reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Policy {
    M27,
    Gs,
}

#[derive(Debug, Clone, Copy)]
enum Geometry {
    /// MMB model bound through an explicit lookup policy.
    Model(effect_bake::ModelBinding),
    /// Explicit type-31 record and group (Bibiki Bay's sea).
    Triangles { record: usize, group: usize },
}

#[derive(Debug, Clone, Copy)]
struct Pick {
    offset: usize,
    geometry: Geometry,
    /// Explicit own blend for a program that carries no 0x021e word. A
    /// program that does carry one always uses (or rejects on) its own word.
    blend_if_absent: Option<WaterBlend>,
    /// Short evidence label (program tag / model) for logs and docs.
    label: &'static str,
}

const fn with(
    offset: usize,
    binding: effect_bake::ModelBinding,
    blend_if_absent: Option<WaterBlend>,
    label: &'static str,
) -> Pick {
    Pick {
        offset,
        geometry: Geometry::Model(binding),
        blend_if_absent,
        label,
    }
}

const fn model(offset: usize, label: &'static str) -> Pick {
    with(
        offset,
        effect_bake::ModelBinding::UniquePaddedName,
        None,
        label,
    )
}

const fn nearest(offset: usize, label: &'static str) -> Pick {
    with(
        offset,
        effect_bake::ModelBinding::NearestAncestorRecord,
        None,
        label,
    )
}

struct Zone {
    name: &'static str,
    /// Bundle file name in the cop-working stage.
    bundle: &'static str,
    dat: &'static str,
    picks: &'static [Pick],
}

const ZONES: &[Zone] = &[
    Zone {
        name: "lufaise",
        bundle: "lufaise.bin",
        dat: "ROM3/0/23.DAT",
        picks: &[
            // f_ta/effe/umi2 kawm: opaque green-tinted lake body (y -24.1).
            nearest(0xbe6a60, "umi2/kawm kwum lake body"),
            // f_ta/effe/kawa kwa0-kwa8: translucent scrolling lake/river surface (y -24).
            model(0xbf1580, "kawa/kwa8"),
            model(0xbf16e0, "kawa/kwa7"),
            model(0xbf1840, "kawa/kwa6"),
            model(0xbf19a0, "kawa/kwa5"),
            model(0xbf1b00, "kawa/kwa4"),
            model(0xbf1c60, "kawa/kwa3"),
            model(0xbf1dc0, "kawa/kwa2"),
            model(0xbf1f20, "kawa/kwa1"),
            model(0xbf2080, "kawa/kwa0"),
            // f_ta/effe/umi2 g000/g001: southern sea surfaces (y -33.2).
            model(0xbe6110, "umi2/g000 umi2 sea"),
            model(0xbe5d50, "umi2/g001 umi3 sea"),
            // f_ta/effe/nami umi0/g002: eastern sea, dark body under a light surface (y -31.9/-31.7).
            model(0xbee9d0, "nami/umi0 umi1 east sea body"),
            model(0xbeeb30, "nami/g002 umi1 east sea surface"),
            // f_ta/weat/suny/isny ikmz: the central pond's untextured surface (y -1.2),
            // fine-weather group; its model is group-local, and it has no blend word.
            with(
                0xa59b00,
                effect_bake::ModelBinding::GroupLocalRecord,
                Some(WaterBlend::Alpha),
                "weat/suny/isny/ikmz iksu pond",
            ),
            // f_ta/effe/ike ikbr: the pond's northern iked surface (y -2.7).
            model(0xbf7e80, "ike/ikbr iked pond north"),
        ],
    },
    Zone {
        name: "misareaux",
        bundle: "misareaux.bin",
        dat: "ROM3/0/24.DAT",
        picks: &[
            // f_ta/effe/umi2 g000: uen1 dark opaque sea body (y -36).
            model(0xcc0230, "umi2/g000 uen1 sea body"),
            // f_ta/effe/umi1 g000/g001: bay surfaces (y -33.2).
            model(0xcb7210, "umi1/g000 umi0 bay"),
            model(0xcb75c0, "umi1/g001 umi3 bay"),
            // f_ta/effe/kawa g000-g007: additive river ripples (y 16).
            model(0xcb4180, "kawa/g000 kw01"),
            model(0xcb4010, "kawa/g001 kw02"),
            model(0xcb3ea0, "kawa/g002 kw03"),
            model(0xcb3d30, "kawa/g003 kw04"),
            model(0xcb3bc0, "kawa/g004 kw05"),
            model(0xcb3a50, "kawa/g005 kw06"),
            model(0xcb38e0, "kawa/g006 kw07"),
            model(0xcb3770, "kawa/g007 kw08"),
        ],
    },
    Zone {
        name: "bibiki",
        bundle: "bibiki-bay.bin",
        dat: "ROM3/0/3.DAT",
        picks: &[
            // f_pa/effe/umi1 umi1: the sea, a type-31 mesh (y 0).
            Pick {
                offset: 0xb03fd0,
                geometry: Geometry::Triangles {
                    record: 0xaa15e0,
                    group: 0,
                },
                blend_if_absent: None,
                label: "umi1/umi1 type31 sea",
            },
            // Not selected: f_pa/effe/umi2 g002-g005 (huw1-4 round Purgonorgo
            // Isle) bake flat but use the shine texture shn1 and draw as faint
            // glints only; they are no sea body.
        ],
    },
];

struct Sources {
    bytes: Vec<u8>,
    literal: Vec<u8>,
    encoded: Vec<u8>,
}

fn bake_layer(
    sources: &Sources,
    archive: &Archive<'_>,
    pick: Pick,
    policy: Policy,
) -> Result<WaterLayer, String> {
    let program = archive
        .programs
        .iter()
        .find(|p| p.offset == pick.offset)
        .ok_or("selected program offset not found")?;
    let look = look(archive, program, pick.blend_if_absent)?;
    let (mesh, mut surface, opacity) = match pick.geometry {
        Geometry::Model(binding) => effect_bake::geometry(
            &sources.bytes,
            &sources.literal,
            &sources.encoded,
            archive,
            program,
            DIVISOR,
            binding,
        )?,
        Geometry::Triangles { record, group } => {
            let bake = effect_bake::placed_triangle_geometry(
                &sources.bytes,
                archive,
                program,
                effect_bake::PlacedTriangleSelection {
                    record,
                    group,
                    divisor: DIVISOR,
                },
            )?;
            (bake.mesh, bake.surface, bake.opacity)
        }
    };
    let bounds = mesh.bounds().ok_or("empty water geometry")?;
    let extent = bounds.max[1] - bounds.min[1];
    if extent > FLAT_TOLERANCE {
        return Err(format!(
            "selected water is not a flat placed surface (vertical extent {extent})"
        ));
    }
    if policy == Policy::Gs {
        gs_texture_alpha(&mut surface);
    }
    let layer = WaterLayer {
        mesh,
        surface,
        opacity,
        tint: look.tint,
        uv_per_tick: look.uv_per_tick,
        blend: look.blend,
    };
    layer.validate()?;
    let mean = layer.opacity.iter().sum::<f32>() / layer.opacity.len() as f32;
    let peak = layer.opacity.iter().copied().fold(0., f32::max);
    let downward = layer
        .mesh
        .vertices
        .iter()
        .filter(|v| v.normal[1] < 0.)
        .count();
    let color: [f32; 3] = std::array::from_fn(|c| {
        layer.mesh.vertices.iter().map(|v| v.color[c]).sum::<f32>()
            / layer.mesh.vertices.len() as f32
    });
    println!("OWN water {} program={:#x} vertices={} images={} bounds={bounds:?} vertical_extent={extent} vertex_opacity_mean={mean} vertex_opacity_max={peak} vertex_color_mean={color:?} downward_normals={downward} material_word={:x?} blend={:?} curve_peak={:?} rgb_curves={} tint={:?} UV/tick={:?} unapplied_0x63_curves={} policy={policy:?}; always active, world anchored, visual only",pick.label,pick.offset,layer.mesh.vertices.len(),layer.surface.images.len(),look.material_word,look.blend,look.curve_peak,look.rgb_curves,look.tint,look.uv_per_tick,look.unapplied_parameter_curves);
    Ok(layer)
}

fn zone(name: &str) -> Result<&'static Zone, String> {
    ZONES
        .iter()
        .find(|z| z.name == name)
        .ok_or_else(|| format!("unknown zone {name}; select lufaise, misareaux or bibiki"))
}

fn owned_sources(root: &Path, zone: &Zone) -> Result<Sources, String> {
    let read = |relative: &str| {
        let path = root
            .join(relative)
            .canonicalize()
            .map_err(|e| e.to_string())?;
        if !path.starts_with(root) {
            return Err("water source must be inside owned root".to_string());
        }
        std::fs::read(path).map_err(|e| e.to_string())
    };
    Ok(Sources {
        bytes: read(zone.dat)?,
        literal: read("ROM/0/75.DAT")?,
        encoded: read("ROM/0/126.DAT")?,
    })
}

fn bake_layers(sources: &Sources, zone: &Zone, policy: Policy) -> Result<Vec<WaterLayer>, String> {
    if zone.picks.is_empty() || zone.picks.len() > engine::water::MAX_LAYERS {
        return Err("select 1..256 programs".into());
    }
    // The whole archive, so flagged curve forms resolve like plain ones.
    let archive = Archive::parse(&sources.bytes).map_err(|e| e.to_string())?;
    zone.picks
        .iter()
        .map(|p| bake_layer(sources, &archive, *p, policy))
        .collect()
}

/// Water attaches only to the source's own world and only where none exists.
fn check_attach(bundle_zone: u64, existing_layers: usize, identity: u64) -> Result<(), String> {
    if bundle_zone != identity {
        return Err("water source does not match cached world identity".into());
    }
    if existing_layers != 0 {
        return Err("input bundle already contains water".into());
    }
    Ok(())
}

const CATALOG: &str = "world-cop.areas";

/// One water stage: which zones are replaced, under which rules, and what
/// water the predecessor's bundle may already carry.
struct StagePlan {
    staged: &'static [&'static str],
    areas: usize,
    policy: Policy,
    /// `None`: the predecessor carries no water. `Some(p)`: it carries either
    /// no water or exactly the `p` bake of the same programs (re-checked with
    /// FFXI_DATA_DIR).
    predecessor_water: Option<Policy>,
    note: &'static str,
    /// Note body; `{base}` is replaced by the predecessor path.
    note_text: &'static str,
}

/// 27M (r14 -> r15). Bibiki Bay bakes for review only: its one sea program
/// covers the mainland's east coast as a faint film with a hard seam, and
/// Purgonorgo Isle's sheets are shine glints, so its bundle stays the
/// predecessor's (27M decision, see the checkpoint notes).
const M27_STAGE: StagePlan = StagePlan {
    staged: &["lufaise", "misareaux"],
    areas: 126,
    policy: Policy::M27,
    predecessor_water: None,
    note: "COP-WATER-STAGING.txt",
    note_text: "Private Chains of Promathia water stage (checkpoint 27M), not a published release.\nPredecessor stage: {base}\nEvery predecessor file is carried byte for byte (bundles, models and caches by hard link) except two bundles; catalog rows that pointed into the predecessor are re-pointed here and are otherwise verbatim.\nReplaced: lufaise.bin and misareaux.bin by the predecessor bundles plus own water layers baked by bake_cop_water from owned type-5 effect programs (ROM3/0/23, ROM3/0/24); world identity, collision, visuals, sky and world effects are unchanged and were re-checked. Water is visual only.\nNot replaced: bibiki-bay.bin (its baked candidate draws only a faint film with a hard seam on the mainland's east coast; Purgonorgo Isle stays undrawn). No profiles were opened.\n",
};

/// 27T (r20 -> r21): Lufaise's programs under the GS rule. Misareaux's GS
/// bake was not clearly better (its western sea turns opaque black with a
/// visible tile grid) and Bibiki Bay has no owned sea body for Purgonorgo
/// Isle, so both stay the predecessor's (cop-water-candidate-r2).
const GS_STAGE: StagePlan = StagePlan {
    staged: &["lufaise"],
    areas: 127,
    policy: Policy::Gs,
    predecessor_water: Some(Policy::M27),
    note: "COP-WATER-GS-STAGING.txt",
    note_text: "Private Chains of Promathia water recalibration stage (checkpoint 27T), not a published release.\nPredecessor stage: {base}\nEvery predecessor file is carried byte for byte (bundles, models and caches by hard link) except one bundle; catalog rows that pointed into the predecessor are re-pointed here and are otherwise verbatim. COP-WATER-STAGING.txt (27M) is carried unchanged.\nReplaced: lufaise.bin, whose 16 27M water layers are re-baked by bake_cop_water --gs from the same owned programs (texture alpha on the GS 0x80 = 1.0 scale). World identity, collision, visuals, sky and world effects are unchanged and were re-checked; layer count, geometry, tint, opacity, UV and blend of every layer are unchanged. Water is visual only.\nNot replaced: misareaux.bin (its GS bake was not clearly better) and bibiki-bay.bin (no owned sea body covers Purgonorgo Isle; see cop-water-candidate-r2/IDENTIFICATION.md). No profiles were opened.\n",
};

fn canonical(path: &Path) -> Result<std::path::PathBuf, String> {
    path.canonicalize()
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// Re-point catalog rows from the predecessor directory to the new one;
/// every other byte is kept.
fn repoint(catalog: &str, from: &str, to: &str, areas: usize) -> Result<String, String> {
    let rows = catalog.lines().collect::<Vec<_>>();
    if rows.first() != Some(&"FFXI_AREAS_V1") || rows.len() != areas + 1 {
        return Err(format!(
            "expected the {areas}-area FFXI_AREAS_V1 catalog, found {} lines",
            rows.len()
        ));
    }
    let from = format!("{from}/");
    let to = format!("{to}/");
    let mut out = rows
        .iter()
        .map(|row| row.replace(&from, &to))
        .collect::<Vec<_>>()
        .join("\n");
    if catalog.ends_with('\n') {
        out.push('\n');
    }
    Ok(out)
}

/// The predecessor may carry only the water the plan allows.
fn check_predecessor_water(
    plan: &StagePlan,
    before: &[WaterLayer],
    picks: usize,
    rebaked: Option<&[WaterLayer]>,
) -> Result<(), String> {
    match (plan.predecessor_water, before.is_empty()) {
        (_, true) => Ok(()),
        (None, false) => Err("predecessor already carries water".into()),
        (Some(_), false) if before.len() != picks => {
            Err("predecessor water is not the selected programs".into())
        }
        (Some(_), false) if rebaked.is_some_and(|r| r != before) => {
            Err("predecessor water is not reproducible under its rules".into())
        }
        (Some(_), false) => Ok(()),
    }
}

/// `--stage`/`--stage-gs`: the predecessor stage carried byte for byte (hard
/// links), with only the staged bundles replaced by checked water candidates.
fn stage(
    plan: &StagePlan,
    base: &Path,
    candidates: &Path,
    out: &Path,
    root: Option<&Path>,
) -> Result<(), String> {
    let base = canonical(base)?;
    let candidates = canonical(candidates)?;
    if out.exists() {
        return Err("new stage directory already exists".into());
    }
    let parent = canonical(out.parent().ok_or("stage parent")?)?;
    let out = parent.join(out.file_name().ok_or("stage name")?);
    let base_text = base.to_str().ok_or("non-UTF-8 stage path")?;
    let out_text = out.to_str().ok_or("non-UTF-8 stage path")?;
    let catalog = std::fs::read_to_string(base.join(CATALOG)).map_err(|e| e.to_string())?;
    let repointed = repoint(&catalog, base_text, out_text, plan.areas)?;
    for zone in ZONES.iter().filter(|z| plan.staged.contains(&z.name)) {
        let before = asset_cache::bundle::ExplorationBundle::read(&base.join(zone.bundle))?;
        let after = asset_cache::bundle::ExplorationBundle::read(&candidates.join(zone.bundle))?;
        let sources = root.map(|r| owned_sources(r, zone)).transpose()?;
        let previous = match (&sources, plan.predecessor_water) {
            (Some(s), Some(policy)) if !before.water.is_empty() => {
                Some(bake_layers(s, zone, policy)?)
            }
            _ => None,
        };
        check_predecessor_water(plan, &before.water, zone.picks.len(), previous.as_deref())
            .map_err(|e| format!("{}: {e}", zone.name))?;
        if after.water.len() != zone.picks.len()
            || after.zone != before.zone
            || after.terrain != before.terrain
            || after.visual != before.visual
            || after.sky != before.sky
            || after.world_effects != before.world_effects
        {
            return Err(format!(
                "{} candidate is not the predecessor plus water",
                zone.name
            ));
        }
        if let Some(sources) = &sources {
            if bake_layers(sources, zone, plan.policy)? != after.water {
                return Err(format!("{} candidate water is not reproducible", zone.name));
            }
        }
        println!(
            "PASS {} candidate: zone={:016x} water_layers={} (predecessor {}) collision_triangles={} = predecessor {}",
            zone.name,
            after.zone,
            after.water.len(),
            before.water.len(),
            after.terrain.indices.len() / 3,
            before.terrain.indices.len() / 3
        );
    }
    std::fs::create_dir(&out).map_err(|e| e.to_string())?;
    let mut carried = 0;
    for entry in std::fs::read_dir(&base).map_err(|e| e.to_string())? {
        let p = entry.map_err(|e| e.to_string())?.path();
        let name = p
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("stage file name")?
            .to_owned();
        if name == CATALOG || name == plan.note {
            continue;
        }
        if p.is_dir() {
            std::fs::create_dir(out.join(&name)).map_err(|e| e.to_string())?;
            for f in std::fs::read_dir(&p).map_err(|e| e.to_string())? {
                let q = f.map_err(|e| e.to_string())?.path();
                if q.is_dir() {
                    return Err(format!("unexpected nested directory in {name}"));
                }
                std::fs::hard_link(&q, out.join(&name).join(q.file_name().ok_or("name")?))
                    .map_err(|e| e.to_string())?;
            }
        } else if let Some(zone) = ZONES
            .iter()
            .find(|z| z.bundle == name && plan.staged.contains(&z.name))
        {
            std::fs::hard_link(candidates.join(zone.bundle), out.join(&name))
                .map_err(|e| e.to_string())?;
            continue;
        } else if name.ends_with(".bin") {
            std::fs::hard_link(&p, out.join(&name)).map_err(|e| e.to_string())?;
        } else {
            std::fs::copy(&p, out.join(&name)).map_err(|e| e.to_string())?;
            if std::fs::read(&p).map_err(|e| e.to_string())?
                != std::fs::read(out.join(&name)).map_err(|e| e.to_string())?
            {
                return Err(format!("carried {name} differs"));
            }
        }
        carried += 1;
    }
    std::fs::write(out.join(CATALOG), &repointed).map_err(|e| e.to_string())?;
    std::fs::write(
        out.join(plan.note),
        plan.note_text.replace("{base}", base_text),
    )
    .map_err(|e| e.to_string())?;
    println!(
        "PASS water stage {} ({:?}): {} catalog rows re-pointed, {carried} carried entries, {} bundles replaced. No profile changes.",
        out.display(),
        plan.policy,
        plan.areas,
        plan.staged.len()
    );
    Ok(())
}

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1).collect::<Vec<_>>();
    let plan = match args.first().map(String::as_str) {
        Some("--stage") => Some(&M27_STAGE),
        Some("--stage-gs") => Some(&GS_STAGE),
        _ => None,
    };
    if let Some(plan) = plan {
        if args.len() != 4 {
            return Err("bake_cop_water --stage|--stage-gs <predecessor stage> <candidate dir> <NEW stage dir> (FFXI_DATA_DIR optional: re-bake check)".into());
        }
        let root = std::env::var_os("FFXI_DATA_DIR")
            .map(|r| canonical(Path::new(&r)))
            .transpose()?;
        return stage(
            plan,
            Path::new(&args[1]),
            Path::new(&args[2]),
            Path::new(&args[3]),
            root.as_deref(),
        );
    }
    let policy = if args.first().is_some_and(|a| a == "--gs") {
        args.remove(0);
        Policy::Gs
    } else {
        Policy::M27
    };
    if args.len() != 3 {
        return Err(
            "bake_cop_water [--gs] <lufaise|misareaux|bibiki> <input bundle> <NEW output bundle>; FFXI_DATA_DIR required"
                .into(),
        );
    }
    let zone = zone(&args[0])?;
    let output = Path::new(&args[2]);
    if output.exists() {
        return Err("output bundle already exists".into());
    }
    let root = std::path::PathBuf::from(
        std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?,
    )
    .canonicalize()
    .map_err(|e| e.to_string())?;
    let sources = owned_sources(&root, zone)?;
    let mut bundle = asset_cache::bundle::ExplorationBundle::read(Path::new(&args[1]))?;
    check_attach(
        bundle.zone,
        bundle.water.len(),
        effect_bake::zone_key(Path::new(zone.dat), &sources.bytes),
    )?;
    bundle.water = bake_layers(&sources, zone, policy)?;
    bundle.write(output)?;
    // Compare against an independent re-read of the input, not the moved copy.
    let before = asset_cache::bundle::ExplorationBundle::read(Path::new(&args[1]))?;
    let loaded = asset_cache::bundle::ExplorationBundle::read(output)?;
    if loaded.zone != before.zone
        || loaded.terrain != before.terrain
        || loaded.visual != before.visual
        || loaded.sky != before.sky
        || loaded.world_effects != before.world_effects
        // The new layers in their encoded form: a water surface's per-vertex
        // `opacity` is not stored (see add_sky), so a read-back layer has the
        // default there and a struct comparison failed after a correct write.
        || loaded.water.len() != bundle.water.len()
        || loaded.encode()? != bundle.encode()?
    {
        return Err("water bake changed cached world/terrain/sky/effects or lost water".into());
    }
    println!(
        "PASS {} water ({policy:?}): zone={:016x} layers={} water_vertices={} collision_triangles={} (unchanged) visual_triangles={} (unchanged); runtime needs no owned DAT",
        zone.name,
        loaded.zone,
        loaded.water.len(),
        loaded.water.iter().map(|w| w.mesh.vertices.len()).sum::<usize>(),
        loaded.terrain.indices.len() / 3,
        loaded.visual.as_ref().map_or(0, |(m, _)| m.indices.len() / 3),
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zone_tables_are_explicit_distinct_and_bounded() {
        for zone in ZONES {
            assert!(!zone.picks.is_empty() && zone.picks.len() <= engine::water::MAX_LAYERS);
            let offsets = zone
                .picks
                .iter()
                .map(|p| p.offset)
                .collect::<std::collections::HashSet<_>>();
            assert_eq!(offsets.len(), zone.picks.len(), "{}", zone.name);
        }
        assert!(zone("lufaise").is_ok() && zone("bibiki").is_ok());
        assert!(zone("pashhow").is_err());
    }

    #[test]
    fn curve_sampling_interpolates_and_clamps() {
        let p = |coordinate, value| formats::effect::CurvePoint { coordinate, value };
        let points = [p(0., 0.4), p(0.25, 0.), p(0.75, 0.2), p(1., 0.4)];
        assert_eq!(sample(&points, 0.), 0.4);
        assert!((sample(&points, 0.5) - 0.1).abs() < 1e-6);
        assert_eq!(sample(&points, 1.), 0.4);
        assert_eq!(sample(&[p(0.2, 0.3)], 0.5), 0.3);
        assert_eq!(sample(&[p(0.5, 0.1), p(0.5, 0.9)], 0.5), 0.9);
    }

    #[test]
    fn catalog_repointing_touches_only_predecessor_paths() {
        for areas in [M27_STAGE.areas, GS_STAGE.areas] {
            let mut rows = vec!["FFXI_AREAS_V1".to_string()];
            rows.extend((0..areas - 1).map(|i| format!("Area {i}\t/x/other/a{i}.bin\t-")));
            rows.push("Lufaise Meadows\t/x/r14/lufaise.bin\t/x/r14/lufaise.area\t/x/r14b/k".into());
            let catalog = rows.join("\n") + "\n";
            let out = repoint(&catalog, "/x/r14", "/x/r15", areas).unwrap();
            assert!(out.ends_with(
                "Lufaise Meadows\t/x/r15/lufaise.bin\t/x/r15/lufaise.area\t/x/r14b/k\n"
            ));
            assert_eq!(out.lines().count(), areas + 1);
            assert_eq!(out.lines().nth(1), catalog.lines().nth(1));
            assert!(repoint(&catalog, "/x/r14", "/x/r15", areas + 1).is_err());
            assert!(repoint("one row\n", "/x/r14", "/x/r15", areas).is_err());
            assert!(repoint(
                &catalog.replacen("FFXI_AREAS_V1", "OTHER", 1),
                "/x/r14",
                "/x/r15",
                areas
            )
            .is_err());
        }
    }

    #[test]
    fn stage_plans_are_closed() {
        assert_eq!(M27_STAGE.policy, Policy::M27);
        assert_eq!(M27_STAGE.predecessor_water, None);
        assert_eq!(GS_STAGE.policy, Policy::Gs);
        assert_eq!(GS_STAGE.predecessor_water, Some(Policy::M27));
        assert_ne!(M27_STAGE.note, GS_STAGE.note);
        for plan in [&M27_STAGE, &GS_STAGE] {
            assert!(plan.staged.iter().all(|z| zone(z).is_ok()));
            assert!(plan.note_text.contains("{base}"));
        }
    }

    fn layer(alpha: u8) -> WaterLayer {
        let mut mesh = engine::mesh::MeshData::new();
        for p in [[0., 0., 0.], [1., 0., 0.], [0., 0., 1.]] {
            mesh.indices.push(mesh.vertices.len() as u32);
            mesh.vertices
                .push(engine::mesh::MeshVertex::new(p, [0., 1., 0.], [1.; 3]));
        }
        WaterLayer {
            mesh,
            surface: engine::surface::MeshSurface {
                repeat: true,
                vertices: Vec::new(),
                images: vec![engine::surface::RgbaImage {
                    width: 1,
                    height: 1,
                    pixels: vec![1, 2, 3, alpha],
                }],
            },
            opacity: vec![1.; 3],
            tint: [1.; 4],
            uv_per_tick: [0.; 2],
            blend: WaterBlend::Alpha,
        }
    }

    #[test]
    fn gs_texture_alpha_doubles_and_saturates_alpha_only() {
        for (before, after) in [(0, 0), (17, 34), (0x80, 0xff), (136, 255), (255, 255)] {
            let mut l = layer(before);
            gs_texture_alpha(&mut l.surface);
            assert_eq!(l.surface.images[0].pixels, [1, 2, 3, after]);
        }
    }

    #[test]
    fn predecessor_water_is_checked_against_the_plan() {
        let water = vec![layer(0x80)];
        let other = vec![layer(0x40)];
        assert!(check_predecessor_water(&M27_STAGE, &[], 1, None).is_ok());
        assert!(check_predecessor_water(&M27_STAGE, &water, 1, None).is_err());
        assert!(check_predecessor_water(&GS_STAGE, &[], 1, None).is_ok());
        assert!(check_predecessor_water(&GS_STAGE, &water, 1, None).is_ok());
        assert!(check_predecessor_water(&GS_STAGE, &water, 1, Some(&water)).is_ok());
        assert!(check_predecessor_water(&GS_STAGE, &water, 1, Some(&other)).is_err());
        assert!(check_predecessor_water(&GS_STAGE, &water, 2, None).is_err());
    }

    #[test]
    fn attach_refuses_foreign_identity_and_existing_water() {
        assert!(check_attach(7, 0, 7).is_ok());
        assert!(check_attach(7, 0, 8).is_err());
        assert!(check_attach(7, 1, 7).is_err());
    }

    /// Owned-data check, skipped without FFXI_DATA_DIR: every selected
    /// program bakes flat, visual-only water, and baking twice is identical.
    #[test]
    fn owned_selections_bake_flat_and_deterministic() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = Path::new(&root).canonicalize().unwrap();
        for zone in ZONES {
            let sources = owned_sources(&root, zone).unwrap();
            let m27 = bake_layers(&sources, zone, Policy::M27).unwrap();
            for policy in [Policy::M27, Policy::Gs] {
                let first = bake_layers(&sources, zone, policy).unwrap();
                let second = bake_layers(&sources, zone, policy).unwrap();
                assert_eq!(first, second, "{} bake is deterministic", zone.name);
                assert_eq!(first.len(), m27.len());
                for (layer, old) in first.iter().zip(&m27) {
                    let b = layer.mesh.bounds().unwrap();
                    assert!(b.max[1] - b.min[1] <= FLAT_TOLERANCE);
                    assert!(layer.tint[3] > 0., "{} layer is visible", zone.name);
                    // 27T changes only tint RGB and texture alpha.
                    assert_eq!(layer.mesh, old.mesh);
                    assert_eq!(layer.opacity, old.opacity);
                    assert_eq!(layer.blend, old.blend);
                    assert_eq!(layer.uv_per_tick, old.uv_per_tick);
                    assert_eq!(layer.tint, old.tint);
                    assert_eq!(layer.surface.vertices, old.surface.vertices);
                }
            }
        }
    }
}
