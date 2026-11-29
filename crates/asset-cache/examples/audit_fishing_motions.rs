//! re878 research: the owned player fishing motions. Reads the owned
//! executable's fishing motion table (`MotionCategory::Fishing`) and, for
//! each body, the motion files from its base, printing every clip's tag and
//! frame count. Prints only; no assets or profiles are written.
use formats::{
    ftable::FileTables,
    pc_tables::{self, LookRace, MotionCategory},
};
use std::path::PathBuf;

fn main() -> Result<(), String> {
    let root: PathBuf = std::env::args_os()
        .nth(1)
        .ok_or("audit_fishing_motions <owned-root> [files per body]")?
        .into();
    let span: u16 = std::env::args()
        .nth(2)
        .and_then(|s| s.parse().ok())
        .unwrap_or(4);
    let dll = std::fs::read(root.join("FFXiMain.dll")).map_err(|e| e.to_string())?;
    let table =
        pc_tables::motion_table(&dll, MotionCategory::Fishing).map_err(|e| e.to_string())?;
    println!("fishing table at {:#x}: {:?}", table.offset, table.bases);
    let tables = FileTables::open(&root).map_err(|e| e.to_string())?;
    for race in LookRace::ALL {
        let base = table.bases[race as usize - 1];
        for k in 0..span {
            let id = base + k;
            let Some(file) = tables.resolve(usize::from(id)) else {
                println!("{race:?} file {id}: unowned");
                continue;
            };
            let path = file.relative_path();
            let bytes = std::fs::read(root.join(&path)).map_err(|e| e.to_string())?;
            let clips = formats::motion::collect(&bytes).unwrap_or_default();
            let tags: Vec<String> = clips
                .iter()
                .map(|c| format!("{}:{}", String::from_utf8_lossy(&c.tag), c.frame_count))
                .collect();
            println!(
                "{race:?} file {id} {path} bones={} {}",
                clips.first().map_or(0, |c| c.bones.len()),
                tags.join(" ")
            );
        }
    }
    Ok(())
}
