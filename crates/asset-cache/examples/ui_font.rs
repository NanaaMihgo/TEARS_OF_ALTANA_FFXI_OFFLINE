//! re840: bake the private owned font cache from the owned menu set and
//! client binary; private outputs only, never overwrite.
use std::{io::Read, path::Path};

fn read(path: &str) -> Result<Vec<u8>, String> {
    let mut b = Vec::new();
    std::fs::File::open(path)
        .map_err(|e| format!("{path}: {e}"))?
        .take(asset_cache::ui_font::MAX_SOURCE as u64 + 1)
        .read_to_end(&mut b)
        .map_err(|e| e.to_string())?;
    Ok(b)
}

fn main() -> Result<(), String> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    let font = match a.first().map(String::as_str) {
        Some("bake") if a.len() == 4 => {
            let font = asset_cache::ui_font::convert(&read(&a[1])?, &read(&a[2])?)?;
            let path = Path::new(&a[3]);
            if path.exists() {
                return Err("Font cache output already exists.".into());
            }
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
                || parent
                    .ancestors()
                    .any(|p| p.join("FTABLE.DAT").is_file() && p.join("VTABLE.DAT").is_file())
                || std::env::var_os("FFXI_DATA_DIR")
                    .and_then(|p| std::fs::canonicalize(p).ok())
                    .is_some_and(|p| parent.starts_with(p))
            {
                return Err(
                    "Font cache output must be outside the repository and owned installation."
                        .into(),
                );
            }
            asset_cache::ui_font::write(path, &font)?;
            font
        }
        Some("check") if a.len() == 2 => asset_cache::ui_font::read(Path::new(&a[1]))?,
        _ => {
            return Err(
                "ui_font bake <owned ROM/119/51.DAT> <owned FFXiMain.dll> <exclusive-private-output> | check <font.ui>"
                    .into(),
            )
        }
    };
    println!(
        "PASS UI font: menu={:016x} binary={:016x} bytes={} text glyphs={} name glyphs={}",
        font.sources[0],
        font.sources[1],
        font.encode()?.len(),
        font.text.glyphs.len(),
        font.name.glyphs.len()
    );
    Ok(())
}
