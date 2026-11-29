//! re794: the owned merit menu text; private outputs only.
//! `ui_merits bake <owned-root> <merits-out>` | `ui_merits check <merits>`.
use asset_cache::ui_merits;
use std::path::Path;

fn private(path: &Path, root: &Path) -> Result<(), String> {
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
    if parent.starts_with(repo) || parent.starts_with(root) {
        return Err("Merit text must be outside the repository and owned installation.".into());
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    match a.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["bake", root, out] => {
            let root = Path::new(root).canonicalize().map_err(|e| e.to_string())?;
            let out = Path::new(out);
            private(out, &root)?;
            let text = ui_merits::bake(&root)?;
            std::fs::write(out, ui_merits::encode(&text)?).map_err(|e| e.to_string())?;
            println!(
                "merits.ui: {} categories, {} merits",
                text.categories.len(),
                text.merits.len()
            );
            Ok(())
        }
        ["check", path] => {
            let text = ui_merits::read(Path::new(path))?;
            for (c, e) in text.categories.iter().enumerate().take(3) {
                println!("category {c}: {} | {}", e.name, e.help.replace('\n', " / "));
            }
            println!(
                "{} merits, first {}",
                text.merits.len(),
                text.merits[0].name
            );
            Ok(())
        }
        _ => Err("usage: ui_merits bake <owned-root> <out> | ui_merits check <merits.ui>".into()),
    }
}
