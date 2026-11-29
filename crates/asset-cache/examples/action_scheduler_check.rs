//! Verify selected control flow from owned resident routines. This proves the
//! numeric scheduler dispatch, not combat authority or completed rendering.
use asset_cache::{action_effects::scheduler as vm, original_emote::resolve_action_program};
use std::{
    io::{Read, Write},
    path::PathBuf,
};
fn load(
    root: &std::path::Path,
    tables: &formats::ftable::FileTables,
    id: u32,
) -> Result<Vec<u8>, String> {
    let path = root
        .join(
            tables
                .resolve(id as usize)
                .ok_or("missing owned slot")?
                .relative_path(),
        )
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if !path.starts_with(root) {
        return Err("owned resource escaped install".into());
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|e| e.to_string())?
        .take(16 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > 16 * 1024 * 1024 {
        return Err("owned scheduler resource exceeds16MiB".into());
    }
    Ok(bytes)
}
fn main() -> Result<(), String> {
    let output = PathBuf::from(
        std::env::args()
            .nth(1)
            .ok_or("action_scheduler_check NEW_REPORT.txt")?,
    );
    if output.exists() {
        return Err("report already exists".into());
    }
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let parent = output
        .parent()
        .unwrap_or(std::path::Path::new("."))
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if parent.starts_with(&root) {
        return Err("report must be outside owned install".into());
    }
    let tables = formats::ftable::FileTables::open(&root).map_err(|e| e.to_string())?;
    let resident = load(&root, &tables, 0)?;
    let movement = load(&root, &tables, 7072)?;
    let mut report=vec!["Scope: actual owned numeric scheduler dispatch; engine-authored result fixtures, not earned combat or rendered proof.".to_owned()];
    let mut failures = 0;
    for (name, variable, cases) in [
        (*b"crtl", 0x2b, vec![(2, Some(*b"hi14")), (0, None)]),
        (
            *b"atpr",
            0x2f,
            vec![
                (1, Some(*b"hit3")),
                (2, Some(*b"hit5")),
                (3, Some(*b"hit9")),
            ],
        ),
        (
            *b"dam0",
            0x33,
            vec![
                (1, Some(*b"sb00")),
                (10, Some(*b"sb09")),
                (0x3f, Some(*b"cnt0")),
            ],
        ),
    ] {
        let (program, particles, skipped) =
            resolve_action_program(&resident, None, &movement, name)?;
        program.validate(particles.generators().len())?;
        report.push(format!(
            "LINK {} programs={} generators={} diagnosed-resource-gaps={}",
            String::from_utf8_lossy(&name),
            program.programs.len(),
            particles.generators().len(),
            skipped.len()
        ));
        for (value, expected) in cases {
            let mut target = vm::Target::default();
            target.actor.entity = 0x01000001;
            target.variables.insert(variable, vm::Value::Signed(value));
            let mut context = vm::Context {
                category: 4,
                targets: vec![target],
                enabled_content: 1,
                seed: 71,
                ..Default::default()
            };
            context.source.predicates[1] = Some(vm::Value::Unsigned(0));
            let out = program.evaluate(&context, 1800);
            if out != program.evaluate(&context, 1800) {
                return Err("owned seeded replay differs".into());
            }
            let selected = out.calls.iter().map(|c| c.name).collect::<Vec<_>>();
            if expected.is_some_and(|name| !selected.contains(&name))
                || (expected.is_none() && !selected.is_empty())
            {
                report.push(format!("UNRESOLVED {} variable{variable:02x}={value} expected={expected:?} selected={selected:?}; {:?}",String::from_utf8_lossy(&name),out.diagnostics));
                failures += 1;
                continue;
            }
            if name == *b"crtl" && value == 2 {
                context.source.entity = 0x01000002;
                let npc = program.evaluate(&context, 1800);
                if !npc.calls.iter().any(|c| c.name == *b"hi29")
                    || npc.calls.iter().any(|c| c.name == *b"hi14")
                {
                    return Err("owned crtl NPC arm wrong".into());
                }
            }
            report.push(format!(
                "PASS {} variable{variable:02x}={value} selected={selected:?} diagnostics={:?}",
                String::from_utf8_lossy(&name),
                out.diagnostics
            ));
        }
    }
    let models = load(&root, &tables, 2298)?;
    let (random, _, skipped) =
        resolve_action_program(&models, Some(resident), &movement, *b"vswy")?;
    for enabled in [0, 1] {
        let context = vm::Context {
            targets: vec![vm::Target::default()],
            enabled_content: enabled,
            seed: 17,
            ..Default::default()
        };
        let out = random.evaluate(&context, 120);
        if (enabled == 0 && !out.sounds.is_empty())
            || (enabled == 1 && out.sounds.len() != 1)
            || out != random.evaluate(&context, 120)
        {
            report.push(format!("UNRESOLVED owned vswy random selection: {:?}", out));
            failures += 1;
            continue;
        }
        report.push(format!(
            "PASS vswy enabled={enabled} sounds={:?} diagnostics={:?} resource-gaps={}",
            out.sounds,
            out.diagnostics,
            skipped.len()
        ));
    }
    report.push(if failures==0 {"PASS all selected control-flow fixtures".to_owned()}else{format!("INCOMPLETE {failures} unresolved selected control-flow fixtures; no full-render or earned-route claim")});
    let text = report.join("\n") + "\n";
    std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(output)
        .map_err(|e| e.to_string())?
        .write_all(text.as_bytes())
        .map_err(|e| e.to_string())?;
    print!("{text}");
    if failures > 0 {
        Err(format!(
            "{failures} owned scheduler fixture(s) remain unresolved; report written"
        ))
    } else {
        Ok(())
    }
}
