//! Pictures of the game: Print Screen (or `/screenshot`) keeps the next
//! frame, interface included, as a PNG in a `screenshots` folder beside the
//! folder of the saves.
use renderer::offscreen::OffscreenFrame;
use std::path::{Path, PathBuf};

pub fn folder(saves: &Path) -> PathBuf {
    saves.with_file_name("screenshots")
}

/// The first unused name of the second `now` (seconds since 1970).
fn name(folder: &Path, now: u64) -> PathBuf {
    (1..)
        .map(|n| match n {
            1 => folder.join(format!("toa-{now}.png")),
            n => folder.join(format!("toa-{now}-{n}.png")),
        })
        .find(|p| !p.exists())
        .expect("an unused number")
}

/// Writes the frame (its encoding off the drawing thread); what to tell.
pub fn keep(folder: &Path, mut frame: OffscreenFrame) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    if let Err(e) = std::fs::create_dir_all(folder) {
        return format!("The screenshot could not be kept: {e}");
    }
    let path = name(folder, now);
    let said = format!(
        "Screenshot: {} in the screenshots folder beside your saves.",
        path.file_name().unwrap_or_default().to_string_lossy()
    );
    // The window's own transparency is no part of the picture.
    for pixel in frame.pixels.as_chunks_mut::<4>().0 {
        pixel[3] = 255;
    }
    // The name is taken at once, so a second picture gets another.
    let kept = std::fs::File::create(&path).and_then(|_| {
        std::thread::Builder::new()
            .name("screenshot".into())
            .spawn(move || {
                if let Err(e) = frame.write_png(&path) {
                    log::error!("screenshot {}: {e}", path.display());
                }
            })
    });
    match kept {
        Ok(_) => said,
        Err(e) => format!("The screenshot could not be kept: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_pictures_of_a_second_have_two_names() {
        let root = std::env::temp_dir().join(format!("shots-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let folder = folder(&root.join("saves"));
        assert_eq!(folder, root.join("screenshots"));
        std::fs::create_dir_all(&folder).unwrap();
        let first = name(&folder, 7);
        std::fs::write(&first, b"").unwrap();
        assert_ne!(name(&folder, 7), first);
        std::fs::remove_dir_all(root).unwrap();
    }
}
