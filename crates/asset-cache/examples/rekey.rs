//! Compare every install-derived expectation the tree commits with an
//! install, and write a report and proposed table changes for review.
//!
//! `rekey --data <install> --out <new folder> [--tree <repository>]`
//!
//! The tree commits values measured on the reference install: the landscape
//! fingerprints (`world_core::landscapes::VERIFIED`), the table revisions the
//! rules bind areas to (Zilart, Promathia and Aht Urhgan zones, Norg, the
//! regional areas), the rig fingerprints of `scripts/game-recipe/world-rigs.tsv`,
//! `scripts/game-recipe/event-creatures.tsv` and
//! `crates/asset-cache/src/monster_models.tsv` (and the registries of
//! `scripts/game-recipe/world-creatures.tsv` that name them), the area plans'
//! actor ids and pinned revisions (`scripts/game-recipe/world/*.area-plan`)
//! and the resident talk lines' message numbers (`world_core::lsb_talk`).
//! This tool recomputes each from the given install and writes, into the new
//! output folder (refused when it exists):
//!
//! - `report.tsv`: one row per expectation, `kind key status committed
//!   install detail`; status `same`, `differ` (the install gives another
//!   value), `missing` (the install cannot give one), or, for rows that are
//!   not expectations of the install, `pinned`, `moved` and `off`. The rigs
//!   the build bakes by key (kinds `rig`, keyed `<source>@<export>`,
//!   `event-rig`, keyed `events/creatures/<file>`, and `registry`) are
//!   `degraded` instead of `differ`: the build still bakes and registers the
//!   rig the install gives (`rig_recipe::Outcome` in the detail), and
//!   `missing` means it is not baked and its actors are left out. A `model`
//!   row (`monster_models.tsv`) that differs stays `differ`: the bakers that
//!   take a model by that table still check its identity.
//! - `summary.txt`: the install's profile, whether it is the reference
//!   install (`owned_tests::reference_check`), the count of each status per
//!   kind, and the rigs degraded and missing.
//! - `proposed/fingerprints.tsv` and `proposed/<file>.changes`: for every
//!   fingerprint that differs, the old and new value, and each committed line
//!   that holds the old one with the line it would become. Nothing is
//!   applied: a table's sort order, a rig's file name and an identity's save
//!   upgrade path need a person's review.
//!
//! It never edits the tree and never reads or writes a save or profile. After
//! the reference install is updated, run it, review the changes, apply the
//! ones you accept, and run the owned tests (`docs/DEVELOPMENT.md`).
use asset_cache::rig_recipe::Outcome;
use asset_cache::{monster_models, rig_recipe};
use formats::ftable::FileTables;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

struct Row {
    kind: &'static str,
    key: String,
    status: &'static str,
    committed: String,
    install: String,
    detail: String,
}

#[derive(Default)]
struct Report {
    rows: Vec<Row>,
    /// Old fingerprint -> new, for the proposed changes.
    rekeyed: BTreeMap<u64, (u64, String)>,
}

impl Report {
    fn push(
        &mut self,
        kind: &'static str,
        key: String,
        status: &'static str,
        committed: String,
        install: String,
        detail: String,
    ) {
        self.rows.push(Row {
            kind,
            key,
            status,
            committed,
            install,
            detail,
        });
    }
    /// A committed fingerprint against what the install gives.
    fn fingerprint(
        &mut self,
        kind: &'static str,
        key: String,
        committed: u64,
        got: Result<u64, String>,
        detail: &str,
    ) {
        match got {
            Ok(f) if f == committed => {
                self.push(kind, key, "same", hex(committed), hex(f), detail.into())
            }
            Ok(f) => {
                self.rekeyed
                    .entry(committed)
                    .or_insert((f, format!("{kind} {key}")));
                self.push(kind, key, "differ", hex(committed), hex(f), detail.into())
            }
            Err(e) => self.push(
                kind,
                key,
                "missing",
                hex(committed),
                "-".into(),
                format!("{detail}{}{e}", if detail.is_empty() { "" } else { "; " }),
            ),
        }
    }
}

