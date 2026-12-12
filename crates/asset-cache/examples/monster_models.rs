//! Gate M1 monster models over a private area catalog.
//!
//! * `survey <catalog>` prints, per area and hostile name, the presentation
//!   kind and the cached creature file it renders with.
//! * `bake <owned-root> <catalog> <new-catalog-name>` rebinds every hostile
//!   whose name is in the engine-authored table (`asset_cache::monster_models`)
//!   to that row's converted owned model. It writes new `*-m1.presentation`
//!   and `*-m1.creatures` files, `models-m1/*.creature` and the new catalog
//!   beside the old one; nothing existing is replaced. An optional suffix
//!   (default `-m1`) names the new sidecars (Gate F1 uses `-f1`).
//! * `check <catalog>` lists, per area, every hostile still on a fallback
//!   (Hume stand-in), a model other than its table row, a model shared with a
//!   different species family, or outside the table.
//! * `clips <owned-root> <relative DAT>` lists one owned DAT's motion clips.
//! * `tracks <owned-root> <relative DAT> <tag>` prints one clip's channels
//!   per bone (Gate F1 diagnostic).
//! * `layout <owned-root> <relative DAT>` lists one owned DAT's skeleton,
//!   mesh and motion records in file order (a file with two skeletons).
//! * `probe <owned-root> <model>...` tries every export, then the
//!   ENGINE-AUTHORED fits (`asset_cache::creature::Fit`), on a monster
//!   model's owned file and prints the first that converts with a body above
//!   the floor, its fingerprint and the vertical span of its four poses.
//! * `scan <dir-or-creature>…` poses every converted model through its four
//!   presentation clips and flags stretched meshes for review (Gate F1).
//! * `event-missing <catalog> <event-registry>` (re724) lists every hostile
//!   the catalog draws as a Hume stand-in (no creature binding, no NPC look)
//!   whose table row has no rig in the event creature registry
//!   (`FFXI_EVENT_CREATURES`), which the viewer consults first by name
//!   (`npc_body::creature`); such an actor has no battle pose.
//! * `event-rigs <owned-root> <catalog> <event-registry> <NEW dir>` (re724)
//!   writes a new event registry directory: plain copies of the base
//!   registry's rigs and rows, then one converted owned rig per identity
//!   `event-missing` lists, each checked against its authored fingerprint.
use asset_cache::{
    area_presentation::{Binding, Definition, Kind},
    creature_registry::Registry,
    monster_models::{self, Row},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};
use world_core::area::Role;

const USAGE: &str = "monster_models survey <catalog> | bake <owned-root> <catalog> <new-catalog-name> [-suffix] | check <catalog> | clips <owned-root> <relative DAT> | tracks <owned-root> <relative DAT> <tag> | scan <dir-or-creature>... | event-missing <catalog> <event-registry> | event-rigs <owned-root> <catalog> <event-registry> <NEW dir> | probe <owned-root> <model>... | layout <owned-root> <relative DAT>";

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["survey", catalog] => survey(Path::new(catalog)),
        ["bake", owned, catalog, name] => bake(Path::new(owned), Path::new(catalog), name, "-m1"),
        ["bake", owned, catalog, name, suffix] if suffix.starts_with('-') => {
            bake(Path::new(owned), Path::new(catalog), name, suffix)
        }
        ["check", catalog] => check(Path::new(catalog)),
        ["clips", root, relative] => clips(Path::new(root), relative),
        ["meshes", root, relative] => meshes(Path::new(root), relative),
        ["layout", root, relative] => layout(Path::new(root), relative),
        ["tracks", root, relative, tag] => tracks(Path::new(root), relative, tag),
        ["scan", dirs @ ..] if !dirs.is_empty() => scan(dirs),
        ["event-missing", catalog, registry] => {
            for (area, name, row) in event_missing(Path::new(catalog), Path::new(registry))? {
                println!(
                    "MISSING\t{area}\t{name}\t{} {}\t{:016x}",
                    row.model.map_or("-".into(), |m| m.to_string()),
                    row.source,
                    row.identity
                );
            }
            Ok(())
        }
        ["probe", owned, models @ ..] if !models.is_empty() => probe(Path::new(owned), models),
        ["event-rigs", owned, catalog, registry, out] => event_rigs(
            Path::new(owned),
            Path::new(catalog),
            Path::new(registry),
            Path::new(out),
        ),
        _ => Err(USAGE.into()),
    }
}

/// One catalog row: the area name and its eight tab-separated columns.
struct Entry {
    fields: Vec<String>,
}
impl Entry {
    fn name(&self) -> &str {
        &self.fields[0]
    }
    fn column(&self, i: usize) -> Option<&str> {
        self.fields.get(i).map(String::as_str).filter(|c| *c != "-")
    }
}

/// Catalog directory, raw lines and the parsed area row of each line.
type Catalog = (PathBuf, Vec<String>, Vec<Option<Entry>>);
fn catalog(path: &Path) -> Result<Catalog, String> {
    let root = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let lines: Vec<String> = text.lines().map(String::from).collect();
    if lines.first().map(String::as_str) != Some("FFXI_AREAS_V1") {
        return Err("Expected FFXI_AREAS_V1 catalog.".into());
    }
    let entries = lines
        .iter()
        .map(|l| {
            (!l.is_empty() && !l.starts_with('#') && l != "FFXI_AREAS_V1").then(|| Entry {
                fields: l.split('\t').map(String::from).collect(),
            })
        })
        .collect();
    Ok((root, lines, entries))
}

