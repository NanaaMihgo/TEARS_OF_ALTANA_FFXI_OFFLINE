//! Bake only the pinned28 source files into a fresh private24-profile raw cache.
//!
//! `bake_puppetmaster_appearance [--output-root <root>] [--parent-registry] <owned-root> <new-output>`
//!
//! The new output directory must lie below the repository's `target/dev-tools`,
//! or, with `--output-root`, below that existing directory, which must be
//! outside the repository and the owned installation. Every path is absolute.
//! The registry `puppetmaster.appearances` is written inside the output, its
//! rows naming `automaton-<profile>.bin`; with `--parent-registry` it is
//! written beside the output instead (the package layout: the engine finds it
//! beside the area catalog), its rows naming `<output name>/automaton-<profile>.bin`.
use asset_cache::{
    automaton::Automaton, automaton_sources, proof_output::Output,
    puppetmaster_appearance::Registry,
};
use std::{
    ffi::OsString,
    fmt::Write,
    path::{Path, PathBuf},
};

const USAGE: &str = "Usage: bake_puppetmaster_appearance [--output-root ABSOLUTE_ROOT] [--parent-registry] ABSOLUTE_OWNED_ROOT ABSOLUTE_NEW_OUTPUT";
const REGISTRY: &str = "puppetmaster.appearances";

#[derive(Debug, PartialEq)]
struct Arguments {
    root: PathBuf,
    destination: PathBuf,
    /// `--output-root`: the directory the output must lie below.
    output_root: Option<PathBuf>,
    /// `--parent-registry`: write the registry beside the output.
    parent_registry: bool,
}

fn arguments(args: impl IntoIterator<Item = OsString>) -> Result<Arguments, String> {
    let mut output_root = None;
    let mut parent_registry = false;
    let mut paths = Vec::new();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        if paths.is_empty() && arg == "--output-root" && output_root.is_none() {
            output_root = Some(PathBuf::from(args.next().ok_or(USAGE)?));
        } else if paths.is_empty() && arg == "--parent-registry" && !parent_registry {
            parent_registry = true;
        } else {
            paths.push(PathBuf::from(arg));
        }
    }
    let [root, destination] = <[PathBuf; 2]>::try_from(paths).map_err(|_| USAGE)?;
    if [&root, &destination]
        .into_iter()
        .chain(output_root.as_ref())
        .any(|p| !p.is_absolute())
    {
        return Err(USAGE.into());
    }
    Ok(Arguments {
        root,
        destination,
        output_root,
        parent_registry,
    })
}

fn workspace_root() -> Result<PathBuf, String> {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())
}

/// The directory the output must lie below: the repository's
/// `target/dev-tools` by default, else an explicit root outside the
/// repository and the install.
fn allowed_root(output_root: Option<&Path>, owned: &Path) -> Result<PathBuf, String> {
    let Some(root) = output_root else {
        return Ok(workspace_root()?.join("target/dev-tools"));
    };
    let root = root
        .canonicalize()
        .map_err(|e| format!("--output-root: {e}"))?;
    let owned = owned.canonicalize().map_err(|e| e.to_string())?;
    if asset_cache::local_path::in_source_tree(&root) || root.starts_with(&owned) {
        return Err("--output-root must be outside the repository and the owned install".into());
    }
    Ok(root)
}

fn main() -> Result<(), String> {
    let a = arguments(std::env::args_os().skip(1))?;
    let (root, destination) = (&a.root, &a.destination);
    let allowed = allowed_root(a.output_root.as_deref(), root)?;
    // With --parent-registry the registry is a new file beside the output.
    let (registry, prefix) = if a.parent_registry {
        let name = destination
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("Output directory needs a UTF-8 name")?;
        let parent = destination.parent().ok_or("Missing output parent")?;
        (parent.join(REGISTRY), format!("{name}/"))
    } else {
        (destination.join(REGISTRY), String::new())
    };
    if a.parent_registry && registry.symlink_metadata().is_ok() {
        return Err(format!("{} already exists", registry.display()));
    }
    // Complete all owned reads/assembly validation before publishing an output.
    let rigs = Automaton::load_owned_all(root)?;
    let output = Output::create(destination, &allowed, root)?;
    let mut rows = Vec::new();
    let mut provenance=String::from("PUP_RAW_ASSEMBLY_B1\nPinned owned bytes; public names are reference-only. Raw tags carry no certified action semantics. Original sampler, no grips; authored opaque nonzero mask cutoff1/255 (independent automaton alpha observations; not native blend-state proof) surface. No native Valkeng, source-role, admission or package claim.\npath\tpublic_slot\tbytes\tsha256\treference_frame\treference_head\n");
    for pin in automaton_sources::all() {
        writeln!(
            provenance,
            "{}\t{}\t{}\t{}\t{:?}\t{:?}",
            pin.path, pin.public_slot, pin.bytes, pin.sha256, pin.frame, pin.head
        )
        .unwrap();
    }
    provenance.push_str("profile\thead\tframe\tidentity\tcache\traw_tags\n");
    for rig in rigs {
        let identity = rig.identity()?;
        let file = format!("automaton-{}.bin", rig.profile());
        output.write(&file, &rig.encode()?)?;
        writeln!(
            provenance,
            "{}\t{:?}\t{:?}\t{identity:016x}\t{file}\t{}",
            rig.profile(),
            rig.head(),
            rig.frame(),
            rig.tags()
                .iter()
                .map(|tag| String::from_utf8_lossy(tag).into_owned())
                .collect::<Vec<_>>()
                .join(",")
        )
        .unwrap();
        rows.push((rig.profile(), identity, format!("{prefix}{file}")));
    }
    output.write("sources.txt", provenance.as_bytes())?;
    output.verify()?;
    Registry::write(&registry, &rows)?;
    output.verify()?;
    Registry::read(&registry)?;
    println!("BAKED24 checked raw assemblies from exactly28 pinned owned files into {} (registry {}); native inspection/runtime semantics/admission remain open",output.path().display(), registry.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn parse(args: &[&str]) -> Result<Arguments, String> {
        arguments(args.iter().map(OsString::from))
    }
    #[test]
    fn arguments_are_closed_and_explicit() {
        assert_eq!(
            parse(&["/owned", "/repo/target/dev-tools/new"]),
            Ok(Arguments {
                root: "/owned".into(),
                destination: "/repo/target/dev-tools/new".into(),
                output_root: None,
                parent_registry: false,
            })
        );
        assert_eq!(
            parse(&[
                "--output-root",
                "/build",
                "--parent-registry",
                "/owned",
                "/build/pkg/puppetmaster"
            ]),
            Ok(Arguments {
                root: "/owned".into(),
                destination: "/build/pkg/puppetmaster".into(),
                output_root: Some("/build".into()),
                parent_registry: true,
            })
        );
        for args in [
            &[][..],
            &["/owned"][..],
            &["owned", "/out"][..],
            &["/owned", "out"][..],
            &["/owned", "/out", "/extra"][..],
            &["--output-root", "build", "/owned", "/build/out"][..],
            &["--output-root"][..],
            &["--parent-registry", "--parent-registry", "/owned", "/out"][..],
            &["/owned", "--parent-registry", "/out"][..],
        ] {
            assert!(parse(args).is_err(), "{args:?}");
        }
    }
}
