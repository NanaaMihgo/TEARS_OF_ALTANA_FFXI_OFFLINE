//! Upgrade an existing own bundle with independently converted owned creature data.
//! Source/output bundles must remain private; existing outputs are never replaced.
fn main() -> Result<(), String> {
    let root = std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?;
    let mut args = std::env::args_os().skip(1);
    let input = args.next().ok_or("input bundle required")?;
    let output = args.next().ok_or("exclusive output bundle required")?;
    let selection = args.next();
    let replace_existing = match args.next() {
        None => false,
        Some(value) if value == "--replace-creature" => true,
        Some(_) => return Err("Fourth argument must be --replace-creature".into()),
    };
    if args.next().is_some() {
        return Err("unexpected argument".into());
    }
    let bundle = asset_cache::bundle::ExplorationBundle::read(std::path::Path::new(&input))?;
    let output = std::path::Path::new(&output);
    let parent = output
        .parent()
        .ok_or("Output needs a parent")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if parent.starts_with(repo)
        || parent.starts_with(std::fs::canonicalize(&root).map_err(|e| e.to_string())?)
        || parent
            .ancestors()
            .any(|p| p.join("FTABLE.DAT").is_file() && p.join("VTABLE.DAT").is_file())
    {
        return Err("Output must be outside repository and owned installation".into());
    }
    let selection = match selection.as_deref() {
        None => "bat",
        Some(s) => s.to_str().ok_or("Creature selection must be UTF-8")?,
    };
    let creature = match selection {
        "bat" => asset_cache::creature::Creature::load_bat(std::path::Path::new(&root)),
        "wasp" => asset_cache::creature::Creature::load_wasp(std::path::Path::new(&root)),
        "rabbit" => asset_cache::creature::Creature::load_rabbit(std::path::Path::new(&root)),
        _ => return Err("Creature selection must be bat, wasp or rabbit".into()),
    }
    .map_err(|e| e.to_string())?;
    let zone = bundle.zone;
    let identity = creature.identity()?;
    bundle.write_creature_upgrade(creature, output, replace_existing)?;
    println!("PASS creature={identity:016x} selection={selection} zone={zone:016x}; complete unrelated cached body unchanged, exclusive private output");
    Ok(())
}
