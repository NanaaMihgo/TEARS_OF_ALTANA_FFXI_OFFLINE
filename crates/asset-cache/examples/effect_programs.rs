//! Read-only framing/scoped-curve census. Execution semantics remain open.
use formats::effect::{Archive, Scoped, Type5Program};
use std::collections::{BTreeMap, BTreeSet};

fn tag(bytes: &[u8; 4]) -> String {
    String::from_utf8_lossy(bytes)
        .trim_end_matches('\0')
        .to_owned()
}

fn inspect(archive: &Archive<'_>, program: &Scoped<Type5Program<'_>>) {
    let mut path = Vec::new();
    let mut scope = Some(program.scope);
    while let Some(i) = scope {
        let group = &archive.scopes[i];
        path.push(format!("{}@{:#x}", tag(&group.tag), group.offset));
        scope = group.parent;
    }
    path.reverse();
    println!(
        "program={} offset={:#x} group={}",
        tag(&program.tag),
        program.offset,
        path.join("/")
    );
    for (i, section) in program.data.sections.iter().enumerate() {
        for command in &section.commands {
            let words = command
                .data
                .as_chunks::<4>()
                .0
                .iter()
                .map(|w| u32::from_le_bytes(*w))
                .collect::<Vec<_>>();
            println!(
                " section={i} payload_offset={:#x} header={:#06x} opaque_words={words:08x?}",
                command.offset, command.header
            );
            if let Some(reference) = command
                .curve_reference()
                .or_else(|| command.parameter_curve_reference())
            {
                if reference.name == [0; 4] {
                    println!(
                        "  curve=null leading={} trailing={}",
                        reference.leading_word, reference.trailing_word
                    );
                } else if let Some(curve) = archive.curve_in_scope(program.scope, reference.name) {
                    let points = curve
                        .data
                        .points
                        .iter()
                        .map(|p| (p.coordinate, p.value))
                        .collect::<Vec<_>>();
                    println!("  curve={} offset={:#x} leading={} trailing={} padding={} normalized_pairs={points:?}", tag(&curve.tag), curve.offset, reference.leading_word, reference.trailing_word, curve.data.padding_bytes);
                } else {
                    println!(
                        "  curve={} UNRESOLVED leading={} trailing={}",
                        tag(&reference.name),
                        reference.leading_word,
                        reference.trailing_word
                    );
                }
            }
        }
    }
}

