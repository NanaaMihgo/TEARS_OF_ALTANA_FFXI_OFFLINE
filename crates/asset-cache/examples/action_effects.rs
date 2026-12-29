//! Bake explicit ordinary action bindings into a new private cache.
//! Gameplay id -> animation id is engine-authored policy, recorded in the report.
//!
//! `action_effects <NEW out | --plan> <arg>...`. `races:<n,...>` applies to
//! the groups and bindings named after it (before the first, all eight
//! bodies), so one bake can hold the player actions for every body and the
//! monster moves for race 1. `--plan` prints the bindings, one
//! `PLAN category:action:animation race` line each, and bakes nothing.
use asset_cache::action_effects::{self, Cache};
use formats::pc_tables::LookRace;
/// The client ability ids of re796's `expansion` rows (the Geomancer's and
/// Rune Fencer's abilities and the runes).
fn expansion_clients() -> Vec<u16> {
    world_core::expansion_runtime::ROWS
        .iter()
        .map(|r| r.client)
        .chain(
            world_core::rune_fencer::Rune::ALL
                .iter()
                .map(|r| r.client()),
        )
        .collect()
}
/// re830: the mob-skill animations of every alter ego's TP moves (each
/// `skills` row of content/lsb/trusts.tsv, through content/lsb/mob-skills.tsv;
/// a skill id the mob-skill table lacks has no animation), sorted, distinct.
fn trust_skill_animations() -> Vec<u16> {
    let skills = &world_core::lsb_battle::tables().mob_skills;
    let mut animations: Vec<u16> = world_core::trust::trusts()
        .iter()
        .flat_map(|t| t.skills.iter())
        .filter_map(|id| skills.get(id).map(|s| s.animation))
        .collect();
    animations.sort_unstable();
    animations.dedup();
    animations
}
type Binding = (u8, u16, u16);
/// Each binding with each body of its `races:` span (the last span starting
/// at or before it), sorted by key and distinct. One key bound to two
/// animations is refused here, before anything is baked.
fn expand(
    bindings: &[Binding],
    spans: &[(usize, Vec<LookRace>)],
) -> Result<Vec<(u8, u16, u16, LookRace)>, String> {
    let mut out: Vec<(u8, u16, u16, LookRace)> = Vec::new();
    for (n, &(c, a, animation)) in bindings.iter().enumerate() {
        let races = &spans
            .iter()
            .rev()
            .find(|(at, _)| *at <= n)
            .ok_or("binding before every races span")?
            .1;
        out.extend(races.iter().map(|race| (c, a, animation, *race)));
    }
    out.sort_unstable_by_key(|(c, a, animation, race)| (*c, *a, *race as u8, *animation));
    out.dedup();
    if let Some(p) = out
        .windows(2)
        .find(|p| (p[0].0, p[0].1, p[0].3) == (p[1].0, p[1].1, p[1].3))
    {
        return Err(format!(
            "{}:{} bound to animations {} and {} for {:?}",
            p[0].0, p[0].1, p[0].2, p[1].2, p[0].3
        ));
    }
    out.sort_unstable_by_key(|(c, a, animation, race)| (*c, *a, *animation, *race as u8));
    Ok(out)
}
fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let output = std::path::PathBuf::from(
        args.next()
            .ok_or("action_effects NEW.cache category:action:animation...")?,
    );
    let plan = output.as_os_str() == "--plan";
    let mut root = None;
    if !plan {
        if output.exists() {
            return Err("Action cache output already exists".into());
        }
        let owned = std::path::PathBuf::from(
            std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?,
        )
        .canonicalize()
        .map_err(|e| e.to_string())?;
        let parent = output
            .parent()
            .unwrap_or(std::path::Path::new("."))
            .canonicalize()
            .map_err(|e| e.to_string())?;
        if parent.starts_with(&owned) {
            return Err("Action cache must be outside owned install".into());
        }
        root = Some(owned);
    }
    let mut bindings = Vec::new();
    // `races:` spans: (first binding index, bodies) — a binding takes the
    // bodies of the last span starting at or before it.
    let mut spans: Vec<(usize, Vec<LookRace>)> = vec![(0, LookRace::ALL.to_vec())];
    // re832: `trustskills` bindings whose result animation the install's
    // file table does not map (3460) are reported and left out.
    let mut unowned_ok = std::collections::BTreeSet::new();
    // Bindings from a whole set (`spells:`): one the owned file cannot
    // resolve is reported and left out instead of failing the bake.
    let mut tolerated = std::collections::BTreeSet::new();
    // re711: `base:<cache>` starts from an existing cache's entries, kept
    // unchanged; a new binding may not repeat one of its keys.
    let mut base = Vec::new();
    // re748: `drop:<category>:<action>` removes that key's base entries
    // (every race) before the new bindings are added: a corrected table row
    // replaces its old binding, a dropped row leaves the cache.
    let mut dropped: Vec<(u8, u16)> = Vec::new();
    for arg in args {
        if let Some(path) = arg.strip_prefix("base:") {
            base.extend(Cache::read(std::path::Path::new(path))?.entries);
            continue;
        }
        if let Some(key) = arg.strip_prefix("drop:") {
            let (c, a) = key.split_once(':').ok_or("drop:<category>:<action>")?;
            dropped.push((
                c.parse().map_err(|_| "drop category")?,
                a.parse().map_err(|_| "drop action")?,
            ));
            continue;
        }
        // re708: `races:<n,...>` bakes only those bodies (1-8), for the
        // groups and bindings named after it.
        if let Some(list) = arg.strip_prefix("races:") {
            let races = list
                .split(',')
                .map(|n| {
                    let n: u8 = n.parse().map_err(|_| "race number")?;
                    LookRace::ALL
                        .into_iter()
                        .find(|r| *r as u8 == n)
                        .ok_or("unknown race")
                })
                .collect::<Result<Vec<_>, _>>()?;
            spans.push((bindings.len(), races));
            continue;
        }
        // re708: `weaponskills` binds every host weapon skill with a client
        // weapon-skill id to that id's own animation (engine policy: the
        // engine, as the server, sends the skill's own id; the client keeps
        // one per-race motion bank per id). The four legacy commands are the
        // first ids of their families' blocks of sixteen, as the
        // source-bound rows sit (Hard Slash 48, Raging Axe 64, Shield Break
        // 80, Slice 96, Double Thrust 112). Authored rows have no client id
        // and present nothing.
        // re784: the bank is the skill's own `animation` (LandSandBoat's
        // weapon_skills.yaml, world_core::retail_weapon_skills), not its id:
        // the client's per-race category-3 banks are laid out by weapon family
        // (sword 1-15, hand-to-hand 16-30, dagger 31-45, axe 46-60 ...), each
        // bank's own group tag naming its family and index (Fast Blade's bank
        // 1 holds '0011', Hard Slash's 106 '0711'). re708's id-as-bank rows
        // played another skill's bank (Fast Blade's 32 is Viper Bite's).
        // Every usable retail row of the level-75 era is bound, and the four legacy
        // commands take their retail skill's bank. Bake over an older cache
        // with `drop:3:<id>` for each re708 row (5 23 48 64 80 96 112 166
        // 42040 42041 42042 42043).
        // re791: `weaponskills99` binds only the rows above re784's table
        // (combat skill 290-357: levels 76-99), for a bake over a cache that
        // already holds re784's 160 rows (v108's).
        if arg == "weaponskills99" {
            for row in world_core::retail_weapon_skills::rows().iter().filter(|r| {
                r.level > 250
                    && matches!(
                        r.gate,
                        world_core::retail_weapon_skills::Gate::Skill
                            | world_core::retail_weapon_skills::Gate::Merit
                    )
            }) {
                bindings.push((3, row.id.id(), row.animation));
            }
            continue;
        }
        if arg == "weaponskills" {
            use world_core::weapon_skills::Id;
            // Every row, the relic and mythic ones too: a mythic row opens
            // with its Vigil weapon or its job's Unlocking a Myth.
            for row in world_core::retail_weapon_skills::rows() {
                bindings.push((3, row.id.id(), row.animation));
            }
            let bank = |id: Id| {
                world_core::retail_weapon_skills::row(id)
                    .expect("retail row")
                    .animation
            };
            for (legacy, retail) in [
                (Id::LegacyCombo, Id::Combo),
                (Id::LegacyWaspSting, Id::WaspSting),
                (Id::LegacyFastBlade, Id::FastBlade),
                (Id::LegacyHeavySwing, Id::HeavySwing),
            ] {
                bindings.push((3, legacy.id(), bank(retail)));
            }
            continue;
        }
        // re708: `spells:<level>` binds every learnable spell some job
        // learns by that level to its own effect file (2800 + id).
        if let Some(level) = arg.strip_prefix("spells:") {
            let level: u8 = level.parse().map_err(|_| "spell level")?;
            for spell in world_core::spellbook::Spell::EXTENDED {
                let definition = spell.definition();
                if world_core::jobs::Job::ROSTER
                    .into_iter()
                    .filter_map(|job| definition.required_level(job))
                    .any(|l| l <= level)
                {
                    bindings.push((4, spell as u16, spell as u16));
                    tolerated.insert((4u8, spell as u16));
                }
            }
            continue;
        }
        // re711: `abilities` binds every job ability of the engine's
        // presentation table (world_core::ability_effects): key action = the
        // owned client ability id, animation = its engine-authored bank.
        // re748: a `body:` row binds (3, BODY_ACTION_BASE + client) to the
        // actor's per-race weapon-skill-category bank.
        if arg == "abilities" {
            // re753: every distinct (variant) bank of a row.
            for row in world_core::ability_effects::rows() {
                bindings.extend(row.bindings());
            }
            continue;
        }
        // `classic-abilities`: `abilities` without the `extra` rows and the
        // rows `expansion` binds (the Geomancer's and Rune Fencer's, which live in the extra
        // cache `FFXI_ACTION_EFFECTS_EXTRA`), for a one-shot main cache.
        if arg == "classic-abilities" {
            let clients = expansion_clients();
            for row in world_core::ability_effects::rows()
                .iter()
                .filter(|r| !clients.contains(&r.client) && !r.extra())
            {
                bindings.extend(row.bindings());
            }
            continue;
        }
        // re717: `monsterskills` binds every monster TP move of the engine's
        // table (world_core::monster_skills): key action = animation = the
        // engine-authored effect file 3900 + animation, category 11. Bake
        // with `races:1` (a monster source keys its entry as race 1).
        if arg == "monsterskills" {
            for m in &world_core::monster_skills::table().moves {
                bindings.push((
                    world_core::monster_skills::CATEGORY,
                    m.animation,
                    m.animation,
                ));
            }
            continue;
        }
        // `petskills` binds the jug pets' Ready moves
        // (world_core::pet_looks) that `monsterskills` does not hold.
        if arg == "petskills" {
            let table = world_core::monster_skills::table();
            let mut animations: Vec<u16> = world_core::pet_looks::models()
                .into_values()
                .flatten()
                .filter(|a| !table.moves.iter().any(|m| m.animation == *a))
                .collect();
            animations.sort_unstable();
            animations.dedup();
            for a in animations {
                bindings.push((world_core::monster_skills::CATEGORY, a, a));
                unowned_ok.insert((world_core::monster_skills::CATEGORY, a));
            }
            continue;
        }
        // re796: `geomancy` binds the sixty Indi-/Geo- spells and Foil:
        // key action = the client spell id (768-827, 840), animation = the
        // spell's own magic effect file 2800 + n (LandSandBoat's
        // `spell_list.animation`; 861 `g_ri` ... 890, Foil 903). An Indi-
        // and a Geo- spell of one effect share their file.
        // re796: `expansion` binds only the Geomancer's and Rune Fencer's
        // presentation rows (their abilities and runes), for a cache baked
        // on its own (no base) that the viewer merges
        // (FFXI_ACTION_EFFECTS_EXTRA).
        if arg == "expansion" {
            let clients = expansion_clients();
            for row in world_core::ability_effects::rows()
                .iter()
                .filter(|r| clients.contains(&r.client) && !r.extra())
            {
                bindings.extend(row.bindings());
            }
            continue;
        }
        // `body-abilities` and `extra-abilities` bind the table's `extra`
        // rows, for the extra cache: the weapon-skill-category banks (for
        // every body), and the effects every race shares (bake with
        // `races:1`; the viewer takes race 1's entry for a race without).
        if arg == "body-abilities" || arg == "extra-abilities" {
            let shared = arg == "extra-abilities";
            for row in world_core::ability_effects::rows()
                .iter()
                .filter(|r| r.extra() && shared == action_effects::shared_by_races(r.category))
            {
                bindings.extend(row.bindings());
            }
            continue;
        }
        if arg == "geomancy" {
            for s in world_core::geomancy::spells() {
                bindings.push((4, s.id, s.animation));
            }
            bindings.push((
                4,
                world_core::rune_fencer::FOIL_SPELL,
                world_core::rune_fencer::FOIL_ANIMATION,
            ));
            continue;
        }
        // re801: the shared spells past the frozen 208 slots
        // (world_core::expansion_magic): key action = the spell id, animation
        // = LandSandBoat's (the -ra spells' 891-902, Shell V 52, Crusade 825
        // ...); Baramnesia/Baramnesra carry none. For a separate extra cache
        // (FFXI_ACTION_EFFECTS_EXTRA), as re796's.
        if arg == "expansion-spells" {
            for row in world_core::expansion_magic::rows() {
                if row.animation != 0 {
                    bindings.push((4, row.spell as u16, row.animation));
                    tolerated.insert((4u8, row.spell as u16));
                }
            }
            continue;
        }
        // re830/re832: `trustskills` binds every alter ego's TP move (the
        // mob-skill ids of each `skills` row of content/lsb/trusts.tsv) to
        // its mob-skill animation (content/lsb/mob-skills.tsv), category
        // 11, key action = animation, as `monsterskills`. Bake with
        // `races:1`. An animation whose effect file the install's file
        // table does not map (3460) is reported UNOWNED and left out.
        if arg == "trustskills" {
            for a in trust_skill_animations() {
                bindings.push((world_core::monster_skills::CATEGORY, a, a));
                unowned_ok.insert((world_core::monster_skills::CATEGORY, a));
            }
            continue;
        }
        // `derivedskills` binds the TP moves of the families the engine's
        // table does not author (world_core::monster_skills::derived:
        // LandSandBoat's lists), as `monsterskills`, each animation once and
        // none the authored table already binds. Bake with `races:1`. An
        // animation without a file in the install, or whose file does not
        // bake, is reported and left out (the move then plays no effect).
        // Not part of the game recipe: the 790 effects come to about 650
        // MB, more than the viewer's combined action caches may hold, so a
        // derived move plays without its effect until the caches load by
        // need.
        if arg == "derivedskills" {
            let table = world_core::monster_skills::table();
            let mut animations: Vec<u16> =
                table.derived_moves().iter().map(|m| m.animation).collect();
            animations.sort_unstable();
            animations.dedup();
            for a in animations {
                if table.moves.iter().any(|m| m.animation == a) {
                    continue;
                }
                let key = (world_core::monster_skills::CATEGORY, a);
                bindings.push((key.0, a, a));
                unowned_ok.insert(key);
                tolerated.insert(key);
            }
            continue;
        }
        if arg == "casts" {
            for family in action_effects::CastFamily::ALL {
                bindings.push((action_effects::CAST_CATEGORY, family as u16, family as u16));
            }
            continue;
        }
        let f: Vec<_> = arg.split(':').collect();
        if f.len() != 3 {
            return Err("Expected category:gameplay-action:result-animation".into());
        }
        bindings.push((
            f[0].parse::<u8>().map_err(|e| e.to_string())?,
            f[1].parse::<u16>().map_err(|e| e.to_string())?,
            f[2].parse::<u16>().map_err(|e| e.to_string())?,
        ));
    }
    let mut bindings = expand(&bindings, &spans)?;
    if !dropped.is_empty() {
        let before = base.len();
        base.retain(|e| !dropped.contains(&(e.key.category, e.key.action)));
        println!("DROPPED {} base entries", before - base.len());
    }
    // re718: a binding the base already holds with the same animation is
    // kept as the base baked it (so `abilities` over a re711 base adds only
    // the new rows); one that would change a base key's animation fails.
    let before = bindings.len();
    bindings.retain(|(c, a, animation, _)| {
        !base
            .iter()
            .any(|e| e.key.category == *c && e.key.action == *a && e.animation == *animation)
    });
    if before != bindings.len() {
        println!(
            "KEPT {} bindings already in the base",
            before - bindings.len()
        );
    }
    if let Some(entry) = base.iter().find(|e| {
        bindings
            .iter()
            .any(|(c, a, _, _)| e.key.category == *c && e.key.action == *a)
    }) {
        return Err(format!("binding repeats base key {:?}", entry.key));
    }
    if bindings.is_empty() {
        return Err("Explicit action bindings required".into());
    }
    if plan {
        for (c, a, animation, race) in &bindings {
            println!("PLAN {c}:{a}:{animation} {}", *race as u8);
        }
        println!(
            "PLANNED {} entries ({} from base)",
            bindings.len(),
            base.len()
        );
        return Ok(());
    }
    let root = root.ok_or("FFXI_DATA_DIR required")?;
    let tables = formats::ftable::FileTables::open(&root).map_err(|e| e.to_string())?;
    let mut cache = Cache::default();
    let based = base.len();
    cache.entries.extend(base);
    let mut failures = 0;
    let first_race = bindings.first().map(|b| b.3);
    for (category, action, animation, race) in bindings {
        {
            if unowned_ok.contains(&(category, action)) {
                let slot = action_effects::resource_slot(category, animation, race, true)?;
                if tables.resolve(slot as usize).is_none() {
                    println!(
                        "UNOWNED {race:?} {category}:{action}:{animation}: file {slot} is not in the install's file table"
                    );
                    continue;
                }
            }
            match action_effects::bake(&root, race, category, action, animation) {
                Ok((entry, skipped)) => {
                    println!("BAKED race={race:?} category={category} action={action} result-animation={animation} slot={} source={:016x} visuals={} generators={} tracks={} mapping=engine-authored",entry.slot,entry.source,entry.particles.visuals().len(),entry.particles.generators().len(),entry.tracks.len());
                    // re711: `ACTION_DUMP=1` prints each resolved program's
                    // commands (inspection: who it runs on, op 0x21/0x25
                    // reactions, op 0x09 hand-offs).
                    if std::env::var_os("ACTION_DUMP").is_some() && Some(race) == first_race {
                        if let Some(set) = &entry.program {
                            for (n, p) in set.programs.iter().enumerate() {
                                println!(
                                    "  program[{n}] '{}' resource={}",
                                    String::from_utf8_lossy(&p.name),
                                    p.resource
                                );
                                for i in &p.commands {
                                    println!(
                                        "    op={:#04x} delay={} dur={} link={:?} args={:x?}",
                                        i.opcode, i.delay, i.duration, i.link, i.args
                                    );
                                }
                            }
                        }
                        for (n, g) in entry.particles.generators().iter().enumerate() {
                            println!(
                                "  gen[{n}] {} anchor={} caster={:?} target={:?}",
                                String::from_utf8_lossy(&g.name()),
                                g.anchor_type(),
                                g.caster(),
                                g.target()
                            );
                        }
                    }
                    for gap in skipped {
                        println!(
                            "GAP race={race:?} action={action} at={} name={} {}",
                            gap.at,
                            String::from_utf8_lossy(&gap.name),
                            gap.reason
                        );
                    }
                    cache.entries.push(entry);
                }
                Err(error) if tolerated.contains(&(category, action)) => {
                    println!("SKIPPED {race:?} {category}:{action}:{animation}: {error}");
                }
                Err(error) => {
                    eprintln!("FAILED {race:?} {category}:{action}:{animation}: {error}");
                    failures += 1;
                }
            }
        }
    }
    if failures > 0 {
        return Err(format!(
            "{failures} action bindings failed; output not written"
        ));
    }
    cache.entries.sort_by_key(|e| e.key);
    cache.write(&output)?;
    let reread = Cache::read(&output)?;
    if reread != cache {
        return Err("Written action cache failed roundtrip".into());
    }
    println!(
        "PASS {} bindings ({} from base) -> {}",
        cache.entries.len(),
        based,
        output.display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use LookRace::*;
    #[test]
    fn races_apply_to_the_bindings_after_them() {
        let spans = vec![(0, LookRace::ALL.to_vec()), (2, vec![HumeMale])];
        let got = expand(&[(4, 1, 1), (3, 5, 9), (11, 7, 7), (11, 8, 8)], &spans).unwrap();
        assert_eq!(got.iter().filter(|b| b.1 == 1).count(), 8);
        assert_eq!(got.iter().filter(|b| b.1 == 5).count(), 8);
        assert_eq!(
            got.iter().filter(|b| b.0 == 11).collect::<Vec<_>>(),
            [&(11, 7, 7, HumeMale), &(11, 8, 8, HumeMale)]
        );
        // A binding named twice is baked once; one key with two animations
        // is refused before baking.
        assert_eq!(
            expand(&[(4, 1, 1), (4, 1, 1)], &spans[..1]).unwrap().len(),
            8
        );
        assert!(expand(&[(4, 1, 1), (4, 1, 2)], &spans[..1]).is_err());
        // Different bodies may bind one action differently.
        let split = vec![(0, vec![Galka]), (1, vec![Mithra])];
        assert_eq!(expand(&[(4, 1, 1), (4, 1, 2)], &split).unwrap().len(), 2);
    }
    #[test]
    fn classic_and_expansion_abilities_partition_the_table() {
        let clients = expansion_clients();
        let rows = world_core::ability_effects::rows();
        let expansion = rows.iter().filter(|r| clients.contains(&r.client)).count();
        let classic = rows.iter().filter(|r| !clients.contains(&r.client)).count();
        assert!(expansion > 0 && classic > expansion);
        assert_eq!(expansion + classic, rows.len());
    }
    /// The alter egos' moves: 139 distinct animations at the current tables,
    /// 3460 among them (its effect file is not in the reference install's
    /// file table, so a bake reports it UNOWNED instead of failing).
    #[test]
    fn trust_skill_animations_come_from_the_trust_and_mob_skill_tables() {
        let a = trust_skill_animations();
        assert!(a.windows(2).all(|p| p[0] < p[1]));
        assert!(a.contains(&3460));
        let skills = &world_core::lsb_battle::tables().mob_skills;
        for t in world_core::trust::trusts() {
            for id in &t.skills {
                if let Some(s) = skills.get(id) {
                    assert!(a.binary_search(&s.animation).is_ok());
                }
            }
        }
    }
}