impl Report {
    /// A rig the build bakes by its key: the same fingerprint, another one
    /// (`degraded`: still baked and registered, from this install), or
    /// none (`missing`: the build leaves it and its actors out).
    fn rig(
        &mut self,
        kind: &'static str,
        key: String,
        committed: u64,
        got: Result<(u64, Outcome), String>,
        detail: &str,
    ) {
        let sep = if detail.is_empty() { "" } else { "; " };
        match got {
            Ok((f, _)) if f == committed => {
                self.push(kind, key, "same", hex(committed), hex(f), detail.into())
            }
            Ok((f, outcome)) => {
                self.rekeyed
                    .entry(committed)
                    .or_insert((f, format!("{kind} {key}")));
                let why = outcome.detail();
                self.push(
                    kind,
                    key,
                    "degraded",
                    hex(committed),
                    hex(f),
                    format!("{detail}{sep}still baked: {why}"),
                )
            }
            Err(e) => self.push(
                kind,
                key,
                "missing",
                hex(committed),
                "-".into(),
                format!("{detail}{sep}not baked, its actors are left out: {e}"),
            ),
        }
    }
}

fn hex(v: u64) -> String {
    format!("{v:016x}")
}

fn clean(s: &str) -> String {
    s.replace(['\t', '\n', '\r'], " ")
}

fn parallel<T: Sync, R: Send, F: Fn(&T) -> R + Sync>(items: &[T], work: F) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let results: Mutex<Vec<Option<R>>> = Mutex::new((0..items.len()).map(|_| None).collect());
    let threads = std::thread::available_parallelism()
        .map_or(2, |n| n.get())
        .min(4);
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(item) = items.get(i) else { break };
                let r = work(item);
                results.lock().unwrap()[i] = Some(r);
            });
        }
    });
    results
        .into_inner()
        .unwrap()
        .into_iter()
        .map(|r| r.expect("every item runs"))
        .collect()
}

fn read_slot(root: &Path, tables: &FileTables, slot: u32) -> Result<Vec<u8>, String> {
    let found = tables
        .resolve(slot as usize)
        .ok_or_else(|| format!("slot {slot} does not resolve"))?;
    std::fs::read(FileTables::path_for(root, &found))
        .map_err(|e| format!("{}: {e}", found.relative_path()))
}

fn landscapes(root: &Path, report: &mut Report) {
    let reflection = world_core::area::fingerprint(b"FFXI engine world: upward Y reflection v1");
    let got = parallel(&world_core::landscapes::VERIFIED, |l| {
        std::fs::read(root.join(l.source))
            .map(|b| world_core::area::fingerprint(&b) ^ reflection)
            .map_err(|e| e.to_string())
    });
    for (l, got) in world_core::landscapes::VERIFIED.iter().zip(got) {
        report.fingerprint(
            "landscape",
            format!("area {}", l.area),
            l.scene,
            got,
            l.source,
        );
    }
}

fn revisions(root: &Path, tables: &FileTables, report: &mut Report) {
    for r in owned_tests::ruled_revisions() {
        let got = owned_tests::slot_fingerprint(root, tables, r.slot);
        report.fingerprint(
            "revision",
            format!("slot {}", r.slot),
            r.fingerprint,
            got,
            &r.source,
        );
    }
}

