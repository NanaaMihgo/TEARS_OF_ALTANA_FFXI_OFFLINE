//! Additive owned Horlais mission population and registered family appearances.
//! Placements and combat values are authored; no server implementation is read.
use asset_cache::{
    area::{self, Placement, SourceBinding},
    area_presentation::{self, Binding, Kind},
    bundle::ExplorationBundle,
    creature::Creature,
};
use glam::{Vec3, Vec3Swizzles};
use std::{io::Read, path::Path};
use world_core::{area::Role, nation_mission::rank_seven as rank};
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 4 {
        return Err("bake_secret_weapon SERVICES_PACKAGE RANK8_WORLD_STAGE MODEL_STAGE NEW_PRIVATE_STAGE; FFXI_DATA_DIR required".into());
    }
    let owned =
        std::fs::canonicalize(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?)
            .map_err(|e| e.to_string())?;
    let base = Path::new(&args[0])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let world_stage = Path::new(&args[1])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let models = Path::new(&args[2])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let out = Path::new(&args[3]);
    let parent = out
        .parent()
        .ok_or("Output parent")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if parent.starts_with(&owned)
        || parent.starts_with(&repo) && !parent.starts_with(repo.join("target"))
    {
        return Err("Keep exclusive staged assets outside owned/tracked sources".into());
    }
    let tables = formats::ftable::FileTables::open(&owned).map_err(|e| e.to_string())?;
    let read = |slot, bound| -> Result<Vec<u8>, String> {
        let r = tables.resolve(slot).ok_or("Missing owned source slot")?;
        let mut b = Vec::new();
        std::fs::File::open(formats::ftable::FileTables::path_for(&owned, &r))
            .map_err(|e| e.to_string())?
            .take(bound as u64 + 1)
            .read_to_end(&mut b)
            .map_err(|e| e.to_string())?;
        if b.len() > bound {
            return Err("Owned metadata exceeds bound".into());
        }
        Ok(b)
    };
    let entities = read(6859, formats::entity_names::MAX_BYTES)?;
    let names = read(
        formats::entity_names::AREA_NAME_SLOT,
        formats::entity_names::AREA_MAX_BYTES,
    )?;
    let bundle = ExplorationBundle::read(&base.join("horlais.bin"))?;
    if bundle.zone != rank::HORLAIS {
        return Err("Wrong Horlais landscape".into());
    }
    let before = area::read(&base.join("horlais-stars.area"))?;
    let collision = world_core::collision::CollisionWorld::new(
        bundle
            .terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
    );
    // Compact authored deployment on the inspected arena floor; the lobby,
    // Stars opponents, circle and battlefield return retain exact old poses.
    let poses = [
        (-156., 110.),
        (-160., 110.),
        (-152., 110.),
        (-162., 115.),
        (-150., 115.),
        (-148., 110.),
    ];
    let ids = rank::ORCS
        .into_iter()
        .chain([rank::WYVERN])
        .collect::<Vec<_>>();
    let mut placements: Vec<Placement> = Vec::new();
    let mut offsets = (-6i32..=6)
        .flat_map(|x| (-6i32..=6).map(move |z| (x, z)))
        .collect::<Vec<_>>();
    offsets.sort_by_key(|(x, z)| x * x + z * z);
    for (&id, (x, z)) in ids.iter().zip(poses) {
        let radius = if [rank::ORCS[3], rank::ORCS[4]].contains(&id) {
            0.7
        } else {
            0.3
        };
        let height = if radius > 0.5 { 2.5 } else { 1.8 };
        let home = offsets
            .iter()
            .find_map(|(dx, dz)| {
                let xz = glam::Vec2::new(x + *dx as f32 * 0.5, z + *dz as f32 * 0.5);
                let g = collision
                    .ground(xz, 28.)
                    .filter(|g| (20. ..=28.).contains(&g.height))?;
                let p = Vec3::new(xz.x, g.height, xz.y);
                let supported = [
                    Vec3::ZERO,
                    Vec3::X * radius,
                    Vec3::NEG_X * radius,
                    Vec3::Z * radius,
                    Vec3::NEG_Z * radius,
                ]
                .into_iter()
                .all(|offset| {
                    collision
                        .ground((p + offset).xz(), p.y + 0.1)
                        .is_some_and(|f| (f.height - p.y).abs() <= 0.1)
                });
                let clear = collision
                    .swept_sphere_hit(
                        p + Vec3::Y * (radius + 0.11),
                        p + Vec3::Y * (height - radius),
                        radius,
                    )
                    .is_none();
                (supported
                    && clear
                    && before
                        .actors()
                        .iter()
                        .all(|a| a.home.distance(p) > a.radius + radius + 0.2)
                    && placements
                        .iter()
                        .all(|a| a.home.distance(p) > a.radius + radius + 0.2))
                .then_some(p)
            })
            .ok_or_else(|| format!("No supported authored deployment near actor{id:#x}"))?;
        println!("authored actor{id:#010x} home{home:?}, radius{radius}, height{height}");
        placements.push(Placement {
            id,
            role: Role::Hostile,
            home,
            radius,
            height,
        });
    }
    let checked = area::convert_with_spawn(
        SourceBinding {
            scene: rank::HORLAIS,
            area_ordinal: 139,
            entity_slot: 6859,
        },
        &entities,
        &names,
        &placements,
        &collision,
        before.spawn(),
    )?;
    area::verify_sources(&checked, &entities, &names)?;
    for (&id, expected) in ids.iter().zip([
        "Darokbok of Clan Reaper",
        "Jagidbod of Clan Reaper",
        "Derakbak of Clan Wolf",
        "Reaper Clan Warmachine",
        "Wolf Clan Warmachine",
        "Orc's Wyvern",
    ]) {
        if checked.actor(id).is_none_or(|a| a.name != expected) {
            return Err(format!("Owned actor {id:#x} name differs"));
        }
    }
    let next = before.extend_source(&checked, &ids)?;
    next.validate_scene(rank::HORLAIS, &collision)?;
    world_core::enemies::builtin()?.validate_area(&next)?;
    let old_visual = area_presentation::read(&base.join("horlais-stars.presentation"), &before)?;
    let orc = Creature::read(&base.join("models/rank2-orc.creature"))?;
    let machine = Creature::read(&models.join("warmachine.creature"))?;
    let wyvern = Creature::read(&models.join("wyvern.creature"))?;
    if machine.identity()? != 0x9f9743ef6061f1f4 || wyvern.identity()? != 0x2d5ab591e3a5b664 {
        return Err("Uninspected family cache revision; preserve old stage".into());
    }
    // Independently re-convert the selected owned resources before binding
    // these inspected families. Actor-to-variant mappings remain authored.
    for (relative, candidate) in [("ROM/5/66.DAT", &machine), ("ROM/97/74.DAT", &wyvern)] {
        let source = Creature::load_owned_candidate(&owned, Path::new(relative))
            .map_err(|e| e.to_string())?;
        if source.identity()? != candidate.identity()? {
            return Err("Owned family/cache mismatch".into());
        }
    }
    let additions = ids
        .iter()
        .enumerate()
        .map(|(i, &id)| {
            Ok(Binding {
                id,
                kind: Kind::RegisteredCreature,
                model: if i < 3 {
                    orc.identity()?
                } else if i < 5 {
                    machine.identity()?
                } else {
                    wyvern.identity()?
                },
                scale: 1.,
                yaw: 0.,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let visual = old_visual.extend(&before, &next, &additions)?;
    for actor in before.actors() {
        if next.actor(actor.id) != Some(actor)
            || next.actor_binding(actor.id) != before.actor_binding(actor.id)
            || visual.binding(actor.id) != old_visual.binding(actor.id)
        {
            return Err("Historical Horlais actor or appearance changed".into());
        }
    }
    if next.spawn() != before.spawn() {
        return Err("Historical lobby spawn changed".into());
    }
    std::fs::create_dir(out).map_err(|e| e.to_string())?;
    std::fs::create_dir(out.join("models")).map_err(|e| e.to_string())?;
    std::fs::hard_link(base.join("horlais.bin"), out.join("horlais.bin"))
        .map_err(|e| e.to_string())?;
    for name in ["rank2-orc", "warmachine", "wyvern"] {
        let from = if name == "rank2-orc" {
            base.join("models/rank2-orc.creature")
        } else {
            models.join(format!("{name}.creature"))
        };
        std::fs::hard_link(from, out.join(format!("models/{name}.creature")))
            .map_err(|e| e.to_string())?;
    }
    let registry_text = format!("FFXI_CREATURES_V1\n{:016x}\tmodels/rank2-orc.creature\n{:016x}\tmodels/warmachine.creature\n{:016x}\tmodels/wyvern.creature\n",orc.identity()?,machine.identity()?,wyvern.identity()?);
    // Keep the historical registry too: its current hostile Maat bindings use
    // bundled Hume; future historical registered families must remain exact.
    let previous_registry = base.join("horlais-stars.creatures");
    let registry_text = if previous_registry.is_file() {
        let old = std::fs::read_to_string(previous_registry).map_err(|e| e.to_string())?;
        if old
            .lines()
            .skip(1)
            .any(|l| !l.is_empty() && !l.starts_with('#'))
        {
            return Err("Historical registered families need explicit preservation".into());
        }
        registry_text
    } else {
        registry_text
    };
    std::fs::write(out.join("horlais-rank8.creatures"), registry_text)
        .map_err(|e| e.to_string())?;
    area::write(&out.join("horlais-rank8.area"), &next)?;
    area_presentation::write(&out.join("horlais-rank8.presentation"), &visual)?;
    let registry =
        asset_cache::creature_registry::Registry::read(&out.join("horlais-rank8.creatures"))?;
    visual.validate_registry(
        &next,
        bundle.creature.as_ref(),
        Some(&bundle.character),
        &registry,
    )?;
    // Carry forward the latest route-stage metadata via immutable links, and
    // point the Horlais row at this new population without changing old files.
    for name in [
        "ronfaure-rank8.area",
        "ronfaure-rank8.objective",
        "ronfaure-rank8.presentation",
        "ronfaure-rank8.loot",
        "ronfaure-rank8.shop",
        "ronfaure-rank8.creatures",
        "bostaunieux-raw.bin",
        "bostaunieux.area",
        "bostaunieux.presentation",
        "rank8.connections",
        "bat.creature",
    ] {
        std::fs::hard_link(world_stage.join(name), out.join(name)).map_err(|e| e.to_string())?;
    }
    std::fs::write(out.join("rank-seven.rules"), rank::SOURCE).map_err(|e| e.to_string())?;
    std::fs::write(out.join("rank-seven-world.rules"), rank::world::SOURCE)
        .map_err(|e| e.to_string())?;
    std::fs::write(out.join("rank-seven-combat.rules"), rank::combat::SOURCE)
        .map_err(|e| e.to_string())?;
    std::fs::write(out.join("secret-weapon-combat.rules"), rank::secret::SOURCE)
        .map_err(|e| e.to_string())?;
    for name in [
        "control-magic.rules",
        "special-abilities.rules",
        "stars.rules",
        "stars-world.rules",
        "steal.rules",
        "maat.rules",
        "stars-transport.rules",
        "item-use.rules",
        "item-use-supply.rules",
    ] {
        if world_stage.join(name).is_file() {
            std::fs::hard_link(world_stage.join(name), out.join(name))
                .map_err(|e| e.to_string())?;
        }
    }
    let mut catalog = Vec::new();
    for line in std::fs::read_to_string(world_stage.join("world-rank8.areas"))
        .map_err(|e| e.to_string())?
        .lines()
    {
        if line.is_empty() || line.starts_with('#') || line == "FFXI_AREAS_V1" {
            catalog.push(line.to_owned());
            continue;
        }
        let mut f = line.split('\t').map(str::to_owned).collect::<Vec<_>>();
        for value in &mut f[1..] {
            if value != "-" {
                *value = world_stage
                    .join(&*value)
                    .to_str()
                    .ok_or("UTF8 catalog path")?
                    .to_owned();
            }
        }
        if f[0] == "Horlais Peak" {
            f[2] = "horlais-rank8.area".into();
            f[4] = "horlais-rank8.presentation".into();
            if f.len() < 8 {
                f.resize(8, "-".into());
            }
            f[7] = "horlais-rank8.creatures".into();
        }
        catalog.push(f.join("\t"));
    }
    std::fs::write(out.join("world-rank8.areas"), catalog.join("\n") + "\n")
        .map_err(|e| e.to_string())?;
    println!("PASS source-bound six-member Secret Weapon staging {:016x}->{:016x}, preserved historical Horlais actors/lobby/Stars visuals, inspected owned Orc/warmachine/wyvern families. No quest publication, controller completion or profile writes.",before.identity(),next.identity());
    Ok(())
}
