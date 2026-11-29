//! Diagnostic: resolve one actor-owned named program (an event 2C start such
//! as the Yagudo High Priest's `damg`) from an owned creature model plus the
//! resident system bank, then evaluate it self-targeted with NO action-result
//! context, printing what the action scheduler emits.
//!
//! `named_actor_program <owned-root> <model file id> <name> [entity hex]`
use asset_cache::action_effects::scheduler::{Actor, Context, Target};
use asset_cache::original_emote_particle::ActionOp;
use std::io::Read;
use std::path::Path;

fn load(root: &Path, tables: &formats::ftable::FileTables, id: usize) -> Result<Vec<u8>, String> {
    let relative = tables
        .resolve(id)
        .ok_or("file absent from FTABLE")?
        .relative_path();
    let mut bytes = Vec::new();
    std::fs::File::open(root.join(relative))
        .map_err(|e| e.to_string())?
        .take(16 << 20)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    Ok(bytes)
}

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [root, file, name, rest @ ..] = args.as_slice() else {
        return Err(
            "Use: named_actor_program <owned-root> <model file> <name> [entity hex]".into(),
        );
    };
    let root = Path::new(root);
    let tables = formats::ftable::FileTables::open(root).map_err(|e| e.to_string())?;
    let model = load(root, &tables, file.parse().map_err(|_| "bad file id")?)?;
    let system = load(root, &tables, 0)?;
    let name: [u8; 4] = name
        .as_bytes()
        .try_into()
        .map_err(|_| "name must be 4 bytes")?;
    let entity = rest
        .first()
        .map(|e| u32::from_str_radix(e.trim_start_matches("0x"), 16))
        .transpose()
        .map_err(|_| "bad entity")?
        .unwrap_or(0x0109_8019);
    // PC event banks have no skeleton of their own: MOVE=<file> supplies
    // the race movement file the PC resolver uses for semantic points.
    let movement = match std::env::var("MOVE") {
        Ok(id) => load(root, &tables, id.parse().map_err(|_| "bad MOVE file id")?)?,
        Err(_) => model.clone(),
    };
    let (set, particles, skipped) =
        asset_cache::original_emote::resolve_action_program(&model, Some(system), &movement, name)?;
    for (i, p) in set.programs.iter().enumerate() {
        println!(
            "program {i} {} resource {}: {}",
            String::from_utf8_lossy(&p.name),
            p.resource,
            p.commands
                .iter()
                .map(|c| format!(
                    "{:02x}@d{}/D{}{}{}",
                    c.opcode,
                    c.delay,
                    c.duration,
                    c.link.map(|l| format!("->{l}")).unwrap_or_default(),
                    c.issue
                        .as_ref()
                        .map(|s| format!("[{s}]"))
                        .unwrap_or_default()
                ))
                .collect::<Vec<_>>()
                .join(" ")
        );
    }
    if std::env::var_os("ARGS").is_some() {
        for p in &set.programs {
            for c in &p.commands {
                println!(
                    "{} {:02x} args {:?}",
                    String::from_utf8_lossy(&p.name),
                    c.opcode,
                    c.args
                        .iter()
                        .map(|w| {
                            let b = w.to_le_bytes();
                            if b.iter().all(|c| c.is_ascii_graphic() || *c == b' ') {
                                String::from_utf8_lossy(&b).to_string()
                            } else {
                                format!("{w:#x}")
                            }
                        })
                        .collect::<Vec<_>>()
                );
            }
        }
    }
    for g in particles.generators() {
        print!("{} ", String::from_utf8_lossy(&g.name()));
    }
    println!("<- generators");
    for s in &skipped {
        println!("skipped {s:?}");
    }
    // An event 2C start: the actor's own model resources, self-targeted, and
    // no retained action-result context (SPEC-action-input-reaction-increment).
    let actor = Actor {
        entity,
        invocation: Some(asset_cache::action_effects::scheduler::Invocation {
            resources: (0..set.programs.len() as u16).filter(|r| *r < 2).collect(),
            ranged_class: None,
            selection_suppressed: None,
        }),
        ..Default::default()
    };
    let context = Context {
        source: actor.clone(),
        targets: vec![Target {
            actor,
            variables: Default::default(),
        }],
        retained: false,
        enabled_content: 1,
        seed: std::env::var("SEED")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0),
        ..Default::default()
    };
    let out = set.evaluate_operations(&context, 3600);
    for o in &out.operations {
        let what = match &o.kind {
            asset_cache::action_effects::scheduler::OperationKind::Begin {
                opcode,
                program,
                parent,
            } => format!("begin resource{program} via {opcode:02x} parent {parent:?}"),
            asset_cache::action_effects::scheduler::OperationKind::Command(c) => {
                format!("cmd {:02x} link {:?}", c.opcode, c.link)
            }
            other => format!("{other:?}"),
        };
        println!("op at{} task{} {what}", o.at, o.task);
    }
    for t in &out.tracks {
        for c in &t.commands {
            println!(
                "track target{} swapped{} at{} {:?} gen={}",
                t.target,
                t.swapped,
                c.at,
                c.op,
                match c.op {
                    ActionOp::Launch { generator, .. } =>
                        String::from_utf8_lossy(&particles.generators()[generator as usize].name())
                            .to_string(),
                    _ => String::new(),
                }
            );
        }
    }
    for s in &out.sounds {
        println!("sound {s:?}");
    }
    for c in &out.calls {
        println!(
            "call at{} {} res{} swapped{}",
            c.at,
            String::from_utf8_lossy(&c.name),
            c.resource,
            c.swapped
        );
    }
    for r in &out.reactions {
        println!(
            "reaction at{} slot{} D{} category{:?} fields {:?}",
            r.at,
            r.slot,
            r.authored_duration,
            r.category,
            r.fields
                .iter()
                .map(|f| f32::from_bits(*f))
                .collect::<Vec<_>>()
        );
    }
    for p in &out.proxy_trace {
        println!("proxy {p:?}");
    }
    for d in &out.diagnostics {
        println!("diagnostic {d}");
    }
    Ok(())
}
