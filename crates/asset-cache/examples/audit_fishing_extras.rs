//! re916 research: the owned fishing files' sounds and float. For each
//! body's fishing file (the action bank's ordinal 1) and one rod file per
//! body (the fishing table base plus a rod model), prints every chunk (tag,
//! type, size), every type-0x3D `SeSep` chunk's wave id, and each
//! `fsh0`-`fsh9` routine's flattened sounds and effect generators
//! (`original_emote::routine_timeline`). Prints only; nothing is written.
use formats::{
    ftable::FileTables,
    pc_tables::{self, LookRace, MotionCategory},
};
use std::path::PathBuf;

fn main() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1);
    let root: PathBuf = args
        .next()
        .ok_or("audit_fishing_extras <owned-root> [rod model] [race 1-8]")?
        .into();
    let model: u32 = args
        .next()
        .and_then(|s| s.to_str()?.parse().ok())
        .unwrap_or(1);
    let only: Option<u8> = args.next().and_then(|s| s.to_str()?.parse().ok());
    let dll = std::fs::read(root.join("FFXiMain.dll")).map_err(|e| e.to_string())?;
    let action = pc_tables::motion_bank(&dll, MotionCategory::Action).map_err(|e| e.to_string())?;
    let fishing =
        pc_tables::motion_table(&dll, MotionCategory::Fishing).map_err(|e| e.to_string())?;
    let tables = FileTables::open(&root).map_err(|e| e.to_string())?;
    for race in LookRace::ALL {
        if only.is_some_and(|r| r != race as u8) {
            continue;
        }
        let body = u32::from(action.resources(race, 1).map_err(|e| e.to_string())?[0]);
        let rod = u32::from(fishing.bases[race as usize - 1]) + model;
        for (what, id) in [("body", body), ("rod", rod)] {
            let Some(file) = tables.resolve(id as usize) else {
                println!("{race:?} {what} file {id}: unowned");
                continue;
            };
            let path = file.relative_path();
            let bytes = std::fs::read(root.join(&path)).map_err(|e| e.to_string())?;
            println!(
                "== {race:?} {what} file {id} {path} ({} bytes)",
                bytes.len()
            );
            let chunks = formats::rom::walk_chunks(&bytes).map_err(|e| e.to_string())?;
            for c in &chunks {
                let kind = c.declared & 0x7f;
                let mut extra = String::new();
                if kind == 0x3d {
                    let payload = &bytes[c.payload_at()..c.offset + c.region()];
                    if let Ok(Some(w)) = formats::sewave::sesep_wave_id(payload) {
                        extra = format!(
                            " wave {w} {} owned={}",
                            formats::sewave::wave_path(w),
                            root.join(formats::sewave::wave_path(w)).exists()
                        );
                    }
                }
                println!(
                    "  chunk {:>4} type {kind:#04x} at {:#08x} size {}{extra}",
                    c.tag_str(),
                    c.offset,
                    c.region()
                );
            }
            let names: Vec<[u8; 4]> = (0..10u8)
                .map(|k| [b'f', b's', b'h', b'0' + k])
                .chain([*b"hits", *b"hitl"])
                .collect();
            for name in names {
                let k = String::from_utf8_lossy(&name).into_owned();
                match asset_cache::original_emote::routine_timeline(&bytes, name) {
                    Ok(t) => {
                        let cues: Vec<String> = t
                            .cues()
                            .iter()
                            .map(|c| {
                                format!(
                                    "{}@{} wave {} until {:?}",
                                    String::from_utf8_lossy(&c.name()),
                                    c.at(),
                                    c.wave(),
                                    c.until()
                                )
                            })
                            .collect();
                        let gens: Vec<String> = t
                            .generators()
                            .iter()
                            .map(|(at, n, _, d)| {
                                format!("{}@{at} d{d}", String::from_utf8_lossy(n))
                            })
                            .collect();
                        println!(
                            "  routine {k}: sounds [{}] generators [{}]",
                            cues.join(", "),
                            gens.join(", ")
                        );
                    }
                    Err(e) => println!("  routine {k}: {e}"),
                }
            }
        }
    }
    Ok(())
}
