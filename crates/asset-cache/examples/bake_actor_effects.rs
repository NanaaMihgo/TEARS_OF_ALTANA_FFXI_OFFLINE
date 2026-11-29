//! Bake an event actor effects cache (`FFXI_EVENT_ACTOR_EFFECTS`): one entry
//! per owned monster model with its named actor programs, particles, semantic
//! points and TYPE3D wave PCM (`asset_cache::action_effects::bake_actor`).
//!
//! `bake_actor_effects <owned-root> <NEW out> <model>:<name>[,<name>...]...`
//! e.g. `606:damg 790:init` for the 152 Yagudo High Priest and Shadow.
//! `BASE=<cache>` keeps an existing cache's entries and adds the specs.
//! An event-bank spec `bank:<file>:<race 1-8>:<skeleton file>:<name>` bakes
//! one routine from a PC event motion bank or an area file
//! (`bake_event_bank`), e.g. `bank:32753:5:<Taru MOVE>:ohh0`. An op 0x7D
//! player bank is the same spec with `main` of file W + 5112 for the player's
//! race and that race's MOVE file, e.g. `bank:5114:1:7072:main`; its program
//! does not depend on the race, only its semantic points do. An op 0x73
//! magic action visual is `main` of file 2800 + id for the performer's race
//! and that race's MOVE file, e.g. `bank:2803:5:19776:main`. A routine whose
//! program presents nothing (`ProgramSet::presents_effects`) gets no entry and
//! is reported; the event runtime counts its start as a no-op.
use std::path::Path;

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [root, out, specs @ ..] = args.as_slice() else {
        return Err(
            "Use: bake_actor_effects <owned-root> <NEW out> <model>:<name>[,<name>]...".into(),
        );
    };
    // With BASE=<existing cache>, its entries are kept and the specs add to
    // them (a key already present refuses).
    let mut entries = match std::env::var_os("BASE") {
        Some(base) => asset_cache::action_effects::Cache::read(Path::new(&base))?.entries,
        None => Vec::new(),
    };
    for e in &entries {
        let roots: Vec<String> = e
            .program
            .as_ref()
            .map(|p| {
                p.programs
                    .iter()
                    .map(|r| String::from_utf8_lossy(&r.name).into_owned())
                    .collect()
            })
            .unwrap_or_default();
        println!(
            "base {}:{}:{} programs {roots:?}",
            e.key.category, e.key.action, e.key.race
        );
    }
    // DROP=<category>:<action>:<race>[,...] removes those base entries first,
    // so a spec can rebake one of them.
    if let Some(drop) = std::env::var_os("DROP") {
        for key in drop.to_str().ok_or("DROP must be text")?.split(',') {
            let parts: Vec<u16> = key
                .split(':')
                .map(|v| v.parse().map_err(|_| "Bad DROP key"))
                .collect::<Result<_, _>>()?;
            let [category, action, race] = parts[..] else {
                return Err("DROP key is <category>:<action>:<race>".into());
            };
            let before = entries.len();
            entries.retain(|e| {
                (
                    u16::from(e.key.category),
                    e.key.action,
                    u16::from(e.key.race),
                ) != (category, action, race)
            });
            if entries.len() + 1 != before {
                return Err(format!(
                    "DROP key {key} matched {} entries",
                    before - entries.len()
                ));
            }
            println!("dropped {key}");
        }
    }
    for spec in specs {
        if let Some(rest) = spec.strip_prefix("bank:") {
            let fields: Vec<&str> = rest.split(':').collect();
            let [file, race, skeleton, name] = fields[..] else {
                return Err("Bank spec is bank:<file>:<race>:<skeleton file>:<name>".into());
            };
            let race: u8 = race.parse().map_err(|_| "Bad race")?;
            let race = formats::pc_tables::LookRace::ALL
                .into_iter()
                .find(|r| *r as u8 == race)
                .ok_or("Race must be 1-8")?;
            let (entry, skipped) = match asset_cache::action_effects::bake_event_bank(
                Path::new(root),
                file.parse().map_err(|_| "Bad bank file id")?,
                race,
                skeleton.parse().map_err(|_| "Bad skeleton file id")?,
                <[u8; 4]>::try_from(name.as_bytes()).map_err(|_| "Names are four bytes")?,
            ) {
                // The runtime counts such a start as a no-op from the same
                // program-set test, so no entry is the resolved outcome.
                Err(error) if error.starts_with(asset_cache::action_effects::NO_PRESENTATION) => {
                    println!("{spec}: no entry needed ({error})");
                    continue;
                }
                other => other?,
            };
            println!(
                "{spec}: {} programs, {} generators, {} PCM waves, {} semantic points",
                entry.program.as_ref().map_or(0, |p| p.programs.len()),
                entry.particles.generators().len(),
                entry.sounds.len(),
                entry.points.len()
            );
            for s in skipped {
                println!(
                    "  skipped {} at{}: {}",
                    String::from_utf8_lossy(&s.name),
                    s.at,
                    s.reason
                );
            }
            entries.push(entry);
            continue;
        }
        let (model, names) = spec.split_once(':').ok_or("Spec must be <model>:<names>")?;
        let model: u16 = model.parse().map_err(|_| "Bad model id")?;
        let names = names
            .split(',')
            .map(|n| <[u8; 4]>::try_from(n.as_bytes()).map_err(|_| "Names are four bytes"))
            .collect::<Result<Vec<_>, _>>()?;
        let (entry, skipped) =
            asset_cache::action_effects::bake_actor(Path::new(root), model, &names)?;
        println!(
            "model{model} {spec}: {} programs, {} generators, {} PCM waves, {} semantic points",
            entry.program.as_ref().map_or(0, |p| p.programs.len()),
            entry.particles.generators().len(),
            entry.sounds.len(),
            entry.points.len()
        );
        for s in skipped {
            println!(
                "  skipped {} at{}: {}",
                String::from_utf8_lossy(&s.name),
                s.at,
                s.reason
            );
        }
        entries.push(entry);
    }
    entries.sort_by_key(|e| e.key);
    let cache = asset_cache::action_effects::Cache { entries };
    cache.validate()?;
    if Path::new(out).exists() {
        return Err("Output exists; never overwrite a baked cache".into());
    }
    cache.write(Path::new(out))?;
    println!("WROTE {out}");
    Ok(())
}