fn header_identity(path: &Path) -> Option<u64> {
    use std::io::Read;
    let mut b = [0u8; 20];
    std::fs::File::open(path).ok()?.read_exact(&mut b).ok()?;
    (&b[..8] == b"FFXICREA").then(|| u64::from_le_bytes(b[12..20].try_into().unwrap()))
}

/// Area, presentation and registered-model paths for one catalog row.
struct Loaded {
    area: world_core::area::Definition,
    presentation: Definition,
    files: BTreeMap<u64, PathBuf>,
}
fn load(root: &Path, entry: &Entry) -> Result<Loaded, String> {
    let area = asset_cache::area::read(&root.join(&entry.fields[2]))?;
    let presentation = asset_cache::area_presentation::read(&root.join(&entry.fields[4]), &area)?;
    let files = match entry.column(7) {
        Some(c) => Registry::references(&root.join(c))?.into_iter().collect(),
        None => BTreeMap::new(),
    };
    Ok(Loaded {
        area,
        presentation,
        files,
    })
}

fn survey(path: &Path) -> Result<(), String> {
    let (root, _, entries) = catalog(path)?;
    let mut known = BTreeMap::new();
    for dir in [root.clone(), root.join("models"), root.join("models-m1")] {
        let Ok(list) = std::fs::read_dir(&dir) else {
            continue;
        };
        for p in list.flatten().map(|e| e.path()) {
            if p.extension().is_some_and(|x| x == "creature") {
                if let Some(id) = header_identity(&p) {
                    known
                        .entry(id)
                        .or_insert_with(Vec::new)
                        .push(p.strip_prefix(&root).unwrap().display().to_string());
                }
            }
        }
    }
    for entry in entries.iter().flatten() {
        let l = load(&root, entry)?;
        let mut rows: BTreeMap<(String, String), usize> = BTreeMap::new();
        for b in l.presentation.bindings() {
            let actor = l.area.actor(b.id).ok_or("binding without actor")?;
            if actor.role != Role::Hostile {
                continue;
            }
            let model = match b.kind {
                Kind::BundledBat | Kind::BundledCreature => format!(
                    "bundled:{}",
                    known
                        .get(&l.presentation.creature())
                        .map(|v| v.join("|"))
                        .unwrap_or(format!("{:016x}", l.presentation.creature()))
                ),
                Kind::RegisteredCreature => l
                    .files
                    .get(&b.model)
                    .map(|p| p.strip_prefix(&root).unwrap_or(p).display().to_string())
                    .unwrap_or(format!("?{:016x}", b.model)),
                Kind::BundledHumeHostile => "HUME-STAND-IN".into(),
                _ => continue,
            };
            *rows
                .entry((actor.name.clone(), format!("{model} x{:.2}", b.scale)))
                .or_default() += 1;
        }
        for ((name, model), n) in rows {
            println!(
                "{}\t{name}\t{n}\t{model}\t{}",
                entry.name(),
                entry.fields[4]
            );
        }
    }
    Ok(())
}

fn with_suffix(column: &str, suffix: &str) -> String {
    let p = Path::new(column);
    let stem = p.file_stem().unwrap_or_default().to_string_lossy();
    let ext = p.extension().unwrap_or_default().to_string_lossy();
    format!("{stem}{suffix}.{ext}")
}

