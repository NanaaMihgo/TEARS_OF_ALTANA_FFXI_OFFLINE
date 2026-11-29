//! Explicit owned lobby/creation menus, sheets and textures; private outputs only.
use asset_cache::ui_lobby;
use std::{io::Read, path::Path};
fn read_source(path: &str) -> Result<Vec<u8>, String> {
    let mut b = Vec::new();
    std::fs::File::open(path)
        .map_err(|e| format!("{path}: {e}"))?
        .take(ui_lobby::MAX_SOURCE as u64 + 1)
        .read_to_end(&mut b)
        .map_err(|e| e.to_string())?;
    Ok(b)
}
fn main() -> Result<(), String> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    let lobby = match a.first().map(String::as_str) {
        Some("bake") if a.len() == 7 => {
            let src: Vec<Vec<u8>> = a[1..6]
                .iter()
                .map(|p| read_source(p))
                .collect::<Result<_, _>>()?;
            let lobby = ui_lobby::convert([&src[0], &src[1], &src[2], &src[3], &src[4]])?;
            let path = Path::new(&a[6]);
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
            let output = parent.join(path.file_name().ok_or("Missing lobby output filename.")?);
            if parent.starts_with(repo)
                || a[1..6]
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
                    "Lobby cache output must be outside the repository and owned installation."
                        .into(),
                );
            }
            ui_lobby::write(path, &lobby)?;
            lobby
        }
        Some("check") if a.len() == 2 => ui_lobby::read(Path::new(&a[1]))?,
        _ => {
            return Err(format!(
                "ui_lobby bake <{}> <exclusive-private-output> | check <lobby>",
                ui_lobby::SOURCES
                    .map(|s| format!("owned-{s}.DAT"))
                    .join("> <")
            ))
        }
    };
    let sources: Vec<_> = lobby.sources.iter().map(|s| format!("{s:016x}")).collect();
    println!(
        "PASS UI lobby: sources={} bytes={} menus={} sheets={} textures={}; owned 0x30/0x31 records, decoded owned pixels, authored resolution order",
        sources.join(","),
        lobby.encode()?.len(),
        lobby.menus.len(),
        lobby.sheets.len(),
        lobby.textures.len()
    );
    Ok(())
}
