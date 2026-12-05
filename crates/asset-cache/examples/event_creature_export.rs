//! Convert engine-authored monster table rows (`asset_cache::monster_models`)
//! to `.creature` files for an event creature registry (`FFXI_EVENT_CREATURES`).
//!
//! `event_creature_export <owned-root> <existing out dir> <row key>...`
//! A key is a table name or `entity:<id>`. The row's recorded identity is the
//! reference install's: a model that converts to another (a patched model
//! file) is still exported, with a `compat` row `event-rig <key> degraded` on
//! stderr. The file is written exclusively and its registry line
//! (`<identity>\t<file>`, the identity this install gave) is printed for the
//! manifest. A model that does not convert at all on this install is not
//! exported: its line is `-\t<file>` (the file it would have been) and a
//! `compat` row `event-rig <key> off` says why; the other rows still are.
use std::io::Write;
use std::path::Path;

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [owned, out, keys @ ..] = args.as_slice() else {
        return Err("Use: event_creature_export <owned-root> <out dir> <row key>...".into());
    };
    let rows = asset_cache::monster_models::table()?;
    for key in keys {
        let row = asset_cache::monster_models::lookup(&rows, key)
            .ok_or_else(|| format!("No monster table row {key}"))?;
        let name = format!("{}-{}.creature", row.family, row.model.unwrap_or_default());
        let creature = match row.load_any(Path::new(owned), Path::new(out)) {
            Ok(creature) => creature,
            Err(error) => {
                eprintln!(
                    "{}",
                    formats::client_profile::compat_line(
                        "event-rig",
                        key,
                        formats::client_profile::CompatStatus::Off,
                        &format!("its model does not convert on your install: {error}"),
                    )
                );
                println!("-\t{name}");
                continue;
            }
        };
        let identity = creature.identity()?;
        if identity != row.identity {
            // A patched model file: the rig is still exported, from this
            // install, and the registry names it by what it gives.
            eprintln!(
                "{}",
                formats::client_profile::compat_line(
                    "event-rig",
                    key,
                    formats::client_profile::CompatStatus::Degraded,
                    &format!(
                        "model file changed; rig rebuilt from your install: recorded {:016x}, \
                         this install gives {identity:016x}",
                        row.identity
                    ),
                )
            );
        }
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(Path::new(out).join(&name))
            .map_err(|e| format!("{name}: {e}"))?;
        file.write_all(&creature.encode()?)
            .map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())?;
        println!("{identity:016x}\t{name}");
    }
    Ok(())
}
