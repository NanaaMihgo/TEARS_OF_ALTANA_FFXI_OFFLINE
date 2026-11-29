//! re718: owned job-ability bank census (the survey behind
//! `content/campaign/ability-effects.tsv`). Needs FFXI_DATA_DIR.
//!
//! - `ability_banks banks [<from> <to>]` — per job-ability effect file
//!   (4412 + n): its texture group names (first four characters, with
//!   counts), its resolved program names, the op 0x05 clip families its
//!   programs name, its waves, its generator count and whether an op 0x25
//!   target reaction appears;
//! - `ability_banks abilities` — every engine job ability (its owned name),
//!   the owned client id of that name (name row 512 + id), and its table row
//!   (bank) or `-`.
use asset_cache::action_effects;
use formats::pc_tables::LookRace;
use std::collections::BTreeMap;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // superset <base.effects> <new.effects>: every base entry is in the new
    // cache unchanged; prints the added keys' (category, action) counts.
    if let [mode, base, new] = args.as_slice() {
        if mode == "superset" {
            let base = action_effects::Cache::read(std::path::Path::new(base))?;
            let new = action_effects::Cache::read(std::path::Path::new(new))?;
            let missing = base
                .entries
                .iter()
                .filter(|e| !new.entries.contains(e))
                .count();
            let mut added: BTreeMap<(u8, u16), usize> = BTreeMap::new();
            for e in new.entries.iter().filter(|e| !base.entries.contains(e)) {
                *added.entry((e.key.category, e.key.action)).or_default() += 1;
            }
            println!(
                "base {} new {} base entries missing or changed {missing} added {}",
                base.entries.len(),
                new.entries.len(),
                added.values().sum::<usize>()
            );
            for ((c, a), n) in added {
                println!("added ({c}, {a}) x{n}");
            }
            return Ok(());
        }
    }
    let root = std::path::PathBuf::from(
        std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?,
    );
    let tables = formats::ftable::FileTables::open(&root).map_err(|e| e.to_string())?;
    let read = |slot: usize| -> Option<Vec<u8>> {
        let r = tables.resolve(slot)?;
        std::fs::read(formats::ftable::FileTables::path_for(&root, &r)).ok()
    };
    match args.first().map(String::as_str) {
        // re753: type7 <slot> — each type-7 (program) record of an owned
        // file: its name, its three section offsets, the bytes between the
        // header and the first section, and whether it parses.
        Some("type7") => {
            let slot: usize = args.get(1).and_then(|s| s.parse().ok()).ok_or("slot")?;
            let bytes = read(slot).ok_or("missing slot")?;
            let scopes = formats::effect::RecordScopes::parse(&bytes).map_err(|e| e.to_string())?;
            let scope_name = |i: Option<usize>| {
                i.map_or("-".to_string(), |i| {
                    let s = &scopes.scopes[i];
                    format!("{i}:{}@{}", String::from_utf8_lossy(&s.tag), s.offset)
                })
            };
            for c in formats::rom::walk_chunks(&bytes).map_err(|e| e.to_string())? {
                if c.declared & 0x7f != 7 {
                    continue;
                }
                let start = c.payload_at();
                let end = c.offset + c.region();
                let payload = &bytes[start..end.min(bytes.len())];
                let word = |at: usize| {
                    payload
                        .get(at..at + 4)
                        .map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()))
                };
                let offsets = [word(0x10), word(0x14), word(0x18)];
                let first = (offsets[0] as usize).saturating_sub(0x10);
                let pad: Vec<String> = payload
                    .get(0x20..first.min(payload.len()))
                    .unwrap_or_default()
                    .chunks(4)
                    .map(|w| format!("{:08x}", u32::from_le_bytes(w.try_into().unwrap_or([0; 4]))))
                    .collect();
                let parsed = formats::effect::parse_type7_program(payload)
                    .map(|_| "ok".to_string())
                    .unwrap_or_else(|e| e.to_string());
                println!(
                    "{}\t{}\toffsets {:x?} word1c {:#x}\tpad[{}]\t{parsed}\tscope {}",
                    c.offset,
                    c.tag_str(),
                    offsets,
                    word(0x1c),
                    pad.join(" "),
                    scope_name(scopes.record_scope(c.offset))
                );
            }
            Ok(())
        }
        // re748: slots <from> <to> — any owned file slot: its texture names
        // and its chunk tags grouped by chunk type, without baking it.
        Some("slots") => {
            let from: usize = args.get(1).and_then(|s| s.parse().ok()).ok_or("from")?;
            let to: usize = args.get(2).and_then(|s| s.parse().ok()).ok_or("to")?;
            for slot in from..=to {
                let Some(bytes) = read(slot) else {
                    println!("{slot}\tmissing");
                    continue;
                };
                let names: Vec<String> = formats::texture::textures(&bytes)
                    .unwrap_or_default()
                    .iter()
                    .map(|t| String::from_utf8_lossy(&t.name).trim_end().to_string())
                    .collect();
                let mut kinds: BTreeMap<u32, std::collections::BTreeSet<String>> = BTreeMap::new();
                for c in formats::rom::walk_chunks(&bytes).unwrap_or_default() {
                    kinds
                        .entry(c.declared & 0x7f)
                        .or_default()
                        .insert(c.tag_str());
                }
                let kinds: Vec<String> = kinds
                    .iter()
                    .map(|(k, t)| {
                        format!(
                            "{k:02x}[{}]",
                            t.iter().cloned().collect::<Vec<_>>().join(" ")
                        )
                    })
                    .collect();
                println!(
                    "{slot}\t{}\ttex[{}]\t{}",
                    bytes.len(),
                    names.join(" "),
                    kinds.join(" ")
                );
            }
            Ok(())
        }
        Some("abilities") => {
            let names = formats::message::MessageTable::decode(
                &read(formats::weapon_skill_catalog::NAME_SLOT).ok_or("name table")?,
            )
            .map_err(|e| e.to_string())?;
            let client = |name: &str| {
                (0..512).find(|id| names.single_string_bytes(512 + id) == Some(name.as_bytes()))
            };
            let mut seen = std::collections::BTreeSet::new();
            for name in world_core::ability_effects::engine_names() {
                if !seen.insert(name) {
                    continue;
                }
                let row = world_core::ability_effects::by_name(name);
                println!(
                    "{name}\t{}\t{}",
                    client(name).map_or("-".into(), |c| c.to_string()),
                    row.map_or("-".into(), |r| r.bank.to_string())
                );
            }
            Ok(())
        }
        Some("banks") => {
            let from: u16 = args
                .get(1)
                .map_or(Ok(0), |s| s.parse())
                .map_err(|_| "from")?;
            let to: u16 = args
                .get(2)
                .map_or(Ok(337), |s| s.parse())
                .map_err(|_| "to")?;
            for n in from..=to {
                let slot = 4412 + usize::from(n);
                let Some(bytes) = read(slot) else {
                    println!("{n}\tmissing");
                    continue;
                };
                let mut groups: BTreeMap<String, usize> = BTreeMap::new();
                if let Ok(textures) = formats::texture::textures(&bytes) {
                    for t in textures {
                        let g = String::from_utf8_lossy(&t.name[..4]).into_owned();
                        *groups.entry(g).or_default() += 1;
                    }
                }
                let groups: Vec<String> = groups.iter().map(|(g, c)| format!("{g}x{c}")).collect();
                // FULL=1: every texture's whole name and the file's chunk tags.
                if std::env::var_os("FULL").is_some() {
                    let names: Vec<String> = formats::texture::textures(&bytes)
                        .unwrap_or_default()
                        .iter()
                        .map(|t| String::from_utf8_lossy(&t.name).trim_end().to_string())
                        .collect();
                    let tags: std::collections::BTreeSet<String> =
                        formats::rom::walk_chunks(&bytes)
                            .unwrap_or_default()
                            .iter()
                            .map(|c| c.tag_str())
                            .collect();
                    println!(
                        "{n}\tnames[{}]\ttags[{}]",
                        names.join(" "),
                        tags.into_iter().collect::<Vec<_>>().join(" ")
                    );
                }
                match action_effects::bake(&root, LookRace::HumeMale, 6, n, n) {
                    Ok((entry, _)) => {
                        let mut programs = Vec::new();
                        let mut clips = std::collections::BTreeSet::new();
                        let mut react = 0;
                        if let Some(set) = &entry.program {
                            for p in &set.programs {
                                programs.push(String::from_utf8_lossy(&p.name).into_owned());
                                for c in &p.commands {
                                    if c.opcode == 0x05 {
                                        let b: Vec<u8> =
                                            c.args.iter().flat_map(|w| w.to_le_bytes()).collect();
                                        if let Some(at) = b
                                            .windows(4)
                                            .position(|w| w.iter().all(|x| x.is_ascii_graphic()))
                                        {
                                            clips.insert(
                                                String::from_utf8_lossy(&b[at..at + 4])
                                                    .into_owned(),
                                            );
                                        }
                                    }
                                    if c.opcode == 0x25 {
                                        react += 1;
                                    }
                                }
                            }
                        }
                        let waves: Vec<String> =
                            entry.sounds.iter().map(|s| s.wave.to_string()).collect();
                        println!(
                            "{n}\ttex[{}]\tprog[{}]\tclips[{}]\twaves[{}]\tgens {}\tr25 {react}",
                            groups.join(" "),
                            programs.join(" "),
                            clips.into_iter().collect::<Vec<_>>().join(" "),
                            waves.join(" "),
                            entry.particles.generators().len(),
                        );
                    }
                    Err(e) => println!("{n}\ttex[{}]\tbake error: {e}", groups.join(" ")),
                }
            }
            Ok(())
        }
        _ => Err("ability_banks banks [<from> <to>] | abilities".into()),
    }
}
