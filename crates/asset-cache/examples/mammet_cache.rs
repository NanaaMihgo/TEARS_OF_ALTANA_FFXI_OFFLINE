//! Bake a private Mammet body/companion cache from the owned installation.
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() != 3 {
        return Err("mammet_cache <owned-root> <2305|2306|2307|2308> <NEW private output>".into());
    }
    let root = std::path::Path::new(&args[0])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let companion: u16 = args[1]
        .to_str()
        .ok_or("companion must be UTF-8")?
        .parse()
        .map_err(|_| "invalid companion")?;
    let output = std::path::Path::new(&args[2]);
    let parent = output
        .parent()
        .ok_or("output needs parent")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if parent.starts_with(&root)
        || (parent.starts_with(&repo) && !parent.starts_with(repo.join("target")))
    {
        return Err("Mammet output must be private and outside the owned installation".into());
    }
    let asset = asset_cache::mammet::Mammet::load(&root, companion).map_err(|e| e.to_string())?;
    asset.write(output)?;
    let read = asset_cache::mammet::Mammet::read(output)?;
    if asset.identity()? != read.identity()? {
        return Err("Mammet cache roundtrip changed identity".into());
    }
    println!("PASS owned Mammet body2304 + companion{companion}; identity={:016x}; encounter and form schedule are authored", read.identity()?);
    Ok(())
}
