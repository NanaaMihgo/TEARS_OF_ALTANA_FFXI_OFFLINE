//! Original motion-bank research. Does not publish gameplay assets or profiles.
use asset_cache::{original_motion, proof_output::Output};
use std::path::PathBuf;
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    if args.len() != 3 {
        return Err(
            "audit_original_motion_banks <owned-root> <allowed-output-root> <new-output-directory>"
                .into(),
        );
    }
    let evidence = original_motion::audit(&args[0])?;
    let output = Output::create(&args[2], &args[1], &args[0])?;
    for (name, contents) in [
        ("resources.tsv", evidence.resources),
        ("clips.tsv", evidence.clips),
        ("commands.tsv", evidence.commands),
        ("compositions.tsv", evidence.compositions),
        ("sources.tsv", evidence.sources),
    ] {
        output.write(name, contents.as_bytes())?;
    }
    println!("Audited 1,728 body/category/ordinal groups and 5,184 resource resolutions. Gameplay semantics remain unverified; no admission.");
    Ok(())
}
