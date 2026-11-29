//! Explicit owned printable-ASCII/hand selection; private outputs only, never overwrite.
use std::{io::Read, path::Path};
fn main() -> Result<(), String> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    let art = match a.first().map(String::as_str) {
        Some("bake") if a.len() == 3 => {
            let mut b = Vec::new();
            std::fs::File::open(&a[1])
                .map_err(|e| e.to_string())?
                .take(asset_cache::ui_art::MAX_SOURCE as u64 + 1)
                .read_to_end(&mut b)
                .map_err(|e| e.to_string())?;
            let art = asset_cache::ui_art::convert(&b)?;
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
            let input = Path::new(&a[1]).canonicalize().map_err(|e| e.to_string())?;
            if parent.starts_with(repo)
                || input == parent.join(path.file_name().ok_or("Missing UI output filename.")?)
                || parent
                    .ancestors()
                    .any(|p| p.join("FTABLE.DAT").is_file() && p.join("VTABLE.DAT").is_file())
                || std::env::var_os("FFXI_DATA_DIR")
                    .and_then(|p| std::fs::canonicalize(p).ok())
                    .is_some_and(|p| parent.starts_with(p))
            {
                return Err(
                    "UI skin output must be outside the repository and owned installation.".into(),
                );
            }
            asset_cache::ui_art::write(path, &art)?;
            art
        }
        Some("check") if a.len() == 2 => asset_cache::ui_art::read(Path::new(&a[1]))?,
        _ => {
            return Err(
                "ui_art bake <explicit-owned-menu.DAT> <exclusive-private-output> | check <art>"
                    .into(),
            )
        }
    };
    println!("PASS UI art: source={:016x} bytes={} ASCII cells=95 pointer=32x32; decoded pixels, authored layout/metrics",art.source,art.encode()?.len());
    Ok(())
}
