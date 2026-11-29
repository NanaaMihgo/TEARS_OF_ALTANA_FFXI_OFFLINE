//! Read-only spell/resource-to-effect candidate census. The base slot is an
//! explicit research hypothesis; this does not bind gameplay or execute scripts.
use formats::{
    effect::{collect_type7_programs, RecordScopes},
    ftable::FileTables,
};
use std::{collections::BTreeSet, io::Read, path::Path};

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
fn load(
    root: &Path,
    tables: &FileTables,
    slot: usize,
) -> Result<Option<(String, Vec<u8>)>, String> {
    let Some(file) = tables.resolve(slot) else {
        return Ok(None);
    };
    let relative = file.relative_path();
    let path = root
        .join(&relative)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if !path.starts_with(root) {
        return Err("source outside owned root".into());
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|e| e.to_string())?
        .take(8 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > 8 * 1024 * 1024 {
        return Err("candidate exceeds 8MiB census bound".into());
    }
    Ok(Some((relative, bytes)))
}
fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let usage =
        "spell_effects <explicit candidate base slot> <row count <=768> [--inspect <row>]...";
    let base: usize = args.next().ok_or(usage)?.parse().map_err(|_| usage)?;
    let count: usize = args.next().ok_or(usage)?.parse().map_err(|_| usage)?;
    if !(1..=768).contains(&count) {
        return Err(usage.into());
    }
    let mut selected = BTreeSet::new();
    while let Some(arg) = args.next() {
        if arg != "--inspect" {
            return Err(usage.into());
        }
        let row: usize = args.next().ok_or(usage)?.parse().map_err(|_| usage)?;
        if row >= count {
            return Err("inspect row outside census".into());
        }
        selected.insert(row);
    }
    let root = std::path::PathBuf::from(
        std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?,
    )
    .canonicalize()
    .map_err(|e| e.to_string())?;
    let tables = FileTables::open(&root).map_err(|e| e.to_string())?;
    let resource = |slot| {
        load(&root, &tables, slot)?
            .map(|(_, b)| b)
            .ok_or("missing owned spell resource".to_owned())
    };
    let catalog =
        formats::spell_catalog::decode(&resource(11)?, &resource(55702)?, &resource(55734)?)
            .map_err(|e| e.to_string())?;
    if count > catalog.len()
        || base
            .checked_add(count)
            .is_none_or(|end| end > tables.slot_count())
    {
        return Err("candidate range outside catalog/slot table".into());
    }
    let (
        mut containers,
        mut missing,
        mut controllers,
        mut commands,
        mut references,
        mut local,
        mut ambiguous,
        mut unresolved,
        mut unscoped,
    ) = (0, 0, 0, 0, 0, 0, 0, 0, 0);
    println!("policy,explicit_base,{base},rows,{count},candidate_only,no_runtime_binding");
    for entry in catalog.iter().take(count) {
        let slot = base + usize::from(entry.id);
        let Some((relative, bytes)) = load(&root, &tables, slot)? else {
            missing += 1;
            println!("missing,{},{slot},{}", entry.id, hex(&entry.name_bytes));
            continue;
        };
        let records =
            formats::rom::walk_chunks_raw_tags(&bytes).map_err(|e| format!("slot {slot}: {e}"))?;
        let programs =
            collect_type7_programs(&bytes, &records).map_err(|e| format!("slot {slot}: {e}"))?;
        let archive = RecordScopes::parse_raw_tags(&bytes);
        if let Err(error) = &archive {
            unscoped += 1;
            println!("scope_error,{slot},{}", hex(error.to_string().as_bytes()));
        }
        containers += 1;
        println!(
            "candidate,{},{slot},{relative},{},{},{},{}",
            entry.id,
            hex(&entry.name_bytes),
            hex(&bytes[..4]),
            programs.len(),
            archive.is_ok()
        );
        for (offset, tag, program) in programs {
            controllers += 1;
            let record = records
                .iter()
                .find(|r| r.offset == offset)
                .ok_or("controller record missing")?;
            let payload = &bytes[record.payload_at()..offset + record.region()];
            let mut rebuilt = vec![0; payload.len()];
            rebuilt[..program.header.len()].copy_from_slice(program.header);
            let mut n = 0;
            for (section, s) in program.sections.iter().enumerate() {
                for command in &s.commands {
                    n += 1;
                    rebuilt[command.offset..command.offset + 4]
                        .copy_from_slice(&command.header.to_le_bytes());
                    rebuilt[command.offset + 4..command.offset + 4 + command.data.len()]
                        .copy_from_slice(command.data);
                    if selected.contains(&usize::from(entry.id)) {
                        println!(
                            "command,{slot},{offset},{section},{},{},{}",
                            command.offset,
                            command.header,
                            hex(command.data)
                        );
                    }
                }
            }
            if rebuilt != payload {
                return Err(format!(
                    "slot {slot} controller {offset:#x}: retained-byte mismatch"
                ));
            }
            commands += n;
            let digest = rebuilt.iter().fold(0xcbf29ce484222325u64, |h, b| {
                (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
            });
            println!(
                "controller,{slot},{offset},{},{n},{digest:016x},{}",
                hex(&tag),
                hex(program.header)
            );
            for (section, command, reference) in program.record_references() {
                references += 1;
                let targets = archive
                    .as_ref()
                    .ok()
                    .and_then(|a| a.record_scope(offset).map(|scope| (a, scope)))
                    .map(|(a, scope)| {
                        records
                            .iter()
                            .filter(|r| {
                                r.tag == reference.name && a.record_scope(r.offset) == Some(scope)
                            })
                            .map(|r| format!("{}@{}", r.declared & 127, r.offset))
                            .collect::<Vec<_>>()
                    });
                match targets.as_ref().map(Vec::len) {
                    Some(1) => local += 1,
                    Some(0) => unresolved += 1,
                    Some(_) => ambiguous += 1,
                    None => {}
                }
                println!(
                    "reference,{slot},{offset},{section},{},{},{},{},{},{}",
                    command.offset,
                    command.header,
                    reference.leading_word,
                    hex(&reference.name),
                    reference.trailing_word,
                    targets.map_or_else(|| "unscoped".into(), |t| t.join(";"))
                );
            }
        }
    }
    println!("summary,containers,{containers},missing,{missing},controllers,{controllers},commands,{commands},references,{references},local,{local},ambiguous,{ambiguous},unresolved,{unresolved},unscoped_containers,{unscoped}");
    Ok(())
}
