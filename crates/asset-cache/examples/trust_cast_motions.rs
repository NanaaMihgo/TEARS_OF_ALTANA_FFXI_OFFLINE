//! Bake the Trust alter egos' own casting motions
//! (`asset_cache::trust_cast_motions`): `trust_cast_motions NEW.motions`
//! (FFXI_DATA_DIR = owned install). Prints, per model, the kinds of magic it
//! has motions for; a model without any uses its player race's.
use asset_cache::trust_cast_motions::{self as tcm, TrustCastMotions};
fn main() -> Result<(), String> {
    let output = std::path::PathBuf::from(
        std::env::args()
            .nth(1)
            .ok_or("trust_cast_motions NEW.motions")?,
    );
    if output.exists() {
        return Err("Trust cast motion output already exists".into());
    }
    let root = std::path::PathBuf::from(
        std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?,
    )
    .canonicalize()
    .map_err(|e| e.to_string())?;
    let rows = asset_cache::trust_models::table()?;
    let mut set = TrustCastMotions::default();
    for row in &rows {
        let model = row.model.ok_or("trust model row without a model")?;
        if set.model(row.identity).is_some() {
            continue;
        }
        match tcm::bake(&root, model, row.identity) {
            Ok((baked, left_out)) => {
                let kinds: Vec<_> = baked.families.iter().map(|f| f.family).collect();
                println!("MODEL {model} casts {kinds:?}");
                for why in left_out {
                    println!("LEFT OUT {model} {why}");
                }
                if !baked.families.is_empty() {
                    set.models.push(baked);
                }
            }
            Err(error) => println!("SKIP model={model}: {error}"),
        }
    }
    set.models.sort_by_key(|m| m.identity);
    tcm::write(&output, &set)?;
    if tcm::read(&output)? != set {
        return Err("Written trust cast motion cache failed roundtrip".into());
    }
    println!(
        "PASS {} trust models -> {}",
        set.models.len(),
        output.display()
    );
    Ok(())
}
