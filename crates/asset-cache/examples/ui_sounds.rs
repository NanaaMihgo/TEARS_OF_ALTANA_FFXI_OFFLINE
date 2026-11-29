//! Explicit owned interface sound effects; private outputs only.
//! `ui_sounds bake <owned-root> <out>` | `ui_sounds check <sounds>`.
use asset_cache::ui_sounds::{self, UiSound};
use std::path::Path;

fn main() -> Result<(), String> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    let sounds = match a.first().map(String::as_str) {
        Some("bake") if a.len() == 3 => {
            let root = Path::new(&a[1])
                .canonicalize()
                .map_err(|e| format!("owned root: {e}"))?;
            if !root.join("FTABLE.DAT").is_file() {
                return Err("The owned root must be the FINAL FANTASY XI install.".into());
            }
            let sounds = ui_sounds::bake(&root)?;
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
                    "Interface sound output must be outside the repository and owned installation."
                        .into(),
                );
            }
            ui_sounds::write(path, &sounds)?;
            sounds
        }
        Some("check") if a.len() == 2 => ui_sounds::read(Path::new(&a[1]))?,
        _ => {
            return Err(
                "ui_sounds bake <owned-root> <exclusive-private-output> | check <sounds>".into(),
            )
        }
    };
    let mut seconds = 0.0f64;
    for sound in UiSound::ALL {
        let e = sounds.entry(sound).ok_or("missing entry")?;
        let m = sounds.pcm(sound)?;
        let s = m.samples.len() as f64 / (m.rate as f64 * m.channels as f64);
        seconds += s;
        println!(
            "{} {sound:?}: wave {} rate {} channels {} {s:.3}s",
            sound.name(),
            e.wave_id,
            m.rate,
            m.channels
        );
    }
    println!(
        "PASS interface sounds: bytes={} entries={} audio={seconds:.2}s; owned .spw waves, each decoded",
        sounds.encode()?.len(),
        sounds.entries.len()
    );
    Ok(())
}
