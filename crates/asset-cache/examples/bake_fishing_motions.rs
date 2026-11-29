//! re882: bake the owned fishing presentation (every body's fishing
//! routines and clips, every rod's model and clips) into a new private
//! cache. `bake_fishing_motions bake <NEW.motions>` (needs `FFXI_DATA_DIR`)
//! | `check <fishing.motions>`. The viewer reads it from
//! `FFXI_FISHING_MOTIONS`. re916: `sounds <NEW fishing.sfx>` (needs
//! `FFXI_DATA_DIR`) bakes the waves the rods' routines play
//! (`asset_cache::fishing_sounds`), read by the viewer from
//! `FFXI_FISHING_SOUNDS`; `check-sounds <fishing.sfx>`.
use asset_cache::fishing_motions::{self, FishingMotions, Show};
use std::path::Path;

fn summary(set: &FishingMotions) {
    for r in &set.races {
        let families: Vec<String> = Show::ALL
            .iter()
            .map(|s| {
                let f: Vec<_> = r
                    .body
                    .families(*s)
                    .iter()
                    .map(|f| String::from_utf8_lossy(f).into_owned())
                    .collect();
                format!("{}={}", String::from_utf8_lossy(&s.routine()), f.join("+"))
            })
            .collect();
        println!(
            "race {:?} body file {} clips {} rods from {}: models {:?} | {}",
            r.look_race(),
            r.body_file,
            r.body.clips().len(),
            r.rod_base,
            r.rods.iter().map(|r| r.model).collect::<Vec<_>>(),
            families.join(" ")
        );
    }
}

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [mode, output] if mode == "bake" => {
            let output = Path::new(output);
            if output.exists() {
                return Err("Fishing motion output already exists".into());
            }
            let root = std::path::PathBuf::from(
                std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?,
            )
            .canonicalize()
            .map_err(|e| e.to_string())?;
            let parent = output
                .parent()
                .unwrap_or(Path::new("."))
                .canonicalize()
                .map_err(|e| e.to_string())?;
            if parent.starts_with(&root) {
                return Err("Fishing motion cache must be outside owned install".into());
            }
            let (sources, set) = fishing_motions::bake(&root)?;
            summary(&set);
            fishing_motions::write(output, &sources)?;
            if fishing_motions::read(output)? != set {
                return Err("Fishing motion cache does not read back".into());
            }
            println!(
                "wrote {} ({} bytes)",
                output.display(),
                std::fs::metadata(output).map_err(|e| e.to_string())?.len()
            );
            Ok(())
        }
        [mode, input] if mode == "check" => {
            let set = fishing_motions::read(Path::new(input))?;
            summary(&set);
            Ok(())
        }
        [mode, output] if mode == "sounds" => {
            let output = Path::new(output);
            if output.exists() {
                return Err("Fishing sound output already exists".into());
            }
            let root = std::path::PathBuf::from(
                std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?,
            )
            .canonicalize()
            .map_err(|e| e.to_string())?;
            let parent = output
                .parent()
                .unwrap_or(Path::new("."))
                .canonicalize()
                .map_err(|e| e.to_string())?;
            if parent.starts_with(&root) {
                return Err("Fishing sound cache must be outside owned install".into());
            }
            let (_, set) = fishing_motions::bake(&root)?;
            let sounds = asset_cache::fishing_sounds::bake(&root, &set)?;
            asset_cache::fishing_sounds::write(output, &sounds)?;
            if asset_cache::fishing_sounds::read(output)? != sounds {
                return Err("Fishing sound cache does not read back".into());
            }
            println!(
                "wrote {} ({} bytes, waves {:?})",
                output.display(),
                std::fs::metadata(output).map_err(|e| e.to_string())?.len(),
                asset_cache::fishing_sounds::WAVES
            );
            Ok(())
        }
        [mode, input] if mode == "check-sounds" => {
            let sounds = asset_cache::fishing_sounds::read(Path::new(input))?;
            for (id, _) in &sounds.waves {
                let pcm = sounds.pcm(*id)?;
                println!(
                    "wave {id}: {} Hz, {} channel(s), {} samples",
                    pcm.rate,
                    pcm.channels,
                    pcm.samples.len()
                );
            }
            Ok(())
        }
        _ => Err("bake_fishing_motions bake <NEW.motions> | check <fishing.motions> | sounds <NEW fishing.sfx> | check-sounds <fishing.sfx>".into()),
    }
}
