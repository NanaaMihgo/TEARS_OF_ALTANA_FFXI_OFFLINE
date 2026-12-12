//! Bake the PC bodies' ground sit and riding motions
//! (`asset_cache::body_shows`) into a new private cache:
//! `bake_body_shows bake <NEW body.shows>` (needs `FFXI_DATA_DIR`) |
//! `check <body.shows>`. The viewer reads it from `FFXI_BODY_SHOWS`.
use asset_cache::body_shows::{self, BodyShows, Show};
use std::path::Path;

fn summary(set: &BodyShows) {
    for r in &set.races {
        let shows: Vec<String> = Show::ALL
            .iter()
            .map(|s| {
                let families: Vec<_> = r
                    .routine(*s)
                    .steps()
                    .iter()
                    .map(|st| String::from_utf8_lossy(&st.family()).into_owned())
                    .collect();
                format!(
                    "{}={}",
                    String::from_utf8_lossy(&s.routine()),
                    families.join("+")
                )
            })
            .collect();
        println!("race {} | {}", r.race, shows.join(" "));
    }
}

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [mode, output] if mode == "bake" => {
            let output = Path::new(output);
            if output.exists() {
                return Err("Body shows output already exists".into());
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
                return Err("Body shows cache must be outside owned install".into());
            }
            let (set, left_out) = body_shows::bake(&root)?;
            for line in &left_out {
                println!("left out: {line}");
            }
            if set.races.is_empty() {
                return Err("No body holds its sit and riding motions".into());
            }
            summary(&set);
            body_shows::write(output, &set)?;
            println!("wrote {} races to {}", set.races.len(), output.display());
            Ok(())
        }
        [mode, cache] if mode == "check" => {
            let set = body_shows::read(Path::new(cache))?;
            summary(&set);
            println!("PASS body shows: {} races", set.races.len());
            Ok(())
        }
        _ => Err("bake_body_shows bake <NEW body.shows> | check <body.shows>".into()),
    }
}
