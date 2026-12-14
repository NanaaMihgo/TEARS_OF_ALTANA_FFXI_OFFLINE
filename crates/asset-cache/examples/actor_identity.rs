//! Writes `crates/asset-cache/src/actor_identity.tsv`
//! (`asset_cache::actor_identity`) to stdout.
//!
//! `actor_identity [sources] [<plan-dir>]` reads every `*.area-plan` in `<plan-dir>`
//! (default `scripts/game-recipe/world`) and, from the install at
//! FFXI_DATA_DIR (the reference install the plans were written against),
//! each by-id actor's name fingerprint and rank among its zone's rows of
//! that name. With `sources` it writes `src/name_sources.tsv` instead: the
//! fingerprints of the install's area-name table and of each entity-name
//! table a plan reads. It writes nothing else.
use std::path::PathBuf;

fn main() -> Result<(), String> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let sources = args.first().is_some_and(|a| a == "sources");
    if sources {
        args.remove(0);
    }
    let dir = args
        .first()
        .cloned()
        .unwrap_or_else(|| "scripts/game-recipe/world".into());
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?);
    let tables = formats::ftable::FileTables::open(&root).map_err(|e| e.to_string())?;
    let mut paths: Vec<_> = std::fs::read_dir(&dir)
        .map_err(|e| format!("{dir}: {e}"))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "area-plan"))
        .collect();
    paths.sort();
    let plans = paths
        .iter()
        .map(|p| std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display())))
        .collect::<Result<Vec<_>, _>>()?;
    let slot = |slot: u32| {
        let found = tables
            .resolve(slot as usize)
            .ok_or_else(|| format!("the install does not resolve slot {slot}"))?;
        std::fs::read(formats::ftable::FileTables::path_for(&root, &found))
            .map_err(|e| e.to_string())
    };
    if sources {
        let areas = slot(formats::entity_names::AREA_NAME_SLOT as u32)?;
        let s = asset_cache::actor_identity::survey_sources(&plans, &areas, slot)?;
        print!("{}", asset_cache::actor_identity::render_sources(&s));
        return Ok(());
    }
    let rows = asset_cache::actor_identity::survey(&plans, slot)?;
    print!("{}", asset_cache::actor_identity::render(&rows));
    Ok(())
}
