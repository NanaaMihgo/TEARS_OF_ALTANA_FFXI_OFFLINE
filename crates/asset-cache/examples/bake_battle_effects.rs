//! Bake the battle effects cache (`FFXI_BATTLE_EFFECTS`, re704,
//! SPEC-battle-fx): each owner's own melee routines with their particles,
//! semantic points and wave PCM (`asset_cache::action_effects::battle`).
//!
//! `bake_battle_effects <owned-root> <NEW out> <set>...` where a set is
//! `creatures` (every owned model of the engine's monster model table and
//! the recorded legacy caches),
//! `creature:<model>`, `ranged` (re708: the system bank's ranged result
//! `ldad` and every creature's ranged reaction `ldam`), `pcs` (every body: its weapon-free routines and the
//! swing and hit routines of model 0 and every main-hand model the engine's
//! item table names for it) or `pc:<race 1-8>:<weapon model>`. A routine an
//! owner does not have is reported and skipped. `defenses` (re721): every
//! creature's and every body's defensive reactions `gurd`/`pary`/`gur1`;
//! `voices` (re721): every body's weapon-free routines and defensive
//! reactions once per face model 0..15, with that face file's voices.
//! re723: `spikes` (the system bank's `sb00`..`sb09`), `counters` (every
//! body's `cnt0` with model 0 and every main-hand model, its battle
//! file's, as `pcs` bakes the swings) and `casts` (the `cabk`/`cawh`/`shbk`/
//! `shwh` of every model of the monster model table and the legacy caches;
//! a model without them is skipped).
//! re830: `readies` (a supplement): every monster model's TP-move readying
//! `cate` (the monster model table, the legacy caches and the species).
//! re765: `species` (a supplement): every routine of the `creatures`,
//! `ranged`, `defenses` and `casts` sets for the models of the monster model
//! table's `lsb-model:<model>` rows only (re756's LandSandBoat species).
//! The system bank's `dada` is always baked except for a `ranged`,
//! `defenses`, `voices`, `spikes`, `counters` or `casts` supplement, which
//! leaves it to the melee cache it joins.
use asset_cache::action_effects::{
    battle::{self, Owner},
    Cache,
};
use formats::pc_tables::LookRace;
use std::path::Path;