/// The area plans: pinned revisions (not expectations of any install) and
/// each listed actor's id, which must be one named row of the install's
/// entity-name table unless the plan gives its row and name.
fn plans(root: &Path, tables: &FileTables, tree: &Path, report: &mut Report) -> Result<(), String> {
    let dir = tree.join("scripts/game-recipe/world");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "area-plan"))
        .collect();
    files.sort();
    for path in files {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut ordinal = None;
        let mut slot = None;
        let mut actors = Vec::new();
        for line in text.lines().skip(1) {
            let f: Vec<&str> = line.split_whitespace().collect();
            match f.as_slice() {
                [] => {}
                [c, ..] if c.starts_with('#') => {}
                ["ordinal", n] => ordinal = n.parse::<u32>().ok(),
                ["slot", n] => slot = n.parse::<u32>().ok(),
                ["entity-revision", v] | ["area-revision", v] => report.push(
                    "pin",
                    format!("{name} {}", f[0]),
                    "pinned",
                    (*v).into(),
                    "-".into(),
                    "an earlier client's table; no install gives it".into(),
                ),
                [id, _, _, _, _, _, _, rest @ ..] => {
                    let overridden = rest
                        .iter()
                        .any(|r| r.starts_with("row=") || r.starts_with("name="));
                    if let Some(id) = parse_id(id) {
                        actors.push((id, overridden));
                    }
                }
                _ => {}
            }
        }
        let Some(ordinal) = ordinal else { continue };
        let slot = slot.unwrap_or(formats::entity_names::zone_slot(ordinal));
        let bytes = read_slot(root, tables, slot);
        let names = bytes
            .as_ref()
            .map_err(Clone::clone)
            .and_then(|b| formats::entity_names::EntityNames::decode(b).map_err(|e| e.to_string()));
        for (id, overridden) in actors {
            let key = format!("{name} {id:#010x}");
            if overridden {
                continue;
            }
            match &names {
                Err(e) => report.push(
                    "actor",
                    key,
                    "missing",
                    "-".into(),
                    "-".into(),
                    format!("slot {slot}: {e}"),
                ),
                Ok(names) => {
                    let rows: Vec<_> = names.candidates(id).collect();
                    match rows.as_slice() {
                        [row] if id > 3 && !row.name_bytes.is_empty() => report.push("actor", key, "same", "-".into(), format!("row {}", row.row), clean(&String::from_utf8_lossy(row.name_bytes))),
                        [] => report.push("actor", key, "differ", "-".into(), "-".into(), "no row has this id; world_plan bake looks it up by its LandSandBoat name".into()),
                        _ => report.push("actor", key, "differ", "-".into(), "-".into(), format!("{} rows or an unnamed row; world_plan bake looks it up by its LandSandBoat name", rows.len())),
                    }
                }
            }
        }
    }
    Ok(())
}

fn parse_id(s: &str) -> Option<u32> {
    match s.strip_prefix("0x") {
        Some(h) => u32::from_str_radix(h, 16).ok(),
        None => s.parse().ok(),
    }
}

/// What a rig key gives on the install (None: it does not convert).
type ByKey = BTreeMap<String, Option<(u64, Outcome)>>;

