//! Every enemy a quest or a mission asks for stands somewhere in the game the
//! public recipe builds: in an area's plan (`scripts/game-recipe/world`), among
//! the field spawns, or called up by the host (`quest_spawns`). Read from the
//! committed tables and plans, so no install is needed.
use crate::{field_spawns, nation_events as ne, quest_spawns, quest_spawns::Caller};
use std::collections::{BTreeMap, BTreeSet};

/// The monsters of every area plan: their ids, and the names a row gives.
fn plans() -> BTreeMap<u32, Option<String>> {
    let dir =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/game-recipe/world");
    let mut out = BTreeMap::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "area-plan") {
            continue;
        }
        for line in std::fs::read_to_string(&path).unwrap().lines() {
            let mut words = line.split_whitespace();
            let (Some(id), Some("hostile")) = (words.next(), words.next()) else {
                continue;
            };
            let id = u32::from_str_radix(id.trim_start_matches("0x"), 16).unwrap();
            let name = line
                .split_once("name=")
                .map(|(_, name)| name.trim().to_owned());
            out.insert(id, name);
        }
    }
    assert!(out.len() > 300, "{}", out.len());
    out
}

/// A plan monster's name: its row's own, else LandSandBoat's for the id.
fn plan_name(id: u32, own: &Option<String>) -> String {
    own.clone().unwrap_or_else(|| {
        let tables = crate::lsb_mobs::tables().unwrap();
        tables
            .spawn(id)
            .map_or_else(String::new, |s| tables.name(s).replace('_', " "))
    })
}

fn zone_of(id: u32) -> u16 {
    ((id >> 12) & 0xfff) as u16
}

#[test]
fn every_mission_battle_has_all_its_opponents() {
    let plans = plans();
    let mut called = BTreeSet::new();
    for id in 1..=27 {
        let f = crate::battle_group::builtin().unwrap().current(id).unwrap();
        for member in &f.members {
            let by_host = quest_spawns::spawn(*member).is_some_and(|s| {
                u32::from(f.area) == u32::from(s.zone) && s.caller == Caller::Mission(id as u8)
            });
            assert!(
                by_host || plans.contains_key(member),
                "{}: {member:#010x} stands nowhere",
                f.key
            );
            assert!(
                !(by_host && plans.contains_key(member)),
                "{}: {member:#010x} stands twice",
                f.key
            );
            if by_host {
                called.insert(*member);
                // Its fight's own definition, at the level its row says.
                let s = quest_spawns::spawn(*member).unwrap();
                let d = crate::enemies::builtin().unwrap().actor(*member).unwrap();
                assert_eq!(d.level, s.level(), "{}", s.name);
                assert!(d.key.starts_with("nation."), "{}", d.key);
            }
        }
    }
    // Every row of a mission's battle is one of that battle's opponents.
    let rows: BTreeSet<u32> = quest_spawns::table()
        .unwrap()
        .iter()
        .filter(|s| matches!(s.caller, Caller::Mission(_)))
        .map(|s| s.id)
        .collect();
    assert_eq!(rows, called);
    assert_eq!(rows.len(), 21);
}

#[test]
fn every_nation_mission_step_has_its_enemy() {
    let plans = plans();
    let stands = |zone: u16, name: &str| {
        field_spawns::zone_spawns(zone).any(|s| s.name.contains(name))
            || plans
                .iter()
                .any(|(id, own)| zone_of(*id) == zone && plan_name(*id, own).contains(name))
    };
    let mut checked = 0;
    for line in &ne::LINES {
        for (i, step) in line.all_steps() {
            let what = format!("{} {} ({})", line.nation.label(), step.mission, step.title);
            match step.trigger {
                ne::Trigger::Defeat { zone, name } => {
                    checked += 1;
                    // A battle fought as one: its opponents are checked
                    // above; the step's own must be among them.
                    let battle = ne::ENCOUNTERS.iter().find(|e| {
                        (e.nation, e.rank) == (line.nation, line.rank)
                            && e.entrance.zone == zone
                            && (e.first_stage..=e.last_stage)
                                .any(|s| ne::next_step(line, true, s) == Some(i))
                    });
                    // (A plan's battlefield monster has no name without the
                    // install, so a battle of planned opponents is enough.)
                    let called = battle.is_some_and(|e| {
                        let f = crate::battle_group::builtin()
                            .unwrap()
                            .current(e.formation)
                            .unwrap();
                        f.members.iter().any(|id| {
                            quest_spawns::spawn(*id).map_or(plans.contains_key(id), |s| {
                                s.caller == Caller::Mission(e.formation as u8)
                                    && s.name.contains(name)
                            })
                        })
                    });
                    assert!(called || stands(zone, name), "{what}: {name} in {zone}");
                }
                ne::Trigger::Collect { zones, name, .. }
                    if !matches!(name, "Telepoint" | "Mythril Seam") =>
                {
                    checked += 1;
                    assert!(zones.iter().any(|z| stands(*z, name)), "{what}: {name}");
                }
                ne::Trigger::Battlefield { formation, .. } => {
                    checked += 1;
                    assert!((1..=27).contains(&formation), "{what}");
                }
                ne::Trigger::Fight { key, .. } => {
                    checked += 1;
                    let fight = crate::bcnm::table().iter().find(|f| f.key == key);
                    assert!(fight.is_some_and(|f| !f.mobs.is_empty()), "{what}: {key}");
                }
                _ => {}
            }
        }
    }
    assert!(checked > 50, "{checked}");
}

