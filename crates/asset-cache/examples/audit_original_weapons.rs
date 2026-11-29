use asset_cache::{original_weapon, proof_output::Output};
use std::path::PathBuf;

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() != 3 {
        return Err(
            "audit_original_weapons <owned-root> <allowed-output-root> <new-output-directory>"
                .into(),
        );
    }
    let root = PathBuf::from(&args[0]);
    let evidence = original_weapon::audit(&root)?;
    let output = Output::create(&PathBuf::from(&args[2]), &PathBuf::from(&args[1]), &root)?;
    for (name, text) in [
        ("models.tsv", evidence.models),
        ("bindings.tsv", evidence.bindings),
        ("sources.tsv", evidence.sources),
    ] {
        output.write(name, text.as_bytes())?;
    }
    println!(
        "Original weapon model/rig audit written. No retail item joins or gameplay admission."
    );
    Ok(())
}
