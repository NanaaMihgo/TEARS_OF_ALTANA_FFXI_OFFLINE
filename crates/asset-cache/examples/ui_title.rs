//! Explicit owned title key art and expansion logos; private outputs only, never overwrite.
use std::{io::Read, path::Path};
fn read_source(path: &str) -> Result<Vec<u8>, String> {
    let mut b = Vec::new();
    std::fs::File::open(path)
        .map_err(|e| format!("{path}: {e}"))?
        .take(asset_cache::ui_title::MAX_SOURCE as u64 + 1)
        .read_to_end(&mut b)
        .map_err(|e| e.to_string())?;
    Ok(b)
}
fn main() -> Result<(), String> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    let title = match a.first().map(String::as_str) {
        Some("bake") if a.len() == 4 => {
            let title = asset_cache::ui_title::convert(&read_source(&a[1])?, &read_source(&a[2])?)?;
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
            let output = parent.join(path.file_name().ok_or("Missing title output filename.")?);
            let inputs = [&a[1], &a[2]]
                .map(|p| Path::new(p).canonicalize().map_err(|e| e.to_string()));
            if parent.starts_with(repo)
                || inputs.iter().any(|i| i.as_ref().is_ok_and(|i| *i == output))
                || parent
                    .ancestors()
                    .any(|p| p.join("FTABLE.DAT").is_file() && p.join("VTABLE.DAT").is_file())
                || std::env::var_os("FFXI_DATA_DIR")
                    .and_then(|p| std::fs::canonicalize(p).ok())
                    .is_some_and(|p| parent.starts_with(p))
            {
                return Err(
                    "Title art output must be outside the repository and owned installation."
                        .into(),
                );
            }
            asset_cache::ui_title::write(path, &title)?;
            title
        }
        Some("check") if a.len() == 2 => asset_cache::ui_title::read(Path::new(&a[1]))?,
        _ => {
            return Err(
                "ui_title bake <owned-titlwin-lobb.DAT> <owned-logo-lobb.DAT> <exclusive-private-output> | check <title>"
                    .into(),
            )
        }
    };
    println!(
        "PASS UI title: key_source={:016x} logo_source={:016x} bytes={} key_art={}x{} logos={}x{}; decoded owned pixels, authored crop/gain/layout",
        title.key_source,
        title.logo_source,
        title.encode()?.len(),
        asset_cache::ui_title::KEY_WIDTH,
        asset_cache::ui_title::KEY_HEIGHT,
        asset_cache::ui_title::LOGO_SIZE,
        asset_cache::ui_title::LOGO_SIZE
    );
    Ok(())
}
