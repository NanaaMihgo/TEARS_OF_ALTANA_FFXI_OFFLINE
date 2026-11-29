//! Additive owned Kazham access/camp stage. Never opens profiles or changes a
//! published asset. Existing actors, services, spawn and bindings remain exact.
use asset_cache::{
    area::{self, Placement, SourceBinding},
    area_presentation::{self, Binding, Kind},
    bundle::ExplorationBundle,
};
use glam::{Vec2, Vec3};
use std::{
    io::Read,
    path::{Path, PathBuf},
    sync::Arc,
};
use world_core::{area::Role, authority::Authority, collision::CollisionWorld, kazham::Route};
fn collision(b: &ExplorationBundle) -> CollisionWorld {
    CollisionWorld::new(
        b.terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| b.terrain.vertices[i as usize].position)),
    )
}
fn feet(w: &CollisionWorld, expected: Vec3) -> Result<Vec3, String> {
    let g = w
        .ground(Vec2::new(expected.x, expected.z), expected.y + 0.6)
        .ok_or(format!("Missing stated floor {expected:?}"))?;
    let p = expected.with_y(g.height);
    if (g.height - expected.y).abs() > 0.6 || !w.can_stand(p, 0.3) {
        return Err(format!("Wrong floor/body {expected:?} -> {p:?}"));
    }
    Ok(p)
}
fn absolute(base: &Path, s: &str) -> Result<String, String> {
    if s == "-" {
        Ok("-".into())
    } else {
        base.join(s)
            .canonicalize()
            .map_err(|e| e.to_string())?
            .to_str()
            .map(str::to_owned)
            .ok_or("UTF8 asset path".into())
    }
}
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 3 {
        return Err("bake_kazham_access FOUNTAIN_PACKAGE FINALE_LAND_STAGE NEW_PRIVATE_STAGE; FFXI_DATA_DIR required".into());
    }
    let root = PathBuf::from(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let base = Path::new(&args[0])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let land = Path::new(&args[1])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let out = Path::new(&args[2]);
    let parent = out
        .parent()
        .ok_or("Output parent")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let out = parent.join(
        out.file_name()
            .ok_or("Output needs a fresh directory name")?,
    );
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if !parent.starts_with(repo.join("target")) || parent.starts_with(&root) || out.exists() {
        return Err("Use a NEW private external target stage".into());
    }
    let tables = formats::ftable::FileTables::open(&root).map_err(|e| e.to_string())?;
    let read = |slot, bound| -> Result<Vec<u8>, String> {
        let r = tables.resolve(slot).ok_or("Missing owned metadata slot")?;
        let p = formats::ftable::FileTables::path_for(&root, &r)
            .canonicalize()
            .map_err(|e| e.to_string())?;
        if !p.starts_with(&root) {
            return Err("Owned source escaped root".into());
        }
        let mut b = Vec::new();
        std::fs::File::open(p)
            .map_err(|e| e.to_string())?
            .take(bound as u64 + 1)
            .read_to_end(&mut b)
            .map_err(|e| e.to_string())?;
        if b.len() > bound {
            return Err("Owned metadata exceeds bound".into());
        }
        Ok(b)
    };
    let names = read(
        formats::entity_names::AREA_NAME_SLOT,
        formats::entity_names::AREA_MAX_BYTES,
    )?;
    let mut rows = Vec::new();
    let mut populations = Vec::new();
    // All historical paths are resolved against the immutable package. New
    // metadata never shadows an old file through a hard link.
    for line in std::fs::read_to_string(base.join("world-fountain.areas"))
        .map_err(|e| e.to_string())?
        .lines()
    {
        if line.is_empty() || line.starts_with('#') || line == "FFXI_AREAS_V1" {
            rows.push(line.to_owned());
            continue;
        }
        let mut f = line.split('\t').map(str::to_owned).collect::<Vec<_>>();
        if f.len() != 8 {
            return Err("Unexpected predecessor catalog".into());
        }
        for s in &mut f[1..] {
            *s = absolute(&base, s)?;
        }
        let area = area::read(Path::new(&f[2]))?;
        if [143, 145, 246, 141].contains(&area.binding().area_ordinal) {
            println!(
                "PREDECESSOR area{} population{:016x} spawn{:?}",
                area.binding().area_ordinal,
                area.identity(),
                area.spawn()
            );
        }
        populations.push(area);
        rows.push(f.join("\t"));
    }
    std::fs::create_dir(&out).map_err(|e| e.to_string())?;
    std::fs::create_dir(out.join("models")).map_err(|e| e.to_string())?;
    for f in std::fs::read_dir(&base).map_err(|e| e.to_string())? {
        let p = f.map_err(|e| e.to_string())?.path();
        if p.extension().is_some_and(|x| x == "rules") {
            let name = p.file_name().ok_or("Rules name")?;
            std::fs::copy(&p, out.join(name)).map_err(|e| e.to_string())?;
        }
    }
    // Models are already shared immutable verified family caches. Full source
    // reconversion was performed when those families entered prior packages.
    let mut models = std::collections::BTreeMap::new();
    for name in ["quadav", "yagudo"] {
        let p = base.join(format!("models/{name}.creature"));
        let c = asset_cache::creature::Creature::read(&p)?;
        std::fs::hard_link(p, out.join(format!("models/{name}.creature")))
            .map_err(|e| e.to_string())?;
        models.insert(name, c.identity()?);
    }
    let specs = [
        (
            246,
            "port-jeuno",
            world_core::kazham::GUDDAL,
            Role::Interactable,
            Vec3::new(8., 0., 12.),
            None,
        ),
        (
            143,
            "palborough",
            0x0108f134,
            Role::Hostile,
            Vec3::new(172., 32.15, 176.),
            Some("quadav"),
        ),
        (
            145,
            "giddeus",
            0x01091191,
            Role::Hostile,
            Vec3::new(-50., -0.999, -84.),
            Some("yagudo"),
        ),
    ];
    let mut changes=String::from("FFXI_POPULATION_EXTENSIONS_V1\n# before-area after-area; explicit migration inputs, no profiles opened\n");
    for (ordinal, label, id, role, home, model) in specs {
        let index = populations
            .iter()
            .position(|a| a.binding().area_ordinal == ordinal)
            .ok_or("Required predecessor area missing")?;
        let before = &populations[index];
        let row = rows
            .iter()
            .position(|l| {
                l.split('\t').nth(2).is_some_and(|p| {
                    area::read(Path::new(p)).is_ok_and(|a| a.binding().area_ordinal == ordinal)
                })
            })
            .ok_or("Catalog row missing")?;
        let mut fields = rows[row].split('\t').map(str::to_owned).collect::<Vec<_>>();
        let b = ExplorationBundle::read(Path::new(&fields[1]))?;
        let w = collision(&b);
        let home = feet(&w, home)?;
        let entities = read(
            6720 + usize::from(ordinal),
            formats::entity_names::MAX_BYTES,
        )?;
        let checked = area::convert_with_spawn(
            SourceBinding {
                scene: b.zone,
                area_ordinal: ordinal,
                entity_slot: 6720 + u32::from(ordinal),
            },
            &entities,
            &names,
            &[Placement {
                id,
                role,
                home,
                radius: 0.3,
                height: 1.8,
            }],
            &w,
            before.spawn(),
        )?;
        area::verify_sources(&checked, &entities, &names)?;
        let next = before.extend_source(&checked, &[id])?;
        before.validate_extension(&next)?;
        next.validate_scene(b.zone, &w)?;
        world_core::landscapes::validate(&next)?;
        world_core::enemies::builtin()?.validate_area(&next)?;
        let old_visual = area_presentation::read(Path::new(&fields[4]), before)?;
        let binding = Binding {
            id,
            kind: if model.is_some() {
                Kind::RegisteredCreature
            } else {
                Kind::AuthoredBook
            },
            model: model.map_or(0, |m| models[m]),
            scale: 1.,
            yaw: 0.,
        };
        let visual = old_visual.extend(before, &next, &[binding])?;
        for a in before.actors() {
            if next.actor(a.id) != Some(a) || next.actor_binding(a.id) != before.actor_binding(a.id)
            {
                return Err("Changed historical actor/source".into());
            }
        }
        for a in old_visual.bindings() {
            if visual.binding(a.id) != Some(*a) {
                return Err("Changed historical presentation".into());
            }
        }
        let next_area = out.join(format!("{label}-kazham.area"));
        let next_visual = out.join(format!("{label}-kazham.presentation"));
        area::write(&next_area, &next)?;
        area_presentation::write(&next_visual, &visual)?;
        changes.push_str(&format!("{}\t{}\n", fields[2], next_area.display()));
        fields[2] = next_area.to_str().ok_or("UTF8 path")?.to_owned();
        fields[4] = next_visual.to_str().ok_or("UTF8 path")?.to_owned();
        // These towns/camps currently have no objective/loot/shop sidecars.
        // Refuse to drop a service if a later predecessor adds one.
        if [3, 5, 6].into_iter().any(|i| fields[i] != "-") {
            return Err(
                "Rebind new predecessor objective/loot/shop explicitly before this extension"
                    .into(),
            );
        }
        if let Some(model) = model {
            let mut registry = if fields[7] == "-" {
                String::from("FFXI_CREATURES_V1\n")
            } else {
                std::fs::read_to_string(&fields[7]).map_err(|e| e.to_string())?
            };
            let entry = format!("{:016x}\tmodels/{model}.creature\n", models[model]);
            if !registry
                .lines()
                .any(|l| l.starts_with(&format!("{:016x}\t", models[model])))
            {
                registry.push_str(&entry);
            }
            let manifest = out.join(format!("{label}-kazham.creatures"));
            std::fs::write(&manifest, registry).map_err(|e| e.to_string())?;
            let registry = asset_cache::creature_registry::Registry::read(&manifest)?;
            visual.validate_registry(&next, b.creature.as_ref(), Some(&b.character), &registry)?;
            fields[7] = manifest.to_str().ok_or("UTF8 path")?.to_owned();
        } else {
            visual.validate_models(&next, b.creature.as_ref(), Some(&b.character))?;
        }
        println!(
            "PASS additive area{ordinal} actor{id:08x} at{home:?}; {} old actors/services retained",
            before.actors().len()
        );
        populations[index] = next;
        rows[row] = fields.join("\t");
    }
    let raw = land.join("kazham-raw.bin");
    let b = ExplorationBundle::read(&raw)?;
    let w = collision(&b);
    let expected = world_core::landscapes::VERIFIED
        .iter()
        .find(|v| v.area == 250)
        .ok_or("Missing verified Kazham")?;
    let owned = std::fs::read(root.join(expected.source)).map_err(|e| e.to_string())?;
    if b.zone != expected.scene || b.zone != world_host::save::zone_identity(&owned) {
        return Err("Kazham landscape/source differs".into());
    }
    let entities = read(6970, formats::entity_names::MAX_BYTES)?;
    let clerk = feet(&w, Vec3::new(-8., 4., -24.))?;
    let spawn = feet(&w, Vec3::new(-6., 4., -24.))?;
    let area = area::convert_with_spawn(
        SourceBinding {
            scene: b.zone,
            area_ordinal: 250,
            entity_slot: 6970,
        },
        &entities,
        &names,
        &[Placement {
            id: Route::ToJeuno.actor(),
            role: Role::Interactable,
            home: clerk,
            radius: 0.3,
            height: 1.8,
        }],
        &w,
        Some(spawn),
    )?;
    area::verify_sources(&area, &entities, &names)?;
    world_core::landscapes::validate(&area)?;
    let visual = area_presentation::Definition::new(
        &area,
        0,
        vec![Binding {
            id: Route::ToJeuno.actor(),
            kind: Kind::AuthoredBook,
            model: 0,
            scale: 1.,
            yaw: 0.,
        }],
    )?;
    visual.validate_models(&area, b.creature.as_ref(), Some(&b.character))?;
    area::write(&out.join("kazham.area"), &area)?;
    area_presentation::write(&out.join("kazham.presentation"), &visual)?;
    std::fs::hard_link(&raw, out.join("kazham.bin")).map_err(|e| e.to_string())?;
    rows.push(format!(
        "Kazham\t{}\t{}\t-\t{}\t-\t-\t-",
        out.join("kazham.bin").display(),
        out.join("kazham.area").display(),
        out.join("kazham.presentation").display()
    ));
    populations.push(area);
    world_core::kazham::validate_acquisition(&populations)?;
    let connections =
        std::fs::read_to_string(base.join("fountain.connections")).map_err(|e| e.to_string())?;
    let graph = world_host::connections::Graph::parse(connections.as_bytes())?
        .with_kazham_services(&populations)?;
    let scenes = populations
        .iter()
        .map(|a| a.binding().scene)
        .collect::<Vec<_>>();
    graph.validate_catalog(&scenes)?;
    graph.validate_royal_pack(&scenes)?;
    graph.validate_stars_pack(&scenes)?;
    graph.validate_rank_seven_pack(&scenes)?;
    graph.validate_fountain_pack(&scenes)?;
    // The exact live host destination preparation checks both clear landings.
    for route in Route::ALL {
        let a = populations
            .iter()
            .find(|a| a.binding().area_ordinal == route.destination_area())
            .ok_or("Missing dock")?;
        let file = if route.destination_area() == 250 {
            out.join("kazham.bin")
        } else {
            base.join("port-jeuno-play.bin")
        };
        let b = ExplorationBundle::read(&file)?;
        let host = Authority::new_area(collision(&b), Vec2::ZERO, b.zone, Arc::new(a.clone()))?;
        let (p, heading, yaw) = world_host::Host::airship_arrival_hint(&host, route)?;
        println!("PASS actual dock arrival {route:?} {p:?} heading{heading} camera{yaw}");
    }
    std::fs::write(out.join("kazham.rules"), world_core::kazham::SOURCE)
        .map_err(|e| e.to_string())?;
    std::fs::write(out.join("kazham.connections"), connections).map_err(|e| e.to_string())?;
    std::fs::write(out.join("world-kazham.areas"), rows.join("\n") + "\n")
        .map_err(|e| e.to_string())?;
    std::fs::write(out.join("kazham-populations.tsv"), changes).map_err(|e| e.to_string())?;
    std::fs::write(out.join("KAZHAM-STAGING.txt"),"Private access stage, not a published release. Owned Guddal/Dheo service identities use explicit temporary book markers pending race/NPC presentation. Positions, key rates and encounter balance are authored offline approximations. Existing actors/spawn/presentation/services are preserved. No profiles were opened. Airship waiting/loading is an offline service adaptation. Jungle/Temple/Lightbringer are not yet in this stage.\n").map_err(|e|e.to_string())?;
    println!("PASS private Kazham access stage: {} areas /{}physical edges /{}earned services. No profile changes or human acceptance.",populations.len(),graph.edges().len(),graph.services().len());
    Ok(())
}
