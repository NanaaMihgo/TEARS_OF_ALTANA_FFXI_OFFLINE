//! re732: the owned item names, descriptions, flags, equipment words and
//! icons for the engine's items (`FFXI_UI_ITEMS`); private outputs only.
use asset_cache::ui_items;
use std::path::Path;
fn main() -> Result<(), String> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    let (items, missing) = match a.first().map(String::as_str) {
        Some("bake") if a.len() == 3 => {
            let root = Path::new(&a[1]);
            let tables = ui_items::tables(root)?;
            let path = Path::new(&a[2]);
            let parent = path
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new("."))
                .canonicalize()
                .map_err(|e| e.to_string())?;
            if asset_cache::local_path::in_source_tree(&parent)
                || root.canonicalize().is_ok_and(|r| parent.starts_with(r))
                || parent
                    .ancestors()
                    .any(|p| p.join("FTABLE.DAT").is_file() && p.join("VTABLE.DAT").is_file())
            {
                return Err(
                    "Item cache output must be outside the repository and owned installation."
                        .into(),
                );
            }
            let (items, missing) = ui_items::convert(&tables, &ui_items::engine_items())?;
            ui_items::write(path, &items)?;
            (items, missing)
        }
        Some("check") if a.len() == 2 => (ui_items::read(Path::new(&a[1]))?, Vec::new()),
        _ => {
            return Err(
                "ui_items bake <owned-install-root> <exclusive-private-output> | check <items>"
                    .into(),
            )
        }
    };
    for m in &missing {
        println!("no owned record: {m}");
    }
    let sources: Vec<_> = items.sources.iter().map(|s| format!("{s:016x}")).collect();
    println!(
        "PASS UI items: sources={} bytes={} entries={} engine items without an owned record={}; owned names, descriptions, flags, equipment words and 32px icons, engine-authored id/name mapping",
        sources.join(","),
        items.encode()?.len(),
        items.entries.len(),
        missing.len()
    );
    Ok(())
}
