//! Bake the rider's own mount (`asset_cache::creature::Creature::load_owned_mount`:
//! the chocobo model the install keeps for riders, with its still,
//! running, walking, back-step and getting-off clips) into a new private
//! mount cache (`Creature::write_mount`).
//! `bake_mount bake <NEW mount.creature>` (needs `FFXI_DATA_DIR`) |
//! `past <NEW mount-past.creature>` (the second mount, the armoured
//! chocobo the client asks for in the Wings of the Goddess past areas) |
//! `check <cache>`. The viewer reads them from `FFXI_MOUNT` and
//! `FFXI_MOUNT_PAST`.
use asset_cache::creature::{Creature, Motion};
use std::path::Path;

fn summary(mount: &Creature) -> Result<(), String> {
    println!(
        "mount: {} bones, still clip {} frames, running clip {} frames, rider's clips {}",
        mount.bone_count(),
        mount.period(Motion::Idle).map_err(|e| e.to_string())?,
        mount.period(Motion::Move).map_err(|e| e.to_string())?,
        asset_cache::creature::MOUNT_EXTRA_CLIPS
            .iter()
            .filter(|t| mount.tagged(**t).is_some())
            .map(|t| String::from_utf8_lossy(t).into_owned())
            .collect::<Vec<_>>()
            .join(" ")
    );
    Ok(())
}

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [mode, output] if mode == "bake" || mode == "past" => {
            let output = Path::new(output);
            if output.exists() {
                return Err("Mount output already exists".into());
            }
            let root = std::path::PathBuf::from(
                std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?,
            )
            .canonicalize()
            .map_err(|e| e.to_string())?;
            let parent = output
                .parent()
                .unwrap_or(Path::new("."))
                .canonicalize()
                .map_err(|e| e.to_string())?;
            if parent.starts_with(&root) {
                return Err("Mount cache must be outside owned install".into());
            }
            let mount =
                Creature::load_owned_mount(&root, mode == "past").map_err(|e| e.to_string())?;
            summary(&mount)?;
            mount.write_mount(output)?;
            println!("wrote {}", output.display());
            Ok(())
        }
        [mode, cache] if mode == "check" => {
            let mount = Creature::read_mount(Path::new(cache))?;
            summary(&mount)?;
            mount.mesh(Motion::Move, 0.).map_err(|e| e.to_string())?;
            println!("PASS mount");
            Ok(())
        }
        _ => Err(
            "bake_mount bake <NEW mount.creature> | past <NEW mount-past.creature> | check <cache>"
                .into(),
        ),
    }
}
