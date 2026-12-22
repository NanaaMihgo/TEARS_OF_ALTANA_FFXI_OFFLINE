//! Text plans of the area catalog's row files (`asset_cache::world_plan`).
//!
//! `world_plan bake <bundle.bin> <plan-dir> <out-dir> <world-rigs.tsv>
//! <event-creatures.tsv> <registry|-> <area> <objective|-> <presentation|->
//! <loot|-> <shop|->` bakes one catalog row: each named file `<name>` from
//! the plan `<plan-dir>/<name>-plan`, written as `<out-dir>/<name>` (new
//! files only). The install is FFXI_DATA_DIR (its entity-name and area-name
//! tables); the bundle gives the scene, collision and bundled rigs; the
//! registry (the row's `.creatures`, rigs beside it) the registered rigs.
//! In place of `<world-rigs.tsv>` the builder gives the package's
//! `rigs.keys` (`rig_recipe::Keys`), so a plan's rig key names the rig the
//! player's install baked, under whatever fingerprint it gave. An actor this install cannot give (its id is not one named row of the
//! install's entity-name table, or its rig is not in the registry because
//! the rig bake skipped it) is left out with its objective target,
//! presentation and loot rows (`world_plan::bake_area_leaving_out`): a `SKIP`
//! line and a `compat` row (`actor <area> <id> off`) on stderr say so; but an
//! actor whose id names another entity on this install is found again by
//! its identity (`actor_identity`: its name and its rank among the rows of
//! that name), else its LandSandBoat name, and kept with that row (a `RESOLVED` line and a `compat` row
//! `actor-id <area> <id> resolved`; the builder lists them in
//! `.build/resolved-ids.tsv`). On the
//! install the plans were written against nothing is left out and the files
//! are exactly the strict bake's.
//!
//! `world_plan export <catalog.areas> <package-dir> <world-rigs.tsv>
//! <event-creatures.tsv> <NEW out-dir> [<area file>...]` writes the plans
//! of every catalog row (or the rows of the named `.area` files) whose files
//! are beside the catalog, reading the bundles and registries from the
//! package, and bakes each plan back in memory: one line per file,
//! `identical` or `DIFFERS` with the reason. Exit status 1 when any differs.
//!
//! `world_plan looks <recipe-dir> <NEW out-dir>` writes the presentation
//! plans of `<recipe-dir>/world` that miss a line for a field spawn of their
//! area, with the missing lines added. Run it after a change that adds field
//! spawns, and copy the plans over the old ones. It needs no install.
use asset_cache::{
    area_presentation,
    bundle::ExplorationBundle,
    creature_registry::Registry,
    world_plan::{self, LeftOut, Names, Resolved, Rigs},
};
use formats::client_profile::{compat_line, CompatStatus};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use world_core::{area::Definition as Area, collision::CollisionWorld};

fn read(path: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|e| format!("read {}: {e}", path.display()))
}
fn text(path: &Path) -> Result<String, String> {
    String::from_utf8(read(path)?).map_err(|_| format!("{} is not UTF-8", path.display()))
}

fn collision(bundle: &ExplorationBundle) -> CollisionWorld {
    CollisionWorld::new(
        bundle
            .terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
    )
}

/// The install's entity-name table of a slot and its area-name table.
struct Install {
    root: PathBuf,
    tables: formats::ftable::FileTables,
    areas: Vec<u8>,
}
impl Install {
    fn open() -> Result<Self, String> {
        let root =
            PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?)
                .canonicalize()
                .map_err(|e| e.to_string())?;
        let tables = formats::ftable::FileTables::open(&root).map_err(|e| e.to_string())?;
        let mut install = Self {
            root,
            tables,
            areas: Vec::new(),
        };
        install.areas = install.slot(
            formats::entity_names::AREA_NAME_SLOT,
            formats::entity_names::AREA_MAX_BYTES,
        )?;
        Ok(install)
    }
    fn slot(&self, slot: usize, bound: usize) -> Result<Vec<u8>, String> {
        let found = self
            .tables
            .resolve(slot)
            .ok_or_else(|| format!("the install does not resolve slot {slot}"))?;
        let bytes = read(&formats::ftable::FileTables::path_for(&self.root, &found))?;
        if bytes.len() > bound {
            return Err(format!("slot {slot} exceeds its bound"));
        }
        Ok(bytes)
    }
    fn entities(&self, slot: u32) -> Result<Vec<u8>, String> {
        self.slot(slot as usize, formats::entity_names::MAX_BYTES)
    }
    /// The entity-name table a population plan names (its `slot`, else the
    /// zone's own).
    fn plan_entities(&self, plan: &str) -> Result<Vec<u8>, String> {
        let word = |key: &str| {
            plan.lines()
                .find_map(|l| l.strip_prefix(key))
                .map(str::trim)
                .map(str::to_owned)
        };
        let slot = match word("slot ") {
            Some(s) => s.parse().map_err(|_| "plan slot")?,
            None => {
                let ordinal: u32 = word("ordinal ")
                    .ok_or("the plan names no ordinal")?
                    .parse()
                    .map_err(|_| "plan ordinal")?;
                formats::entity_names::zone_slot(ordinal)
            }
        };
        self.entities(slot)
    }
}