fn bake(owned: &Path, path: &Path, name: &str, suffix: &str) -> Result<(), String> {
    if name.contains('/') || !name.ends_with(".areas") {
        return Err("New catalog name must be a plain *.areas file name.".into());
    }
    let table = monster_models::table()?;
    let (root, lines, entries) = catalog(path)?;
    let out = root.join(name);
    if out.exists() {
        return Err(format!("{} exists; nothing is replaced", out.display()));
    }
    std::fs::create_dir_all(root.join("models-m1")).map_err(|e| e.to_string())?;
    // Convert each referenced model once; an existing cache must match exactly.
    let mut models: BTreeMap<u64, String> = BTreeMap::new();
    let mut convert = |row: &Row| -> Result<String, String> {
        if let Some(file) = models.get(&row.identity) {
            return Ok(file.clone());
        }
        let file = format!("models-m1/{}", row.cache_name());
        let target = root.join(&file);
        if target.exists() {
            if header_identity(&target) != Some(row.identity)
                || asset_cache::creature::Creature::read(&target)?.identity()? != row.identity
            {
                return Err(format!("{} exists with another model", target.display()));
            }
        } else {
            row.load(owned, &root)?.write(&target)?;
        }
        models.insert(row.identity, file.clone());
        Ok(file)
    };
    let mut output = Vec::new();
    let mut changed_areas = 0;
    let mut rebound = 0;
    for (line, entry) in lines.iter().zip(&entries) {
        let Some(entry) = entry else {
            output.push(line.clone());
            continue;
        };
        let l = load(&root, entry)?;
        let mut bindings = Vec::new();
        let mut paths: BTreeMap<u64, String> = BTreeMap::new();
        let mut changed = false;
        for b in l.presentation.bindings() {
            let actor = l.area.actor(b.id).ok_or("binding without actor")?;
            let row = (actor.role == Role::Hostile)
                .then(|| monster_models::lookup(&table, &actor.name))
                .flatten();
            let binding = match row {
                Some(row) => {
                    paths.insert(row.identity, convert(row)?);
                    Binding {
                        id: b.id,
                        kind: Kind::RegisteredCreature,
                        model: row.identity,
                        scale: row.scale,
                        yaw: b.yaw,
                    }
                }
                None => *b,
            };
            changed |= binding != *b;
            rebound += usize::from(binding != *b);
            if matches!(
                binding.kind,
                Kind::RegisteredCreature | Kind::RegisteredCreatureNpc
            ) && !paths.contains_key(&binding.model)
            {
                let source = l
                    .files
                    .get(&binding.model)
                    .ok_or("Kept registered model missing from the old registry")?;
                let relative = source
                    .strip_prefix(&root)
                    .map_err(|_| "Kept registered model outside the catalog directory")?;
                paths.insert(binding.model, relative.display().to_string());
            }
            bindings.push(binding);
        }
        if !changed {
            output.push(line.clone());
            continue;
        }
        let any = |kinds: &[Kind]| bindings.iter().any(|b| kinds.contains(&b.kind));
        let bat = if any(&[Kind::BundledBat, Kind::BundledCreature]) {
            l.presentation.creature()
        } else {
            0
        };
        let hume = if any(&[
            Kind::BundledHume,
            Kind::BundledHumeAlternate,
            Kind::BundledHumeHostile,
        ]) {
            l.presentation.hume()
        } else {
            0
        };
        let def = Definition::new_with_hume(&l.area, bat, hume, bindings)?;
        let mut fields = entry.fields.clone();
        fields.resize(8, "-".into());
        let presentation = with_suffix(&fields[4], suffix);
        // Several areas may share one old registry; each new one is per area,
        // named after the area's own (unique) presentation.
        let registry = presentation.replace(".presentation", ".creatures");
        if !presentation.ends_with(".presentation") || registry == presentation {
            return Err(format!("{}: unexpected presentation name", entry.name()));
        }
        let mut manifest = String::from("FFXI_CREATURES_V1\n");
        for (identity, file) in &paths {
            manifest.push_str(&format!("{identity:016x}\t{file}\n"));
        }
        asset_cache::area_presentation::write(&root.join(&presentation), &def)?;
        write_new(&root.join(&registry), manifest.as_bytes())?;
        let read = Registry::read(&root.join(&registry))?;
        let required: BTreeSet<u64> = def
            .bindings()
            .iter()
            .filter(|b| {
                matches!(
                    b.kind,
                    Kind::RegisteredCreature | Kind::RegisteredCreatureNpc
                )
            })
            .map(|b| b.model)
            .collect();
        if required != read.identities().collect() {
            return Err(format!("{}: registry/presentation mismatch", entry.name()));
        }
        fields[4] = presentation;
        fields[7] = registry;
        output.push(fields.join("\t"));
        changed_areas += 1;
    }
    let mut text = output.join("\n");
    text.push('\n');
    write_new(&out, text.as_bytes())?;
    println!(
        "PASS baked {changed_areas} areas, {rebound} hostile bindings, {} models -> {}",
        models.len(),
        out.display()
    );
    Ok(())
}

