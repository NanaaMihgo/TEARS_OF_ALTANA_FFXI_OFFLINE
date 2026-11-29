//! Validate the shipped progression and currently implemented starter definitions.
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let progression = match args.as_slice() {
        [] => world_core::campaign::progression()?.clone(),
        [path] => {
            use std::io::Read;
            let mut text = String::new();
            std::fs::File::open(path)
                .map_err(|e| e.to_string())?
                .take(16 * 1024 + 1)
                .read_to_string(&mut text)
                .map_err(|e| e.to_string())?;
            world_core::campaign::Progression::parse(&text)?
        }
        _ => return Err("Usage: validate_campaign [progression.txt]".into()),
    };
    world_core::equipment_upgrades::validate()?;
    world_core::limit_break::validate_definition()?;
    world_core::artifact_chains::validate_definition()?;
    println!(
        "PASS {} artifact steps across {} chains (reserved own item IDs, authored offline routes)",
        world_core::artifact_chains::STEPS,
        world_core::artifact_chains::CHAINS
    );
    world_core::weapon_skill_unlocks::validate_definition()?;
    println!(
        "PASS {} ordinary and {} quested weapon-skill rows (reserved own skill IDs, authored offline rows)",
        world_core::weapon_skill_unlocks::ORDINARY_ROWS,
        world_core::weapon_skill_unlocks::QUESTED_ROWS
    );
    let enemies = world_core::enemies::builtin()?;
    println!(
        "PASS {} versioned enemy definitions and spawn references (authored balance)",
        enemies.len()
    );
    for job in world_core::jobs::Job::ALL {
        let career = world_core::jobs::Career::start_campaign(
            job,
            world_core::campaign::Campaign::SanDoria,
        )?;
        if let Some(starter) = world_core::equipment::campaign_starter(job) {
            if !world_core::equipment::allowed(career, starter) {
                return Err(format!("{} cannot equip its starting weapon.", job.label()));
            }
        }
    }
    println!(
        "PASS progression={} revision={} levels={} fingerprint={:016x}",
        progression.id(),
        progression.revision(),
        progression.levels(),
        progression.fingerprint()
    );
    println!(
        "PASS six starting careers and weapon references; current runtime level cap={}",
        world_core::campaign::SUPPORTED_LEVEL
    );
    println!("OPEN encounter variety, town services, broader economy, missions, parties and later content packs; this checks definitions, not complete campaign playability.");
    Ok(())
}
