//! Explicit owned in-game HUD menus, sheets, textures and status icons;
//! private outputs only.
use asset_cache::ui_hud;
use std::{io::Read, path::Path};
fn read_source(path: &str) -> Result<Vec<u8>, String> {
    let mut b = Vec::new();
    std::fs::File::open(path)
        .map_err(|e| format!("{path}: {e}"))?
        .take(ui_hud::MAX_SOURCE as u64 + 1)
        .read_to_end(&mut b)
        .map_err(|e| e.to_string())?;
    Ok(b)
}
fn main() -> Result<(), String> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    let hud = match a.first().map(String::as_str) {
        Some("bake") if a.len() == 6 => {
            let src: Vec<Vec<u8>> = a[1..5]
                .iter()
                .map(|p| read_source(p))
                .collect::<Result<_, _>>()?;
            let hud = ui_hud::convert([&src[0], &src[1], &src[2], &src[3]])?;
            let path = Path::new(&a[5]);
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
            let output = parent.join(path.file_name().ok_or("Missing HUD output filename.")?);
            if parent.starts_with(repo)
                || a[1..5]
                    .iter()
                    .any(|p| Path::new(p).canonicalize().is_ok_and(|i| i == output))
                || parent
                    .ancestors()
                    .any(|p| p.join("FTABLE.DAT").is_file() && p.join("VTABLE.DAT").is_file())
                || std::env::var_os("FFXI_DATA_DIR")
                    .and_then(|p| std::fs::canonicalize(p).ok())
                    .is_some_and(|p| parent.starts_with(p))
            {
                return Err(
                    "HUD cache output must be outside the repository and owned installation."
                        .into(),
                );
            }
            ui_hud::write(path, &hud)?;
            hud
        }
        Some("check") if a.len() == 2 => ui_hud::read(Path::new(&a[1]))?,
        _ => {
            return Err(format!(
                "ui_hud bake <{}> <exclusive-private-output> | check <hud>",
                ui_hud::SOURCES
                    .map(|s| format!("owned-{s}.DAT"))
                    .join("> <")
            ))
        }
    };
    let sources: Vec<_> = hud.sources.iter().map(|s| format!("{s:016x}")).collect();
    println!(
        "PASS UI HUD: sources={} bytes={} menus={} sheets={} textures={} icons={}x{}px help={}; owned 0x30/0x31 records, frames->framesus, decoded owned pixels and status icons, owned help strings, authored resolution order and status selection",
        sources.join(","),
        hud.encode()?.len(),
        hud.menus.len(),
        hud.sheets.len(),
        hud.textures.len(),
        hud.icons.len(),
        hud.icon_side,
        hud.help.len()
    );
    Ok(())
}