fn rigs(root: &Path, tree: &Path, report: &mut Report) -> Result<ByKey, String> {
    // fingerprint -> the install's (None: does not convert)
    let mut known: BTreeMap<u64, Option<(u64, Outcome)>> = BTreeMap::new();
    let mut by_key = ByKey::new();
    let path = tree.join("scripts/game-recipe/world-rigs.tsv");
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let rows = rig_recipe::parse(&text)?;
    // As `bake_rigs bake` takes them (rig_recipe::Row::bake_any).
    let got = parallel(&rows, |r: &rig_recipe::Row| {
        let id = |c: Result<asset_cache::creature::Creature, String>| Ok(((), c?.identity()?));
        rig_recipe::resolve(
            r.identity,
            !r.fit.is_empty(),
            id(r.mode.convert_fitted(root, &r.source, r.fit)),
            || id(r.mode.convert(root, &r.source)),
        )
        .map(|((), f, outcome)| (f, outcome))
    });
    for (r, got) in rows.iter().zip(got) {
        known.insert(r.identity, got.as_ref().ok().copied());
        by_key.insert(r.key(), got.as_ref().ok().copied());
        report.rig("rig", r.key(), r.identity, got, &r.path);
    }
    // monster_models.tsv: each distinct conversion once.
    let table = monster_models::table()?;
    let mut distinct: Vec<&monster_models::Row> = Vec::new();
    let mut seen = BTreeSet::new();
    for row in &table {
        if row.export == monster_models::Export::Cache {
            continue;
        }
        if seen.insert((
            row.source.clone(),
            row.export.name(),
            row.fit.suffix(),
            row.identity,
        )) {
            distinct.push(row);
        }
    }
    let got = parallel(&distinct, |r: &&monster_models::Row| {
        r.export
            .load_fitted(root, Path::new(&r.source), r.fit)
            .map_err(|e| e.to_string())
            .and_then(|c| c.identity())
    });
    for (r, got) in distinct.iter().zip(got) {
        known
            .entry(r.identity)
            .or_insert(got.as_ref().ok().map(|f| (*f, Outcome::Rebuilt)));
        report.fingerprint(
            "model",
            r.name.clone(),
            r.identity,
            got,
            &format!("{} {}{}", r.source, r.export.name(), r.fit.suffix()),
        );
    }
    // event-creatures.tsv: identity of the monster_models row its key names.
    let path = tree.join("scripts/game-recipe/event-creatures.tsv");
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    for line in text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.starts_with("identity\t") && !l.is_empty())
    {
        let f: Vec<&str> = line.split('\t').collect();
        let [identity, file, key, _] = f.as_slice() else {
            return Err(format!("event-creatures.tsv: bad line {line:?}"));
        };
        let identity = u64::from_str_radix(identity, 16)
            .map_err(|_| format!("event-creatures.tsv: bad identity {identity}"))?;
        let got = match monster_models::lookup(&table, key) {
            None => Err(format!("monster_models has no row {key}")),
            Some(row) => match known.get(&row.identity) {
                Some(Some((f, _))) if row.identity == identity => Ok((*f, Outcome::Rebuilt)),
                Some(None) => Err("its model does not convert".into()),
                _ if row.identity != identity => Err(format!(
                    "monster_models row {key} records {:016x}",
                    row.identity
                )),
                _ => Err("not converted".into()),
            },
        };
        known.entry(identity).or_insert(got.as_ref().ok().copied());
        by_key.insert(
            format!("events/creatures/{file}"),
            got.as_ref().ok().copied(),
        );
        report.rig(
            "event-rig",
            format!("events/creatures/{file}"),
            identity,
            got,
            key,
        );
    }
    Ok(by_key)
}

/// world-creatures.tsv: each registry row's rig by its key.
fn registries(tree: &Path, known: &ByKey, report: &mut Report) -> Result<(), String> {
    let path = tree.join("scripts/game-recipe/world-creatures.tsv");
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    for line in text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.starts_with("registry\t") && !l.is_empty())
    {
        let [registry, f, rig] = line.split('\t').collect::<Vec<_>>()[..] else {
            return Err(format!("world-creatures.tsv: bad line {line:?}"));
        };
        let committed = u64::from_str_radix(f, 16)
            .map_err(|_| format!("world-creatures.tsv: bad fingerprint {f}"))?;
        let got = match known.get(rig) {
            Some(Some(v)) => Ok(*v),
            Some(None) => Err("its rig does not convert".to_string()),
            None => Err("no rig table names it".to_string()),
        };
        report.rig("registry", format!("{registry} {rig}"), committed, got, "");
    }
    Ok(())
}

