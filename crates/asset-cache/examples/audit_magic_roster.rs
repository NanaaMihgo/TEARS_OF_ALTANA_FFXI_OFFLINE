//! Read-only owned numeric/name/scroll inventory for six-job coverage work.
//! Reports candidates, not verified pre2010 eligibility or implemented effects.
//! Does not copy descriptions, create gameplay definitions, or touch profiles.
use std::{
    io::{Read, Seek, SeekFrom},
    path::PathBuf,
};
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let fountain = args == ["--fountain-spells"];
    if !args.is_empty() && !fountain {
        return Err("audit_magic_roster [--fountain-spells]; requires FFXI_DATA_DIR, writes bounded metadata TSV to stdout".into());
    }
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?);
    let tables = formats::ftable::FileTables::open(&root).map_err(|e| e.to_string())?;
    let path = |slot| {
        tables
            .resolve(slot)
            .map(|r| formats::ftable::FileTables::path_for(&root, &r))
            .ok_or_else(|| format!("Missing owned slot{slot}"))
    };
    let load = |slot| -> Result<Vec<u8>, String> {
        let mut bytes = Vec::new();
        std::fs::File::open(path(slot)?)
            .map_err(|e| e.to_string())?
            .take(4 * 1024 * 1024 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        if bytes.len() > 4 * 1024 * 1024 {
            return Err("Owned resource exceeds bounded audit extent".into());
        }
        Ok(bytes)
    };
    let catalog = formats::spell_catalog::decode(&load(11)?, &load(55702)?, &load(55734)?)
        .map_err(|e| e.to_string())?;
    if fountain {
        let mut found = Vec::new();
        for row in &catalog {
            let name = std::str::from_utf8(&row.name_bytes).map_err(|_| "Non-UTF8 spell name")?;
            if ["Silencega", "Paralyga", "Paralyzega"].contains(&name) {
                let p = &row.numeric.prefix;
                let mp = u16::from_le_bytes([p[10], p[11]]);
                println!(
                    "{}\t{}\tmp{}\tcast{}\trecast{}",
                    row.id,
                    name,
                    mp,
                    u16::from(p[12]) * 15,
                    u16::from(p[13]) * 15
                );
                found.push(name);
            }
        }
        if found.len() != 2 || !found.contains(&"Silencega") || !found.contains(&"Paralyga") {
            return Err("Owned Fountain spell-name audit was not unique".into());
        }
        eprintln!("AUDIT two owned enemy spell names only; installed numeric values do not establish pre2010 AI timing, duration, acquisition or functionality");
        return Ok(());
    }
    let mut items = std::fs::File::open(path(5)?).map_err(|e| e.to_string())?;
    println!("id\tname\tgroup\tskill\tmp\tcast_ticks\trecast_ticks\tWAR\tMNK\tWHM\tBLM\tRDM\tTHF\tscroll_link\ttyped_id");
    let mut count = 0;
    for row in catalog {
        let p = &row.numeric.prefix;
        let word = |at| u16::from_le_bytes([p[at], p[at + 1]]);
        if !matches!(word(2), 1 | 2) || !p[15..21].iter().any(|v| (1..=75).contains(v)) {
            continue;
        }
        let name = std::str::from_utf8(&row.name_bytes).map_err(|_| "Non-UTF8 spell name")?;
        if name.chars().any(char::is_control) {
            return Err("Control character in spell name".into());
        }
        let item = 4608 + u32::from(row.id);
        items
            .seek(SeekFrom::Start(
                u64::from(item - 4096) * formats::scroll::RECORD_SIZE as u64,
            ))
            .map_err(|e| e.to_string())?;
        let mut bytes = [0; formats::scroll::RECORD_SIZE];
        items.read_exact(&mut bytes).map_err(|e| e.to_string())?;
        let linked = formats::scroll::ScrollRecord::decode(&bytes, item)
            .ok()
            .is_some_and(|s| s.spell_id == u32::from(row.id));
        let known = world_core::spellbook::Spell::decode(row.id).is_ok();
        let levels = p[15..21]
            .iter()
            .map(|v| {
                if *v == 255 {
                    "--".into()
                } else {
                    v.to_string()
                }
            })
            .collect::<Vec<_>>()
            .join("\t");
        println!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            row.id,
            name,
            word(2),
            word(8),
            word(10),
            u16::from(p[12]) * 15,
            u16::from(p[13]) * 15,
            levels,
            if linked {
                format!("id-linked:{item}")
            } else {
                "no-offset-linked-scroll".into()
            },
            if known { "known" } else { "missing" }
        );
        count += 1;
    }
    eprintln!("AUDIT {count} owned six-job level<=75 candidates; later additions and historical levels/timing/acquisition still require audit. Numeric metadata and ID-linked scrolls do not prove functionality or baseline eligibility.");
    Ok(())
}