/// re724: every (area, hostile, table row) the catalog draws as a Hume
/// stand-in whose row's identity the event creature registry lacks.
fn event_missing(
    catalog_path: &Path,
    registry: &Path,
) -> Result<Vec<(String, String, Row)>, String> {
    let table = monster_models::table()?;
    let have: BTreeSet<u64> = Registry::references(registry)?
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    let (root, _, entries) = catalog(catalog_path)?;
    let mut out = Vec::new();
    for entry in entries.iter().flatten() {
        let l = load(&root, entry)?;
        let mut seen = BTreeSet::new();
        for b in l.presentation.bindings() {
            let actor = l.area.actor(b.id).ok_or("binding without actor")?;
            if actor.role != Role::Hostile || b.kind != Kind::BundledHumeHostile {
                continue;
            }
            let look = world_core::npc_look::look(actor.id).is_some_and(|e| {
                matches!(e.appearance, world_core::npc_look::Appearance::Body { .. })
            });
            let row = monster_models::lookup(&table, &format!("entity:{:08x}", actor.id))
                .or_else(|| monster_models::lookup(&table, &actor.name));
            if let (false, Some(row)) = (look, row) {
                if !have.contains(&row.identity) && seen.insert(actor.name.clone()) {
                    out.push((entry.name().to_string(), actor.name.clone(), row.clone()));
                }
            }
        }
        // re807: the quest monsters an event calls up in this area
        // (`world_core::quest_spawns`) are never in its population; the
        // viewer draws them with their entity row's rig from this registry.
        // re916: a fished monster draws with the area's own rig of its look
        // (the viewer's `resident_stream::Stream::register_fished_rigs`).
        for s in world_core::quest_spawns::zone_spawns(l.area.binding().area_ordinal)
            .filter(|s| s.caller != world_core::quest_spawns::Caller::Fished)
        {
            let row = monster_models::lookup(&table, &format!("entity:{:08x}", s.id))
                .ok_or_else(|| format!("quest monster {:08x} has no entity row", s.id))?;
            if !have.contains(&row.identity) && seen.insert(s.name.clone()) {
                out.push((entry.name().to_string(), s.name.clone(), row.clone()));
            }
        }
        // re924: the event-only cast with a model of its own
        // (`world_core::lsb_npcs::event_cast`: Lilisette, Count Bifrons, the
        // Shadow Lord and the demons of the Peculiar Glint scenes); the
        // viewer draws each with its entity row's rig from this registry.
        for (id, name, model) in world_core::lsb_npcs::event_cast(l.area.binding().area_ordinal) {
            let row = monster_models::lookup(&table, &format!("entity:{id:08x}"))
                .ok_or_else(|| format!("event actor {id:08x} {name} has no entity row"))?;
            if row.model != Some(model) {
                return Err(format!(
                    "event actor {id:08x} {name}: entity row model {:?}, LandSandBoat look {model}",
                    row.model
                ));
            }
            if !have.contains(&row.identity) && seen.insert(name.to_string()) {
                out.push((entry.name().to_string(), name.to_string(), row.clone()));
            }
        }
    }
    Ok(out)
}

fn event_rigs(
    owned: &Path,
    catalog_path: &Path,
    registry: &Path,
    out: &Path,
) -> Result<(), String> {
    let missing = event_missing(catalog_path, registry)?;
    std::fs::create_dir(out)
        .map_err(|e| format!("{}: must be a new directory: {e}", out.display()))?;
    let name = registry.file_name().ok_or("registry file name")?;
    let mut manifest = String::from("FFXI_CREATURES_V1\n");
    let mut files = BTreeSet::new();
    for (identity, source) in Registry::references(registry)? {
        let file = source
            .file_name()
            .ok_or("rig file name")?
            .to_string_lossy()
            .into_owned();
        if !files.insert(file.clone()) {
            return Err(format!("{file}: duplicate rig file name"));
        }
        std::fs::copy(&source, out.join(&file)).map_err(|e| e.to_string())?;
        manifest.push_str(&format!("{identity:016x}\t{file}\n"));
    }
    let mut added = BTreeSet::new();
    for (area, actor, row) in &missing {
        if !added.insert(row.identity) {
            continue;
        }
        let file = row.cache_name();
        if !files.insert(file.clone()) {
            return Err(format!("{file}: rig file name already used"));
        }
        row.load(owned, Path::new("."))?.write(&out.join(&file))?;
        manifest.push_str(&format!("{:016x}\t{file}\n", row.identity));
        println!(
            "ADDED\t{file}\t{:016x}\tfirst {area} / {actor}",
            row.identity
        );
    }
    write_new(&out.join(name), manifest.as_bytes())?;
    let read = Registry::read(&out.join(name))?;
    println!(
        "PASS {} rigs ({} added for {} hostiles) -> {}",
        read.identities().count(),
        added.len(),
        missing.len(),
        out.join(name).display()
    );
    Ok(())
}

