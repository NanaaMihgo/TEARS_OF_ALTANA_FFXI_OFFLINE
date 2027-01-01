//! re717: bake the monster TP move body clips (`FFXIMSMO`) for every model
//! the engine draws a monster with TP moves with: the authored families' and
//! those LandSandBoat's lists give the others (`monster_skills::derived`). `monster_skill_motions NEW.motions` (FFXI_DATA_DIR = owned
//! install). Prints each resolved request; a request no resource answers is
//! reported (the move then plays without a body clip).
//!
//! re721: `monster_skill_motions NEW.motions --reactions BASE.motions` adds
//! to a copy of BASE, for every model of the engine's monster model table
//! and the recorded legacy caches, the clips its battle reactions (`sway`,
//! `gurd`, `pary`, `gur1`) request, keyed by its model file.
use asset_cache::monster_skill_motions::{self as msm, MonsterSkillMotions};
fn reactions(output: &std::path::Path, base: &std::path::Path) -> Result<(), String> {
    let root = std::path::PathBuf::from(
        std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?,
    )
    .canonicalize()
    .map_err(|e| e.to_string())?;
    let mut set = msm::read(base)?;
    let before = set.models.len();
    // re756: one model per converted identity, the first row's in table
    // order (two model ids can convert to the same rig: re756's bomb 280 is
    // the same file content as the table's 281).
    let mut identities: Vec<(u64, u16)> = Vec::new();
    for (identity, model) in asset_cache::monster_models::table()?
        .iter()
        .filter_map(|r| Some((r.identity, r.model?)))
        .chain(
            asset_cache::action_effects::battle::LEGACY_CREATURES
                .iter()
                .map(|(i, m, _)| (*i, *m)),
        )
    {
        if !identities.iter().any(|(i, _)| *i == identity) {
            identities.push((identity, model));
        }
    }
    identities.sort_unstable();
    let mut by_model = std::collections::BTreeMap::new();
    let (mut added, mut clips) = (0, 0);
    for (identity, model) in identities {
        let baked = match by_model.get(&model) {
            Some(b) => b,
            None => {
                // A model the battle cache cannot bake either (no single
                // skeleton) has no reaction clips.
                let (found, report) = match msm::bake_reactions(&root, model) {
                    Ok(baked) => baked,
                    Err(error) => {
                        println!("SKIP model={model}: {error}");
                        (None, Vec::new())
                    }
                };
                for (routine, want, got) in report {
                    println!(
                        "{} model={model} routine={} request={} clip={}",
                        if got.is_some() { "CLIP" } else { "MISSING" },
                        String::from_utf8_lossy(&routine),
                        String::from_utf8_lossy(&want),
                        got.map_or("-".into(), |t| String::from_utf8_lossy(&t).into_owned())
                    );
                }
                by_model.entry(model).or_insert(found)
            }
        };
        if let Some((file, bones, motions)) = baked.clone() {
            let n = motions.len();
            match msm::add_file(&mut set, identity, model, bones, file, motions) {
                Ok(()) => {
                    clips += n;
                    added += 1;
                }
                // re830: re-baked over a cache that already holds them.
                Err(e) if e.contains("already present") => {}
                Err(e) => return Err(e),
            }
        }
    }
    msm::write(output, &set)?;
    if msm::read(output)? != set {
        return Err("Written monster skill motion cache failed roundtrip".into());
    }
    println!(
        "PASS {} models ({before} before, {added} identities gained reaction clips, {clips} clips) -> {}",
        set.models.len(),
        output.display()
    );
    Ok(())
}
/// re830: `monster_skill_motions NEW.motions --trusts` bakes, for every
/// alter ego of the Trust model table (`asset_cache::trust_models`), the
/// body clips its TP moves' effect files ask for (LandSandBoat's mob-skill
/// animations, category 11), keyed by its converted rig identity: the
/// alter ego plays its own owned motion (`FFXI_TRUST_SKILL_MOTIONS`).
fn trusts(output: &std::path::Path) -> Result<(), String> {
    let root = std::path::PathBuf::from(
        std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?,
    )
    .canonicalize()
    .map_err(|e| e.to_string())?;
    let rows = asset_cache::trust_models::table()?;
    let lsb = world_core::lsb_battle::tables();
    let mut set = MonsterSkillMotions::default();
    let mut seen = std::collections::BTreeSet::new();
    for t in world_core::trust::trusts() {
        let Some(row) = asset_cache::trust_models::lookup(&rows, t.model) else {
            println!("SKIP {} model={}: no converted rig", t.name, t.model);
            continue;
        };
        if !seen.insert(row.identity) {
            continue;
        }
        // Every alter ego drawing this rig: their moves' animations.
        let mut animations: Vec<u16> = world_core::trust::trusts()
            .iter()
            .filter(|o| {
                asset_cache::trust_models::lookup(&rows, o.model).map(|r| r.identity)
                    == Some(row.identity)
            })
            .flat_map(|o| o.skills.iter())
            .filter_map(|s| lsb.mob_skills.get(s).map(|m| m.animation))
            .collect();
        animations.sort_unstable();
        animations.dedup();
        let (motions, report) =
            match msm::bake_model(&root, t.model, row.identity, &animations, true) {
                Ok(baked) => baked,
                Err(error) => {
                    println!("SKIP {} model={}: {error}", t.name, t.model);
                    continue;
                }
            };
        for r in report {
            for (want, tag, own) in &r.clips {
                println!(
                    "CLIP {} model={} file={} request={} clip={} from={}",
                    t.name,
                    t.model,
                    r.file,
                    String::from_utf8_lossy(want),
                    String::from_utf8_lossy(tag),
                    if *own { "effect-file" } else { "model" }
                );
            }
            for want in &r.missing {
                println!(
                    "MISSING {} model={} file={} request={}",
                    t.name,
                    t.model,
                    r.file,
                    String::from_utf8_lossy(want)
                );
            }
        }
        if !motions.files.is_empty() {
            set.models.push(motions);
        }
    }
    set.models.sort_by_key(|m| m.identity);
    msm::write(output, &set)?;
    if msm::read(output)? != set {
        return Err("Written trust skill motion cache failed roundtrip".into());
    }
    println!(
        "PASS {} trust models -> {}",
        set.models.len(),
        output.display()
    );
    Ok(())
}
/// One converted rig and the TP moves of every monster drawn with it.
struct Rig {
    /// The first species drawn with it, and the owned model.
    species: &'static str,
    model: u16,
    /// An authored family and its skeleton's bones.
    bones: Option<(&'static str, u16)>,
    /// The moves' animations, and whether an authored family uses each.
    animations: std::collections::BTreeMap<u16, bool>,
}
/// The rigs of the monsters with TP moves, by converted identity: the
/// authored table's species, every species of LandSandBoat's lists under its
/// own row, and each field spawn and called monster under the row it is drawn
/// by (a species can have several models).
fn rigs(
    rows: &[asset_cache::monster_models::Row],
) -> Result<std::collections::BTreeMap<u64, Rig>, String> {
    use asset_cache::monster_models as mm;
    let table = world_core::monster_skills::table();
    let mut rigs = std::collections::BTreeMap::<u64, Rig>::new();
    let mut add = |species: &'static str, family: &'static str, row: &mm::Row, own: bool| {
        // The rig's first model in the table, as `--reactions` takes it (two
        // models can convert to one rig).
        let first = rows.iter().filter(|r| r.identity == row.identity);
        let Some(model) = first.filter_map(|r| r.model).next() else {
            return;
        };
        // A spawn of an authored species can have another model, which need
        // not have the family's skeleton.
        let authored = table.families.iter().find(|f| own && f.name == family);
        let rig = rigs.entry(row.identity).or_insert(Rig {
            species,
            model,
            bones: authored.map(|f| (f.name, f.bones)),
            animations: Default::default(),
        });
        for s in table.skills(family) {
            *rig.animations
                .entry(s.definition().animation)
                .or_insert(false) |= authored.is_some();
        }
    };
    for (species, family) in &table.species {
        let row = mm::lookup(rows, species).ok_or(format!("{species}: no monster model row"))?;
        if row.model.is_none() {
            return Err(format!("{species}: no owned model"));
        }
        add(species, family, row, true);
    }
    for (species, family) in table.derived_species() {
        if let Some(row) = mm::lookup(rows, species) {
            add(species, family, row, false);
        }
    }
    let called = world_core::quest_spawns::table()?
        .iter()
        .map(|s| (s.id, s.name.as_str()));
    for (id, name) in world_core::field_spawns::table()?
        .iter()
        .map(|s| (s.id, s.name.as_str()))
        .chain(called)
    {
        if let (Some(family), Some(row)) = (
            table.family_of_variant(name),
            mm::lookup_actor(rows, id, name),
        ) {
            add(name, family, row, false);
        }
    }
    Ok(rigs)
}
fn main() -> Result<(), String> {
    let output = std::path::PathBuf::from(
        std::env::args()
            .nth(1)
            .ok_or("monster_skill_motions NEW.motions")?,
    );
    if output.exists() {
        return Err("Monster skill motion output already exists".into());
    }
    if std::env::args().nth(2).as_deref() == Some("--trusts") {
        return trusts(&output);
    }
    if std::env::args().nth(2).as_deref() == Some("--reactions") {
        let base = std::env::args()
            .nth(3)
            .ok_or("monster_skill_motions NEW --reactions BASE")?;
        return reactions(&output, std::path::Path::new(&base));
    }
    let root = std::path::PathBuf::from(
        std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?,
    )
    .canonicalize()
    .map_err(|e| e.to_string())?;
    let rows = asset_cache::monster_models::table()?;
    let mut set = MonsterSkillMotions::default();
    let mut moves = msm::MoveFiles::open(&root)?;
    for (identity, rig) in rigs(&rows)? {
        let Rig { species, model, .. } = rig;
        let animations: Vec<u16> = rig.animations.keys().copied().collect();
        // A model a patch changed so that it no longer bakes, or no longer
        // has its family's skeleton, is left out (its moves play without a
        // body clip), with a compat row; the other species still bake. So is
        // an authored family's move that no longer fits.
        let baked = moves
            .bake(model, identity, &animations, false)
            .and_then(|b| match rig.bones {
                Some((family, bones)) if b.0.bones != bones => Err(format!(
                    "model {model} has {} bones, family {family} {bones}",
                    b.0.bones
                )),
                _ => Ok(b),
            })
            .and_then(|(motions, report)| {
                let broken = report
                    .iter()
                    .find_map(|(a, r)| rig.animations[a].then(|| r.as_ref().err()).flatten());
                broken
                    .map_or(Ok(()), |e| Err(e.clone()))
                    .map(|()| (motions, report))
            });
        let (motions, report) = match baked {
            Ok(baked) => baked,
            Err(error) => {
                println!("SKIP {species} model={model}: {error}");
                if rig.bones.is_some() {
                    eprintln!(
                        "{}",
                        formats::client_profile::compat_line(
                            "skill-motions",
                            species,
                            formats::client_profile::CompatStatus::Off,
                            &format!(
                                "{error}; its TP moves play without a body clip on your install"
                            ),
                        )
                    );
                }
                continue;
            }
        };
        for (animation, r) in report {
            let r = match r {
                Ok(r) => r,
                Err(error) => {
                    println!("LEFT OUT {species} model={model} animation={animation}: {error}");
                    continue;
                }
            };
            for (want, tag, own) in &r.clips {
                println!(
                    "CLIP {species} model={model} file={} request={} clip={} from={}",
                    r.file,
                    String::from_utf8_lossy(want),
                    String::from_utf8_lossy(tag),
                    if *own { "effect-file" } else { "model" }
                );
            }
            for want in &r.missing {
                println!(
                    "MISSING {species} model={model} file={} request={}",
                    r.file,
                    String::from_utf8_lossy(want)
                );
            }
        }
        if !motions.files.is_empty() {
            set.models.push(motions);
        }
    }
    msm::write(&output, &set)?;
    if msm::read(&output)? != set {
        return Err("Written monster skill motion cache failed roundtrip".into());
    }
    println!("PASS {} models -> {}", set.models.len(), output.display());
    Ok(())
}
