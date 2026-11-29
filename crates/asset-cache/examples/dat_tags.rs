//! Diagnostic: list `<type> <tag>` of every chunk in owned DAT files whose tag
//! starts with a prefix, and with `PROGRAM=<name>` each such TYPE7 program's
//! body commands. `dat_tags <owned-root> <prefix> <file id>...`
use std::io::Read;
use std::path::Path;

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [root, prefix, files @ ..] = args.as_slice() else {
        return Err("Use: [PROGRAM=name] dat_tags <owned-root> <prefix> <file id>...".into());
    };
    let root = Path::new(root);
    // With PROVIDERS=<cache>, first print that provider cache's PC bindings.
    if let Ok(cache) = std::env::var("PROVIDERS") {
        let cache =
            asset_cache::original_emote::event_motion::ProviderCache::read(Path::new(&cache))?;
        for line in cache.report()?.lines().filter(|l| {
            l.starts_with("actor") || l.starts_with(" provider") || l.starts_with("allowed")
        }) {
            println!("{line}");
        }
    }
    let tables = formats::ftable::FileTables::open(root).map_err(|e| e.to_string())?;
    // `all` scans every FTABLE slot and prints only files with hits.
    let all = files.len() == 1 && files[0] == "all";
    let ids: Vec<usize> = if all {
        (0..tables.slot_count()).collect()
    } else {
        files
            .iter()
            .map(|id| id.parse().map_err(|_| "Bad file id"))
            .collect::<Result<_, _>>()?
    };
    for id in ids {
        let Some(file) = tables.resolve(id) else {
            if all {
                continue;
            }
            return Err("file absent from FTABLE".into());
        };
        let relative = file.relative_path();
        let mut bytes = Vec::new();
        let Ok(handle) = std::fs::File::open(root.join(relative)) else {
            if all {
                continue;
            }
            return Err(format!("file {id} unreadable"));
        };
        handle
            .take(64 << 20)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        let records = match formats::rom::walk_chunks(&bytes) {
            Ok(records) => records,
            Err(_) if all => continue,
            Err(e) => return Err(e.to_string()),
        };
        let mut hits: Vec<String> = records
            .iter()
            .filter(|r| r.tag.starts_with(prefix.as_bytes()))
            .map(|r| {
                format!(
                    "{:02x}:{}",
                    r.declared & 0x7f,
                    String::from_utf8_lossy(&r.tag)
                )
            })
            .collect();
        hits.dedup();
        if all && hits.is_empty() {
            continue;
        }
        println!("file {id} ({} bytes): {}", bytes.len(), hits.join(" "));
        // TYPE7 programs named by PROGRAM: opcode, delay, selector bytes.
        if let Ok(name) = std::env::var("PROGRAM") {
            let programs = formats::effect::collect_type7_programs(&bytes, &records)
                .map_err(|e| e.to_string())?;
            for (_, tag, program) in programs.iter().filter(|(_, t, _)| t == name.as_bytes()) {
                for c in &program.sections[1].commands {
                    let sel = c.data.get(4..8).map(String::from_utf8_lossy);
                    println!(
                        "  {} op{:02x} delay {} sel {:?}",
                        String::from_utf8_lossy(tag),
                        c.opcode(),
                        c.data
                            .get(..2)
                            .map_or(0, |d| u16::from_le_bytes([d[0], d[1]])),
                        sel
                    );
                }
            }
        }
    }
    Ok(())
}
