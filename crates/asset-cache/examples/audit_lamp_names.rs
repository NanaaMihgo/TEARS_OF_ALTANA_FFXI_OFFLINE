//! re901: the evidence for the reviewed lamp table
//! (`crates/asset-cache/src/zone_lights/lamps.tsv`). For every zone of the
//! owned install, every placement name that the lamp table lists, that holds
//! a lamp-like word or romaji ([`LOOK`]), or whose placements mostly keep an
//! owned light close by, with per name: placements and zones, its model
//! size, textures and blend, how many placements keep an owned light within
//! 3 units, hold a zone effect generator inside their box or sit within 2
//! units of another such name (a part), the median owned light near them,
//! and the ENGINE lights the current table gives it.
//!
//! `FFXI_DATA_DIR=<install> audit_lamp_names NEW_OUTPUT_DIR`
//! writes `names.tsv` (one row per name) and `zones.tsv` (name, zone,
//! placements, ENGINE lights). Names are identifiers only.
use asset_cache::zone_lights::{self, engine};
use glam::Vec3;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

/// Words (English and romaji) that make a name worth a look (re901 added
/// the romaji the first pass found: `ramp`/`rmp` lamp, `rantan`/`lanp`
/// lantern, `tochi` torch, `takibi` bonfire, `syouku`/`shokdai`
/// candlestick).
const LOOK: [&str; 42] = [
    "light", "lamp", "lant", "torch", "taima", "fire", "flame", "candle", "cand", "syoku", "shoku",
    "lump", "akari", "tou", "turo", "toro", "kagari", "brazier", "hono", "hi_", "glow", "lumi",
    "shine", "chand", "sconce", "crystal", "kuri", "rou", "lmp", "lit", "moe", "hibachi",
    "bonfire", "fuse", "ramp", "rmp", "rantan", "lanp", "tochi", "takibi", "syouku", "shokdai",
];

#[derive(Default)]
struct Model {
    extent: f32,
    textures: BTreeSet<String>,
    blended: bool,
    bright: f32,
}

#[derive(Default)]
struct Name {
    placements: usize,
    zones: BTreeMap<u16, (usize, usize)>,
    sizes: Vec<f32>,
    textures: BTreeSet<String>,
    blended: bool,
    bright: f32,
    with_owned: usize,
    with_effect: usize,
    effect_inside: usize,
    /// Placements with another lamp-worded name's placement within 2 units.
    with_part: usize,
    /// The nearest owned light's (r, g, b, range, strength) per lit placement.
    owned: Vec<[f32; 5]>,
    effect_kinds: BTreeSet<u8>,
    engine: usize,
    no_bounds: usize,
}

fn label(id: &[u8; 16]) -> String {
    let end = id
        .iter()
        .position(|b| *b == 0 || *b == b' ')
        .unwrap_or(id.len());
    String::from_utf8_lossy(&id[..end]).into_owned()
}