/// Resident talk lines: where each LandSandBoat message number's quoted line
/// is on the install (`world_core::lsb_talk::resolve_line`). `same` when it is
/// at its number (or there is nothing to check), `moved` when the viewer
/// shows another number, `off` when it is not near.
fn talk(root: &Path, tables: &FileTables, report: &mut Report) {
    use formats::event::text;
    use world_core::lsb_talk::{quote, resolve_line, scripts, Line, Talk};
    let mut files = BTreeMap::new();
    for script in scripts() {
        let Some(row) = world_core::lsb_npcs::rows()
            .iter()
            .find(|r| r.lsb_id == script.lsb_id)
        else {
            continue;
        };
        let zone = u32::from(script.zone);
        let file = files.entry(zone).or_insert_with(|| {
            let bytes =
                read_slot(root, tables, formats::event::message_file_id_english(zone)).ok()?;
            text::MessageFile::parse(&bytes).ok()
        });
        let Some(file) = file.as_ref() else {
            continue;
        };
        let line = |n: u32| -> Option<String> {
            let tokens = text::tokens(file.get(n as usize)?).ok()?;
            let f = text::format(&tokens, &text::Context::default());
            Some(
                f.pages
                    .iter()
                    .map(|(p, _)| p.replace('\n', " "))
                    .collect::<Vec<_>>()
                    .join(" "),
            )
        };
        for c in script.choices() {
            let Talk::Text { message } = c.talk else {
                continue;
            };
            let key = format!(
                "zone {} actor {:#010x} message {message}",
                script.zone, row.id
            );
            match resolve_line(message, quote(row.id, message), &line) {
                Line::Verified(_) | Line::Unchecked(_) => report.push(
                    "talk",
                    key,
                    "same",
                    message.to_string(),
                    message.to_string(),
                    String::new(),
                ),
                Line::Moved(n) => report.push(
                    "talk",
                    key,
                    "moved",
                    message.to_string(),
                    n.to_string(),
                    "LandSandBoat's number shows another line; the viewer shows the quoted one"
                        .into(),
                ),
                Line::Missing => report.push(
                    "talk",
                    key,
                    "off",
                    message.to_string(),
                    "-".into(),
                    "the quoted line is not near its number; the viewer does not show it".into(),
                ),
            }
        }
    }
}

/// Files a fingerprint may be committed in, relative to the tree.
fn committed_files(tree: &Path) -> Vec<PathBuf> {
    let mut out = vec![
        PathBuf::from("crates/world-core/src/landscapes.rs"),
        PathBuf::from("crates/asset-cache/src/monster_models.tsv"),
        PathBuf::from("scripts/game-recipe/world-rigs.tsv"),
        PathBuf::from("scripts/game-recipe/event-creatures.tsv"),
        PathBuf::from("scripts/game-recipe/world-creatures.tsv"),
    ];
    for dir in [
        "crates/world-core/src",
        "crates/world-core/content",
        "scripts/game-recipe/world",
    ] {
        let mut stack = vec![tree.join(dir)];
        while let Some(d) = stack.pop() {
            let Ok(entries) = std::fs::read_dir(&d) else {
                continue;
            };
            for e in entries.flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else if let Ok(rel) = p.strip_prefix(tree) {
                    if !out.iter().any(|o| o == rel) {
                        out.push(rel.to_path_buf());
                    }
                }
            }
        }
    }
    out.sort();
    out
}