/// The registered rigs' identities by reference: the rig a reference names
/// (`Rigs`) must be one the registry lists, whose file it reads and checks.
struct RigIdentities {
    by_path: Vec<(PathBuf, u64)>,
    base: PathBuf,
}
impl RigIdentities {
    fn open(registry: Option<&Path>) -> Result<Self, String> {
        let Some(registry) = registry else {
            return Ok(Self {
                by_path: Vec::new(),
                base: PathBuf::new(),
            });
        };
        Registry::read(registry)?; // every rig file against its fingerprint
        let base = registry
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."))
            .canonicalize()
            .map_err(|e| e.to_string())?;
        let by_path = Registry::references(registry)?
            .into_iter()
            .map(|(identity, path)| (path, identity))
            .collect();
        Ok(Self { by_path, base })
    }
    fn identity(&self, rigs: &Rigs, reference: &str) -> Result<u64, String> {
        let rel = rigs
            .path(reference)
            .ok_or_else(|| format!("no rig row is {reference:?}"))?;
        let path = self
            .base
            .join(rel)
            .canonicalize()
            .map_err(|e| format!("rig {rel}: {e}"))?;
        self.by_path
            .iter()
            .find(|(p, _)| *p == path)
            .map(|(_, i)| *i)
            .ok_or_else(|| format!("the area's creature registry does not list {rel}"))
    }
}

/// One catalog row's files: area, objective, presentation, loot, shop
/// (`None` for `-`).
struct Row<'a> {
    area: &'a str,
    objective: Option<&'a str>,
    presentation: Option<&'a str>,
    loot: Option<&'a str>,
    shop: Option<&'a str>,
}

struct Baked {
    area: Area,
    files: Vec<(String, Vec<u8>)>,
    /// The listed actors left out (a tolerant bake only).
    left: Vec<LeftOut>,
    /// The listed actors found again by name (a tolerant bake only).
    resolved: Vec<Resolved>,
    /// The hostile actors standing in for an objective whose targets were
    /// all left out (`world_plan::objective_on_this_install`).
    stand_ins: Vec<u32>,
}

/// The actors of a presentation plan whose registered rig is not in the
/// build (the rig bake skipped it), with the reason.
fn missing_rigs(
    presentation: &str,
    rigs: &Rigs,
    registered: &RigIdentities,
) -> BTreeMap<u32, String> {
    let mut out = BTreeMap::new();
    for line in presentation.lines().skip(1) {
        let words: Vec<_> = line.split_whitespace().collect();
        let [id, kind, ..] = words.as_slice() else {
            continue;
        };
        let Some(reference) = kind
            .strip_prefix("creature:")
            .or_else(|| kind.strip_prefix("npc-creature:"))
        else {
            continue;
        };
        let id = id
            .strip_prefix("0x")
            .and_then(|h| u32::from_str_radix(h, 16).ok());
        if let (Some(id), Err(e)) = (id, registered.identity(rigs, reference)) {
            out.insert(id, format!("its rig {reference} is not in the build ({e})"));
        }
    }
    out
}

