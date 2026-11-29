//! re846: the owned English title names (`titles.ui`, read by the viewer
//! from `FFXI_UI_TITLES` or beside `FFXI_UI_ITEMS`); private outputs only.
use asset_cache::ui_titles;
use std::path::Path;
fn main() -> Result<(), String> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    let titles = match a.first().map(String::as_str) {
        Some("bake") if a.len() == 3 => {
            let root = Path::new(&a[1]);
            let ft = formats::ftable::FileTables::open(root).map_err(|e| e.to_string())?;
            let r = ft
                .resolve(formats::title_names::SLOT)
                .ok_or("No owned title table.")?;
            let bytes = std::fs::read(formats::ftable::FileTables::path_for(root, &r))
                .map_err(|e| e.to_string())?;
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
            if parent.starts_with(repo) || root.canonicalize().is_ok_and(|r| parent.starts_with(r))
            {
                return Err(
                    "Title cache output must be outside the repository and owned installation."
                        .into(),
                );
            }
            let titles = ui_titles::convert(&bytes)?;
            ui_titles::write(path, &titles)?;
            titles
        }
        Some("check") if a.len() == 2 => ui_titles::read(Path::new(&a[1]))?,
        _ => {
            return Err(
                "ui_titles bake <owned-install-root> <exclusive-private-output> | check <titles>"
                    .into(),
            )
        }
    };
    println!(
        "PASS UI titles: source={:016x} bytes={} titles={}; owned names, row = LandSandBoat title id",
        titles.source,
        titles.encode()?.len(),
        titles.names.len()
    );
    Ok(())
}
