//! re786: the zone meshes' MMB vertex colours (baked shading) written into
//! catalog bundles.
//!
//! `bake_zone_colours <catalog .areas> --out <NEW dir> [--only <name>,...]
//! [--list]` or `bake_zone_colours <catalog .areas> --spawns` (each area's
//! spawn point, for probe walks).
//!
//! The client multiplies every zone vertex's packed D3DCOLOR into its lit
//! colour (the diffuse and ambient material, then the stage-0 MODULATE2X;
//! SPEC-weather-night-lighting-re734 §1.3–§2.4). Bundles baked before re786
//! carry a unit colour on every visual vertex. For each catalog bundle this
//! decodes the zone file named by the area's ordinal, matches the baked
//! visual corner for corner against the decode at the near level of detail
//! (re742) or the plain one (`zone::recolour_visual`), and writes the bundle
//! with the decode's colours (re867: and its blended overlay corners with
//! the decode's vertex alpha, a V15 bundle). Every other field is carried and re-checked:
//! zone identity, terrain, water layers, the visual's positions, normals,
//! surface vertices and images. A bundle whose visual matches no level is
//! reported and left alone. `--list` writes only the report.
use asset_cache::bundle::ExplorationBundle;
use std::{
    collections::{BTreeSet, HashSet},
    path::PathBuf,
};

#[allow(dead_code)]
#[path = "support/effect_bake.rs"]
mod effect_bake;

fn same_except_colour(a: &asset_cache::zone::Visual, b: &asset_cache::zone::Visual) -> bool {
    let corners = |v: &asset_cache::zone::Visual| {
        v.0.indices
            .iter()
            .map(|&i| {
                let (m, s) = (&v.0.vertices[i as usize], &v.1.vertices[i as usize]);
                // re867: the blended corners' opacity may change too.
                let s = engine::surface::SurfaceVertex { opacity: 1., ..*s };
                (m.position, m.normal, s)
            })
            .collect::<Vec<_>>()
    };
    a.1.images == b.1.images && a.1.repeat == b.1.repeat && corners(a) == corners(b)
}

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let (mut catalog, mut out, mut only, mut list) = (None, None, None::<BTreeSet<String>>, false);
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
            "--spawns" => {
                let catalog = PathBuf::from(args.next().ok_or("--spawns <catalog>")?);
                let dir = catalog.parent().unwrap().to_path_buf();
                let text = std::fs::read_to_string(&catalog).map_err(|e| e.to_string())?;
                for line in text.lines().skip(1) {
                    let cols: Vec<&str> = line.split('\t').collect();
                    if cols.len() > 2 && cols[2] != "-" {
                        let area = asset_cache::area::read(&dir.join(cols[2]))?;
                        println!("{}\t{:?}", cols[0], area.spawn().map(|v| v.to_array()));
                    }
                }
                return Ok(());
            }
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
    let literal = std::fs::read(root.join("ROM/0/75.DAT")).map_err(|e| e.to_string())?;
    let encoded = std::fs::read(root.join("ROM/0/126.DAT")).map_err(|e| e.to_string())?;
    let mut done = HashSet::new();
    let mut report = String::from(
        "area\tbundle\tordinal\tlevel\tcorners\tvertices_before\tvertices_after\tshaded\tshaded_pct\tmean_r\tmean_g\tmean_b\tnormals_differ\tfeathered\tskipped\tresult\n",
    );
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
        let ordinal = asset_cache::area::read(&dir.join(cols[2]))?
            .binding()
            .area_ordinal;
        let mut bundle = ExplorationBundle::read(&source)?;
        let r = tables
            .resolve(100 + usize::from(ordinal))
            .ok_or("zone file")?;
        let dat = formats::ftable::FileTables::path_for(&root, &r);
        let bytes = std::fs::read(&dat).map_err(|e| e.to_string())?;
        let row = |level: &str, c: Option<&asset_cache::zone::Recolour>, result: &str| {
            match c {
                Some(c) => format!(
                    "{}\t{name}\t{ordinal}\t{level}\t{}\t{}\t{}\t{}\t{:.2}\t{:.4}\t{:.4}\t{:.4}\t{}\t{}\t{}\t{result}\n",
                    cols[0],
                    c.corners,
                    c.vertices.0,
                    c.vertices.1,
                    c.shaded,
                    100. * c.shaded as f64 / c.corners.max(1) as f64,
                    c.mean[0],
                    c.mean[1],
                    c.mean[2],
                    c.normals_differ,
                    c.feathered,
                    c.skipped
                ),
                None => format!(
                    "{}\t{name}\t{ordinal}\t{level}\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-\t-\t{result}\n",
                    cols[0]
                ),
            }
        };
        if effect_bake::zone_key(&dat, &bytes) != bundle.zone {
            eprintln!("{name}: zone file identity differs from the bundle; skipped");
            report.push_str(&row("-", None, "identity differs"));
            continue;
        }
        let Some(baked) = bundle.visual.take() else {
            report.push_str(&row("-", None, "no visual"));
            continue;
        };
        let (visual, c) =
            match asset_cache::zone::recolour_visual(&bytes, &literal, &encoded, &baked) {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("{name}: {e}; left alone");
                    report.push_str(&row("-", None, &e));
                    continue;
                }
            };
        if visual.0.vertices.len() > asset_cache::bundle::MAX_VISUAL_VERTICES {
            eprintln!("{name}: coloured visual exceeds the vertex bound; left alone");
            report.push_str(&row(c.level, Some(&c), "over the vertex bound"));
            continue;
        }
        if visual == baked {
            report.push_str(&row(c.level, Some(&c), "unchanged"));
            continue;
        }
        if !same_except_colour(&visual, &baked) {
            return Err(format!("{name}: recolour changed more than colours"));
        }
        eprintln!(
            "{name}: {} level, {} of {} corners shaded, mean {:?}, {} feathered",
            c.level, c.shaded, c.corners, c.mean, c.feathered
        );
        if list {
            report.push_str(&row(c.level, Some(&c), "listed"));
            continue;
        }
        let (zone, terrain, water) = (bundle.zone, bundle.terrain.clone(), bundle.water.clone());
        bundle.visual = Some(visual.clone());
        let path = out.join(&name);
        bundle.write(&path)?;
        let back = ExplorationBundle::read(&path)?;
        if back.zone != zone
            || back.terrain != terrain
            || back.water != water
            || back.visual.as_ref() != Some(&visual)
        {
            return Err(format!("{name}: carried fields changed"));
        }
        report.push_str(&row(c.level, Some(&c), "written"));
    }
    std::fs::write(out.join("colours.tsv"), report).map_err(|e| e.to_string())
}
