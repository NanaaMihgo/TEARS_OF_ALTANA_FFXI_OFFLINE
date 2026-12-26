//! Bake the models of the Mog House furnishings
//! (`asset_cache::furniture`): `bake_furniture <NEW out>` with the install
//! in `FFXI_DATA_DIR`.
use std::path::PathBuf;

fn main() {
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").expect("FFXI_DATA_DIR"));
    let out = PathBuf::from(std::env::args_os().nth(1).expect("NEW output path"));
    assert!(!out.exists(), "never overwrite an earlier bake");
    let (models, left) = asset_cache::furniture::bake(&root).expect("furniture");
    let bytes = asset_cache::furniture::encode(&models).expect("encode");
    std::fs::write(&out, &bytes).expect("write");
    for line in &left {
        println!("left out: {line}");
    }
    println!(
        "{} furnishings, {} left out, {} bytes",
        models.len(),
        left.len(),
        bytes.len()
    );
}
