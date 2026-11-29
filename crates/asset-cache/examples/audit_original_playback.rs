//! Closed-source controller audit; no new body or runtime cache admission.
use asset_cache::{original_playback, proof_output::Output};
use std::path::{Path, PathBuf};

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() != 2 {
        return Err("audit_original_playback <owned-root> <new-target-output>".into());
    }
    let root = PathBuf::from(&args[0]);
    let allowed = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let output = Output::create(&PathBuf::from(&args[1]), &allowed, &root)?;
    let evidence = original_playback::audit(&root)?;
    output.write("sources.tsv", evidence.sources.as_bytes())?;
    output.write("clocks.tsv", evidence.clocks.as_bytes())?;
    output.write("endpoints.tsv", evidence.endpoints.as_bytes())?;
    let summary = format!("{} independently started motion clocks; {} updates. No routine/resource-priority/initial-phase/mesh-parity or gameplay admission implied. Track endpoint observations are diagnostics, not a new decoder.\n", evidence.motion_count, evidence.update_count);
    output.write("readiness.txt", summary.as_bytes())?;
    print!("{summary}");
    Ok(())
}
