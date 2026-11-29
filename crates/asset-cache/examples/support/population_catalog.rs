//! Read-only predecessor check before a sequence of additive migrations.
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    path::Path,
};

pub fn check(journal: &world_host::journal::Journal, catalogs: &[&Path]) -> Result<(), String> {
    let career = journal.active().career;
    if !world_core::campaign::nation_play(career.campaign())
        || !career.encounters_enabled()
        || world_core::job_content::rules_for(career)?.level_cap() < 50
    {
        return Err(
            "Upgrade this character with the crests launcher first; no saves changed.".into(),
        );
    }
    let mut allowed = BTreeMap::<u64, BTreeSet<u64>>::new();
    for catalog in catalogs {
        let mut text = String::new();
        std::fs::File::open(catalog)
            .map_err(|e| e.to_string())?
            .take(1_048_577)
            .read_to_string(&mut text)
            .map_err(|e| e.to_string())?;
        if text.len() > 1_048_576 || text.lines().next() != Some("FFXI_AREAS_V1") {
            return Err("Invalid bounded population catalog".into());
        }
        let mut scenes = BTreeSet::new();
        for line in text
            .lines()
            .skip(1)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
        {
            let fields = line.split('\t').collect::<Vec<_>>();
            if !(5..=8).contains(&fields.len()) || fields[2] == "-" {
                return Err("Invalid population catalog row".into());
            }
            let area = asset_cache::area::read(
                &catalog.parent().unwrap_or(Path::new(".")).join(fields[2]),
            )?;
            if !scenes.insert(area.binding().scene)
                || scenes.len() > world_host::journal::MAX_WORLDS
            {
                return Err("Duplicate scene or oversized population catalog".into());
            }
            allowed
                .entry(area.binding().scene)
                .or_default()
                .insert(area.identity());
        }
    }
    let mut matched = 0;
    for (scene, identities) in allowed {
        if let Some(identity) = journal.population_identity(scene) {
            if !identities.contains(&identity) {
                return Err(format!("Unknown predecessor population for {scene:016x}; upgrade with the crests launcher first. No saves changed."));
            }
            matched += 1;
        }
    }
    if matched != journal.world_count() {
        return Err(
            "Journal contains a scene outside the supplied catalogs; no saves changed.".into(),
        );
    }
    Ok(())
}

/// Read only the bounded small definitions used by explicit pack adoption.
pub fn areas(catalog: &Path) -> Result<Vec<world_core::area::Definition>, String> {
    let mut text = String::new();
    std::fs::File::open(catalog)
        .map_err(|e| e.to_string())?
        .take(1_048_577)
        .read_to_string(&mut text)
        .map_err(|e| e.to_string())?;
    if text.len() > 1_048_576 || text.lines().next() != Some("FFXI_AREAS_V1") {
        return Err("Invalid bounded population catalog".into());
    }
    let mut result = Vec::new();
    let mut seen = BTreeSet::new();
    for line in text
        .lines()
        .skip(1)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let f = line.split('\t').collect::<Vec<_>>();
        if !(5..=8).contains(&f.len())
            || f[2] == "-"
            || result.len() >= world_host::journal::MAX_WORLDS
        {
            return Err("Invalid population catalog row/count".into());
        }
        let a = asset_cache::area::read(&catalog.parent().unwrap_or(Path::new(".")).join(f[2]))?;
        world_core::landscapes::validate(&a)?;
        if !seen.insert(a.binding().scene) {
            return Err("Duplicate population catalog scene".into());
        }
        result.push(a);
    }
    Ok(result)
}