fn main() {
    let root = std::path::PathBuf::from(std::env::var_os("FFXI_DATA_DIR").expect("FFXI_DATA_DIR"))
        .canonicalize()
        .unwrap();
    let mut sources = Vec::new();
    let mut selected = BTreeSet::new();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--inspect" {
            let id = args.next().expect("--inspect <1-4 byte tag>");
            assert!(
                !id.is_empty() && id.len() <= 4 && id.is_ascii(),
                "ASCII tag required"
            );
            let mut name = [0; 4];
            name[..id.len()].copy_from_slice(id.as_bytes());
            selected.insert(name);
        } else {
            assert!(!arg.starts_with("--"), "unknown option: {arg}");
            sources.push(arg);
        }
    }
    assert!(
        !sources.is_empty(),
        "effect_programs <relative DAT>... [--inspect <tag>]..."
    );
    let mut found = BTreeSet::new();
    for relative in sources {
        let path = root.join(&relative).canonicalize().unwrap();
        assert!(path.starts_with(&root));
        let bytes = std::fs::read(path).unwrap();
        let archive = Archive::parse(&bytes).unwrap();
        let mut commands = 0;
        let mut opcodes = BTreeMap::<u8, usize>::new();
        let mut flags = BTreeSet::new();
        let mut state_headers = BTreeMap::<u32, usize>::new();
        let mut state_words = BTreeMap::<u32, usize>::new();
        let (mut resolved, mut nulls, mut unresolved) = (0, 0, 0);
        let mut parameter_headers = BTreeMap::<u32, usize>::new();
        let (mut parameter_resolved, mut parameter_nulls, mut parameter_unresolved) = (0, 0, 0);
        for program in &archive.programs {
            for command in program.data.sections.iter().flat_map(|s| &s.commands) {
                commands += 1;
                *opcodes.entry(command.opcode()).or_default() += 1;
                flags.insert(command.header & !0x1fff);
                if command.opcode() == 0x1e {
                    *state_headers.entry(command.header).or_default() += 1;
                    if command.header == 0x021e && command.data.len() == 4 {
                        let word = u32::from_le_bytes(command.data.try_into().unwrap());
                        *state_words.entry(word).or_default() += 1;
                    }
                }
                if let Some(reference) = command.curve_reference() {
                    if reference.name == [0; 4] {
                        nulls += 1;
                    } else if archive
                        .curve_in_scope(program.scope, reference.name)
                        .is_some()
                    {
                        resolved += 1;
                    } else {
                        unresolved += 1;
                    }
                }
                if let Some(reference) = command.parameter_curve_reference() {
                    *parameter_headers.entry(command.header).or_default() += 1;
                    if reference.name == [0; 4] {
                        parameter_nulls += 1;
                    } else if archive
                        .curve_in_scope(program.scope, reference.name)
                        .is_some()
                    {
                        parameter_resolved += 1;
                    } else {
                        parameter_unresolved += 1;
                    }
                }
            }
        }
        let points = archive
            .curves()
            .iter()
            .map(|c| c.data.points.len())
            .sum::<usize>();
        println!("source={relative} groups={} programs={} sections={} commands={commands} curves={} points={points} resolved_bindings={resolved} null_bindings={nulls} unresolved_bindings={unresolved} opaque_flags={flags:x?} opcodes={opcodes:x?}",
            archive.scopes.len(), archive.programs.len(), archive.programs.len() * 4, archive.curves().len());
        println!("source={relative} opaque_1e_headers={state_headers:x?} unflagged_1e_words={state_words:x?}");
        println!("source={relative} parameter_curve_headers={parameter_headers:x?} parameter_resolved={parameter_resolved} parameter_nulls={parameter_nulls} parameter_unresolved={parameter_unresolved}; property/flag/time semantics remain opaque");
        for program in archive
            .programs
            .iter()
            .filter(|p| selected.contains(&p.tag))
        {
            found.insert(program.tag);
            inspect(&archive, program);
        }
    }
    for missing in selected.difference(&found) {
        println!("program={} NOT FOUND", tag(missing));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn owned_parameter_curves_resolve_with_distinct_weather_group_identity() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        for (source, expected) in [(75, 54), (125, 42), (126, 93), (118, 0)] {
            let bytes = std::fs::read(root.join(format!("ROM/0/{source}.DAT"))).unwrap();
            let archive = Archive::parse(&bytes).unwrap();
            let mut count = 0;
            for program in &archive.programs {
                for command in program.data.sections.iter().flat_map(|s| &s.commands) {
                    if let Some(reference) = command.parameter_curve_reference() {
                        assert_eq!((reference.leading_word, reference.trailing_word), (0, 0));
                        assert_ne!(reference.name, [0; 4]);
                        assert!(archive
                            .curve_in_scope(program.scope, reference.name)
                            .is_some());
                        count += 1;
                    }
                }
            }
            assert_eq!(count, expected, "source {source}");
            if source == 125 {
                let bound = |offset| {
                    let program = archive
                        .programs
                        .iter()
                        .find(|p| p.offset == offset)
                        .unwrap();
                    let reference = program.data.sections[1]
                        .commands
                        .iter()
                        .find_map(|c| c.parameter_curve_reference().filter(|r| r.name == *b"kcr1"))
                        .unwrap();
                    archive
                        .curve_in_scope(program.scope, reference.name)
                        .unwrap()
                };
                let (thunder, cloud) = (bound(0xab3b0), bound(0xeb1f0));
                assert_ne!(thunder.scope, cloud.scope);
                assert_ne!(thunder.offset, cloud.offset);
                assert_ne!(thunder.data.points, cloud.data.points);
                assert!(archive.curve_in_scope(0, *b"kcr1").is_none());
            }
        }
    }
}
