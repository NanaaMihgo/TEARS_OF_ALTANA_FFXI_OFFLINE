//! Closed model attachment proof; no item joins or gameplay capabilities.
use asset_cache::{
    character::Locomotion,
    original_action::{Family, Set},
    original_body,
    original_gear::{Cache, Outfit, Presentation},
    original_weapon::{self, DrawState, Pose, Weapon},
    proof_output::Output,
};
use engine::{mesh::MeshData, surface::MeshSurface};
use formats::pc_tables::ModelSlot;
use glam::Vec3;
use renderer::{mesh::MeshRenderer, Headless};
use std::{
    fmt::Write,
    path::{Path, PathBuf},
    sync::Arc,
};

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() != 3
        || !matches!(
            args[2].to_str(),
            Some(
                "audit"
                    | "native"
                    | "artifacts-audit"
                    | "artifacts-native"
                    | "ranged-audit"
                    | "ranged-native"
                    | "combat-audit"
                    | "combat-native"
                    | "combat-mixed-audit"
                    | "combat-mixed-native"
                    | "wardrobe-audit"
                    | "wardrobe-native"
            )
        )
    {
        return Err(
            "preview_original_weapons <owned-root> <new-target-output> <audit|native|artifacts-audit|artifacts-native|ranged-audit|ranged-native|combat-audit|combat-native|combat-mixed-audit|wardrobe-audit|wardrobe-native>".into(),
        );
    }
    let root = PathBuf::from(&args[0]);
    let allowed = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let output = Output::create(&PathBuf::from(&args[1]), &allowed, &root)?;
    let mode = args[2].to_str().unwrap();
    let gpu = if mode.ends_with("native") {
        Some(Headless::new().ok_or("GPU unavailable")?)
    } else {
        None
    };
    if mode.starts_with("wardrobe-") {
        return wardrobe(&root, &output, gpu.as_ref());
    }
    let mut cache = Cache::open(&root)?;
    if mode.starts_with("artifacts-") {
        return artifacts(&mut cache, &output, gpu.as_ref());
    }
    if mode.starts_with("combat-") {
        return combat(
            &root,
            &mut cache,
            &output,
            gpu.as_ref(),
            mode.starts_with("combat-mixed-"),
        );
    }
    if mode.starts_with("ranged-") {
        return ranged(&root, &mut cache, &output, gpu.as_ref());
    }
    let mut observations = "case\tvertices\tvisible_pixels\n".to_owned();
    let mut unresolved = "case\treason\n".to_owned();
    let mut sources = "body\tslot\tmodel\tpath\tbytes\tsha256\n".to_owned();
    let mut count = 0;
    let mut failed = 0;
    for (race, _) in original_body::CANDIDATES {
        let body = cache.prepare(race, Outfit::BASE)?;
        let other_race = if race as u8 == 5 {
            original_body::CANDIDATES[1].0
        } else {
            original_body::CANDIDATES[0].0
        };
        let other = cache.prepare(other_race, Outfit::BASE)?;
        let actions = Set::load(&root, race)?;
        let mut loaded = Vec::new();
        for (slot, model) in original_weapon::proof_models(race)? {
            let weapon = Weapon::load(&mut cache, &body, slot, model)?;
            let source = weapon.source();
            writeln!(
                sources,
                "{}\t{}\t{model}\t{}\t{}\t{}",
                race as u8, slot as u8, source.path, source.bytes, source.sha256
            )
            .unwrap();
            for state in [
                Locomotion::Idle,
                Locomotion::Walk,
                Locomotion::Run,
                Locomotion::Rest,
                Locomotion::Downed,
            ] {
                let bare = body.mesh(state, 0.5)?;
                for draw in [DrawState::Stowed, DrawState::Drawn] {
                    for (index, phase) in [0., 0.5, 1.].into_iter().enumerate() {
                        let name = format!(
                            "b{}-s{}-m{model}-{state:?}-{draw:?}-p{index}",
                            race as u8, slot as u8
                        );
                        match original_weapon::compose(
                            &body,
                            &[(&weapon, draw)],
                            Pose::Locomotion(state),
                            phase,
                        ) {
                            Ok((mesh, surface)) => {
                                if phase == 0.5
                                    && mesh.vertices[..bare.vertices.len()] != bare.vertices
                                {
                                    return Err("Weapon override changed body geometry".into());
                                }
                                let native = matches!(state, Locomotion::Idle) && index == 1;
                                record(
                                    &output,
                                    if native { gpu.as_ref() } else { None },
                                    &mesh,
                                    &surface,
                                    &name,
                                    &mut observations,
                                )?;
                                count += 1;
                            }
                            Err(e) => {
                                writeln!(unresolved, "{name}\t{e}").unwrap();
                                failed += 1;
                            }
                        }
                    }
                }
            }
            for stage in actions.stages().iter().filter(|s| {
                matches!(
                    s.family(),
                    Family::BlackMagic | Family::Archery | Family::Marksmanship
                )
            }) {
                let name = format!(
                    "b{}-s{}-m{model}-{}-Stowed",
                    race as u8,
                    slot as u8,
                    String::from_utf8_lossy(&stage.clip())
                );
                let (mesh, surface) = original_weapon::compose(
                    &body,
                    &[(&weapon, DrawState::Stowed)],
                    Pose::Action(stage),
                    0.5,
                )?;
                record(&output, None, &mesh, &surface, &name, &mut observations)?;
                count += 1;
            }
            for result in [
                original_weapon::compose(
                    &other,
                    &[(&weapon, DrawState::Stowed)],
                    Pose::Locomotion(Locomotion::Idle),
                    0.,
                ),
                original_weapon::compose(
                    &body,
                    &[(&weapon, DrawState::Stowed)],
                    Pose::Locomotion(Locomotion::Idle),
                    f32::NAN,
                ),
                original_weapon::compose(
                    &body,
                    &[(&weapon, DrawState::Stowed), (&weapon, DrawState::Stowed)],
                    Pose::Locomotion(Locomotion::Idle),
                    0.,
                ),
            ] {
                if result.is_ok() {
                    return Err("Weapon proof accepted invalid body/phase/slot".into());
                }
            }
            loaded.push(weapon);
        }
        for (label, main, sub) in [
            ("paired", 130, 130),
            ("dual", 249, 249),
            ("shield", 249, 32),
        ] {
            let main = loaded
                .iter()
                .find(|w| w.slot() == ModelSlot::Main && w.model() == main)
                .unwrap();
            let sub = loaded
                .iter()
                .find(|w| w.slot() == ModelSlot::Sub && w.model() == sub)
                .unwrap();
            for draw in [DrawState::Stowed, DrawState::Drawn] {
                let name = format!("b{}-{label}-{draw:?}", race as u8);
                let (mesh, surface) = original_weapon::compose(
                    &body,
                    &[(main, draw), (sub, draw)],
                    Pose::Locomotion(Locomotion::Idle),
                    0.5,
                )?;
                record(
                    &output,
                    gpu.as_ref(),
                    &mesh,
                    &surface,
                    &name,
                    &mut observations,
                )?;
                count += 1;
            }
        }
        let weapon = &loaded[0];
        let mut current = Presentation::new(Arc::clone(&other), 7u32);
        if current
            .replace(&mut cache, Outfit::BASE, |p| {
                original_weapon::compose(
                    p,
                    &[(weapon, DrawState::Drawn)],
                    Pose::Locomotion(Locomotion::Idle),
                    0.,
                )?;
                Ok(8)
            })
            .is_ok()
            || !Arc::ptr_eq(current.current(), &other)
            || *current.render() != 7
        {
            return Err("Failed weapon preparation replaced valid presentation".into());
        }
    }
    output.write("observations.tsv", observations.as_bytes())?;
    output.write("unresolved.tsv", unresolved.as_bytes())?;
    output.write("sources.tsv", sources.as_bytes())?;
    println!("{count} prepared model poses; {failed} explicit unresolved poses; {} shared decoded pieces. No original combat schedule or retail joins inferred.", cache.decoded_piece_count());
    Ok(())
}

