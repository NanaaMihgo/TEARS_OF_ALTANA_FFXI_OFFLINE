//! Owned battle messages, name colours, target cursor and damage glyphs;
//! private outputs only.
//! `ui_combat bake <owned-root> <messages-out> <colours-out>` |
//! `ui_combat check <messages> <colours>` |
//! `ui_combat show <messages> <first> <last>` (re723: every supported
//! template in the id range, rendered with placeholder names).
use asset_cache::ui_combat::{self, USED_MESSAGES};
use formats::battle_message::{render, Context, Entity, Param};
use std::path::Path;

fn private(path: &Path, root: &Path) -> Result<(), String> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if asset_cache::local_path::in_source_tree(&parent)
        || parent.starts_with(root)
        || parent
            .ancestors()
            .any(|p| p.join("FTABLE.DAT").is_file() && p.join("VTABLE.DAT").is_file())
    {
        return Err("Combat outputs must be outside the repository and owned installation.".into());
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    if a.first().map(String::as_str) == Some("show") && a.len() == 4 {
        let messages = ui_combat::read_messages(Path::new(&a[1]))?;
        let first: u16 = a[2].parse().map_err(|_| "first id")?;
        let last: u16 = a[3].parse().map_err(|_| "last id")?;
        let entity = |name| Entity {
            name,
            article: false,
            plural: false,
            female: false,
        };
        let cx = Context {
            actor: entity("Actor"),
            target: entity("Target"),
            params: [Param::Any; 4],
        };
        for id in first..=last {
            let Some(entry) = messages.entry(id) else {
                break;
            };
            if let Some(lines) = render(entry, &cx) {
                println!("{id:3}: {}", lines.join(" | "));
                // The template's control codes (parameter slots), escaped.
                println!("     {}", entry.escape_ascii());
            } else if std::env::var_os("FFXI_SHOW_UNSUPPORTED").is_some() {
                // A template with codes the renderer does not expand.
                println!("{id:3}! {}", entry.escape_ascii());
            }
        }
        return Ok(());
    }
    let (messages, colours) = match a.first().map(String::as_str) {
        Some("bake") if a.len() == 4 => {
            let root = Path::new(&a[1])
                .canonicalize()
                .map_err(|e| format!("owned root: {e}"))?;
            if !root.join("FTABLE.DAT").is_file() {
                return Err("The owned root must be the FINAL FANTASY XI install.".into());
            }
            let read = |slot: usize| ui_combat::read_slot(&root, slot);
            // re768: version 2, with the owned status names.
            let mut messages = ui_combat::convert_messages_with_statuses(
                &read(ui_combat::MESSAGES_SLOT)?,
                &read(ui_combat::STATUS_SLOT)?,
            )?;
            // A used template this client words otherwise keeps the
            // engine's text.
            for id in messages.unsupported() {
                eprintln!(
                    "{}",
                    formats::client_profile::compat_line(
                        "battle message",
                        &id.to_string(),
                        formats::client_profile::CompatStatus::Degraded,
                        "its template does not expand on this client; the engine's text is shown",
                    )
                );
            }
            // re919: version 4, with the owned crafting text.
            messages.crafting = Some(ui_combat::convert_craft_text(
                &read(ui_combat::SKILL_SLOT)?,
                &read(ui_combat::SYSTEM_SLOT)?,
                &read(ui_combat::RESULT_SLOT)?,
            )?);
            // Version 5, with the system message rows.
            messages.system = ui_combat::convert_system_rows(&read(ui_combat::RESULT_SLOT)?)?;
            messages.skills = ui_combat::convert_skill_names(&read(ui_combat::SKILL_SLOT)?)?;
            // Version 6, with the alter egos' Trust lines; a client without
            // the table keeps the version 5 form (the engine's text).
            match read(ui_combat::TRUST_SLOT).and_then(|t| ui_combat::convert_trust_lines(&t)) {
                Ok(lines) => messages.trust = lines,
                Err(e) => eprintln!(
                    "{}",
                    formats::client_profile::compat_line(
                        "trust messages",
                        &ui_combat::TRUST_SLOT.to_string(),
                        formats::client_profile::CompatStatus::Degraded,
                        &format!("{e}; the alter egos' lines keep the engine's text"),
                    )
                ),
            }
            let colours = ui_combat::convert_colours(&read(ui_combat::COLOURS_SLOT)?)?;
            let (m, c) = (Path::new(&a[2]), Path::new(&a[3]));
            private(m, &root)?;
            private(c, &root)?;
            ui_combat::write_messages(m, &messages)?;
            ui_combat::write_colours(c, &colours)?;
            (messages, colours)
        }
        Some("check") if a.len() == 3 => (
            ui_combat::read_messages(Path::new(&a[1]))?,
            ui_combat::read_colours(Path::new(&a[2]))?,
        ),
        _ => return Err(
            "ui_combat bake <owned-root> <messages-out> <colours-out> | check <messages> <colours>"
                .into(),
        ),
    };
    let cx = Context {
        actor: Entity {
            name: "Aldric",
            article: false,
            plural: false,
            female: false,
        },
        target: Entity {
            name: "Wild Rabbit",
            article: true,
            plural: false,
            female: false,
        },
        params: [Param::Any; 4],
    };
    for id in USED_MESSAGES {
        let lines =
            render(messages.entry(id).ok_or("missing entry")?, &cx).ok_or("unrendered template")?;
        println!("{id:3}: {}", lines.join(" | "));
    }
    for (i, c) in colours.names.iter().enumerate() {
        println!("ncol {i:2}: {c:02x?}");
    }
    println!("hpcol: {:02x?}", colours.hp);
    for (i, g) in colours.digits.iter().enumerate() {
        println!(
            "dmgnum {i:2}: drawn {}x{}, texels {}x{}",
            g.screen.0, g.screen.1, g.size.0, g.size.1
        );
    }
    println!(
        "PASS combat presentation: {} messages ({} used, {} status names), {} name and {} HP colours, {} cursor frames ({}x{}), {} damage glyphs; owned DAT values, decoded and re-sealed",
        messages.entries.len(),
        USED_MESSAGES.len(),
        messages.statuses.len(),
        colours.names.len(),
        colours.hp.len(),
        colours.cursor.len(),
        ui_combat::CURSOR_W,
        ui_combat::CURSOR_H,
        colours.digits.len()
    );
    Ok(())
}
