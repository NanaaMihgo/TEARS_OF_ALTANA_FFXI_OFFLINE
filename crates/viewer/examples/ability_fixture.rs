//! re711 private probe fixture: raise a fresh character's main job to a level
//! so its job abilities can be shown in field play. Use only on a fresh probe
//! save dir a viewer just created (never ordinary profiles): it awards the
//! level's experience threshold, refills HP/MP and commits the next journal
//! revision. This simulates earned levels; it is not a play path.
//! `ability_fixture <fresh save dir> <character name> <level> [ws]`
//!
//! re714: with `ws`, it also trains the main weapon's skill as far as the
//! level's cap allows (the host's own skill-up rule, repeated) and gives
//! 1000 TP (the host's own outgoing-hit return, repeated), so a weapon skill
//! can be shown; again a simulation of earned play.
//!
//! re723: with `traits`, it also adopts the campaign job-trait pack (as the
//! Skills page's Adopt does; the MNK Counter trait), so a counter can be
//! shown.
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let usage = "ability_fixture <fresh save dir> <character name> <level> [ws] [traits]";
    let [root, name, level, options @ ..] = args.as_slice() else {
        return Err(usage.into());
    };
    if options.iter().any(|o| o != "ws" && o != "traits") {
        return Err(usage.into());
    }
    let ws = options.iter().any(|o| o == "ws");
    let traits = options.iter().any(|o| o == "traits");
    let root = std::path::Path::new(root);
    let level: u8 = level.parse().map_err(|_| "level")?;
    let entry = world_host::identity::CharacterEntry::load(root);
    let profile = entry
        .view()
        .profiles
        .iter()
        .find(|p| p.name == *name)
        .ok_or("no such character in this save dir")?
        .clone();
    let store = world_host::journal::Store::new(root, &profile)?;
    let journal = store.load()?.ok_or("character has no journal")?;
    let mut snapshot = journal.active();
    {
        let data = snapshot.data_mut();
        let before = world_core::melee_skills::career_level(data.career);
        data.career.award(
            world_core::campaign::progression()?
                .threshold(level)
                .ok_or("level threshold")?,
            world_core::job_content::rules_for(data.career)?,
        )?;
        if traits {
            let adopted = data.party_battle.traits.adopt(data.career, true)?;
            println!("{name}: job traits adopted {adopted}");
        }
        let caps = world_core::resources::caps(data.career);
        data.health.hp = caps.hp;
        data.magic.mana = caps.mp;
        if ws {
            let career = data.career;
            let level = world_core::melee_skills::career_level(career);
            let skill = world_core::melee_skills::weapon(data.inventory);
            for _ in 0..4096 {
                data.tactical.skills.train(career, skill, level);
            }
            // The legacy study records are the skills' projection (as the
            // host's own melee_skills::project_studies keeps them).
            let raw = |s| data.tactical.skills.raw(s) / 10;
            use world_core::melee_skills::Skill;
            data.sword_study =
                world_core::sword_study::Study::from_skill_projection(raw(Skill::Sword));
            data.staff_study =
                world_core::staff_study::Study::from_skill_projection(raw(Skill::Staff));
            data.dagger_study =
                world_core::dagger_study::Study::from_skill_projection(raw(Skill::Dagger));
            data.hand_study =
                world_core::hand_study::Study::from_skill_projection(raw(Skill::HandToHand));
            let delay = world_core::melee_skills::player_delay(career, data.inventory);
            for _ in 0..4096 {
                if data.tactical.amount() >= 1000 {
                    break;
                }
                data.tactical.normal_impact(true, 1, delay);
            }
            println!(
                "{name}: {skill:?} skill {} TP {}",
                data.tactical.skills.raw(skill),
                data.tactical.amount()
            );
        }
        println!(
            "{name}: level {before} -> {} (hp {} mp {})",
            world_core::melee_skills::career_level(data.career),
            caps.hp,
            caps.mp
        );
    }
    let next = journal.checkpoint(snapshot)?;
    store.commit(Some(journal.revision()), &next)?;
    println!("PASS fixture journal revision {}", next.revision());
    Ok(())
}
