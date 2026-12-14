//! ENGINE: how a second install differs from the reference one for the
//! actors the area plans name by id (`world_plan::bake_area_leaving_out`).
//!
//! `drift_survey <plan-dir> <reference install> <other install>` reads every
//! `*.area-plan` in `<plan-dir>`; for each listed actor without `row=` it
//! looks the id up in both installs' entity-name tables (the plan's `slot`,
//! else the zone's) and prints one tab-separated line per actor whose row or
//! name differs (`plan id role class ref-row other-row`, where class is
//! `row-moved` (same name, another row), `renamed` (the id names another
//! entity there) or `missing`), then a count per class. The output names
//! no entity; it reads two installs and writes nothing.
use formats::entity_names::{zone_slot, EntityNames, MAX_BYTES};
use formats::ftable::FileTables;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

struct Install {
    root: PathBuf,
    tables: FileTables,
}
impl Install {
    fn open(root: &str) -> Result<Self, String> {
        let root = PathBuf::from(root);
        let tables = FileTables::open(&root).map_err(|e| e.to_string())?;
        Ok(Self { root, tables })
    }
    fn slot(&self, slot: usize, bound: usize) -> Result<Vec<u8>, String> {
        let found = self
            .tables
            .resolve(slot)
            .ok_or_else(|| format!("slot {slot} does not resolve"))?;
        let bytes =
            std::fs::read(FileTables::path_for(&self.root, &found)).map_err(|e| e.to_string())?;
        (bytes.len() <= bound)
            .then_some(bytes)
            .ok_or_else(|| format!("slot {slot} exceeds its bound"))
    }
}

/// The one named row `id` names, as `world_plan` reads it.
fn unique<'a>(t: &'a EntityNames<'a>, id: u32) -> Option<(usize, &'a [u8])> {
    let mut rows = t.candidates(id);
    let r = rows.next()?;
    (rows.next().is_none() && id > 3 && !r.name_bytes.is_empty()).then_some((r.row, r.name_bytes))
}

fn word<'a>(plan: &'a str, key: &str) -> Option<&'a str> {
    plan.lines()
        .find_map(|l| l.strip_prefix(key))
        .map(str::trim)
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [dir, a, b] = args.as_slice() else {
        return Err("usage: drift_survey <plan-dir> <reference install> <other install>".into());
    };
    let (reference, other) = (Install::open(a)?, Install::open(b)?);
    let mut plans: Vec<_> = std::fs::read_dir(Path::new(dir))
        .map_err(|e| e.to_string())?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.to_string_lossy().ends_with(".area-plan"))
        .collect();
    plans.sort();
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for path in plans {
        let plan = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
        let slot = match (word(&plan, "slot "), word(&plan, "ordinal ")) {
            (Some(s), _) => s.parse::<u32>().map_err(|_| "slot")?,
            (None, Some(o)) => zone_slot(o.parse().map_err(|_| "ordinal")?),
            _ => continue,
        };
        let (Ok(ra), Ok(rb)) = (
            reference.slot(slot as usize, MAX_BYTES),
            other.slot(slot as usize, MAX_BYTES),
        ) else {
            *counts.entry("slot-unreadable".into()).or_default() += 1;
            continue;
        };
        let (ta, tb) = (
            EntityNames::decode(&ra).map_err(|e| e.to_string())?,
            EntityNames::decode(&rb).map_err(|e| e.to_string())?,
        );
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        for line in plan.lines().skip(1) {
            let f: Vec<_> = line.split_whitespace().collect();
            if f.len() < 7 || line.contains(" row=") {
                continue;
            }
            let Ok(id) = u32::from_str_radix(f[0].trim_start_matches("0x"), 16) else {
                continue;
            };
            let class = match (unique(&ta, id), unique(&tb, id)) {
                (Some(x), Some(y)) if x == y => "same",
                (Some(x), Some(y)) if x.1 == y.1 => "row-moved",
                (Some(_), Some(_)) => "renamed",
                (Some(_), None) => "missing",
                (None, _) => "not-on-reference",
            };
            *counts.entry(format!("{} {class}", f[1])).or_default() += 1;
            if class != "same" {
                let row =
                    |t: &EntityNames, id| unique(t, id).map_or("-".into(), |r| r.0.to_string());
                let lsb = world_core::lsb_npcs::row(id)
                    .map(|r| r.name.replace('_', " "))
                    .or_else(|| world_core::lsb_npcs::field_name(id).map(str::to_owned))
                    .or_else(|| {
                        let t = world_core::lsb_mobs::tables().ok()?;
                        let s = t.spawn(id)?;
                        Some(
                            world_core::lsb_mobs::owned_name(s)
                                .map_or_else(|| t.name(s), str::to_owned),
                        )
                    });
                // How many named rows of the other table carry the
                // reference's name, and whether LandSandBoat's is that name.
                let wanted = unique(&ta, id).map(|r| r.1);
                let same = tb
                    .rows()
                    .iter()
                    .filter(|r| Some(r.name_bytes) == wanted)
                    .count();
                let agrees = match (&lsb, wanted) {
                    (Some(n), Some(w)) => {
                        if n.as_bytes() == w {
                            "lsb-agrees"
                        } else {
                            "lsb-differs"
                        }
                    }
                    (None, _) => "no-lsb-name",
                    _ => "-",
                };
                // What the tolerant bake makes of it (`actor_identity`).
                let resolved = asset_cache::actor_identity::lookup(slot, id)
                    .and_then(|w| {
                        asset_cache::actor_identity::resolve(&tb, id, w, &Default::default())
                    })
                    .map_or("unresolved".to_string(), |(r, how)| {
                        format!("row {} {how:?}", r.row)
                    });
                println!(
                    "{name}\t{id:#010x}\t{}\t{class}\t{}\t{}\t{same} rows\t{agrees}\t{resolved}",
                    f[1],
                    row(&ta, id),
                    row(&tb, id)
                );
            }
        }
    }
    for (k, n) in counts {
        eprintln!("{n:6} {k}");
    }
    Ok(())
}
