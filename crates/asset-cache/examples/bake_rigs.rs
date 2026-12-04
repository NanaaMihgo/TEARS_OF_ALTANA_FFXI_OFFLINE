//! Bake the world's creature rigs from the owned install by their recorded
//! keys (`asset_cache::rig_recipe`).
//!
//! `bake_rigs bake <owned-root> <rigs.tsv> <out dir>`
//!   converts every row and writes `<out dir>/<path>` (a new file; parent
//!   folders are made). A row that does not convert, or whose conversion
//!   gives another fingerprint (a patched install), is skipped: its file is
//!   not written, and a `SKIP` line and a `compat` row (`rig <fingerprint>
//!   off`, `formats::client_profile::compat_line`) on stderr say why. The
//!   bake fails only when no rig bakes; no single rig is required (the
//!   areas that show a skipped rig leave its actors out). Rows run in
//!   parallel; each file depends only on its row.
//! `bake_rigs probe <owned-root> <source>...`
//!   converts each source with every export rule and prints
//!   `<fingerprint>\t<source>\t<export>` for each one that converts (to find
//!   the key of a rig whose fingerprint is known).
//!
//! Never reads or writes a save or profile.
use asset_cache::rig_recipe::{parse, Mode, Row};
use formats::client_profile::{compat_line, CompatStatus};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

fn write_new(path: &Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    file.write_all(bytes).map_err(|e| e.to_string())
}

fn parallel<T: Sync, F: Fn(&T) -> Result<String, String> + Sync>(
    items: &[T],
    work: F,
) -> Vec<Result<String, String>> {
    let next = AtomicUsize::new(0);
    let results = Mutex::new(vec![None; items.len()]);
    let threads = std::thread::available_parallelism()
        .map_or(2, |n| n.get())
        .min(6);
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(item) = items.get(i) else { break };
                let result = work(item);
                results.lock().unwrap()[i] = Some(result);
            });
        }
    });
    results
        .into_inner()
        .unwrap()
        .into_iter()
        .map(|r| r.unwrap_or_else(|| Err("not run".into())))
        .collect()
}

fn bake(owned: &Path, recipe: &Path, out: &Path) -> Result<(), String> {
    let text = std::fs::read_to_string(recipe).map_err(|e| format!("{}: {e}", recipe.display()))?;
    let rows = parse(&text)?;
    if !out.is_dir() {
        return Err(format!("{} must be an existing folder", out.display()));
    }
    // A rig that does not convert is skipped; a file that cannot be written
    // is the output folder's fault and fails the bake.
    let unwritten = Mutex::new(Vec::new());
    let results = parallel(&rows, |row: &Row| {
        let bytes = row.bake(owned)?.encode()?;
        if let Err(e) = write_new(&out.join(&row.path), &bytes) {
            unwritten.lock().unwrap().push(e);
        }
        Ok(format!("{:016x}\t{}", row.identity, row.path))
    });
    let unwritten = unwritten.into_inner().unwrap();
    if let Some(first) = unwritten.first() {
        return Err(format!(
            "{} rigs could not be written: {first}",
            unwritten.len()
        ));
    }
    let mut failed = 0;
    for (row, result) in rows.iter().zip(results) {
        match result {
            Ok(line) => println!("{line}"),
            Err(e) => {
                failed += 1;
                // One rig off, not the step: its file is not written and the
                // builder drops it from the registries (the areas that show it
                // leave its actors out).
                eprintln!("SKIP {e}");
                eprintln!(
                    "{}",
                    compat_line(
                        "rig",
                        &format!("{:016x}", row.identity),
                        CompatStatus::Off,
                        &if e.starts_with(&row.path) {
                            e.clone()
                        } else {
                            format!("{}: {e}", row.path)
                        }
                    )
                );
            }
        }
    }
    if failed == rows.len() && !rows.is_empty() {
        return Err(format!(
            "none of the {} rigs baked: the install or the converter is broken",
            rows.len()
        ));
    }
    println!("PASS rigs: {} baked, {failed} skipped", rows.len() - failed);
    Ok(())
}

fn probe(owned: &Path, sources: &[String]) -> Result<(), String> {
    let jobs: Vec<(String, Mode)> = sources
        .iter()
        .flat_map(|s| {
            Mode::ALL
                .into_iter()
                .filter(|m| !m.fixed())
                .map(move |m| (s.clone(), m))
        })
        .collect();
    let results = parallel(&jobs, |(source, mode)| {
        let identity = mode.convert(owned, source)?.identity()?;
        Ok(format!("{identity:016x}\t{source}\t{}", mode.name()))
    });
    for line in results.into_iter().flatten() {
        println!("{line}");
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [cmd, owned, recipe, out] if cmd == "bake" => {
            bake(Path::new(owned), Path::new(recipe), Path::new(out))
        }
        [cmd, owned, sources @ ..] if cmd == "probe" && !sources.is_empty() => {
            probe(Path::new(owned), sources)
        }
        _ => Err(
            "bake_rigs bake <owned-root> <rigs.tsv> <out dir> | bake_rigs probe <owned-root> <source>..."
                .into(),
        ),
    }
}