/// Bake a row from its plans (`plan(name)` gives the plan text of file
/// `name`). `tolerant`: a listed actor that does not resolve on this install
/// (`world_plan::bake_area_leaving_out`) or whose rig is not in the build is
/// left out, with the other plans' rows for it; otherwise every actor must
/// resolve.
#[allow(clippy::too_many_arguments)]
fn bake_row(
    row: &Row,
    plan: &dyn Fn(&str) -> Result<String, String>,
    install: &Install,
    bundle: &ExplorationBundle,
    world: &CollisionWorld,
    rigs: &Rigs,
    registered: &RigIdentities,
    tolerant: bool,
) -> Result<Baked, String> {
    let area_plan = plan(row.area)?;
    let entities = install.plan_entities(&area_plan)?;
    let names = Names {
        entities: &entities,
        areas: &install.areas,
    };
    let (area, left, resolved) = if tolerant {
        let leave = match row.presentation {
            Some(name) => missing_rigs(&plan(name)?, rigs, registered),
            None => BTreeMap::new(),
        };
        world_plan::bake_area_leaving_out(&area_plan, bundle.zone, world, names, &leave)
    } else {
        world_plan::bake_area(&area_plan, bundle.zone, world, names)
            .map(|a| (a, Vec::new(), Vec::new()))
    }
    .map_err(|e| format!("{}: {e}", row.area))?;
    let ids: BTreeSet<u32> = left.iter().map(|l| l.id).collect();
    // The objective's, presentation's and loot's rows for a left-out actor
    // go with it (the shop names its keeper only: it fails if that is gone).
    let whole = plan;
    let plan = |name: &str| -> Result<String, String> {
        let text = whole(name)?;
        Ok(if ids.is_empty() || Some(name) == row.shop {
            text
        } else {
            world_plan::without_actors(&text, &ids)
        })
    };
    let mut files = vec![(row.area.to_owned(), area.encode())];
    let mut stand_ins = Vec::new();
    if let Some(name) = row.objective {
        let (text, stood) = world_plan::objective_on_this_install(&whole(name)?, &area, &ids)
            .map_err(|e| format!("{name}: {e}"))?;
        let def = world_plan::bake_objective(&text, &area).map_err(|e| format!("{name}: {e}"))?;
        files.push((name.to_owned(), def.encode()));
        stand_ins = stood;
    }
    let mut named = |name: Option<&str>,
                     make: &dyn Fn(&str) -> Result<Vec<u8>, String>|
     -> Result<(), String> {
        if let Some(name) = name {
            let bytes = make(&plan(name)?).map_err(|e| format!("{name}: {e}"))?;
            files.push((name.to_owned(), bytes));
        }
        Ok(())
    };
    named(row.presentation, &|t| {
        let def = world_plan::bake_presentation(
            t,
            &area,
            || {
                bundle
                    .creature
                    .as_ref()
                    .ok_or("the bundle has no selected creature rig")?
                    .identity()
            },
            || bundle.character.identity(),
            |r| registered.identity(rigs, r),
        )?;
        Ok(def.encode())
    })?;
    named(row.loot, &|t| {
        world_plan::bake_loot(t, &area).map(|d| d.encode())
    })?;
    named(row.shop, &|t| {
        world_plan::bake_shop(t, &area).map(|d| d.encode())
    })?;
    Ok(Baked {
        area,
        files,
        left,
        resolved,
        stand_ins,
    })
}

fn optional(s: &str) -> Option<&str> {
    (s != "-").then_some(s)
}

