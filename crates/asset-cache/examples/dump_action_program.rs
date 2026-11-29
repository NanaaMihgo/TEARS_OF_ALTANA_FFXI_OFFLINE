//! Print the resolved scheduler program set of one named routine in an owned
//! file (with the resident system bank and a skeleton file), for inspection.
//! `dump_action_program <owned-root> <file> <mode> <name>...`, mode:
//! - a skeleton file id: an event-bank routine (`bake_event_bank`);
//! - `raw:<skeleton>`: the same, printed even when it presents nothing;
//! - `actor`: `file` is a monster model, its own named programs;
//! - `pc:<race 1-8>`: `file` is a main weapon model, a battle routine;
//! - `system` / `creature`: the system bank's / monster model `file`'s
//!   battle routine (re721);
//! - `list [type]`: the file's top-level chunk names (of one declared type).
//!
//! Inspection only (re704 SPEC-battle-fx); writes nothing.
fn tag(word: u32) -> String {
    let b = word.to_le_bytes();
    if b.iter().all(|c| c.is_ascii_graphic() || *c == b' ') {
        format!("'{}'", String::from_utf8_lossy(&b))
    } else {
        format!("{word:#x}")
    }
}
fn name(n: &str) -> [u8; 4] {
    let mut out = [b' '; 4];
    let len = n.len().min(4);
    out[..len].copy_from_slice(&n.as_bytes()[..len]);
    out
}
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [root, file, skeleton, names @ ..] = args.as_slice() else {
        return Err(
            "Use: dump_action_program <root> <file> <skeleton-file|actor> <name>...".into(),
        );
    };
    let root = std::path::Path::new(root);
    let file: u16 = file.parse().map_err(|_| "file id")?;
    if skeleton == "list" {
        // `list [type]`: the top-level chunk names (of one declared type).
        let tables = formats::ftable::FileTables::open(root).map_err(|e| e.to_string())?;
        let path = root.join(
            tables
                .resolve(usize::from(file))
                .ok_or("missing owned slot")?
                .relative_path(),
        );
        let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
        let want: Option<u32> = names.first().and_then(|n| n.parse().ok());
        println!("{}", path.display());
        for r in formats::rom::walk_chunks_raw_tags(&bytes).map_err(|e| e.to_string())? {
            let kind = r.declared & 0x7f;
            if want.is_none_or(|w| w == kind) {
                println!("{kind:#04x} '{}'", String::from_utf8_lossy(&r.tag));
            }
        }
        return Ok(());
    }
    if let Some(skeleton) = skeleton.strip_prefix("raw:") {
        // `raw:<skeleton>`: the resolved program even when it presents nothing.
        let tables = formats::ftable::FileTables::open(root).map_err(|e| e.to_string())?;
        let load = |id: u32| {
            std::fs::read(
                root.join(
                    tables
                        .resolve(id as usize)
                        .ok_or("missing owned slot")?
                        .relative_path(),
                ),
            )
            .map_err(|e| e.to_string())
        };
        let mmb = formats::mmb_encoded::Decoder::from_containers(
            &std::fs::read(root.join("ROM/0/75.DAT")).map_err(|e| e.to_string())?,
            &std::fs::read(root.join("ROM/0/126.DAT")).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        let (set, _, skipped) = asset_cache::original_emote::resolve_event_action_program_baked(
            &load(u32::from(file))?,
            Some(load(0)?),
            &load(skeleton.parse().map_err(|_| "skeleton id")?)?,
            name(names.first().ok_or("name")?),
            std::rc::Rc::new(mmb),
        )?;
        for (n, p) in set.programs.iter().enumerate() {
            println!(
                "program[{n}] '{}' resource={}",
                String::from_utf8_lossy(&p.name),
                p.resource
            );
            for i in &p.commands {
                println!(
                    "  op={:#04x} delay={} dur={} link={:?} args=[{}]",
                    i.opcode,
                    i.delay,
                    i.duration,
                    i.link,
                    i.args.iter().map(|w| tag(*w)).collect::<Vec<_>>().join(" ")
                );
            }
        }
        for s in skipped {
            println!("SKIP '{}' {}", String::from_utf8_lossy(&s.name), s.reason);
        }
        return Ok(());
    }
    let (entry, skipped) = if let Some(race) = skeleton.strip_prefix("pc:") {
        // `pc:<race 1-8>`: `file` is the PC's main weapon model; the name a
        // battle routine (`action_effects::battle`).
        use asset_cache::action_effects::battle;
        let race = formats::pc_tables::LookRace::ALL
            .into_iter()
            .find(|r| race.parse::<u8>().ok() == Some(*r as u8))
            .ok_or("race")?;
        let routine = battle::routine(name(names.first().ok_or("name")?)).ok_or("routine")?;
        battle::bake(root, battle::Owner::Pc(race, file), routine)?
    } else if let Some(spec) = skeleton.strip_prefix("pcface:") {
        // re721: `pcface:<race>:<face model>`: a body's weapon-free battle
        // routine with that face file's voice hooks (`file` ignored).
        use asset_cache::action_effects::battle;
        let (race, face) = spec.split_once(':').ok_or("pcface:<race>:<face>")?;
        let race = formats::pc_tables::LookRace::ALL
            .into_iter()
            .find(|r| race.parse::<u8>().ok() == Some(*r as u8))
            .ok_or("race")?;
        let routine = battle::routine(name(names.first().ok_or("name")?)).ok_or("routine")?;
        let face = battle::voiced(face.parse().map_err(|_| "face model")?).ok_or("face")?;
        battle::bake(root, battle::Owner::Pc(race, face), routine)?
    } else if skeleton == "system" || skeleton == "creature" {
        // re721: `system` (file ignored) is the resident bank's battle
        // routine; `creature` is monster model `file`'s battle routine.
        use asset_cache::action_effects::battle;
        let routine = battle::routine(name(names.first().ok_or("name")?)).ok_or("routine")?;
        let owner = if skeleton == "system" {
            battle::Owner::System
        } else {
            battle::Owner::Creature(file)
        };
        battle::bake(root, owner, routine)?
    } else if skeleton == "actor" {
        let names: Vec<_> = names.iter().map(|n| name(n)).collect();
        asset_cache::action_effects::bake_actor(root, file, &names)?
    } else {
        asset_cache::action_effects::bake_event_bank(
            root,
            file,
            formats::pc_tables::LookRace::HumeMale,
            skeleton.parse().map_err(|_| "skeleton id")?,
            name(names.first().ok_or("name")?),
        )?
    };
    let set = entry.program.as_ref().ok_or("no program")?;
    let particles = &entry.particles;
    println!(
        "sounds={:?}",
        entry.sounds.iter().map(|s| s.wave).collect::<Vec<_>>()
    );
    println!(
        "entry={} programs={} generators={} visuals={} points={}",
        set.entry,
        set.programs.len(),
        particles.generators().len(),
        particles.visuals().len(),
        entry.points.len()
    );
    // `DUMP_POINTS=1`: the entry's semantic points (re708).
    if std::env::var_os("DUMP_POINTS").is_some() {
        for p in &entry.points {
            println!("  point {p:?}");
        }
    }
    for (n, g) in particles.generators().iter().enumerate() {
        println!(
            "  gen[{n}] {} wave={:?} anchor={} caster={:?} target={:?} scale={:?}",
            String::from_utf8_lossy(&g.name()),
            g.wave(),
            g.anchor_type(),
            g.caster(),
            g.target(),
            g.scale_factors()
        );
    }
    for (n, p) in set.programs.iter().enumerate() {
        println!(
            "program[{n}] '{}' resource={}",
            String::from_utf8_lossy(&p.name),
            p.resource
        );
        for i in &p.commands {
            println!(
                "  op={:#04x} delay={} dur={} link={:?} args=[{}]{}",
                i.opcode,
                i.delay,
                i.duration,
                i.link,
                i.args.iter().map(|w| tag(*w)).collect::<Vec<_>>().join(" "),
                i.issue
                    .as_ref()
                    .map_or(String::new(), |s| format!(" issue={s}"))
            );
        }
    }
    for s in skipped {
        println!(
            "SKIP at={} '{}' {}",
            s.at,
            String::from_utf8_lossy(&s.name),
            s.reason
        );
    }
    Ok(())
}
