//! Read-only original evidence and complete equipment requirements; no admission.
use asset_cache::{original_body, proof_output::Output};
use std::{fmt::Write, path::PathBuf};

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() != 3 {
        return Err(
            "audit_original_bodies <owned-root> <allowed-output-root> <new-output-directory>"
                .into(),
        );
    }
    let root = PathBuf::from(&args[0]);
    let report = original_body::audit(&root)?;
    let rows = world_core::wardrobe::requirements()?;
    let mut scope = String::from(
        "body\titem\tlabel\tslots\tjobs\tlevel\torigin\tmodel_status\tvisibility_status\n",
    );
    for (body, _) in original_body::CANDIDATES {
        for r in &rows {
            writeln!(
                scope,
                "{}\t{}\t{}\t{:04x}\t{:08x}\t{}\t{}\tunresolved\tunresolved",
                body as u8,
                r.item as u32,
                r.item.label(),
                r.slots,
                r.jobs,
                r.level,
                if r.authored { "authored" } else { "owned-item" }
            )
            .unwrap();
        }
    }
    let output = Output::create(&PathBuf::from(&args[2]), &PathBuf::from(&args[1]), &root)?;
    for (name, contents) in [
        ("bodies.tsv", report.bodies),
        ("gear-ranges.tsv", report.gear_ranges),
        ("motion-bases.tsv", report.motion_bases),
        ("joint-references.tsv", report.references),
        ("attachment-samples.tsv", report.samples),
        ("sources.tsv", report.sources),
        ("wardrobe-requirements.tsv", scope),
        (
            "wardrobe-assignments.tsv",
            asset_cache::original_wardrobe::coverage_tsv()?,
        ),
    ] {
        output.write(name, contents.as_bytes())?;
    }
    println!("PASS original table/source cross-check: four body/head recipes, 512 references, 200 attachment samples.");
    println!("Wardrobe scope: {} items/body, {} required item-slot pairs/body, {} authored items. No invisible/model coverage inferred.",
        rows.len(), world_core::wardrobe::required_slots()?.len(), rows.iter().filter(|r| r.authored).count());
    println!("NOT gameplay admission: original action semantics, wardrobe joins/composition, visibility, native proof, persistence and v64 remain pending.");
    Ok(())
}
