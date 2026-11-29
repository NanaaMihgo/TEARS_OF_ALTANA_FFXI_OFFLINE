//! re840: the owned font cache (`FFXI_UI_GAME_FONT`, baked by
//! `asset-cache`'s `ui_font` example from the user's owned install). When it
//! is set and valid, its bytes stand in for the font file every text painter
//! is built from (HUD, game windows, name plates, title, lobby and creation,
//! Modern, development panels), so all text draws with the client's faces.
//! Unset, unreadable or stale: the previous font file (system or bundled),
//! with one warning.
use std::io::Read;
use std::path::Path;

/// The launcher variable naming the cache.
pub const ENV: &str = "FFXI_UI_GAME_FONT";

/// Read and strictly check a cache, returning its bytes.
pub fn read(path: &Path) -> Result<Vec<u8>, String> {
    let mut b = Vec::new();
    std::fs::File::open(path)
        .map_err(|e| format!("open font cache: {e}"))?
        .take(ui::font::MAX_BYTES as u64 + 1)
        .read_to_end(&mut b)
        .map_err(|e| format!("read font cache: {e}"))?;
    ui::font::OwnedFont::decode(&b)?;
    Ok(b)
}

/// The cache's bytes when [`ENV`] names a valid one.
pub fn from_env() -> Option<Vec<u8>> {
    let path = std::env::var_os(ENV).filter(|p| !p.is_empty())?;
    match read(Path::new(&path)) {
        Ok(bytes) => Some(bytes),
        Err(error) => {
            static WARNED: std::sync::Once = std::sync::Once::new();
            WARNED.call_once(|| log::warn!("{ENV} {path:?}: {error}; using the font file"));
            None
        }
    }
}

/// The owned cache when set, else `fallback` (re868: which stays
/// registered as the engine font).
pub fn or(fallback: Vec<u8>) -> Vec<u8> {
    match from_env() {
        Some(owned) => {
            register_engine_font(move || Ok(fallback));
            owned
        }
        None => {
            register_engine_font(|| Ok(fallback.clone()));
            fallback
        }
    }
}

/// re868: register the font file `load` gives as the engine text font (the
/// player's alternative to the owned font), once per run.
pub fn register_engine_font(load: impl FnOnce() -> Result<Vec<u8>, String>) {
    if ui::font::engine_font_available() {
        return;
    }
    match load().and_then(ui::font::set_engine_font) {
        Ok(()) => {
            log::info!("engine text font registered; Settings > Interface > Text font switches")
        }
        Err(error) => {
            static WARNED: std::sync::Once = std::sync::Once::new();
            WARNED.call_once(|| {
                log::warn!("engine text font unavailable ({error}); text stays in the owned font")
            });
        }
    }
}

/// re868: the player's text font (re908: `interface.toml`'s `text_font`).
pub fn apply_choice(font: crate::settings::TextFont) {
    ui::font::use_text_mode(font.mode());
}

/// re912: the player's figure style (`interface.toml`'s `figure_style`):
/// the outline font's HUD figures and damage numbers upright or italic.
pub fn apply_figures(style: crate::settings::FigureStyle) {
    ui::font::outline::use_italic_figures(style.italic());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_damaged_or_foreign_file_is_refused() {
        let dir = std::env::temp_dir().join(format!("re840-font-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("font.ui");
        std::fs::write(&path, b"FFXIUIFN not really").unwrap();
        assert!(read(&path).is_err());
        std::fs::write(&path, b"\0\x01\0\0 a font file").unwrap();
        assert!(read(&path).is_err());
        assert!(read(&dir.join("missing.ui")).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