/// re756: for each owned model id, its DAT (the slot `formats::ftable::model_slot` of the model, re767, through
/// the owned slot tables), its rigs, mesh parts, clip tags and textures, and
/// the first explicit export that converts it (owned, owned-stationary,
/// owned-hidden-defeat, owned-interactable, owned-npc) with the converted
/// fingerprint.
/// One tab-separated `PROBE` or `FAIL` line per model; read only.
fn probe(owned: &Path, models: &[&str]) -> Result<(), String> {
    use asset_cache::creature::Creature;
    let root = owned.canonicalize().map_err(|e| e.to_string())?;
    let tables = formats::ftable::FileTables::open(&root).map_err(|e| e.to_string())?;
    for m in models {
        let model: u16 = m.parse().map_err(|_| format!("model id {m}"))?;
        let Some(file) = tables.resolve(formats::ftable::model_slot(model) as usize) else {
            println!("FAIL\t{model}\t-\tno owned slot");
            continue;
        };
        let relative = file.relative_path();
        let bytes = std::fs::read(root.join(&relative)).map_err(|e| e.to_string())?;
        let rigs = formats::skeleton::collect(&bytes)
            .map(|r| r.iter().map(|s| s.bones.len()).collect::<Vec<_>>())
            .unwrap_or_default();
        let parts = formats::skinned::collect(&bytes).map_or(0, |p| p.len());
        let mut tags: Vec<String> = formats::motion::collect(&bytes)
            .unwrap_or_default()
            .iter()
            .map(|c| String::from_utf8_lossy(&c.tag).into_owned())
            .collect();
        tags.sort();
        tags.dedup();
        let textures = formats::texture::textures(&bytes).map_or(0, |t| t.len());
        type Load = fn(&Path, &Path) -> Result<Creature, asset_cache::character::CharacterError>;
        let attempts: [(&str, Load); 8] = [
            ("owned", Creature::load_owned_candidate),
            ("owned-stationary", Creature::load_owned_stationary),
            ("owned-hidden-defeat", Creature::load_owned_hidden_defeat),
            ("owned-layered", Creature::load_owned_layered),
            ("owned-battle-stance", Creature::load_owned_battle_stance),
            ("owned-death-overlay", Creature::load_owned_death_overlay),
            ("owned-interactable", Creature::load_owned_interactable),
            ("owned-npc", Creature::load_owned_npc),
        ];
        let mut errors = Vec::new();
        let mut done = false;
        // An assembled look (a part file with no rig of its own) is tried
        // on the base model its `init` routine names.
        match Creature::assembled_base(&root, Path::new(&relative)) {
            Ok(Some((base, base_file))) => {
                for rule in monster_models::ASSEMBLED_RULES {
                    let export = monster_models::Export::Assembled(rule);
                    match export.load(&root, Path::new(&relative)) {
                        Ok(c) => {
                            println!(
                                "PROBE\t{model}\t{relative}\t{}\t{:016x}\tbase={base} {base_file}\tparts={parts}\ttextures={textures}\t{}",
                                export.name(),
                                c.identity()?,
                                idle_span(&c)?,
                            );
                            done = true;
                            break;
                        }
                        Err(e) => errors.push(format!("{}: {e}", export.name())),
                    }
                }
                if !done {
                    println!(
                        "FAIL\t{model}\t{relative}\tbase={base} {base_file}\t{}",
                        errors.join("; ")
                    );
                }
                continue;
            }
            Ok(None) => {}
            Err(e) => errors.push(format!("assembled: {e}")),
        }
        // ENGINE-AUTHORED fits (`asset_cache::creature::Fit`), tried after
        // the plain hostile exports and before the friendly ones: the
        // surfaced stance set of a burrowing rig, and for a rig with no
        // `at00` the first full-rig `at?0` clip in tag order, else its
        // battle stance `btl0` when it has attack clips but none covers the
        // rig.
        let clips = formats::motion::collect(&bytes).unwrap_or_default();
        let bones = formats::skeleton::collect(&bytes)
            .ok()
            .and_then(|r| r.first().map(|s| s.bones.len()));
        let full = |tag: &[u8]| {
            clips
                .iter()
                .any(|c| c.tag == tag && Some(c.bones.len()) == bones)
        };
        let has_at00 = clips.iter().any(|c| c.tag == *b"at00");
        let mut attack: Vec<[u8; 4]> = clips
            .iter()
            .map(|c| c.tag)
            .filter(|t| t[..2] == *b"at" && t[3] == b'0' && full(t))
            .collect();
        attack.sort();
        let strike = if has_at00 {
            None
        } else if let Some(first) = attack.first() {
            Some(*first)
        } else if clips.iter().any(|c| c.tag[..2] == *b"at") && full(b"btl0") {
            Some(*b"btl0")
        } else {
            None
        };
        let mut fits = vec![asset_cache::creature::Fit {
            strike: None,
            surfaced: true,
            ..Default::default()
        }];
        if strike.is_some() {
            fits.push(asset_cache::creature::Fit {
                strike,
                surfaced: false,
                ..Default::default()
            });
            fits.push(asset_cache::creature::Fit {
                strike,
                surfaced: true,
                ..Default::default()
            });
        }
        let below = |c: &Creature| -> bool {
            c.mesh(asset_cache::creature::Motion::Idle, 0.)
                .ok()
                .and_then(|m| m.bounds())
                .is_some_and(|b| b.max[1] < 0.)
        };
        let mut tries: Vec<(String, Result<Creature, String>)> = Vec::new();
        let plain = |export: &str, load: Load| {
            (
                export.to_string(),
                load(&root, Path::new(&relative)).map_err(|e| e.to_string()),
            )
        };
        for (export, load) in attempts.into_iter().take(6) {
            tries.push(plain(export, load));
        }
        for export in [
            monster_models::Export::Owned,
            monster_models::Export::OwnedStationary,
            monster_models::Export::OwnedHiddenDefeat,
        ] {
            for fit in &fits {
                tries.push((
                    format!("{}{}", export.name(), fit.suffix()),
                    export
                        .load_fitted(&root, Path::new(&relative), *fit)
                        .map_err(|e| e.to_string()),
                ));
            }
        }
        for (export, load) in attempts.into_iter().skip(6) {
            tries.push(plain(export, load));
        }
        for (export, loaded) in tries {
            match loaded {
                Ok(c) if below(&c) => {
                    errors.push(format!("{export}: idle pose wholly below the origin"))
                }
                Ok(c) => {
                    println!(
                        "PROBE\t{model}\t{relative}\t{export}\t{:016x}\trigs={rigs:?}\tparts={parts}\ttextures={textures}\t{}\tclips={}",
                        c.identity()?,
                        idle_span(&c)?,
                        tags.join(",")
                    );
                    done = true;
                    break;
                }
                Err(e) => errors.push(format!("{export}: {e}")),
            }
        }
        if !done {
            println!(
                "FAIL\t{model}\t{relative}\t{}\trigs={rigs:?}\tparts={parts}\ttextures={textures}\tclips={}",
                errors.join("; "),
                tags.join(",")
            );
        }
    }
    Ok(())
}