fn bake(args: &[String]) -> Result<(), String> {
    let [bundle, plans, out, world_rigs, event_rigs, registry, area, objective, presentation, loot, shop] =
        args
    else {
        return Err(usage());
    };
    let install = Install::open()?;
    let bundle = ExplorationBundle::read(Path::new(bundle))?;
    let world = collision(&bundle);
    let rigs = Rigs::parse(&text(Path::new(world_rigs))?, &text(Path::new(event_rigs))?)?;
    let registered = RigIdentities::open(optional(registry).map(Path::new))?;
    let row = Row {
        area,
        objective: optional(objective),
        presentation: optional(presentation),
        loot: optional(loot),
        shop: optional(shop),
    };
    let plans = Path::new(plans);
    let baked = bake_row(
        &row,
        &|name| text(&plans.join(format!("{name}-plan"))),
        &install,
        &bundle,
        &world,
        &rigs,
        &registered,
        true,
    )?;
    for r in &baked.resolved {
        eprintln!(
            "RESOLVED {} plan line {}: actor {:#010x} is row {} {:?} (install id {:#010x}) {}",
            row.area,
            r.line,
            r.id,
            r.row,
            r.name,
            r.install_id,
            r.how.word()
        );
        eprintln!(
            "{}",
            compat_line(
                "actor-id",
                &format!("{} {:#010x}", row.area, r.id),
                CompatStatus::Resolved,
                &format!(
                    "install id {:#010x} row {} name {:?}: found by its LandSandBoat name",
                    r.install_id, r.row, r.name
                )
            )
        );
    }
    for left in &baked.left {
        let at = match left.line {
            0 => "field spawn".to_owned(),
            n => format!("plan line {n}"),
        };
        eprintln!(
            "SKIP {} {at}: actor {:#010x} left out: {}",
            row.area, left.id, left.reason
        );
        eprintln!(
            "{}",
            compat_line(
                "actor",
                &format!("{} {:#010x}", row.area, left.id),
                CompatStatus::Off,
                &format!("{at}: {}", left.reason)
            )
        );
    }
    if !baked.stand_ins.is_empty() {
        let ids: Vec<_> = baked
            .stand_ins
            .iter()
            .map(|id| format!("{id:#010x}"))
            .collect();
        eprintln!(
            "STAND-IN {}: every objective target was left out; the hostile actors nearest the giver stand in: {}",
            row.area,
            ids.join(" ")
        );
        eprintln!(
            "{}",
            compat_line(
                "objective",
                row.area,
                CompatStatus::Degraded,
                &format!(
                    "every listed target was left out; the nearest hostile actors stand in: {}",
                    ids.join(" ")
                )
            )
        );
    }
    let out = Path::new(out);
    for (name, bytes) in &baked.files {
        let path = out.join(name);
        if path.exists() {
            return Err(format!("{} exists; never overwrite a bake", path.display()));
        }
        std::fs::write(&path, bytes).map_err(|e| format!("write {}: {e}", path.display()))?;
    }
    println!(
        "PASS {} area={:016x} actors={} files={}",
        row.area,
        baked.area.identity(),
        baked.area.actors().len(),
        baked.files.len()
    );
    Ok(())
}

fn looks(args: &[String]) -> Result<(), String> {
    let [recipe, out] = args else {
        return Err(usage());
    };
    let (recipe, out) = (Path::new(recipe), Path::new(out));
    let world = recipe.join("world");
    std::fs::create_dir(out).map_err(|e| format!("{}: must be new: {e}", out.display()))?;
    let rigs = Rigs::parse(
        &text(&recipe.join("world-rigs.tsv"))?,
        &text(&recipe.join("event-creatures.tsv"))?,
    )?;
    let (mut plans, mut added) = (0, 0);
    for line in text(&world.join("world.areas"))?.lines().skip(1) {
        let c: Vec<&str> = line.split('\t').collect();
        if line.starts_with('#') || c.len() != 8 || c[4] == "-" {
            continue;
        }
        let name = format!("{}-plan", c[4]);
        let presentation = text(&world.join(&name))?;
        let area = text(&world.join(format!("{}-plan", c[2])))?;
        let missing = world_plan::field_spawns_without_look(&area, &presentation)
            .map_err(|e| format!("{}: {e}", c[2]))?;
        if missing.is_empty() {
            continue;
        }
        let plan = world_plan::with_field_looks(&presentation, &missing, &rigs)
            .map_err(|e| format!("{name}: {e}"))?;
        std::fs::write(out.join(&name), plan).map_err(|e| e.to_string())?;
        println!("{name}: {} added", missing.len());
        plans += 1;
        added += missing.len();
    }
    println!("PASS looks: {added} lines in {plans} plans");
    Ok(())
}