fn race(n: u8) -> Result<LookRace, String> {
    LookRace::ALL
        .into_iter()
        .find(|r| *r as u8 == n)
        .ok_or_else(|| format!("unknown race {n}"))
}
fn pc_routines(weapon: u16) -> Vec<usize> {
    if battle::weapon_free(weapon) {
        vec![battle::DAMAGE, battle::EVADE, battle::DEATH]
    } else {
        battle::SWING.iter().copied().chain([battle::HIT]).collect()
    }
}
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [root, out, sets @ ..] = args.as_slice() else {
        return Err("Use: bake_battle_effects <owned-root> <NEW out> <set>...".into());
    };
    let (root, out) = (Path::new(root), Path::new(out));
    if out.exists() {
        return Err("Battle effects output already exists".into());
    }
    // Every swing starts the resident system bank's result routine.
    // A `ranged`-only supplement leaves it to the melee cache it joins.
    let mut owners: Vec<(Owner, Vec<usize>)> = if sets.iter().all(|s| {
        [
            "ranged", "defenses", "voices", "spikes", "counters", "casts", "species", "readies",
        ]
        .contains(&s.as_str())
    }) {
        Vec::new()
    } else {
        vec![(Owner::System, vec![battle::RESULT])]
    };
    let all = || (0..battle::RESULT).collect::<Vec<_>>();
    for set in sets {
        let f: Vec<_> = set.split(':').collect();
        match f.as_slice() {
            ["creatures"] => {
                let mut models: Vec<u16> = asset_cache::monster_models::table()?
                    .iter()
                    .filter_map(|r| r.model)
                    .chain(battle::LEGACY_CREATURES.iter().map(|(_, m, _)| *m))
                    .filter(|m| u32::from(*m) < battle::WIDE_END)
                    .collect();
                models.sort_unstable();
                models.dedup();
                owners.extend(models.into_iter().map(|m| (Owner::Creature(m), all())));
            }
            ["ranged"] => {
                // re708: the system bank's ranged result `ldad` and every
                // owned monster model's ranged hit reaction `ldam`.
                owners.push((Owner::System, vec![battle::RANGED_RESULT]));
                let mut models: Vec<u16> = asset_cache::monster_models::table()?
                    .iter()
                    .filter_map(|r| r.model)
                    .chain(battle::LEGACY_CREATURES.iter().map(|(_, m, _)| *m))
                    .filter(|m| u32::from(*m) < battle::WIDE_END)
                    .collect();
                models.sort_unstable();
                models.dedup();
                owners.extend(
                    models
                        .into_iter()
                        .map(|m| (Owner::Creature(m), vec![battle::RANGED_DAMAGE])),
                );
            }
            ["defenses"] => {
                // re721: the target's guard/parry/shield reactions.
                let mut models: Vec<u16> = asset_cache::monster_models::table()?
                    .iter()
                    .filter_map(|r| r.model)
                    .chain(battle::LEGACY_CREATURES.iter().map(|(_, m, _)| *m))
                    .filter(|m| u32::from(*m) < battle::WIDE_END)
                    .collect();
                models.sort_unstable();
                models.dedup();
                owners.extend(
                    models
                        .into_iter()
                        .map(|m| (Owner::Creature(m), battle::DEFENSES.to_vec())),
                );
                owners.extend(
                    LookRace::ALL
                        .into_iter()
                        .map(|r| (Owner::Pc(r, battle::ANY_WEAPON), battle::DEFENSES.to_vec())),
                );
            }
            ["voices"] => {
                for r in LookRace::ALL {
                    for face in 0..battle::FACES {
                        let owner = Owner::Pc(r, battle::voiced(face).ok_or("face")?);
                        owners.push((
                            owner,
                            pc_routines(battle::ANY_WEAPON)
                                .into_iter()
                                .chain(battle::DEFENSES)
                                .collect(),
                        ));
                    }
                }
            }
            ["spikes"] => owners.push((Owner::System, battle::SPIKES.to_vec())),
            ["counters"] => {
                for r in LookRace::ALL {
                    let body = world_core::appearance::BodyKey::ALL
                        .into_iter()
                        .find(|b| *b as u16 == r as u16)
                        .ok_or("body without a race")?;
                    let mut weapons =
                        world_core::item_models::models(body, world_core::loadout::Slot::Main);
                    weapons.push(0);
                    weapons.sort_unstable();
                    weapons.dedup();
                    for w in weapons.into_iter().filter(|w| *w < battle::VOICED) {
                        owners.push((Owner::Pc(r, w), vec![battle::COUNTER]));
                    }
                }
            }
            ["casts"] => {
                // Every owned model of the engine's monster model table and
                // the recorded legacy caches: a caster species is drawn
                // with whatever body its package's creature cache records
                // (La Theine's Poltergeist is the goobbue body 296 there).
                let mut models: Vec<u16> = asset_cache::monster_models::table()?
                    .iter()
                    .filter_map(|r| r.model)
                    .chain(battle::LEGACY_CREATURES.iter().map(|(_, m, _)| *m))
                    .filter(|m| u32::from(*m) < battle::WIDE_END)
                    .collect();
                models.sort_unstable();
                models.dedup();
                owners.extend(
                    models
                        .into_iter()
                        .map(|m| (Owner::Creature(m), battle::CASTS.to_vec())),
                );
            }
            ["readies"] => {
                // re830: every monster model's TP-move readying `cate` (a
                // supplement: a model without it is skipped).
                let mut models: Vec<u16> = asset_cache::monster_models::table()?
                    .iter()
                    .filter_map(|r| r.model)
                    .chain(battle::LEGACY_CREATURES.iter().map(|(_, m, _)| *m))
                    .chain(asset_cache::monster_models::species_models()?)
                    .filter(|m| u32::from(*m) < battle::WIDE_END)
                    .collect();
                models.sort_unstable();
                models.dedup();
                owners.extend(
                    models
                        .into_iter()
                        .map(|m| (Owner::Creature(m), battle::READIES.to_vec())),
                );
            }
            ["species"] => {
                // re765: the species re756 rigged from LandSandBoat's pool
                // look models (`lsb-model:<model>` rows): every creature
                // routine (swings, reactions, death), the ranged reaction,
                // the defensive reactions and the cast glows a model owns,
                // as one supplement beside the existing caches (no `dada`).
                for m in asset_cache::monster_models::species_models()? {
                    let routines = (0..battle::RESULT)
                        .chain([battle::RANGED_DAMAGE])
                        .chain(battle::DEFENSES)
                        .chain(battle::CASTS)
                        .collect();
                    owners.push((Owner::Creature(m), routines));
                }
            }
            ["creature", model] => owners.push((
                Owner::Creature(model.parse().map_err(|_| "creature model")?),
                all(),
            )),
            ["pcs"] => {
                for r in LookRace::ALL {
                    owners.push((
                        Owner::Pc(r, battle::ANY_WEAPON),
                        pc_routines(battle::ANY_WEAPON),
                    ));
                    let body = world_core::appearance::BodyKey::ALL
                        .into_iter()
                        .find(|b| *b as u16 == r as u16)
                        .ok_or("body without a race")?;
                    let mut weapons =
                        world_core::item_models::models(body, world_core::loadout::Slot::Main);
                    weapons.push(0);
                    weapons.sort_unstable();
                    weapons.dedup();
                    for w in weapons.into_iter().filter(|w| *w < battle::VOICED) {
                        owners.push((Owner::Pc(r, w), pc_routines(w)));
                    }
                }
            }
            ["pc", r, w] => {
                let w: u16 = w.parse().map_err(|_| "weapon model")?;
                owners.push((
                    Owner::Pc(race(r.parse().map_err(|_| "race")?)?, w),
                    pc_routines(w),
                ));
            }
            _ => return Err(format!("unknown set {set}")),
        }
    }
    // A routine two sets both name (`species` beside `creatures`) is baked
    // once; nothing is dropped after baking.
    let mut requests: Vec<(Owner, usize)> = Vec::new();
    for (owner, routines) in owners {
        for routine in routines {
            if !requests.contains(&(owner, routine)) {
                requests.push((owner, routine));
            }
        }
    }
    let mut entries = Vec::new();
    let (mut baked, mut skipped) = (0, 0);
    for (owner, routine) in requests {
        {
            let name = String::from_utf8_lossy(&battle::ROUTINES[routine]).into_owned();
            match battle::bake(root, owner, routine) {
                Ok((entry, gaps)) => {
                    println!(
                        "BAKED {owner:?} {name} programs={} generators={} waves={:?} gaps={}",
                        entry.program.as_ref().map_or(0, |p| p.programs.len()),
                        entry.particles.generators().len(),
                        entry.sounds.iter().map(|s| s.wave).collect::<Vec<_>>(),
                        gaps.len()
                    );
                    entries.push(entry);
                    baked += 1;
                }
                Err(error) => {
                    println!("SKIP {owner:?} {name}: {error}");
                    skipped += 1;
                }
            }
        }
    }
    entries.sort_by_key(|e| e.key);
    // Two distinct routines on one key would lose one: refuse instead.
    if let Some(p) = entries.windows(2).find(|p| p[0].key == p[1].key) {
        return Err(format!(
            "two baked routines share battle key {:?}",
            p[0].key
        ));
    }
    let cache = Cache { entries };
    cache.write(out)?;
    // The written cache must read back exactly.
    let back = Cache::read(out)?;
    if back.entries.len() != cache.entries.len() {
        return Err("Battle effects cache did not read back".into());
    }
    println!(
        "WROTE {} entries ({baked} baked, {skipped} skipped) {} bytes",
        back.entries.len(),
        std::fs::metadata(out).map_err(|e| e.to_string())?.len()
    );
    Ok(())
}
