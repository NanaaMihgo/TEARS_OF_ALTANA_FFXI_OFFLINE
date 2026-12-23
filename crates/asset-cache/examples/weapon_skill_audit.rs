//! Report what each weapon skill of an action cache presents, per race.
//! `weapon_skill_audit <actions.effects> <action.motions>`: reads two baked
//! caches, writes nothing. One line per retail weapon skill, race 1..8 merged:
//! particle launches, sounds, body clips (resolved / asked), target reactions
//! and what the scheduler left out.
use asset_cache::action_effects::{holds, scheduler as vm, Cache, Key};
use asset_cache::action_motions as am;
use std::collections::BTreeMap;
fn main() -> Result<(), String> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    let [effects, motions] = a.as_slice() else {
        return Err("Use: weapon_skill_audit <actions.effects> <action.motions>".into());
    };
    let cache = Cache::read(std::path::Path::new(effects))?;
    let motions = am::read(std::path::Path::new(motions))?;
    let actor = |entity| vm::Actor {
        entity,
        state: Some(holds::ActorHandle {
            entity,
            generation: 1,
        }),
        reaction: None,
        ..Default::default()
    };
    let mut totals: BTreeMap<String, (usize, String)> = BTreeMap::new();
    for row in world_core::retail_weapon_skills::rows() {
        let mut line = Vec::new();
        let mut notes: BTreeMap<String, usize> = BTreeMap::new();
        for race in 1..=8u8 {
            let key = Key {
                category: 3,
                action: row.id.id(),
                race,
            };
            let Some(entry) = cache.entry(key) else {
                line.push("MISSING".to_string());
                continue;
            };
            let Some(program) = &entry.program else {
                line.push("noprogram".into());
                continue;
            };
            let mut variables: BTreeMap<u32, vm::Value> = BTreeMap::new();
            variables.insert(0x2d, vm::Value::Unsigned(50));
            variables.insert(0x28, vm::Value::Unsigned(0));
            variables.insert(0x2a, vm::Value::Signed(i32::from(entry.animation)));
            let context = vm::Context {
                category: 3,
                source: actor(0),
                targets: vec![vm::Target {
                    actor: actor(7),
                    variables,
                }],
                enabled_content: 1,
                skip_unpresented_2c: true,
                ..Default::default()
            };
            let mut e = program.evaluate(&context, entry.window);
            e.motions.sort_by_key(|m| m.at);
            am::loop_until_next(&mut e.motions);
            let launches: usize = e.tracks.iter().map(|t| t.schedule.launches().len()).sum();
            let rm = motions
                .races
                .iter()
                .find(|r| r.race == race)
                .ok_or("race")?;
            let mut good = 0;
            for m in &e.motions {
                // Every weapon class of the skill's family the cache holds.
                let hit = (0..128u8).map(Some).chain([None]).any(|class| {
                    rm.parts(
                        am::Lookup {
                            file: entry.slot,
                            engaged_class: class,
                            shield: false,
                        },
                        m.family(),
                    )
                    .is_some()
                });
                let step = am::step(m).is_some_and(|s| s.loops() != 0);
                if hit && step {
                    good += 1;
                } else {
                    *notes
                        .entry(format!(
                            "clip {} hit={hit} step={step}",
                            String::from_utf8_lossy(&m.tag)
                        ))
                        .or_default() += 1;
                }
            }
            for t in &e.trails {
                if entry.trail(t.tag).is_none() {
                    let tag = String::from_utf8_lossy(&t.tag);
                    *notes.entry(format!("trail {tag} missing")).or_default() += 1;
                }
            }
            for d in &e.diagnostics {
                *notes.entry(d.clone()).or_default() += 1;
            }
            line.push(format!(
                "p{launches}/s{}/t{}/m{good}:{}/r{}/w{}",
                e.sounds.len(),
                e.trails.len(),
                e.motions.len(),
                e.reactions.len(),
                entry.window
            ));
        }
        line.dedup();
        println!(
            "{}\t{}\t{:?}\t{:?}\t{}\t{}",
            row.id.id(),
            row.name,
            row.family,
            row.gate,
            row.animation,
            line.join(" ")
        );
        for (n, c) in notes {
            let k = n
                .split_once(": ")
                .map_or(n.as_str(), |(_, r)| r)
                .to_string();
            let t = totals.entry(k).or_insert((0, row.name.to_string()));
            t.0 += 1;
            println!("\t\t{c}x {n}");
        }
    }
    println!("== totals (skills)");
    for (n, (c, first)) in totals {
        println!("{c}\t{n}\t(first {first})");
    }
    Ok(())
}
