//! Read-only source observations for the selected owned creature candidates.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = std::path::PathBuf::from(
        std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?,
    );
    let root = root.canonicalize()?;
    let selection = std::env::args().skip(1).collect::<Vec<_>>();
    let (relative, creature) = match selection.as_slice() {
        [] => (
            "ROM/4/111.DAT",
            asset_cache::creature::Creature::load_wasp(&root)?,
        ),
        [name] if name == "rabbit" => (
            "ROM/4/108.DAT",
            asset_cache::creature::Creature::load_rabbit(&root)?,
        ),
        _ => return Err("creature_audit [rabbit]".into()),
    };
    let path = root.join(relative).canonicalize()?;
    if !path.starts_with(&root) || path.metadata()?.len() > 16 * 1024 * 1024 {
        return Err("Owned candidate path or size".into());
    }
    let bytes = std::fs::read(path)?;
    for clip in formats::motion::collect(&bytes)? {
        println!(
            "tag={:?} frames={} bones={:?}",
            String::from_utf8_lossy(&clip.tag),
            clip.frame_count,
            clip.bones.iter().map(|b| b.bone_index).collect::<Vec<_>>()
        );
    }
    println!(
        "validated candidate fingerprint={:016x}",
        creature.identity()?
    );
    for motion in [
        asset_cache::creature::Motion::Idle,
        asset_cache::creature::Motion::Move,
        asset_cache::creature::Motion::Strike,
        asset_cache::creature::Motion::Downed,
    ] {
        println!(
            "motion={motion:?} period={} bounds={:?}",
            creature.period(motion)?,
            creature.mesh(motion, 0.)?.bounds()
        );
    }
    Ok(())
}
