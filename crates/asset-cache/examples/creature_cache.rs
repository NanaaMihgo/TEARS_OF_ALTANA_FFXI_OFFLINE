//! Extract one converted creature from a private bundle without revisiting DATs.
use asset_cache::{
    bundle::ExplorationBundle,
    creature::{Creature, Motion},
};
use std::path::Path;
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let source_reads = args.first().is_some_and(|s| {
        matches!(
            s.as_str(),
            "owned"
                | "owned-interactable"
                | "owned-defeat"
                | "owned-hidden-defeat"
                | "owned-attack-variant"
                | "owned-layered-death"
                | "owned-stationary"
        )
    });
    let creature = match args.as_slice() {
        [command, root, relative, output] if command == "owned" || command == "owned-interactable" || command=="owned-defeat" || command == "owned-hidden-defeat" || command == "owned-attack-variant" || command == "owned-layered-death" || command == "owned-stationary" => {
            let root = Path::new(root).canonicalize().map_err(|e| e.to_string())?;
            let relative = Path::new(relative);
            if relative.is_absolute() {
                return Err("Owned candidate must be relative to the install root.".into());
            }
            let output = Path::new(output);
            let parent = output
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new("."))
                .canonicalize()
                .map_err(|e| e.to_string())?;
            let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .canonicalize()
                .map_err(|e| e.to_string())?;
            if (parent.starts_with(&repo) && !parent.starts_with(repo.join("target")))
                || parent.starts_with(&root)
                || parent
                    .ancestors()
                    .any(|p| p.join("FTABLE.DAT").is_file() && p.join("VTABLE.DAT").is_file())
            {
                return Err("Creature output must be outside tracked sources and owned installation.".into());
            }
            let creature = if command == "owned-interactable" {
                Creature::load_owned_interactable(&root, relative)
            } else if command=="owned-defeat" {Creature::load_owned_with_defeat(&root,relative,true)} else if command == "owned-hidden-defeat" { Creature::load_owned_hidden_defeat(&root, relative) } else if command == "owned-attack-variant" { Creature::load_owned_attack_variant(&root, relative) } else if command == "owned-layered-death" { Creature::load_owned_layered_death(&root, relative) } else if command == "owned-stationary" { Creature::load_owned_stationary(&root, relative) } else { Creature::load_owned_candidate(&root, relative) }.map_err(|e| e.to_string())?;
            creature.write(output)?;
            let loaded = Creature::read(output)?;
            if loaded.identity()? != creature.identity()? {
                return Err("Owned creature cache changed during round-trip.".into());
            }
            loaded
        }
        [command, input, output] if command == "extract" => {
            let output = Path::new(output);
            let parent = output
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new("."))
                .canonicalize()
                .map_err(|e| e.to_string())?;
            let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .canonicalize()
                .map_err(|e| e.to_string())?;
            if (parent.starts_with(&repo) && !parent.starts_with(repo.join("target")))
                || parent
                    .ancestors()
                    .any(|p| p.join("FTABLE.DAT").is_file() && p.join("VTABLE.DAT").is_file())
                || std::env::var_os("FFXI_DATA_DIR")
                    .and_then(|p| std::fs::canonicalize(p).ok())
                    .is_some_and(|p| parent.starts_with(p))
            {
                return Err(
                    "Creature output must be outside tracked sources and owned installation.".into(),
                );
            }
            let creature = ExplorationBundle::read(Path::new(input))?
                .creature
                .ok_or("Bundle has no creature.")?;
            creature.write(output)?;
            let loaded = Creature::read(output)?;
            if loaded.identity()? != creature.identity()?
                || loaded.surface().map_err(|e| e.to_string())?
                    != creature.surface().map_err(|e| e.to_string())?
            {
                return Err("Standalone creature changed during round-trip.".into());
            }
            for motion in [Motion::Idle, Motion::Move, Motion::Strike, Motion::Downed] {
                let period = creature.period(motion).map_err(|e| e.to_string())?;
                for frame in [0., period * 0.25, period * 0.5, period * 0.75, period] {
                    if loaded.mesh(motion, frame).map_err(|e| e.to_string())?
                        != creature.mesh(motion, frame).map_err(|e| e.to_string())?
                    {
                        return Err(
                            "Standalone creature animation changed during round-trip.".into()
                        );
                    }
                }
            }
            loaded
        }
        [command, input] if command == "check" => Creature::read(Path::new(input))?,
        _ => return Err("creature_cache owned|owned-interactable|owned-defeat|owned-hidden-defeat|owned-attack-variant|owned-layered-death|owned-stationary <owned-install> <relative-DAT-path> <exclusive-private-output> | extract <bundle> <exclusive-private-output> | check <creature-cache>".into()),
    };
    println!("PASS creature={:016x} bytes={} source_reads={source_reads}; explicit authored presentation, no retail model association inferred", creature.identity()?, creature.encode()?.len());
    Ok(())
}