/// A texture reference: all 16 bytes (they pad inside with spaces).
fn texture(id: &[u8; 16]) -> String {
    String::from_utf8_lossy(id)
        .split([' ', '\0'])
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn models(
    bytes: &[u8],
    decoder: &formats::mmb_encoded::Decoder,
) -> Result<BTreeMap<[u8; 16], Model>, String> {
    let records = formats::rom::walk_chunks(bytes).map_err(|e| e.to_string())?;
    let encoded = !formats::mmb::encoded_records(bytes, &records)
        .map_err(|e| e.to_string())?
        .is_empty();
    let list = if encoded {
        decoder.collect(bytes, &records)
    } else {
        formats::mmb::collect_from_container(bytes, &records)
    }
    .map_err(|e| e.to_string())?;
    let mut out = BTreeMap::new();
    for (_, _, geometry) in &list {
        let mut m = Model::default();
        let mut lo = Vec3::splat(f32::MAX);
        let mut hi = Vec3::splat(f32::MIN);
        let (mut sum, mut n) = (0f32, 0usize);
        for model in geometry.pieces.iter().flat_map(|p| &p.models) {
            m.textures.insert(texture(&model.texture_name));
            m.blended |= model.blend & 0x8000 != 0;
            for v in &model.vertices {
                lo = lo.min(Vec3::from(v.position));
                hi = hi.max(Vec3::from(v.position));
                let c = v.color;
                let rgb = [(c >> 16) & 0xff, (c >> 8) & 0xff, c & 0xff];
                sum += rgb.iter().copied().max().unwrap() as f32 / 128.;
                n += 1;
            }
        }
        if lo.x <= hi.x {
            m.extent = (hi - lo).max_element();
        }
        m.bright = if n > 0 { sum / n as f32 } else { 0. };
        out.insert(geometry.model_name, m);
    }
    Ok(out)
}

/// The per-field median of the paired owned lights, `-` when none.
fn owned_median(v: &[[f32; 5]]) -> String {
    if v.is_empty() {
        return "-".into();
    }
    let m: Vec<f32> = (0..5)
        .map(|i| {
            let mut x: Vec<f32> = v.iter().map(|r| r[i]).collect();
            x.sort_by(f32::total_cmp);
            x[x.len() / 2]
        })
        .collect();
    format!(
        "{:02x}{:02x}{:02x}/{}/{}",
        (m[0] * 128.).round() as u32,
        (m[1] * 128.).round() as u32,
        (m[2] * 128.).round() as u32,
        m[3],
        m[4]
    )
}

fn main() -> Result<(), String> {
    let out = std::env::args()
        .nth(1)
        .ok_or("audit_lamp_names NEW_OUTPUT_DIR")?;
    let out = Path::new(&out);
    if out.exists() {
        return Err(format!("{} exists", out.display()));
    }
    let root = std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR is not set")?;
    let root = Path::new(&root);
    let tables = formats::ftable::FileTables::open(root).map_err(|e| e.to_string())?;
    let literal = std::fs::read(root.join("ROM/0/75.DAT")).map_err(|e| e.to_string())?;
    let encoded = std::fs::read(root.join("ROM/0/126.DAT")).map_err(|e| e.to_string())?;
    let decoder = formats::mmb_encoded::Decoder::from_containers(&literal, &encoded)
        .map_err(|e| e.to_string())?;
    let mut names: BTreeMap<String, Name> = BTreeMap::new();
    // Every placement: (count, an effect inside its box, an owned light
    // within 3 units).
    let mut baseline = (0usize, 0usize, 0usize);
    for zone in 0..=299u16 {
        let Some(file) = tables.resolve(formats::ftable::zone_slot(u32::from(zone))) else {
            continue;
        };
        let Ok(bytes) = std::fs::read(formats::ftable::FileTables::path_for(root, &file)) else {
            continue;
        };
        let Ok(owned) = zone_lights::zone_lights(&bytes) else {
            continue;
        };
        let Ok(props) = engine::zone_props(&bytes, Some(&decoder)) else {
            continue;
        };
        let models = models(&bytes, &decoder).unwrap_or_default();
        let effects = engine::effect_sites(&bytes).unwrap_or_default();
        let made = engine::engine_lights(&owned, &props);
        let mut made_by: BTreeMap<String, usize> = BTreeMap::new();
        for e in &made {
            *made_by.entry(label(&e.model)).or_default() += 1;
        }
        // Names with an owned light within 3 units in this zone.
        let near = |p: Vec3, r: f32| {
            owned
                .lights
                .iter()
                .any(|l| Vec3::from(l.position).distance(p) <= r)
        };
        let mut seen: BTreeMap<String, (usize, usize)> = BTreeMap::new();
        let worded_at: Vec<(String, Vec3)> = props
            .iter()
            .filter_map(|p| {
                let name = label(&p.object.id);
                let lower = name.to_ascii_lowercase();
                (LOOK.iter().any(|w| lower.contains(w))
                    || engine::lamp_kind(&p.object.id).is_some())
                .then(|| {
                    let t = p.object.translation;
                    (name, Vec3::new(t[0], -t[1], t[2]))
                })
            })
            .collect();
        for prop in &props {
            let name = label(&prop.object.id);
            let o = &prop.object;
            let at = Vec3::new(o.translation[0], -o.translation[1], o.translation[2]);
            // The placement's world box (engine frame), 0.5 units larger.
            let inside = prop.bounds.map(|(lo, hi)| {
                let (mut a, mut b) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
                for i in 0..8 {
                    let c = [
                        if i & 1 == 0 { lo[0] } else { hi[0] },
                        if i & 2 == 0 { lo[1] } else { hi[1] },
                        if i & 4 == 0 { lo[2] } else { hi[2] },
                    ];
                    let w = o.transform_point(c);
                    let w = Vec3::new(w[0], -w[1], w[2]);
                    a = a.min(w);
                    b = b.max(w);
                }
                (a - Vec3::splat(0.5), b + Vec3::splat(0.5))
            });
            let fx_inside = inside.is_some_and(|(a, b)| {
                effects.iter().any(|e| {
                    let p = Vec3::from(e.position);
                    p.cmpge(a).all() && p.cmple(b).all()
                })
            });
            baseline.0 += 1;
            baseline.1 += usize::from(fx_inside);
            baseline.2 += usize::from(near(at, 3.));
            let lower = name.to_ascii_lowercase();
            let listed = engine::lamp_kind(&prop.object.id).is_some();
            let old = lower.contains("light")
                || lower.contains("lamp")
                || LOOK.iter().any(|w| lower.contains(w));
            let owned_near = near(at, 3.);
            if !(listed || old || owned_near) {
                continue;
            }
            let entry = names.entry(name.clone()).or_default();
            entry.placements += 1;
            seen.entry(name.clone()).or_default().0 += 1;
            let scale = Vec3::from(o.scale).abs().max_element();
            match models.get(&o.id) {
                Some(m) => {
                    entry.sizes.push(m.extent * scale);
                    entry.textures.extend(m.textures.iter().cloned());
                    entry.blended |= m.blended;
                    entry.bright = entry.bright.max(m.bright);
                }
                None => entry.no_bounds += 1,
            }
            if owned_near {
                entry.with_owned += 1;
                if let Some(l) = owned.lights.iter().min_by(|a, b| {
                    Vec3::from(a.position)
                        .distance(at)
                        .total_cmp(&Vec3::from(b.position).distance(at))
                }) {
                    let c = l.color();
                    entry.owned.push([c[0], c[1], c[2], l.range, l.strength]);
                }
            }
            if worded_at
                .iter()
                .any(|(n, p)| *n != name && p.distance(at) <= 2.)
            {
                entry.with_part += 1;
            }
            let fx: Vec<&engine::EffectSite> = effects
                .iter()
                .filter(|e| Vec3::from(e.position).distance(at) <= 3.)
                .collect();
            if fx_inside {
                entry.effect_inside += 1;
            }
            if !fx.is_empty() {
                entry.with_effect += 1;
                entry.effect_kinds.extend(fx.iter().map(|e| e.kind));
            }
        }
        for (name, (count, _)) in seen {
            let lights = made_by.get(&name).copied().unwrap_or(0);
            let entry = names.get_mut(&name).unwrap();
            entry.engine += lights;
            entry.zones.insert(zone, (count, lights));
        }
    }
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let mut rows = String::from(
        "name\tlisted\tplacements\tzones\tsize_median\tsize_max\twith_owned\twith_effect\teffect_inside\twith_part\towned_rgb_range_strength\teffect_kinds\tblended\tbright\tengine\tno_bounds\ttextures\n",
    );
    let mut zones = String::from("name\tzone\tplacements\tengine\n");
    for (name, n) in &names {
        // Skip names seen only through a near owned light that are not
        // mostly with one (walls, floors) to keep the table reviewable.
        let lower = name.to_ascii_lowercase();
        let worded = LOOK.iter().any(|w| lower.contains(w));
        let mut id = [b' '; 16];
        id[..name.len().min(16)].copy_from_slice(&name.as_bytes()[..name.len().min(16)]);
        let listed = engine::lamp_kind(&id);
        let mut sizes = n.sizes.clone();
        sizes.sort_by(f32::total_cmp);
        let median = sizes.get(sizes.len() / 2).copied().unwrap_or(f32::NAN);
        let max = sizes.last().copied().unwrap_or(f32::NAN);
        if !worded && listed.is_none() && (n.with_owned * 2 < n.placements || median > 8.) {
            continue;
        }
        let _ = writeln!(
            rows,
            "{name}\t{}\t{}\t{}\t{median:.2}\t{max:.2}\t{}\t{}\t{}\t{}\t{}\t{:?}\t{}\t{:.2}\t{}\t{}\t{}",
            listed.map_or("-".to_string(), |k| format!("{k:?}")),
            n.placements,
            n.zones.len(),
            n.with_owned,
            n.with_effect,
            n.effect_inside,
            n.with_part,
            owned_median(&n.owned),
            n.effect_kinds,
            n.blended,
            n.bright,
            n.engine,
            n.no_bounds,
            n.textures.iter().cloned().collect::<Vec<_>>().join(","),
        );
        for (zone, (count, lights)) in &n.zones {
            let _ = writeln!(zones, "{name}\t{zone}\t{count}\t{lights}");
        }
    }
    std::fs::write(out.join("names.tsv"), rows).map_err(|e| e.to_string())?;
    std::fs::write(out.join("zones.tsv"), zones).map_err(|e| e.to_string())?;
    println!(
        "{} placements: {} with a zone effect inside their box, {} with an owned light within 3 units",
        baseline.0, baseline.1, baseline.2
    );
    println!("wrote {}", out.display());
    Ok(())
}
