//! Owned-source verified Maat/circle staging; preserves historical actors and
//! visuals. Explicit bundled-Hume hostile appearance is a temporary stand-in.
use asset_cache::{
    area::{self, Placement, SourceBinding},
    area_presentation::{self, Binding, Definition, Kind},
    bundle::ExplorationBundle,
};
use std::{io::Read, path::Path};
use world_core::{
    area::Role,
    limit_break::stars::{self, world},
};
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 3 {
        return Err("bake_stars_arenas SPECIAL_PACKAGE HORLAIS_RAW_BUNDLE NEW_PRIVATE_STAGE; FFXI_DATA_DIR required".into());
    }
    let owned =
        std::fs::canonicalize(std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?)
            .map_err(|e| e.to_string())?;
    let out = Path::new(&args[2]);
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
        return Err("Keep private staged assets outside tracked and owned sources".into());
    }
    let base = Path::new(&args[0]);
    let tables = formats::ftable::FileTables::open(&owned).map_err(|e| e.to_string())?;
    let read = |slot: usize, bound: usize| -> Result<Vec<u8>, String> {
        let r = tables.resolve(slot).ok_or("Missing owned slot")?;
        let mut b = Vec::new();
        std::fs::File::open(formats::ftable::FileTables::path_for(&owned, &r))
            .map_err(|e| e.to_string())?
            .take(bound as u64 + 1)
            .read_to_end(&mut b)
            .map_err(|e| e.to_string())?;
        if b.len() > bound {
            return Err("Owned source exceeds bound".into());
        }
        Ok(b)
    };
    let names = read(
        formats::entity_names::AREA_NAME_SLOT,
        formats::entity_names::AREA_MAX_BYTES,
    )?;
    std::fs::create_dir(out).map_err(|e| e.to_string())?;
    for a in world::arenas() {
        let stem = match a.ordinal {
            139 => "horlais",
            144 => "waughroon",
            146 => "balga",
            _ => unreachable!(),
        };
        let bundle_path = if a.ordinal == 139 {
            std::path::PathBuf::from(&args[1])
        } else {
            base.join(format!("{stem}-play.bin"))
        };
        let bundle = ExplorationBundle::read(&bundle_path)?;
        if bundle.zone != a.scene {
            return Err("Stars scene identity differs".into());
        }
        let before = if a.ordinal == 139 {
            None
        } else {
            Some(area::read(&base.join(format!("{stem}.area")))?)
        };
        let collision = world_core::collision::CollisionWorld::new(
            bundle
                .terrain
                .indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
        );
        let mut plan = world::opponents()
            .iter()
            .filter(|o| stars::trial(o.job).ordinal == a.ordinal)
            .map(|o| Placement {
                id: o.actor,
                role: Role::Hostile,
                home: o.home,
                radius: 0.3,
                height: 1.8,
            })
            .collect::<Vec<_>>();
        plan.push(Placement {
            id: a.exit,
            role: Role::Interactable,
            home: a.exit_home,
            radius: 0.1,
            height: 0.8,
        });
        if before.is_none() {
            plan.push(Placement {
                id: a.circle,
                role: Role::Interactable,
                home: a.circle_home,
                radius: 0.1,
                height: 0.8,
            });
        }
        let ids = plan.iter().map(|p| p.id).collect::<Vec<_>>();
        let entities = read(
            6720 + usize::from(a.ordinal),
            formats::entity_names::MAX_BYTES,
        )?;
        let checked = area::convert_with_spawn(
            SourceBinding {
                scene: a.scene,
                area_ordinal: a.ordinal,
                entity_slot: 6720 + u32::from(a.ordinal),
            },
            &entities,
            &names,
            &plan,
            &collision,
            before.as_ref().and_then(|b| b.spawn()).or(Some(a.lobby)),
        )?;
        let next = if let Some(before) = &before {
            before.extend_source(&checked, &ids)?
        } else {
            checked
        };
        next.validate_scene(a.scene, &collision)?;
        area::verify_sources(&next, &entities, &names)?;
        world::validate_area(&next)?;
        world_core::enemies::builtin()?.validate_area(&next)?;
        let previous = before
            .as_ref()
            .map(|b| area_presentation::read(&base.join(format!("{stem}.presentation")), b))
            .transpose()?;
        let mut bindings = previous
            .as_ref()
            .map_or(Vec::new(), |p| p.bindings().to_vec());
        bindings.extend(plan.iter().map(|p| Binding {
            id: p.id,
            kind: if p.role == Role::Hostile {
                Kind::BundledHumeHostile
            } else {
                Kind::LandscapeAnchor
            },
            model: 0,
            scale: 1.,
            yaw: 0.,
        }));
        let visual = Definition::new_with_hume(
            &next,
            previous.as_ref().map_or(0, |p| p.creature()),
            bundle.character.identity()?,
            bindings,
        )?;
        let registry = if before.is_some() {
            asset_cache::creature_registry::Registry::read(&base.join(format!("{stem}.creatures")))?
        } else {
            Default::default()
        };
        visual.validate_registry(
            &next,
            bundle.creature.as_ref(),
            Some(&bundle.character),
            &registry,
        )?;
        if let Some(previous) = previous {
            for b in previous.bindings() {
                if visual.binding(b.id) != Some(*b) {
                    return Err("Historical presentation changed".into());
                }
            }
        }
        area::write(&out.join(format!("{stem}-stars.area")), &next)?;
        area_presentation::write(&out.join(format!("{stem}-stars.presentation")), &visual)?;
        println!("PASS {stem} {:016x}:{} actors; old actors/spawn/visual bindings exact; owned Maat/circle identities and terrain checked; explicit Hume stand-in, not verified Maat appearance",next.identity(),next.actors().len());
    }
    Ok(())
}