fn write_new(path: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .and_then(|mut f| f.write_all(bytes))
        .map_err(|e| format!("{}: {e}", path.display()))
}

fn check(path: &Path) -> Result<(), String> {
    let table = monster_models::table()?;
    let family_of: BTreeMap<u64, &str> = table
        .iter()
        .map(|r| (r.identity, r.family.as_str()))
        .collect();
    let (root, _, entries) = catalog(path)?;
    let mut totals: BTreeMap<&str, usize> = BTreeMap::new();
    for entry in entries.iter().flatten() {
        let l = load(&root, entry)?;
        let mut seen: BTreeMap<(String, &str), String> = BTreeMap::new();
        // Species families rendering each model in this area.
        let mut families: BTreeMap<u64, BTreeSet<String>> = BTreeMap::new();
        let model_of = |b: &Binding| match b.kind {
            Kind::BundledBat | Kind::BundledCreature => l.presentation.creature(),
            _ => b.model,
        };
        for b in l.presentation.bindings() {
            let actor = l.area.actor(b.id).ok_or("binding without actor")?;
            if actor.role != Role::Hostile || b.kind == Kind::BundledHumeHostile {
                continue;
            }
            let family = monster_models::lookup(&table, &actor.name)
                .map(|r| r.family.clone())
                .unwrap_or_else(|| "unmapped".into());
            families.entry(model_of(b)).or_default().insert(family);
        }
        for b in l.presentation.bindings() {
            let actor = l.area.actor(b.id).ok_or("binding without actor")?;
            if actor.role != Role::Hostile {
                continue;
            }
            let row = monster_models::lookup(&table, &actor.name);
            let model = model_of(b);
            let shared = families.get(&model).is_some_and(|f| f.len() > 1)
                || (row.is_none() && family_of.contains_key(&model));
            let look = world_core::npc_look::look(actor.id)
                .filter(|e| matches!(e.appearance, world_core::npc_look::Appearance::Body { .. }));
            let (status, detail) = if let (Kind::BundledHumeHostile, Some(look)) = (b.kind, look) {
                // Gate F1: a humanoid opponent drawn through the NPC look
                // table (the viewer's npc_body path), not the plain Hume.
                (
                    "NPC-LOOK",
                    format!(
                        "{} {:?} ({:?})",
                        look.preset,
                        look.appearance_body(),
                        look.confidence
                    ),
                )
            } else if b.kind == Kind::BundledHumeHostile {
                ("FALLBACK", "Hume stand-in".to_string())
            } else if shared {
                (
                    "SHARED",
                    format!(
                        "{model:016x} also renders {:?}",
                        families.get(&model).cloned().unwrap_or_default()
                    ),
                )
            } else if let Some(row) = row {
                if model == row.identity {
                    ("OK", format!("model {} ({})", row.cache_name(), row.family))
                } else {
                    (
                        "WRONG",
                        format!("{model:016x}, table {:016x}", row.identity),
                    )
                }
            } else {
                ("KEPT", format!("{model:016x} (outside the M1 table)"))
            };
            seen.insert((actor.name.clone(), status), detail);
        }
        for ((name, status), detail) in seen {
            *totals.entry(status).or_default() += 1;
            if status != "OK" {
                println!("{status}\t{}\t{name}\t{detail}", entry.name());
            }
        }
    }
    println!(
        "monster-model check (area/species pairs): {}",
        totals
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join(" ")
    );
    Ok(())
}

