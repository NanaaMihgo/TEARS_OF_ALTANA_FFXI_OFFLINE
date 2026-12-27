//! The owned footstep sounds (`asset_cache::footsteps`): bake and check.
//!
//! `footsteps bake <NEW file>` (reads `FFXI_DATA_DIR`), `footsteps check <file>`
use asset_cache::footsteps as fs;
use std::path::Path;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let steps = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["bake", out] => {
            let root = std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR is not set")?;
            let steps = fs::bake(Path::new(&root), 1..300)?;
            fs::write(Path::new(out), &steps)?;
            steps
        }
        ["check", path] => fs::read(Path::new(path))?,
        _ => return Err("footsteps bake <NEW file> | check <file>".into()),
    };
    println!(
        "PASS footsteps: {} areas, {} sounds, {} sets, {} shoes",
        steps.areas(),
        steps.waves.len(),
        steps.sets.len(),
        steps.shoes.len()
    );
    Ok(())
}