/// Abyssea's notorious monsters whose ??? LandSandBoat has no data for
/// (docs/STATUS.md): their quests cannot be finished yet.
const UNREACHED: [&str; 3] = ["Sedna", "Cirein-croin", "Resheph"];

#[test]
fn every_quest_of_several_steps_has_its_monsters() {
    let plans = plans();
    let (mut checked, mut gaps) = (0, 0);
    for c in crate::quest_log::chains() {
        for step in &c.steps {
            if step.fell {
                checked += 1;
                let plan = plans.iter().any(|(id, own)| {
                    zone_of(*id) == step.zone && plan_name(*id, own).contains(&step.target)
                });
                // One an item at a ??? brings (Abyssea's Briareus), whatever
                // quest is under way.
                let popped = quest_spawns::zone_spawns(step.zone).any(|s| {
                    matches!(s.caller, Caller::Abyssea | Caller::Field)
                        && s.name.contains(&step.target)
                });
                let field =
                    field_spawns::zone_spawns(step.zone).any(|s| s.name.contains(&step.target));
                let stands = plan || popped || field;
                // Known gaps (docs/STATUS.md): a listed one that stands by
                // now leaves the list.
                let gap = UNREACHED.contains(&step.target.as_str());
                assert!(
                    stands != gap,
                    "{}: {} in {}",
                    c.name,
                    step.target,
                    step.zone
                );
                gaps += usize::from(gap);
                continue;
            }
            let foes = step
                .call
                .as_ref()
                .map_or_else(Vec::new, |call| call.foes.clone());
            for foe in step.monster.into_iter().chain(foes) {
                checked += 1;
                let called = quest_spawns::spawn(foe)
                    .is_some_and(|s| s.caller == Caller::Quest(c.log, c.id) && s.zone == step.zone);
                assert!(
                    called || plans.contains_key(&foe) || field_spawns::spawn(foe).is_some(),
                    "{}: {} ({foe:#010x}) stands nowhere",
                    c.name,
                    step.target
                );
            }
        }
    }
    assert!(checked > 100, "{checked}");
    assert_eq!(gaps, UNREACHED.len());
}

/// The definitions the story missions bind (`zilart`, `cop`, `toau` and the
/// nations' tables) are bound to monsters that stand.
#[test]
fn every_story_opponent_stands() {
    let plans = plans();
    let mut checked = 0;
    for source in [
        crate::zilart_zones::enemy_source(),
        crate::promathia_zones::enemy_source(),
        crate::aht_urhgan_zones::enemy_source(),
        ne::enemy_source(),
    ] {
        for line in source.lines().filter(|l| l.starts_with("spawn ")) {
            let id = line.split_whitespace().nth(2).unwrap();
            let id = u32::from_str_radix(id.trim_start_matches("0x"), 16).unwrap();
            checked += 1;
            assert!(
                plans.contains_key(&id)
                    || field_spawns::spawn(id).is_some()
                    || quest_spawns::spawn(id).is_some(),
                "{line} stands nowhere"
            );
        }
    }
    assert!(checked > 150, "{checked}");
}

/// A plan's mission door or point stands at its LandSandBoat spot unless
/// another body of the plan has that place (`area::Definition::at_retail_spots`):
/// then it would stay where the plan first put it, in another room even.
#[test]
fn no_plan_monster_stands_in_a_mission_door_or_point() {
    let dir =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/game-recipe/world");
    let mut doors = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "area-plan") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        // id, role, x, floor, z, radius, height
        let bodies: Vec<(u32, &str, [f32; 5])> = text
            .lines()
            .filter_map(|line| {
                let words: Vec<&str> = line.split_whitespace().take(7).collect();
                let id = u32::from_str_radix(words.first()?.strip_prefix("0x")?, 16).ok()?;
                let mut n = words[2..].iter().map(|w| {
                    let number = w.trim_start_matches('~').parse::<f32>();
                    number.unwrap_or_else(|_| panic!("{}: {line}", path.display()))
                });
                let n = std::array::from_fn(|_| n.next().unwrap());
                Some((id, words[1], n))
            })
            .collect();
        for (id, _, [.., radius, height]) in bodies.iter().filter(|b| b.1 == "interactable") {
            let Some(post) = crate::lsb_npcs::area_post(*id) else {
                continue;
            };
            doors += 1;
            for (other, _, [x, floor, z, r, _]) in bodies.iter().filter(|b| b.1 == "hostile") {
                let at = post.position;
                let across = (at.x - x).hypot(at.z - z);
                assert!(
                    across >= radius + r || (floor - at.y).abs() > height + 3.6,
                    "{}: {other:#010x} stands in {} ({id:#010x}), {across:.1} m from its middle",
                    path.display(),
                    post.name
                );
            }
        }
    }
    assert!(doors > 100, "{doors}");
}