/// Read-only list of the owned motion clips (tag, frames, bone count) in one DAT.
/// re767: every type-0x2a mesh record of one owned DAT: its header words,
/// the five section entries (offset, length in bytes), the vertex count
/// table and the reader's verdict.
fn meshes(root: &Path, relative: &str) -> Result<(), String> {
    let root = root.canonicalize().map_err(|e| e.to_string())?;
    let path = root
        .join(relative)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if !path.starts_with(&root) {
        return Err("Owned DAT path".into());
    }
    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
    let word = |p: &[u8], o: usize| {
        p.get(o..o + 2)
            .map_or(0, |b| u16::from_le_bytes([b[0], b[1]]))
    };
    let long = |p: &[u8], o: usize| {
        p.get(o..o + 4)
            .map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    for r in formats::rom::walk_chunks(&bytes).map_err(|e| e.to_string())? {
        if r.declared & 127 != 0x2a {
            continue;
        }
        let start = r.payload_at();
        let p = &bytes[start..(start + r.region().saturating_sub(16)).min(bytes.len())];
        let sections: Vec<(u32, u32)> = (0..5)
            .map(|i| (long(p, 6 + i * 6) * 2, u32::from(word(p, 10 + i * 6)) * 2))
            .collect();
        let counts = sections
            .get(2)
            .map(|(at, len)| {
                (0..(*len as usize / 2))
                    .map(|k| word(p, *at as usize + k * 2))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let verdict = formats::skinned::parse_record(&bytes, &r)
            .map(|m| format!("ok vertices={} faces={}", m.vertices.len(), m.faces.len()))
            .unwrap_or_else(|e| format!("refused: {e}"));
        println!(
            "{}\tat={:#x}\tlen={}\theader={:04x} {:04x} {:04x}\tsections={sections:?}\tcounts={counts:?}\t{verdict}",
            r.tag_str(),
            r.offset,
            p.len(),
            word(p, 0),
            word(p, 2),
            word(p, 4)
        );
    }
    Ok(())
}

/// One owned DAT's skeleton, mesh and motion records in file order (offset,
/// kind, tag, size), so a file holding two skeletons shows which records
/// follow which.
fn layout(root: &Path, relative: &str) -> Result<(), String> {
    let root = root.canonicalize().map_err(|e| e.to_string())?;
    let path = root
        .join(relative)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if !path.starts_with(&root) {
        return Err("Owned DAT path".into());
    }
    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
    let mut rows = Vec::new();
    let skeletons = formats::skeleton::collect(&bytes).map_err(|e| e.to_string())?;
    for (i, s) in skeletons.iter().enumerate() {
        let bones: Vec<String> = s
            .bones
            .iter()
            .map(|b| format!("{}:{:?}", b.parent, b.translation))
            .collect();
        rows.push((
            s.record_offset,
            format!(
                "skeleton#{i}\t{}\tbones={}\tsame-as-first={}\theader={:#x}\ttail={}\t{}",
                String::from_utf8_lossy(&s.tag),
                s.bones.len(),
                s.bones == skeletons[0].bones,
                s.header_word,
                s.opaque_tail_len,
                bones[..bones.len().min(4)].join(" ")
            ),
        ));
    }
    for m in formats::skinned::collect(&bytes).map_err(|e| e.to_string())? {
        let top = m.bone_palette.iter().max().copied().unwrap_or(0);
        rows.push((
            m.record_offset,
            format!(
                "mesh\t{}\tvertices={}\tfaces={}\tpalette={} max={top}",
                String::from_utf8_lossy(&m.tag),
                m.vertices.len(),
                m.faces.len(),
                m.bone_palette.len()
            ),
        ));
    }
    for c in formats::motion::collect(&bytes).map_err(|e| e.to_string())? {
        let top = c.bones.iter().map(|b| b.bone_index).max().unwrap_or(0);
        rows.push((
            c.record_offset,
            format!(
                "motion\t{}\tbones={} max={top}",
                String::from_utf8_lossy(&c.tag),
                c.bones.len()
            ),
        ));
    }
    rows.sort_by_key(|r| r.0);
    for (offset, row) in rows {
        println!("{offset:#09x}\t{row}");
    }
    Ok(())
}

/// The vertical span of a converted rig's four presentation poses at their
/// first frame (`idle_y=min..max` first): a body wholly below 0 stands under
/// the floor.
fn idle_span(c: &asset_cache::creature::Creature) -> Result<String, String> {
    use asset_cache::creature::Motion;
    let mut spans = Vec::new();
    for (name, motion) in [
        ("idle", Motion::Idle),
        ("move", Motion::Move),
        ("strike", Motion::Strike),
        ("downed", Motion::Downed),
    ] {
        let mesh = c.mesh(motion, 0.).map_err(|e| e.to_string())?;
        spans.push(mesh.bounds().map_or(format!("{name}_y=empty"), |b| {
            format!("{name}_y={:.2}..{:.2}", b.min[1], b.max[1])
        }));
    }
    Ok(spans.join(" "))
}

fn clips(root: &Path, relative: &str) -> Result<(), String> {
    let root = root.canonicalize().map_err(|e| e.to_string())?;
    let path = root
        .join(relative)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if !path.starts_with(&root)
        || std::fs::metadata(&path).map_err(|e| e.to_string())?.len() > 16 << 20
    {
        return Err("Owned DAT path or size".into());
    }
    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
    let rigs = formats::skeleton::collect(&bytes).map_err(|e| e.to_string())?;
    println!(
        "rigs={} bones={:?}",
        rigs.len(),
        rigs.iter().map(|r| r.bones.len()).collect::<Vec<_>>()
    );
    for clip in formats::motion::collect(&bytes).map_err(|e| e.to_string())? {
        println!(
            "{}\tframes={}\tbones={}",
            String::from_utf8_lossy(&clip.tag),
            clip.frame_count,
            clip.bones.len()
        );
    }
    Ok(())
}

/// Per bone of one clip: each translation/scale channel as `kind:value` or
/// the sampled range (diagnostic for stretched poses).
fn tracks(root: &Path, relative: &str, tag: &str) -> Result<(), String> {
    let root = root.canonicalize().map_err(|e| e.to_string())?;
    let path = root
        .join(relative)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if !path.starts_with(&root) {
        return Err("Owned DAT path".into());
    }
    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
    let rig = formats::skeleton::collect(&bytes).map_err(|e| e.to_string())?;
    let show = |t: &formats::motion::Track| match (t.reference, t.samples.is_empty()) {
        (0x8000_0000, _) => "M".to_string(),
        (_, true) => format!("c{:.3}", t.constant),
        (_, false) => {
            let lo = t.samples.iter().copied().fold(f32::MAX, f32::min);
            let hi = t.samples.iter().copied().fold(f32::MIN, f32::max);
            format!("[{lo:.3},{hi:.3}]")
        }
    };
    for clip in formats::motion::collect(&bytes).map_err(|e| e.to_string())? {
        if String::from_utf8_lossy(&clip.tag) != tag {
            continue;
        }
        println!(
            "{tag} frames={} timing={} header={:#x}",
            clip.frame_count, clip.timing, clip.header_word
        );
        for b in &clip.bones {
            let bind = &rig[0].bones[b.bone_index as usize];
            println!(
                "bone {:3} parent {:3} bindT {:?} bindR {:?} | R {} | T {} | S {}",
                b.bone_index,
                bind.parent,
                bind.translation,
                bind.rotation,
                b.rotation.iter().map(show).collect::<Vec<_>>().join(" "),
                b.translation.iter().map(show).collect::<Vec<_>>().join(" "),
                b.scale.iter().map(show).collect::<Vec<_>>().join(" ")
            );
        }
    }
    Ok(())
}

/// Stretch metrics of one posed mesh against a reference pose of the same
/// creature: the largest triangle-edge length ratio, the share of edges
/// stretched past 4x, and the bounding-box diagonal ratio.
fn stretch(reference: &engine::mesh::MeshData, posed: &engine::mesh::MeshData) -> (f32, f32, f32) {
    let edge = |m: &engine::mesh::MeshData, a: u32, b: u32| {
        let p = |i: u32| glam::Vec3::from_array(m.vertices[i as usize].position);
        p(a).distance(p(b))
    };
    let (mut worst, mut stretched, mut edges) = (1f32, 0usize, 0usize);
    for t in reference.indices.as_chunks::<3>().0 {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            let base = edge(reference, a, b);
            if base < 0.01 {
                continue;
            }
            let ratio = edge(posed, a, b) / base;
            edges += 1;
            worst = worst.max(ratio);
            stretched += usize::from(ratio > 4.);
        }
    }
    let diagonal = |m: &engine::mesh::MeshData| {
        m.bounds()
            .map(|b| glam::Vec3::from_array(b.max).distance(glam::Vec3::from_array(b.min)))
            .unwrap_or(0.)
    };
    (
        worst,
        stretched as f32 / edges.max(1) as f32,
        diagonal(posed) / diagonal(reference).max(1e-4),
    )
}

/// Pose every `*.creature` in the given directories through all four
/// presentation clips at every half frame and flag stretched meshes (an
/// automated check for smeared clips).
fn scan(dirs: &[&str]) -> Result<(), String> {
    use asset_cache::creature::{Creature, Motion};
    let mut files = Vec::new();
    for dir in dirs {
        let path = Path::new(dir);
        if path.is_file() {
            files.push(path.to_path_buf());
            continue;
        }
        for p in std::fs::read_dir(path)
            .map_err(|e| format!("{dir}: {e}"))?
            .flatten()
        {
            if p.path().extension().is_some_and(|x| x == "creature") {
                files.push(p.path());
            }
        }
    }
    files.sort();
    let mut flagged = 0;
    for file in &files {
        let creature = match Creature::read(file) {
            Ok(c) => c,
            Err(e) => {
                println!("{}\tUNREADABLE\t{e}", file.display());
                continue;
            }
        };
        let reference = creature.mesh(Motion::Idle, 0.).map_err(|e| e.to_string())?;
        let mut line = Vec::new();
        let mut bad = false;
        for (name, motion) in [
            ("idle", Motion::Idle),
            ("move", Motion::Move),
            ("attack", Motion::Strike),
            ("death", Motion::Downed),
        ] {
            let period = creature.period(motion).map_err(|e| e.to_string())?;
            let (mut worst, mut share, mut diag, mut at) = (1f32, 0f32, 1f32, 0f32);
            let mut frame = 0f32;
            while frame <= period {
                let mesh = creature.mesh(motion, frame).map_err(|e| e.to_string())?;
                let (w, s, d) = stretch(&reference, &mesh);
                if s > share || (s == share && w > worst) {
                    (worst, share, at) = (w, s, frame);
                }
                diag = diag.max(d);
                frame += 0.5;
            }
            // A smear stretches a visible share of the surface, not one sliver.
            let smeared = share > 0.005 || diag > 2.5;
            bad |= smeared;
            line.push(format!(
                "{name}:{}{worst:.1}x/{:.1}%@{at}/box{diag:.2}",
                if smeared { "SMEAR " } else { "" },
                share * 100.
            ));
        }
        flagged += usize::from(bad);
        println!(
            "{}\t{}\t{}",
            file.file_name().unwrap().to_string_lossy(),
            if bad { "FLAG" } else { "ok" },
            line.join("\t")
        );
    }
    // Flags are for review: tongues, tendrils and curling bodies legitimately
    // stretch a few long edges (Gate F1 reviewed every flag on contact sheets).
    println!(
        "scanned {} models, {flagged} flagged for review",
        files.len()
    );
    Ok(())
}
