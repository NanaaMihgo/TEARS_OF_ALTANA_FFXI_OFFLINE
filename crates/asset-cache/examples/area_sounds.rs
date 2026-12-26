//! The areas' own sounds (`asset_cache::area_sounds`): bake and check.
//!
//! `area_sounds bake <NEW file>` (reads `FFXI_DATA_DIR`), `area_sounds check <file>`
use asset_cache::area_sounds as sounds;
use std::path::Path;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let set = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["bake", out] => {
            let root = std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR is not set")?;
            let set = sounds::bake(Path::new(&root), 1..300)?;
            sounds::write(Path::new(out), &set)?;
            set
        }
        ["check", path] => sounds::read(Path::new(path))?,
        _ => return Err("area_sounds bake <NEW file> | check <file>".into()),
    };
    let mut sources = 0;
    for id in set.area_ids() {
        sources += set.area(id).unwrap()?.direct.len();
    }
    let (areas, waves) = set.counts();
    println!("PASS area sounds: {areas} areas, {sources} sources, {waves} waves");
    Ok(())
}
