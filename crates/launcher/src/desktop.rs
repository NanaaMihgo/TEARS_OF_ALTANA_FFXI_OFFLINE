//! `--install-desktop` (Linux): a menu entry for the launcher, from the
//! template in crates/launcher/linux/, with this executable's full path,
//! and the icon (the logo's crystal) in the user's icon theme.
use std::path::{Path, PathBuf};

const TEMPLATE: &str = include_str!("../linux/tears-of-altana-launcher.desktop");
pub const NAME: &str = "tears-of-altana-launcher";

/// The entry's text for an executable at `exe`.
pub fn entry(exe: &Path) -> String {
    let quoted = format!(
        "\"{}\"",
        exe.display()
            .to_string()
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
    );
    TEMPLATE
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| {
            if l.starts_with("Exec=") {
                format!("Exec={quoted}")
            } else {
                l.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

/// Writes the entry and the icon under `data` (`$XDG_DATA_HOME`, default
/// `~/.local/share`); returns the files written.
pub fn install(data: &Path, exe: &Path) -> Result<Vec<PathBuf>, String> {
    let apps = data.join("applications");
    let icons = data.join("icons/hicolor/256x256/apps");
    for dir in [&apps, &icons] {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let desktop = apps.join(format!("{NAME}.desktop"));
    std::fs::write(&desktop, entry(exe)).map_err(|e| format!("{}: {e}", desktop.display()))?;
    let icon = crate::logo::icon();
    let image = eframe::egui::ColorImage::from_rgba_unmultiplied(
        [icon.width as usize, icon.height as usize],
        &icon.rgba,
    );
    let png = icons.join(format!("{NAME}.png"));
    crate::logo::write_png(&png, &image)?;
    Ok(vec![desktop, png])
}

pub fn run() -> Result<Vec<PathBuf>, String> {
    if !cfg!(target_os = "linux") {
        return Err("--install-desktop is for Linux; on Windows, pin the launcher to Start or make a shortcut to it".into());
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let data = crate::paths::os_env("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| crate::paths::os_env("HOME").map(|h| Path::new(&h).join(".local/share")))
        .ok_or("neither XDG_DATA_HOME nor HOME is set")?;
    install(&data, &exe)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entry_names_the_executable() {
        let text = entry(Path::new("/opt/My Games/tears-of-altana-launcher"));
        assert!(text.contains("Exec=\"/opt/My Games/tears-of-altana-launcher\"\n"));
        assert!(text.contains("Icon=tears-of-altana-launcher\n"));
        assert!(!text.contains('#'));
        let dir = crate::testdir::TestDir::new("desktop");
        let files = install(dir.path(), Path::new("/x/launcher")).unwrap();
        assert!(files.iter().all(|f| f.is_file()));
    }
}
