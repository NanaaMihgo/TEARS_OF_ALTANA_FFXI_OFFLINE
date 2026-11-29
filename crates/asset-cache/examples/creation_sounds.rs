//! Explicit owned creation foley sounds; private outputs only.
//! `creation_sounds bake <owned-root> <preview-cache-dir> <out>` |
//! `creation_sounds check <sounds>`.
use asset_cache::{
    creation_preview::{self, RACES},
    creation_sounds,
};
use std::path::Path;

fn main() -> Result<(), String> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    let sounds = match a.first().map(String::as_str) {
        Some("bake") if a.len() == 4 => {
            let root = Path::new(&a[1])
                .canonicalize()
                .map_err(|e| format!("owned root: {e}"))?;
            if !root.join("FTABLE.DAT").is_file() {
                return Err("The owned root must be the FINAL FANTASY XI install.".into());
            }
            let previews = Path::new(&a[2]);
            let caches = (0..RACES)
                .map(|race| {
                    let c = creation_preview::read(&previews.join(creation_preview::file_name(race)))?;
                    if c.race != race {
                        return Err(format!("preview cache {race} holds race {}", c.race));
                    }
                    Ok(c)
                })
                .collect::<Result<Vec<_>, String>>()?;
            let sounds = creation_sounds::bake(&root, &caches)?;
            let path = Path::new(&a[3]);
            let parent = path
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new("."))
                .canonicalize()
                .map_err(|e| e.to_string())?;
            let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .canonicalize()
                .map_err(|e| e.to_string())?;
            if parent.starts_with(repo)
                || parent.starts_with(&root)
                || parent
                    .ancestors()
                    .any(|p| p.join("FTABLE.DAT").is_file() && p.join("VTABLE.DAT").is_file())
            {
                return Err(
                    "Creation sound output must be outside the repository and owned installation."
                        .into(),
                );
            }
            creation_sounds::write(path, &sounds)?;
            sounds
        }
        Some("check") if a.len() == 2 => creation_sounds::read(Path::new(&a[1]))?,
        _ => {
            return Err(
                "creation_sounds bake <owned-root> <preview-cache-dir> <exclusive-private-output> | check <sounds>"
                    .into(),
            )
        }
    };
    let mut seconds = 0.0f64;
    for race in 0..RACES {
        let entries: Vec<_> = sounds.entries.iter().filter(|e| e.race == race).collect();
        let mut race_seconds = 0.0f64;
        for e in &entries {
            let m = sounds.pcm(race, &e.name)?;
            race_seconds += m.samples.len() as f64 / (m.rate as f64 * m.channels as f64);
        }
        seconds += race_seconds;
        println!(
            "race {race}: sounds={} audio={race_seconds:.2}s first={:?}",
            entries.len(),
            entries.first().map(|e| (&e.name, e.wave_id))
        );
    }
    println!(
        "PASS creation sounds: bytes={} entries={} audio={seconds:.1}s; owned .spw waves, each decoded",
        sounds.encode()?.len(),
        sounds.entries.len()
    );
    Ok(())
}
