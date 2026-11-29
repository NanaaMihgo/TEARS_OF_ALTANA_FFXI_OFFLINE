//! Explicit owned creation music; private outputs only.
use asset_cache::ui_music;
use std::{io::Read, path::Path};
fn main() -> Result<(), String> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    let music = match a.first().map(String::as_str) {
        Some("bake") if a.len() == 3 => {
            let root = Path::new(&a[1])
                .canonicalize()
                .map_err(|e| format!("owned root: {e}"))?;
            if !root.join("FTABLE.DAT").is_file() {
                return Err("The owned root must be the FINAL FANTASY XI install.".into());
            }
            let mut sources = Vec::new();
            for track in ui_music::TRACKS {
                let path = root.join(ui_music::source_path(track));
                let mut b = Vec::new();
                std::fs::File::open(&path)
                    .map_err(|e| format!("{}: {e}", path.display()))?
                    .take(ui_music::MAX_SOURCE as u64 + 1)
                    .read_to_end(&mut b)
                    .map_err(|e| e.to_string())?;
                sources.push(b);
            }
            let music = ui_music::convert(sources)?;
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
            if parent.starts_with(repo)
                || parent.starts_with(&root)
                || parent
                    .ancestors()
                    .any(|p| p.join("FTABLE.DAT").is_file() && p.join("VTABLE.DAT").is_file())
            {
                return Err(
                    "Creation music output must be outside the repository and owned installation."
                        .into(),
                );
            }
            ui_music::write(path, &music)?;
            music
        }
        Some("check") if a.len() == 2 => ui_music::read(Path::new(&a[1]))?,
        _ => {
            return Err(
                "ui_music bake <owned-root> <exclusive-private-output> | check <music>".into(),
            )
        }
    };
    println!(
        "PASS creation music: bytes={} tracks={:?}; owned BGW streams, each decoded at bake",
        music.encode()?.len(),
        ui_music::TRACKS
    );
    Ok(())
}
