//! The area maps of zones with several (`asset_cache::map_sections`).
//!
//! `map_sections table <NEW file>`: the rows of
//! `world-core/content/map-sections.tsv` from the owned area files.
//! `map_sections audit [zone...]`: how much of each zone's walkable floor
//! has a map and a square (every zone with a map row when none is named).
//! Both read `FFXI_DATA_DIR`.
use asset_cache::map_sections as ms;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use world_core::map_grid;

/// `work` for each zone on a few threads, in the zones' order.
fn each<T: Send>(zones: &[u16], work: impl Fn(u16) -> T + Sync) -> Vec<(u16, T)> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(zone) = zones.get(i) else { break };
                let out = work(*zone);
                done.lock().unwrap().push((*zone, out));
            });
        }
    });
    let mut done = done.into_inner().unwrap();
    done.sort_by_key(|d| d.0);
    done
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR is not set")?);
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["table", out] => {
            if Path::new(out).exists() {
                return Err(format!("{out} exists"));
            }
            let zones: Vec<u16> = map_grid::zones()
                .filter(|z| map_grid::maps(*z).len() > 1)
                .collect();
            let mut text = String::new();
            for (zone, regions) in each(&zones, |z| ms::floor(&root, z).map(|f| ms::regions(z, &f)))
            {
                match regions {
                    Ok(regions) => {
                        eprintln!("zone {zone}: {} regions", regions.len());
                        for r in regions {
                            let _ = writeln!(text, "{zone}\t{r}");
                        }
                    }
                    Err(e) => eprintln!("zone {zone}: {e}"),
                }
            }
            std::fs::write(out, text).map_err(|e| e.to_string())
        }
        ["audit", ref only @ ..] => {
            let only = only
                .iter()
                .map(|z| z.parse().map_err(|_| "zone"))
                .collect::<Result<Vec<u16>, _>>()?;
            let zones: Vec<u16> = map_grid::zones()
                .filter(|z| only.is_empty() || only.contains(z))
                .collect();
            println!("zone\tmaps\tfloor\ton a map\tanswered\tagree\tsquare");
            for (zone, a) in each(&zones, |z| ms::floor(&root, z).map(|f| ms::audit(z, &f))) {
                let maps = map_grid::maps(zone).len();
                match a {
                    Ok(a) => {
                        let part = |n: usize| 100. * n as f32 / a.floor.max(1) as f32;
                        println!(
                            "{zone}\t{maps}\t{}\t{:.1}%\t{:.1}%\t{:.1}%\t{:.1}%",
                            a.floor,
                            part(a.mapped),
                            part(a.answered),
                            part(a.agree),
                            part(a.square)
                        );
                    }
                    Err(e) => println!("{zone}\t{maps}\t{e}"),
                }
            }
            Ok(())
        }
        _ => Err("map_sections table <NEW file> | audit [zone...]".into()),
    }
}
