//! Bake an exact private Outer194 apparatus material/light sidecar.
fn main() -> Result<(), String> {
    use std::{io::Write, path::Path};
    let root = std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?;
    let args = std::env::args_os().skip(1).collect::<Vec<_>>();
    if args.len() != 1 {
        return Err("usage: scene_surfaces NEW_OUTPUT".into());
    }
    let cache = asset_cache::scene_surfaces::bake(
        Path::new(&root),
        asset_cache::scene_surfaces::BumpPolicy::UncompressedLevelZero,
    )?;
    let bytes = cache.encode()?;
    let mut file = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&args[0])
        .map_err(|e| e.to_string())?;
    file.write_all(&bytes)
        .and_then(|_| file.sync_all())
        .map_err(|e| e.to_string())?;
    println!("PASS apparatus source bindings: {} parts, {} source images, {} bytes -> {:?}; uncompressed level0 normal policy, native-device parity unclaimed",cache.parts.len(),cache.images.len(),bytes.len(),args[0]);
    Ok(())
}