/// Sample the original action tracks without adding a hand override. This
/// records visibility/shape, and does not execute the routine's full schedule.
fn combat(
    root: &Path,
    cache: &mut Cache,
    output: &Output,
    gpu: Option<&Headless>,
    mixed: bool,
) -> Result<(), String> {
    use asset_cache::original_combat;
    let mut observations = "case\tvertices\tvisible_pixels\n".to_owned();
    let mut unresolved = "case\treason\n".to_owned();
    let mut sources = "body\tanimation\tvariant\tpart\tpath\tbytes\tsha256\n".to_owned();
    let mut commands =
        "body\tanimation\tvariant\tkind\tclip\troutine\trecord_offset\tcommand_offset\tdata_hex\n"
            .to_owned();
    let mut count = 0;
    let mut failed = 0;
    for (race, _) in original_body::CANDIDATES {
        let mut banks = std::collections::BTreeMap::new();
        for &armor in if mixed {
            &[0, 1, 3, 64, 66, 68, 70, 72, 74][..]
        } else {
            &[0][..]
        } {
            let body = cache.prepare(race, Outfit { models: [armor; 5] })?;
            for (_, model) in original_weapon::proof_models(race)?
                .into_iter()
                .filter(|(s, _)| *s == ModelSlot::Main)
            {
                let weapon = Weapon::load(cache, &body, ModelSlot::Main, model)?;
                let Some(animation) = weapon.combat_animation() else {
                    writeln!(
                        unresolved,
                        "b{}-m{model}\tMissing original combat metadata",
                        race as u8
                    )
                    .unwrap();
                    failed += 1;
                    continue;
                };
                if let std::collections::btree_map::Entry::Vacant(entry) = banks.entry(animation) {
                    let loaded = original_combat::Set::load(root, race, animation);
                    if let Ok(bank) = &loaded {
                        for (part, s) in bank.sources().iter().enumerate() {
                            writeln!(
                                sources,
                                "{}\t{}\t{}\t{part}\t{}\t{}\t{}",
                                race as u8, animation.0, animation.1, s.path, s.bytes, s.sha256
                            )
                            .unwrap();
                        }
                        for stage in bank.stages() {
                            let (a, b, data) = stage.command().map_or(
                                (String::new(), String::new(), String::new()),
                                |(a, b, d)| {
                                    (
                                        a.to_string(),
                                        b.to_string(),
                                        d.iter().map(|v| format!("{v:02x}")).collect(),
                                    )
                                },
                            );
                            writeln!(
                                commands,
                                "{}\t{}\t{}\t{:?}\t{}\t{}\t{a}\t{b}\t{data}",
                                race as u8,
                                animation.0,
                                animation.1,
                                stage.kind(),
                                String::from_utf8_lossy(&stage.clip()),
                                stage
                                    .routine()
                                    .map_or(String::new(), |s| String::from_utf8_lossy(&s)
                                        .into_owned())
                            )
                            .unwrap();
                        }
                    }
                    entry.insert(loaded);
                }
                let bank = match &banks[&animation] {
                    Ok(bank) => bank,
                    Err(e) => {
                        writeln!(unresolved, "b{}-m{model}\t{e}", race as u8).unwrap();
                        failed += 1;
                        continue;
                    }
                };
                for stage in bank.stages() {
                    for (index, phase) in [0., 0.5, 1.].into_iter().enumerate() {
                        for draw in [DrawState::Stowed, DrawState::Drawn] {
                            let name = format!(
                                "b{}-a{armor}-m{model}-{:?}-{draw:?}-p{index}",
                                race as u8,
                                stage.kind()
                            )
                            .replace(['(', ')'], "");
                            match original_weapon::compose(
                                &body,
                                &[(&weapon, draw)],
                                Pose::Combat(stage),
                                phase,
                            ) {
                                Ok((mesh, surface)) => {
                                    let (bare, _) = original_weapon::compose(
                                        &body,
                                        &[],
                                        Pose::Combat(stage),
                                        phase,
                                    )?;
                                    if mesh.vertices[..bare.vertices.len()] != bare.vertices {
                                        return Err("Combat attachment changed body".into());
                                    }
                                    record(
                                        output,
                                        if index == 1
                                            && matches!(draw, DrawState::Stowed)
                                            && ((model == 289 && armor == 0)
                                                || (mixed
                                                    && (race as u8 == 5 || race as u8 == 6)
                                                    && armor == 64
                                                    && (model == 79 || model == 220)))
                                        {
                                            gpu
                                        } else {
                                            None
                                        },
                                        &mesh,
                                        &surface,
                                        &name,
                                        &mut observations,
                                    )?;
                                    count += 1;
                                }
                                Err(e) => {
                                    writeln!(unresolved, "{name}\t{e}").unwrap();
                                    failed += 1;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    output.write("observations.tsv", observations.as_bytes())?;
    output.write("unresolved.tsv", unresolved.as_bytes())?;
    output.write("sources.tsv", sources.as_bytes())?;
    output.write("commands.tsv", commands.as_bytes())?;
    println!("{count} combat source compositions; {failed} unresolved. Source stages only, no effect schedule, gameplay hit timing or retail joins.");
    Ok(())
}

fn ranged(
    root: &Path,
    cache: &mut Cache,
    output: &Output,
    gpu: Option<&Headless>,
) -> Result<(), String> {
    let mut evidence = "case\tvertices\tvisible_pixels\n".to_owned();
    let mut geometry = "case\tnondegenerate_weapon_triangles\n".to_owned();
    let mut unresolved = "case\treason\n".to_owned();
    let mut sources = "body\tslot\tmodel\tranged_type\tpath\tbytes\tsha256\n".to_owned();
    let mut count = 0;
    let mut failed = 0;
    for (race, _) in original_body::CANDIDATES {
        let body = cache.prepare(race, Outfit::BASE)?;
        let actions = Set::load(root, race)?;
        for (slot, model) in original_weapon::proof_models(race)?
            .into_iter()
            .filter(|(s, _)| *s == ModelSlot::Ranged)
        {
            let weapon = Weapon::load(cache, &body, slot, model)?;
            let kind = weapon.ranged_type();
            let source = weapon.source();
            writeln!(
                sources,
                "{}\t{}\t{model}\t{}\t{}\t{}\t{}",
                race as u8,
                slot as u8,
                kind.map_or_else(|| "none".to_owned(), |value| value.to_string()),
                source.path,
                source.bytes,
                source.sha256
            )
            .unwrap();
            let family = match kind {
                Some(3) => Family::Marksmanship,
                Some(4) => Family::Throwing,
                Some(6) => Family::Archery,
                _ => {
                    writeln!(
                        unresolved,
                        "b{}-m{model}\tSource type {kind:?} has no verified action mapping",
                        race as u8
                    )
                    .unwrap();
                    failed += 1;
                    continue;
                }
            };
            for stage in actions.stages().iter().filter(|s| s.family() == family) {
                for (index, phase) in [0., 0.5, 1.].into_iter().enumerate() {
                    let name = format!(
                        "b{}-m{model}-{}-SourcePose-p{index}",
                        race as u8,
                        String::from_utf8_lossy(&stage.clip())
                    );
                    let result = original_weapon::compose(
                        &body,
                        &[(&weapon, DrawState::Stowed)],
                        Pose::Action(stage),
                        phase,
                    );
                    let (mesh, surface) = match result {
                        Ok(value) => value,
                        Err(e) => {
                            writeln!(unresolved, "{name}\t{e}").unwrap();
                            failed += 1;
                            continue;
                        }
                    };
                    let (bare, _) =
                        original_weapon::compose(&body, &[], Pose::Action(stage), phase)?;
                    if mesh.vertices[..bare.vertices.len()] != bare.vertices {
                        return Err("Ranged source pose changed armor".into());
                    }
                    let nondegenerate = mesh.indices[bare.indices.len()..]
                        .as_chunks::<3>()
                        .0
                        .iter()
                        .filter(|ids| {
                            let a = Vec3::from_array(mesh.vertices[ids[0] as usize].position);
                            let b = Vec3::from_array(mesh.vertices[ids[1] as usize].position);
                            let c = Vec3::from_array(mesh.vertices[ids[2] as usize].position);
                            (b - a).cross(c - a).length_squared() > 1e-12
                        })
                        .count();
                    writeln!(geometry, "{name}\t{nondegenerate}").unwrap();
                    record(
                        output,
                        if matches!(model, 25 | 33 | 52 | 60) {
                            gpu
                        } else {
                            None
                        },
                        &mesh,
                        &surface,
                        &name,
                        &mut evidence,
                    )?;
                    count += 1;
                }
            }
        }
    }
    output.write("observations.tsv", evidence.as_bytes())?;
    output.write("geometry.tsv", geometry.as_bytes())?;
    output.write("sources.tsv", sources.as_bytes())?;
    output.write("unresolved.tsv", unresolved.as_bytes())?;
    println!("{count} ranged source poses; {failed} unresolved. No draw override, visibility timing, projectile dispatch or gameplay admission inferred.");
    Ok(())
}

fn artifacts(cache: &mut Cache, output: &Output, gpu: Option<&Headless>) -> Result<(), String> {
    use asset_cache::original_gear::artifact_armor_model;
    use world_core::artifact_chains;
    let mut evidence = "case\tvertices\tvisible_pixels\n".to_owned();
    let mut assignments = "body\titem\tjob\tmain\tpaired\tpolicy\n".to_owned();
    let mut sources = "body\titem\tslot\tmodel\tpath\tbytes\tsha256\n".to_owned();
    let mut count = 0;
    for (race, _) in original_body::CANDIDATES {
        for step in artifact_chains::tables() {
            let Some(models) = original_weapon::artifact_weapon_models(step.item) else {
                continue;
            };
            let mut full = Outfit::BASE;
            for armor in artifact_chains::tables()
                .iter()
                .filter(|a| a.chain == step.chain)
            {
                if let Some((slot, model)) = artifact_armor_model(armor.item) {
                    full.models[slot as usize - 1] = model;
                }
            }
            writeln!(
                assignments,
                "{}\t{}\t{}\t{}\t{}\tauthored-original-model",
                race as u8,
                step.item as u32,
                step.chain.key(),
                models.main,
                models.paired.map_or("-".into(), |m| m.to_string())
            )
            .unwrap();
            for (outfit_name, outfit) in [("base", Outfit::BASE), ("full", full)] {
                let body = cache.prepare(race, outfit)?;
                let main = Weapon::load(cache, &body, ModelSlot::Main, models.main)?;
                let sub = models
                    .paired
                    .map(|m| Weapon::load(cache, &body, ModelSlot::Sub, m))
                    .transpose()?;
                if outfit_name == "base" {
                    for weapon in std::iter::once(&main).chain(sub.iter()) {
                        let s = weapon.source();
                        writeln!(
                            sources,
                            "{}\t{}\t{}\t{}\t{}\t{}\t{}",
                            race as u8,
                            step.item as u32,
                            weapon.slot() as u8,
                            weapon.model(),
                            s.path,
                            s.bytes,
                            s.sha256
                        )
                        .unwrap();
                    }
                }
                for state in [
                    Locomotion::Idle,
                    Locomotion::Walk,
                    Locomotion::Run,
                    Locomotion::Rest,
                    Locomotion::Downed,
                ] {
                    for draw in [DrawState::Stowed, DrawState::Drawn] {
                        let mut weapons = vec![(&main, draw)];
                        if let Some(sub) = &sub {
                            weapons.push((sub, draw));
                        }
                        for (index, phase) in [0., 0.5, 1.].into_iter().enumerate() {
                            let name = format!(
                                "b{}-{}-{outfit_name}-{state:?}-{draw:?}-p{index}",
                                race as u8,
                                step.chain.key()
                            );
                            let (mesh, surface) = original_weapon::compose(
                                &body,
                                &weapons,
                                Pose::Locomotion(state),
                                phase,
                            )?;
                            let bare = body.mesh(state, phase)?;
                            if mesh.vertices[..bare.vertices.len()] != bare.vertices {
                                return Err("Artifact weapon deformed armor".into());
                            }
                            record(
                                output,
                                if matches!(state, Locomotion::Idle) && index == 1 {
                                    gpu
                                } else {
                                    None
                                },
                                &mesh,
                                &surface,
                                &name,
                                &mut evidence,
                            )?;
                            count += 1;
                        }
                    }
                }
            }
        }
    }
    output.write("artifact-weapons.tsv", assignments.as_bytes())?;
    output.write("sources.tsv", sources.as_bytes())?;
    output.write("observations.tsv", evidence.as_bytes())?;
    println!("{count} authored artifact weapon poses; 24 body/item assignments. Retail joins, combat schedules and gameplay admission remain separate.");
    Ok(())
}

/// Synthetic inventory snapshots exercise only visual composition; no profile,
/// level, acquisition or gameplay admission is fabricated by this proof.
fn wardrobe(root: &Path, output: &Output, gpu: Option<&Headless>) -> Result<(), String> {
    use asset_cache::original_wardrobe as wardrobe;
    use world_core::{
        artifact_chains, equipment_mods,
        inventory::{Bag, Item},
        loadout::{self, Loadout, Slot},
    };
    fn snapshot(items: &[(Slot, Item)]) -> Result<Bag, String> {
        let mut bytes = [0; loadout::RECORD_SIZE];
        bytes[..4].copy_from_slice(b"EQP1");
        bytes[4..8].copy_from_slice(&1u32.to_le_bytes());
        bytes[8..16].copy_from_slice(&loadout::identity().to_le_bytes());
        let mut bag = Bag::default();
        for (slot, item) in items {
            if *slot == Slot::Main {
                bag.weapon = Some(*item);
            } else {
                let at = 16 + (*slot as usize - 1) * 4;
                bytes[at..at + 4].copy_from_slice(&(*item as u32).to_le_bytes());
            }
        }
        bag.loadout = Loadout::decode(&bytes)?;
        Ok(bag)
    }
    let mut cache = wardrobe::Cache::open(root)?;
    let mut observations = "case\tvertices\tvisible_pixels\n".to_owned();
    let mut count = 0;
    let mut transactions = 0;
    for (race, _) in original_body::CANDIDATES {
        let empty = Bag::default();
        let mut shown = wardrobe::Presentation::new(cache.prepare(race, &empty)?, 0usize);
        for weapon in artifact_chains::tables()
            .iter()
            .filter(|s| s.piece == artifact_chains::Piece::Weapon)
        {
            let mut items = Vec::new();
            for step in artifact_chains::tables()
                .iter()
                .filter(|s| s.chain == weapon.chain)
            {
                let slot = if step.piece == artifact_chains::Piece::Weapon {
                    Slot::Main
                } else {
                    let (slot, _) = asset_cache::original_gear::artifact_armor_model(step.item)
                        .ok_or("Missing AF policy")?;
                    [Slot::Head, Slot::Body, Slot::Hands, Slot::Legs, Slot::Feet][slot as usize - 1]
                };
                items.push((slot, step.item));
            }
            for row in equipment_mods::tables().iter().filter(|r| !r.is_ranged()) {
                items.push((row.slot, row.item));
            }
            let bag = snapshot(&items)?;
            let before_bag = bag;
            let previous = Arc::clone(shown.current());
            let previous_render = *shown.render();
            let rejected =
                shown.replace(&mut cache, &bag, |_| Err("simulated upload failure".into()));
            if rejected.is_ok()
                || !Arc::ptr_eq(&previous, shown.current())
                || *shown.render() != previous_render
                || bag != before_bag
            {
                return Err("Failed upload damaged wardrobe/gameplay snapshot".into());
            }
            shown.replace(&mut cache, &bag, |prepared| {
                let (mesh, _) = prepared.mesh(
                    Pose::Locomotion(Locomotion::Idle),
                    0.5,
                    [DrawState::Drawn; 3],
                )?;
                Ok(mesh.vertices.len())
            })?;
            if shown.current().equipped(Slot::Main) != Some(weapon.item) || *shown.render() == 0 {
                return Err("Wardrobe swap failed".into());
            }
            transactions += 1;
            for state in [
                Locomotion::Idle,
                Locomotion::Walk,
                Locomotion::Run,
                Locomotion::Rest,
                Locomotion::Downed,
            ] {
                for (phase_index, phase) in [0., 0.5, 1.].into_iter().enumerate() {
                    let (mesh, surface) = shown.current().mesh(
                        Pose::Locomotion(state),
                        phase,
                        [DrawState::Drawn; 3],
                    )?;
                    record(
                        output,
                        if matches!(state, Locomotion::Idle) && phase_index == 1 {
                            gpu
                        } else {
                            None
                        },
                        &mesh,
                        &surface,
                        &format!(
                            "b{}-{}-{state:?}-p{phase_index}",
                            race as u8,
                            weapon.chain.key()
                        ),
                        &mut observations,
                    )?;
                    count += 1;
                }
            }
            let current = Arc::clone(shown.current());
            let mut missing = bag;
            missing.weapon = Some(Item::BronzeSword);
            if shown
                .replace(&mut cache, &missing, |_| {
                    panic!("Missing join reached upload")
                })
                .is_ok()
                || !Arc::ptr_eq(&current, shown.current())
                || bag != before_bag
            {
                return Err("Missing retail join damaged previous wardrobe".into());
            }
            if shown
                .replace(&mut cache, &bag, |p| {
                    p.mesh(
                        Pose::Locomotion(Locomotion::Idle),
                        f32::NAN,
                        [DrawState::Drawn; 3],
                    )
                    .map(|_| 1)
                })
                .is_ok()
                || !Arc::ptr_eq(&current, shown.current())
            {
                return Err("Invalid pose damaged previous wardrobe".into());
            }
            shown.replace(&mut cache, &empty, |p| {
                p.mesh(
                    Pose::Locomotion(Locomotion::Idle),
                    0.,
                    [DrawState::Stowed; 3],
                )
                .map(|m| m.0.vertices.len())
            })?;
            if Slot::ALL
                .into_iter()
                .any(|s| shown.current().equipped(s).is_some())
            {
                return Err("Unequip left stale items".into());
            }
        }
        let bow = equipment_mods::tables()
            .iter()
            .find(|r| r.kind == equipment_mods::Kind::RangedWeapon)
            .unwrap();
        let bag = snapshot(&[(Slot::Range, bow.item)])?;
        let prepared = cache.prepare(race, &bag)?;
        let actions = Set::load(root, race)?;
        let stage = actions
            .stages()
            .iter()
            .find(|s| s.clip() == *b"yu1")
            .ok_or("Missing bow stage")?;
        let (mesh, surface) = prepared.mesh(Pose::Action(stage), 0.5, [DrawState::Stowed; 3])?;
        record(
            output,
            gpu,
            &mesh,
            &surface,
            &format!("b{}-authored-bow-yu1", race as u8),
            &mut observations,
        )?;
        count += 1;
        let ammo = equipment_mods::tables()
            .iter()
            .find(|r| r.kind == equipment_mods::Kind::RangedAmmo)
            .unwrap();
        if cache
            .prepare(race, &snapshot(&[(Slot::Ammo, ammo.item)])?)
            .is_ok()
        {
            return Err("Unresolved ammo was silently hidden".into());
        }
    }
    output.write("observations.tsv", observations.as_bytes())?;
    output.write(
        "wardrobe-assignments.tsv",
        wardrobe::coverage_tsv()?.as_bytes(),
    )?;
    output.write("transactions.txt", format!("{transactions} full item-driven AF equip/unequip transactions; upload, invalid phase, missing retail joins and unresolved ammo rejected without previous-render replacement. Synthetic snapshots only; no gameplay admission.\n").as_bytes())?;
    println!("{count} item-driven poses; {transactions} atomic equip/unequip cases. Retail joins and ammunition remain gated.");
    Ok(())
}

fn record(
    output: &Output,
    gpu: Option<&Headless>,
    mesh: &MeshData,
    surface: &MeshSurface,
    name: &str,
    observations: &mut String,
) -> Result<(), String> {
    if mesh.vertices.len() != surface.vertices.len()
        || mesh
            .vertices
            .iter()
            .any(|v| v.position.iter().chain(&v.normal).any(|x| !x.is_finite()))
    {
        return Err("Invalid composed weapon geometry".into());
    }
    let Some(gpu) = gpu else {
        writeln!(observations, "{name}\t{}\t-", mesh.vertices.len()).unwrap();
        return Ok(());
    };
    let mut render = MeshRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
    render.set_unlit(true);
    render.set_fog_enabled(false);
    render.upload_dynamic(&gpu.device, &gpu.queue, mesh);
    render.attach_surface(&gpu.device, &gpu.queue, mesh, surface)?;
    for (view, direction) in [
        ("front", Vec3::new(0., 0.08, 1.)),
        ("side", Vec3::new(1., 0.08, 0.)),
    ] {
        let (vp, eye) = renderer::mesh::frame_bounds_dir(
            &mesh.bounds().ok_or("Empty weapon proof")?,
            1.,
            direction,
        );
        for size in [384, 768] {
            let frame = render.render_offscreen(&gpu.device, &gpu.queue, vp, eye, size, size);
            if frame.non_background_count() < (size * size / 100) as usize {
                return Err("Weapon proof did not rasterize".into());
            }
            let file = format!("{name}-{view}-{size}.png");
            output.write(&file, &frame.png_bytes())?;
            writeln!(
                observations,
                "{file}\t{}\t{}",
                mesh.vertices.len(),
                frame.non_background_count()
            )
            .unwrap();
        }
    }
    Ok(())
}