fn export(args: &[String]) -> Result<bool, String> {
    let [catalog, package, world_rigs, event_rigs, out, only @ ..] = args else {
        return Err(usage());
    };
    let catalog = Path::new(catalog);
    let dir = catalog.parent().unwrap_or(Path::new("."));
    let package = Path::new(package);
    let out = Path::new(out);
    std::fs::create_dir(out).map_err(|e| format!("{}: must be new: {e}", out.display()))?;
    let install = Install::open()?;
    let rigs = Rigs::parse(&text(Path::new(world_rigs))?, &text(Path::new(event_rigs))?)?;
    let source = text(catalog)?;
    let (mut identical, mut differs) = (0, 0);
    for line in source
        .lines()
        .skip(1)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let c: Vec<&str> = line.split('\t').collect();
        if c.len() != 8 {
            return Err(format!("catalog row has {} columns: {line:?}", c.len()));
        }
        if !only.is_empty() && !only.iter().any(|o| o == c[2]) {
            continue;
        }
        let row = Row {
            area: c[2],
            objective: optional(c[3]),
            presentation: optional(c[4]),
            loot: optional(c[5]),
            shop: optional(c[6]),
        };
        let bundle = ExplorationBundle::read(&package.join(c[1]))?;
        let world = collision(&bundle);
        let registry = optional(c[7]).map(|r| package.join(r));
        let registered = RigIdentities::open(registry.as_deref())?;
        // The plans of the shipped files.
        let original = Area::decode(&read(&dir.join(row.area))?)?;
        let entities = install.entities(original.binding().entity_slot)?;
        let names = Names {
            entities: &entities,
            areas: &install.areas,
        };
        let mut plans: Vec<(String, Vec<u8>, String)> = Vec::new();
        let area_plan = world_plan::export_area(&original, &world, names)
            .map_err(|e| format!("{}: {e}", row.area))?;
        plans.push((row.area.into(), original.encode(), area_plan));
        let side = |name: Option<&str>,
                    export: &dyn Fn(&[u8]) -> Result<String, String>|
         -> Result<Option<(String, Vec<u8>, String)>, String> {
            let Some(name) = name else { return Ok(None) };
            let bytes = read(&dir.join(name))?;
            let plan = export(&bytes).map_err(|e| format!("{name}: {e}"))?;
            Ok(Some((name.to_owned(), bytes, plan)))
        };
        plans.extend(side(row.objective, &|b| {
            Ok(world_plan::export_objective(
                &world_core::area_objective::Definition::decode(b, &original)?,
            ))
        })?);
        plans.extend(side(row.presentation, &|b| {
            world_plan::export_presentation(
                &area_presentation::Definition::decode(b, &original)?,
                |f| rigs.reference(f).map(str::to_owned),
            )
        })?);
        plans.extend(side(row.loot, &|b| {
            Ok(world_plan::export_loot(
                &world_core::area_loot::Definition::decode(b, &original)?,
            ))
        })?);
        plans.extend(side(row.shop, &|b| {
            world_plan::export_shop(
                &world_core::area_shop::Definition::decode(b, &original)?,
                &original,
            )
        })?);
        for (name, _, plan) in &plans {
            std::fs::write(out.join(format!("{name}-plan")), plan).map_err(|e| e.to_string())?;
        }
        // Bake them back.
        let baked = bake_row(
            &row,
            &|name| {
                plans
                    .iter()
                    .find(|p| p.0 == name)
                    .map(|p| p.2.clone())
                    .ok_or_else(|| format!("no plan {name}"))
            },
            &install,
            &bundle,
            &world,
            &rigs,
            &registered,
            false,
        );
        for (name, bytes, _) in &plans {
            let verdict = match &baked {
                Err(e) => format!("bake failed: {e}"),
                Ok(b) => match b.files.iter().find(|f| f.0 == *name) {
                    Some((_, ours)) if ours == bytes => String::new(),
                    Some((_, ours)) => {
                        let at = ours.iter().zip(bytes).position(|(a, b)| a != b);
                        format!(
                            "{} bytes vs {}; first difference at {at:?}",
                            ours.len(),
                            bytes.len()
                        )
                    }
                    None => "not baked".into(),
                },
            };
            if verdict.is_empty() {
                identical += 1;
                println!("identical\t{name}");
            } else {
                differs += 1;
                println!("DIFFERS\t{name}\t{verdict}");
            }
        }
    }
    println!("{identical} identical, {differs} differ");
    Ok(differs == 0)
}

fn usage() -> String {
    "world_plan bake <bundle.bin> <plan-dir> <out-dir> <world-rigs.tsv|rigs.keys> <event-creatures.tsv> <registry|-> <area> <objective|-> <presentation|-> <loot|-> <shop|-> | export <catalog.areas> <package-dir> <world-rigs.tsv> <event-creatures.tsv> <NEW out-dir> [<area file>...] | looks <recipe-dir> <NEW out-dir>".into()
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("bake") => bake(&args[1..]),
        Some("looks") => looks(&args[1..]),
        Some("export") => {
            if !export(&args[1..])? {
                std::process::exit(1);
            }
            Ok(())
        }
        _ => Err(usage()),
    }
}