fn proposed(tree: &Path, out: &Path, report: &Report) -> Result<usize, String> {
    let dir = out.join("proposed");
    std::fs::create_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut list = String::from("# old\tnew\tfirst named by\n");
    for (old, (new, by)) in &report.rekeyed {
        let _ = writeln!(list, "{}\t{}\t{}", hex(*old), hex(*new), clean(by));
    }
    std::fs::write(dir.join("fingerprints.tsv"), list).map_err(|e| e.to_string())?;
    let mut files = 0;
    if report.rekeyed.is_empty() {
        return Ok(0);
    }
    for rel in committed_files(tree) {
        let Ok(text) = std::fs::read_to_string(tree.join(&rel)) else {
            continue;
        };
        let mut changes = String::new();
        for (n, line) in text.lines().enumerate() {
            let mut new = line.to_string();
            for (old, (to, _)) in &report.rekeyed {
                new = new.replace(&hex(*old), &hex(*to));
            }
            if new != line {
                let _ = writeln!(changes, "@@ line {}\n-{line}\n+{new}", n + 1);
            }
        }
        if !changes.is_empty() {
            let name = rel.to_string_lossy().replace(['/', '\\'], "__");
            let header = format!("# Proposed changes to {} (not applied; review the table's order, file names and identities).\n", rel.display());
            std::fs::write(
                dir.join(format!("{name}.changes")),
                format!("{header}{changes}"),
            )
            .map_err(|e| e.to_string())?;
            files += 1;
        }
    }
    Ok(files)
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut data = None;
    let mut out = None;
    let mut tree = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut value = || {
            it.next()
                .cloned()
                .ok_or_else(|| format!("{a} needs a value"))
        };
        match a.as_str() {
            "--data" => data = Some(PathBuf::from(value()?)),
            "--out" => out = Some(PathBuf::from(value()?)),
            "--tree" => tree = PathBuf::from(value()?),
            _ => return Err(format!("unknown argument {a}; usage: rekey --data <install> --out <new folder> [--tree <repository>]")),
        }
    }
    let usage = "usage: rekey --data <install> --out <new folder> [--tree <repository>]";
    let root = data.ok_or(usage)?;
    let out = out.ok_or(usage)?;
    if out.exists() {
        return Err(format!(
            "{} exists; rekey writes only to a new folder",
            out.display()
        ));
    }
    let profile = formats::client_profile::ClientProfile::read(&root).map_err(|e| e.0)?;
    let tables = FileTables::open(&root).map_err(|e| e.to_string())?;
    std::fs::create_dir(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    let mut report = Report::default();
    eprintln!("rekey: landscapes");
    landscapes(&root, &mut report);
    eprintln!("rekey: table revisions and area plans");
    revisions(&root, &tables, &mut report);
    plans(&root, &tables, &tree, &mut report)?;
    eprintln!("rekey: rigs");
    let known = rigs(&root, &tree, &mut report)?;
    registries(&tree, &known, &mut report)?;
    eprintln!("rekey: talk lines");
    talk(&root, &tables, &mut report);

    let mut tsv = String::from("kind\tkey\tstatus\tcommitted\tinstall\tdetail\n");
    for r in &report.rows {
        let _ = writeln!(
            tsv,
            "{}\t{}\t{}\t{}\t{}\t{}",
            r.kind,
            clean(&r.key),
            r.status,
            r.committed,
            r.install,
            clean(&r.detail)
        );
    }
    std::fs::write(out.join("report.tsv"), tsv).map_err(|e| e.to_string())?;
    let changed = proposed(&tree, &out, &report)?;

    let mut counts: BTreeMap<(&str, &str), usize> = BTreeMap::new();
    for r in &report.rows {
        *counts.entry((r.kind, r.status)).or_default() += 1;
    }
    let differences = report
        .rows
        .iter()
        .filter(|r| matches!(r.status, "differ" | "missing" | "degraded"))
        .count();
    let rigs = |status: &str| {
        report
            .rows
            .iter()
            .filter(|r| matches!(r.kind, "rig" | "event-rig") && r.status == status)
            .count()
    };
    let mut summary = String::new();
    for line in profile.install_lines() {
        let _ = writeln!(summary, "{line}");
    }
    let _ = writeln!(
        summary,
        "reference install: {}",
        match owned_tests::reference_check(&root) {
            Ok(()) => "yes".to_string(),
            Err(why) => format!("no ({why})"),
        }
    );
    for ((kind, status), n) in &counts {
        let _ = writeln!(summary, "{kind}\t{status}\t{n}");
    }
    let _ = writeln!(summary, "differences\t{differences}");
    let _ = writeln!(
        summary,
        "rigs degraded (another fingerprint, still baked)\t{}",
        rigs("degraded")
    );
    let _ = writeln!(
        summary,
        "rigs missing (not baked, their actors left out)\t{}",
        rigs("missing")
    );
    let _ = writeln!(summary, "fingerprints to rekey\t{}", report.rekeyed.len());
    let _ = writeln!(summary, "files with proposed changes\t{changed}");
    std::fs::write(out.join("summary.txt"), &summary).map_err(|e| e.to_string())?;
    print!("{summary}");
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("rekey: {e}");
        std::process::exit(1);
    }
}
