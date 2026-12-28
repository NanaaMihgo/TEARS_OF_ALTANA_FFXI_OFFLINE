//! The owned key items (`key_items.ui`, read by the viewer beside
//! `FFXI_UI_ITEMS`); private outputs only.
use asset_cache::ui_key_items;
use std::path::Path;
fn main() -> Result<(), String> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    let book = match a.first().map(String::as_str) {
        Some("bake") if a.len() == 3 => {
            let root = Path::new(&a[1]);
            let ft = formats::ftable::FileTables::open(root).map_err(|e| e.to_string())?;
            let r = ft
                .resolve(formats::key_item::SLOT)
                .ok_or("No owned key-item table.")?;
            let bytes = std::fs::read(formats::ftable::FileTables::path_for(root, &r))
                .map_err(|e| e.to_string())?;
            let path = Path::new(&a[2]);
            let parent = path
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new("."))
                .canonicalize()
                .map_err(|e| e.to_string())?;
            if asset_cache::local_path::in_source_tree(&parent)
                || root.canonicalize().is_ok_and(|r| parent.starts_with(r))
            {
                return Err(
                    "Key-item cache output must be outside the repository and owned installation."
                        .into(),
                );
            }
            let book = ui_key_items::convert(&bytes)?;
            ui_key_items::write(path, &book)?;
            book
        }
        Some("check") if a.len() == 2 => ui_key_items::read(Path::new(&a[1]))?,
        _ => return Err(
            "ui_key_items bake <owned-install-root> <exclusive-private-output> | check <key-items>"
                .into(),
        ),
    };
    println!(
        "PASS UI key items: source={:016x} bytes={} categories={} key items={}",
        book.source,
        book.encode()?.len(),
        book.categories.len(),
        book.entries.len()
    );
    Ok(())
}
