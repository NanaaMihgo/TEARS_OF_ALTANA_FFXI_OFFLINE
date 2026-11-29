//! Explicit owned creation-preview caches (one per race); private outputs only.
//! `creation_preview bake <owned-root> <out-dir>` | `creation_preview check <dir>`.
use asset_cache::creation_preview::{self, Preview, RACES};
use formats::dancer;
use std::path::Path;

fn guard(dir: &Path, root: Option<&Path>) -> Result<(), String> {
    let dir = dir.canonicalize().map_err(|e| e.to_string())?;
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if dir.starts_with(repo)
        || root.is_some_and(|r| dir.starts_with(r))
        || dir
            .ancestors()
            .any(|p| p.join("FTABLE.DAT").is_file() && p.join("VTABLE.DAT").is_file())
    {
        return Err(
            "Creation preview output must be outside the repository and owned installation.".into(),
        );
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    let dir = match a.first().map(String::as_str) {
        Some("bake") if a.len() == 3 => {
            let root = Path::new(&a[1])
                .canonicalize()
                .map_err(|e| format!("owned root: {e}"))?;
            if !root.join("FTABLE.DAT").is_file() {
                return Err("The owned root must be the FINAL FANTASY XI install.".into());
            }
            let dir = Path::new(&a[2]);
            if !dir.is_dir() {
                let parent = dir
                    .parent()
                    .filter(|p| !p.as_os_str().is_empty())
                    .unwrap_or(Path::new("."));
                guard(parent, Some(&root))?;
                std::fs::create_dir(dir).map_err(|e| format!("output directory: {e}"))?;
            }
            guard(dir, Some(&root))?;
            let source = dancer::Source::open(&root).map_err(|e| e.to_string())?;
            // Validate every race before writing any of them.
            let caches = (0..RACES)
                .map(|race| {
                    creation_preview::bake(&source, race)
                        .map_err(|e| format!("{}: {e}", dancer::RACES[race]))
                })
                .collect::<Result<Vec<_>, _>>()?;
            for cache in &caches {
                creation_preview::write(&dir.join(creation_preview::file_name(cache.race)), cache)?;
            }
            dir.to_owned()
        }
        Some("check") if a.len() == 2 => Path::new(&a[1]).to_owned(),
        _ => {
            return Err(
                "creation_preview bake <owned-root> <exclusive-private-dir> | check <dir>".into(),
            )
        }
    };
    let mut total = 0;
    for race in 0..RACES {
        let path = dir.join(creation_preview::file_name(race));
        let cache = creation_preview::read(&path)?;
        if cache.race != race {
            return Err(format!("{} holds race {}.", path.display(), cache.race));
        }
        cache.validate_contents()?;
        let bytes = cache.encode()?.len();
        total += bytes;
        let preview = Preview::new(cache, 0, 0)?;
        let mesh = preview.pose(0.0, creation_preview::Mode::Performance)?;
        println!(
            "race {race} ({}): bytes={bytes} performance={:.2}s vertices={} triangles={}",
            dancer::RACES[race],
            preview.performance_length(),
            mesh.vertices.len(),
            mesh.triangle_count()
        );
    }
    println!("PASS creation preview: {RACES} race caches, bytes={total}; owned files parsed and cross-checked");
    Ok(())
}
