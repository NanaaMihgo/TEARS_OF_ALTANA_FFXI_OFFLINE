//! Stage S4b: the engine spell cast motion cache from owned movement files; private outputs only.
use asset_cache::original_cast;
use std::path::Path;
fn main() -> Result<(), String> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    let motions = match a.first().map(String::as_str) {
        Some("bake") if a.len() == 3 => {
            let root = Path::new(&a[1])
                .canonicalize()
                .map_err(|e| format!("owned root: {e}"))?;
            let path = Path::new(&a[2]);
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
            if parent.starts_with(repo) || parent.starts_with(&root) {
                return Err(
                    "Cast motion output must be outside the repository and owned installation."
                        .into(),
                );
            }
            let motions = original_cast::load_all(&root)?;
            original_cast::write(path, &motions)?;
            motions
        }
        Some("check") if a.len() == 2 => original_cast::read(Path::new(&a[1]))?,
        _ => {
            return Err(
                "cast_motions bake <owned-root> <private-output> | check <cast.motions>".into(),
            )
        }
    };
    for (race, m) in &motions.entries {
        let start = m.start.steps();
        let release = m.release.steps();
        println!(
            "{race:?} {:?}: start {} D{} loops {}; release {} steps, {} ticks; {} clips",
            m.family,
            String::from_utf8_lossy(&start[0].family()),
            start[0].duration(),
            start[0].loops(),
            release.len(),
            m.release.length(),
            m.clips.len()
        );
    }
    println!(
        "PASS cast motions: {} race families, {} bytes",
        motions.entries.len(),
        motions.encode()?.len()
    );
    Ok(())
}
