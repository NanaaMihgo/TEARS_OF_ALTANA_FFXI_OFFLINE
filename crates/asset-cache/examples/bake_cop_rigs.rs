//! Chains of Promathia rig stage (checkpoint 27P). Reads the 126-area
//! `cop-working-r17` stage, never changes it, and writes a NEW catalog
//! directory that carries every r17 file byte for byte (zone bundles, models
//! and caches by hard link; sidecars, rules and route catalogs copied) and
//! adds no zone, actor or passage. It adds:
//! - the owned Omega and Ultima rigs (`models/omega.creature`, monster model
//!   1077, image names `p_omega0`-`2`; `models/ultima.creature`, monster
//!   model 1076, image names `ultima01`-`03`), hard-linked from the rig
//!   candidate after an identity check;
//! - Sealion's Den's `sealions-den-cop8.presentation/.creatures`: the r17
//!   presentation with exactly two bindings re-pointed, Omega and Ultima from
//!   the cached doll stand-in to their owned rigs
//!   (`world_core::promathia_zones::{OMEGA_MODEL, ULTIMA_MODEL}`). Every
//!   other binding, the population (`sealions-den-cop7.area`) and so its
//!   identity are unchanged.
//!
//! Rows that pointed into r17 are re-pointed here; every other row is kept
//! verbatim. Never opens profiles or owned data.
use asset_cache::{
    area,
    area_presentation::{self, Binding, Kind},
    bundle::ExplorationBundle,
    creature::Creature,
};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};
use world_core::{
    content_policies::{self, COP_TELEPORTS},
    cop_missions, landscapes as l,
    promathia_zones::{self as pz, FEARED_FOES, OMEGA_MODEL, ULTIMA_MODEL},
    zilart_zones::DOLL_MODEL,
};

const AREAS: usize = 126;
const CATALOG: &str = "world-cop.areas";
const CONNECTIONS: &str = "world-cop.connections";
const PREDECESSOR_NOTE: &str = "COP-PSOXJA-STAGING.txt";
const NOTE: &str = "COP-RIGS-STAGING.txt";
const STEM: &str = "sealions-den-cop8";
/// The new rigs: (identity, stage file, candidate file).
const RIGS: [(u64, &str, &str); 2] = [
    (OMEGA_MODEL, "models/omega.creature", "omega-1077.creature"),
    (
        ULTIMA_MODEL,
        "models/ultima.creature",
        "ultima-1076.creature",
    ),
];

fn canonical(s: &Path) -> Result<PathBuf, String> {
    s.canonicalize()
        .map_err(|e| format!("{}: {e}", s.display()))
}
fn same_bytes(a: &Path, b: &Path) -> Result<bool, String> {
    Ok(std::fs::read(a).map_err(|e| e.to_string())?
        == std::fs::read(b).map_err(|e| e.to_string())?)
}

fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 3 {
        return Err("bake_cop_rigs COP_R17_STAGE RIG_CANDIDATE_DIR NEW_STAGE_DIR".into());
    }
    let base = canonical(Path::new(&args[0]))?;
    let rigs = canonical(Path::new(&args[1]))?;
    let out = Path::new(&args[2]);
    let parent = canonical(out.parent().ok_or("Output parent")?)?;
    let out = parent.join(
        out.file_name()
            .ok_or("Output needs a fresh directory name")?,
    );
    let repo = canonical(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))?;
    if !parent.starts_with(repo.join("target")) || out.exists() {
        return Err("Use a NEW private stage directory under target/".into());
    }
    if base == out || out.starts_with(&base) || rigs.starts_with(&base) || rigs.starts_with(&out) {
        return Err("The predecessor stage and the rig candidate stay unchanged".into());
    }
    if !base.join(PREDECESSOR_NOTE).is_file()
        || !base.join("psoxja-cop5.area").is_file()
        || base.join(NOTE).exists()
        || base.join(format!("{STEM}.presentation")).exists()
    {
        return Err("Predecessor must be the cop-working-r17 stage".into());
    }
    for (file, source) in [
        (content_policies::COP, "cop-policy.txt"),
        (content_policies::COP_DAWN, "cop-dawn-policy.txt"),
    ] {
        if !same_bytes(
            &base.join(file.name),
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../world-core/content/campaign")
                .join(source)
                .as_path(),
        )? {
            return Err(format!("Predecessor {} differs from the policy", file.name));
        }
    }
    if std::fs::read(base.join(COP_TELEPORTS.name)).map_err(|e| e.to_string())?
        != COP_TELEPORTS.source.as_bytes()
    {
        return Err("Predecessor cop-teleports.rules differs from the policy".into());
    }
    content_policies::validate_definition()?;
    cop_missions::validate_definition()?;

    // 1. Predecessor catalog: every row parsed; rows into r17 re-pointed.
    let mut rows = Vec::new();
    let mut populations = Vec::new();
    let mut den = None;
    for line in std::fs::read_to_string(base.join(CATALOG))
        .map_err(|e| e.to_string())?
        .lines()
    {
        if line.is_empty() || line.starts_with('#') || line == "FFXI_AREAS_V1" {
            rows.push(line.to_owned());
            continue;
        }
        let f = line.split('\t').collect::<Vec<_>>();
        if f.len() != 8 {
            return Err("Unexpected predecessor catalog row".into());
        }
        let population = area::read(Path::new(f[2]))?;
        if population.binding().area_ordinal == l::SEALIONS_DEN {
            if den.is_some() {
                return Err("Two Sealion's Den rows".into());
            }
            den = Some((rows.len(), populations.len(), line.to_owned()));
        }
        rows.push(
            f.iter()
                .map(|col| {
                    let p = Path::new(col);
                    if *col != "-" && p.parent() == Some(base.as_path()) {
                        out.join(p.file_name().unwrap()).display().to_string()
                    } else {
                        (*col).to_owned()
                    }
                })
                .collect::<Vec<_>>()
                .join("\t"),
        );
        populations.push(population);
    }
    if populations.len() != AREAS {
        return Err(format!(
            "Expected the {AREAS}-area cop-working-r17 catalog, found {}",
            populations.len()
        ));
    }
    let every_chapter = |p: &[world_core::area::Definition]| -> Result<bool, String> {
        Ok(pz::validate_psoxja(p)?
            && pz::validate_bibiki(p)?
            && pz::validate_chapter_eight(p)?
            && pz::validate_late(p)?
            && pz::validate_ulmia(p)?
            && pz::validate_louverance(p)?
            && pz::validate_chapter_five(p)?
            && pz::validate_chapter_four(p)?
            && pz::validate_chapter_three(p)?
            && pz::validate_chapter_two(p)?
            && pz::validate_spires(p)?)
    };
    if !every_chapter(&populations)? {
        return Err(
            "Predecessor must carry every Promathia chapter and Pso'Xja's 27O shape".into(),
        );
    }
    world_core::zilart_zones::validate_arenas(&populations)?;
    for (model, file, candidate) in RIGS {
        if base.join(file).exists() {
            return Err(format!("Predecessor already carries {file}"));
        }
        let creature = Creature::read(&rigs.join(candidate))?;
        if creature.identity()? != model {
            return Err(format!("{candidate} rig identity differs"));
        }
        println!("PASS rig {model:016x} {file} ({candidate})");
    }

    // 2. Sealion's Den: the r17 presentation with Omega and Ultima re-pointed
    // from the doll stand-in to their owned rigs; nothing else changes.
    let (row, index, line) = den.ok_or("Predecessor lacks Sealion's Den")?;
    let cols = line.split('\t').collect::<Vec<_>>();
    let population = populations[index].clone();
    let old_path = base.join(Path::new(cols[4]).file_name().ok_or("Presentation")?);
    let old = area_presentation::read(&old_path, &population)?;
    let swaps = [
        (FEARED_FOES[5].id, OMEGA_MODEL),
        (FEARED_FOES[6].id, ULTIMA_MODEL),
    ];
    let mut bindings = old.bindings().to_vec();
    for (id, model) in swaps {
        let b = bindings
            .iter_mut()
            .find(|b| b.id == id)
            .ok_or(format!("Den lacks {id:#010x}"))?;
        if b.kind != Kind::RegisteredCreature || b.model != DOLL_MODEL {
            return Err(format!("{id:#010x} is not on the r17 doll stand-in"));
        }
        b.model = model;
    }
    let visual =
        area_presentation::Definition::new_with_hume(&population, old.bat(), old.hume(), bindings)?;
    let changed = old
        .bindings()
        .iter()
        .zip(visual.bindings())
        .filter(|(a, b)| a != b)
        .map(|(a, b): (&Binding, &Binding)| (a.id, b.model))
        .collect::<Vec<_>>();
    if changed != swaps.to_vec() {
        return Err(format!("Unexpected binding changes {changed:x?}"));
    }
    let mut registry = BTreeMap::new();
    for b in visual.bindings() {
        if matches!(
            b.kind,
            Kind::RegisteredCreature | Kind::RegisteredCreatureNpc
        ) {
            let file = match b.model {
                OMEGA_MODEL => RIGS[0].1.to_owned(),
                ULTIMA_MODEL => RIGS[1].1.to_owned(),
                m => asset_cache::creature_registry::Registry::references(
                    &base.join(Path::new(cols[7]).file_name().ok_or("Registry")?),
                )?
                .into_iter()
                .find(|(id, _)| *id == m)
                .and_then(|(_, p)| p.strip_prefix(&base).ok().map(|p| p.display().to_string()))
                .ok_or(format!("r17 registry lacks {m:016x}"))?,
            };
            registry.insert(b.model, file);
        }
    }
    let registry = registry
        .iter()
        .fold(String::from("FFXI_CREATURES_V1\n"), |s, (id, file)| {
            s + format!("{id:016x}\t{file}\n").as_str()
        });

    // 3. New stage: r17 carried byte for byte, the sidecars and rigs added.
    std::fs::create_dir(&out).map_err(|e| e.to_string())?;
    let mut carried = 0;
    for f in std::fs::read_dir(&base).map_err(|e| e.to_string())? {
        let p = f.map_err(|e| e.to_string())?.path();
        let name = p
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("Stage file name")?
            .to_owned();
        if name == CATALOG {
            continue;
        }
        if p.is_dir() {
            std::fs::create_dir(out.join(&name)).map_err(|e| e.to_string())?;
            for f in std::fs::read_dir(&p).map_err(|e| e.to_string())? {
                let q = f.map_err(|e| e.to_string())?.path();
                if q.is_dir() {
                    return Err(format!("Unexpected nested directory in {name}"));
                }
                std::fs::hard_link(&q, out.join(&name).join(q.file_name().ok_or("Name")?))
                    .map_err(|e| e.to_string())?;
            }
        } else if name.ends_with(".bin") {
            std::fs::hard_link(&p, out.join(&name)).map_err(|e| e.to_string())?;
        } else {
            std::fs::copy(&p, out.join(&name)).map_err(|e| e.to_string())?;
            if !same_bytes(&p, &out.join(&name))? {
                return Err(format!("Carried {name} differs"));
            }
        }
        carried += 1;
    }
    for (_, file, candidate) in RIGS {
        std::fs::hard_link(rigs.join(candidate), out.join(file)).map_err(|e| e.to_string())?;
    }
    let file = |x: &str| out.join(format!("{STEM}.{x}"));
    area_presentation::write(&file("presentation"), &visual)?;
    if area_presentation::read(&file("presentation"), &population)? != visual {
        return Err("Published presentation differs".into());
    }
    std::fs::write(file("creatures"), &registry).map_err(|e| e.to_string())?;
    let parsed = asset_cache::creature_registry::Registry::read(&file("creatures"))?;
    let mut cols = rows[row].split('\t').map(str::to_owned).collect::<Vec<_>>();
    let bundle = ExplorationBundle::read(Path::new(&cols[1]))?;
    visual.validate_registry(
        &population,
        bundle.creature.as_ref(),
        Some(&bundle.character),
        &parsed,
    )?;
    cols[4] = file("presentation").display().to_string();
    cols[7] = file("creatures").display().to_string();
    rows[row] = cols.join("\t");
    std::fs::write(out.join(CATALOG), rows.join("\n") + "\n").map_err(|e| e.to_string())?;
    // The written catalog reads back to exactly the r17 populations.
    let mut reread = Vec::new();
    for line in std::fs::read_to_string(out.join(CATALOG))
        .map_err(|e| e.to_string())?
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#') && *l != "FFXI_AREAS_V1")
    {
        let f = line.split('\t').collect::<Vec<_>>();
        if f.iter()
            .any(|c| Path::new(c).parent() == Some(base.as_path()))
        {
            return Err("A row still points into the predecessor".into());
        }
        reread.push(area::read(Path::new(f[2]))?);
    }
    if reread != populations || !every_chapter(&reread)? {
        return Err("The written catalog's populations differ from r17".into());
    }
    if !same_bytes(&out.join(CONNECTIONS), &base.join(CONNECTIONS))? {
        return Err("The route catalog differs".into());
    }
    std::fs::write(out.join(NOTE), format!("Private Chains of Promathia rig stage (checkpoint 27P), not a published release.\nPredecessor stage: {}\nEvery predecessor file is carried byte for byte (bundles, models and caches by hard link; sidecars, rules and route catalogs copied); rows that pointed into the predecessor are re-pointed here and every other row is verbatim, except Sealion's Den's, which now lists its {STEM} presentation and creature registry (its population, sealions-den-cop7.area, and so its identity are unchanged). No zone, actor or passage is added.\nRebound (presentation only): Omega (row 6) and Ultima (row 7) of One to be Feared, from the cached doll stand-in to their owned rigs. Every other binding is unchanged.\nRigs added (from {}; identities checked): models/omega.creature ({OMEGA_MODEL:016x}; owned infe monster model 1077, ROM3/9/83.DAT, images p_omega0-2) and models/ultima.creature ({ULTIMA_MODEL:016x}; owned genu monster model 1076, ROM3/9/82.DAT, images ultima01-03), both exported with plain creature_cache owned.\nSaves and journals: no population identity changed, so no save or journal is refused by this stage. No profiles were opened.\n", base.display(), rigs.display())).map_err(|e| e.to_string())?;
    println!(
        "PASS Promathia rig stage {}: {} areas / {carried} carried entries; Sealion's Den {:016x} unchanged, presentation {:016x} -> {:016x}; added {STEM} sidecars and {} rigs. No profile changes.",
        out.display(),
        populations.len(),
        population.identity(),
        old.identity(),
        visual.identity(),
        RIGS.len()
    );
    Ok(())
}
