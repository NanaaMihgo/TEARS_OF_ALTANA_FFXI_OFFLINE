//! Private additive jungle staging. Source-checked actors and local motor
//! crossings; no profile writes or claim that Lightbringer is enabled/complete.
use asset_cache::{
    area::{self, Placement, SourceBinding},
    area_presentation::{self, Binding, Kind},
    bundle::ExplorationBundle,
};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::{io::Read, path::Path};

#[path = "support/temple_access.rs"]
mod temple_access;
use world_core::{
    area::Role,
    collision::{BodyObstacle, CollisionWorld, Player},
};

const KAZHAM: u64 = 0x801b308e3376f92b;
const YUHTUNGA: u64 = 0x9f415bf6bd030ef9;
const YHOATOR: u64 = 0xbb3e532dd5cd2cbb;
const TEMPLE: u64 = 0xfcd4da5f7e9ee3ec;
// Main entrance, central-temple exit, and west-temple re-entry. These
// authored planes sit before the terminal stair/door meshes, on checked floors.
const TEMPLE_EXITS: &str = "bb3e532dd5cd2cbb\tfcd4da5f7e9ee3ec\tZ\t-654\t-1\t298\t302\t3\t5\t180\t8\t38\t0\t0\nfcd4da5f7e9ee3ec\tbb3e532dd5cd2cbb\tZ\t42\t1\t178\t182\t7\t9\t-378\t-8.3\t160\t3.1415927\t3.1415927\n";
const YHOATOR_EXITS: &str = "9f415bf6bd030ef9\tbb3e532dd5cd2cbb\tX\t-70\t1\t398\t402\t-1\t1\t-434\t-8.5\t178\t-1.5707963\t-1.5707963\nbb3e532dd5cd2cbb\t9f415bf6bd030ef9\tX\t-438\t-1\t176\t180\t-9.5\t-7\t-70.5\t0\t400\t1.5707963\t1.5707963\n";
// Authored loading boundaries within inspected approaches, not decoded retail
// trigger volumes. North-fence approach is corroborated by a 2006 player list.
const EXITS: &str = "801b308e3376f92b\t9f415bf6bd030ef9\tZ\t-154\t-1\t-62\t-58\t8.5\t10.5\t-240\t-0.3\t512\t0\t0\n9f415bf6bd030ef9\t801b308e3376f92b\tZ\t525\t1\t-242\t-238\t-1\t1\t-60\t9.75\t-148\t3.1415927\t3.1415927\n";

fn read(path: &Path, bound: usize) -> Result<Vec<u8>, String> {
    let mut b = Vec::new();
    std::fs::File::open(path)
        .map_err(|e| e.to_string())?
        .take(bound as u64 + 1)
        .read_to_end(&mut b)
        .map_err(|e| e.to_string())?;
    if b.len() > bound {
        return Err(format!("Source exceeds bound: {}", path.display()));
    }
    Ok(b)
}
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
fn feet(w: &CollisionWorld, p: Vec3) -> Result<Vec3, String> {
    let hit = w
        .ground(Vec2::new(p.x, p.z), p.y + 1.)
        .ok_or(format!("Missing stated floor {p:?}"))?;
    let actual = p.with_y(hit.height);
    if (hit.height - p.y).abs() > 1. || !w.can_stand(actual, 0.3) {
        return Err(format!("Wrong floor/body {p:?} -> {actual:?}"));
    }
    Ok(actual)
}
fn obstacles(a: &world_core::area::Definition) -> Vec<BodyObstacle> {
    a.actors()
        .iter()
        .map(|a| BodyObstacle {
            feet: a.home,
            radius: a.radius,
            height: a.height,
        })
        .collect()
}
fn verify_exit(
    exit: world_host::connections::Exit,
    source: (&CollisionWorld, &world_core::area::Definition),
    destination: (&CollisionWorld, &world_core::area::Definition),
    reverse: world_host::connections::Exit,
) -> Result<(), String> {
    let (w, a) = source;
    let start = feet(w, exit.source_approach_hint())?;
    let (_, outward) = exit.map_hint();
    let mut p = Player::new(start);
    let mut crossed = false;
    for _ in 0..60 {
        let before = p.position;
        p.tick_with_obstacles(
            w,
            Vec2::new(outward.x, -outward.z),
            0.,
            1. / 60.,
            &obstacles(a),
        );
        if exit.crossed(before, p.position) {
            crossed = true;
            break;
        }
    }
    if !crossed || exit.crossed(p.position, start) || exit.crossed(start, start) {
        return Err(format!("Local directed motor crossing failed for {exit:?}"));
    }
    let (w, a) = destination;
    let (hint, _, _) = exit.arrival_hint();
    let arrival = feet(w, hint)?;
    if obstacles(a).iter().any(|b| b.blocks(arrival)) {
        return Err("Arrival overlaps an actor".into());
    }
    let mut p = Player::new(arrival);
    let (_, outward) = reverse.map_hint();
    for _ in 0..60 {
        let before = p.position;
        p.tick_with_obstacles(
            w,
            Vec2::new(-outward.x, outward.z),
            0.,
            1. / 60.,
            &obstacles(a),
        );
        if reverse.crossed(before, p.position) {
            return Err("Arrival immediately crosses return exit".into());
        }
    }
    if p.position.distance(arrival) < 2.5 || (p.position.y - arrival.y).abs() > 1.5 {
        return Err(format!(
            "Arrival cannot walk into destination {arrival:?}->{:?}",
            p.position
        ));
    }
    println!(
        "PASS local motor crossing {:016x}->{:016x}, checked arrival{arrival:?}, walk-away{:?}",
        exit.source(),
        exit.destination(),
        p.position
    );
    Ok(())
}

fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 5 {
        return Err("bake_jungle_access KAZHAM_PACKAGE FINALE_LAND_STAGE JUNGLE_MODEL_STAGE TEMPLE_MODEL_STAGE NEW_PRIVATE_STAGE; FFXI_DATA_DIR required".into());
    }
    let root = std::path::PathBuf::from(
        std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR required")?,
    )
    .canonicalize()
    .map_err(|e| e.to_string())?;
    let base = Path::new(&args[0])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let land = Path::new(&args[1])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let models = Path::new(&args[2])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let temple_models = Path::new(&args[3])
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let requested = Path::new(&args[4]);
    let parent = requested
        .parent()
        .ok_or("Output parent")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let out = parent.join(requested.file_name().ok_or("Output name")?);
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if !parent.starts_with(repo.join("target")) || parent.starts_with(&root) || out.exists() {
        return Err("Use a NEW private external target stage".into());
    }
    let tables = formats::ftable::FileTables::open(&root).map_err(|e| e.to_string())?;
    let owned = |slot, bound| -> Result<Vec<u8>, String> {
        let r = tables.resolve(slot).ok_or("Owned source slot missing")?;
        let p = formats::ftable::FileTables::path_for(&root, &r)
            .canonicalize()
            .map_err(|e| e.to_string())?;
        if !p.starts_with(&root) {
            return Err("Owned source escaped root".into());
        }
        read(&p, bound)
    };
    let names = owned(
        formats::entity_names::AREA_NAME_SLOT,
        formats::entity_names::AREA_MAX_BYTES,
    )?;
    let text = String::from_utf8(read(&base.join("world-kazham.areas"), 1_048_576)?)
        .map_err(|e| e.to_string())?;
    if text.lines().next() != Some("FFXI_AREAS_V1") {
        return Err("Unknown predecessor catalog".into());
    }
    let mut rows = vec!["FFXI_AREAS_V1".to_owned()];
    let mut populations = Vec::new();
    let mut chateau_lightbringer: Option<(
        world_core::area::Definition,
        area_presentation::Definition,
    )> = None;
    let mut kazham_bundle = None;
    for line in text
        .lines()
        .skip(1)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let mut f = line.split('\t').map(str::to_owned).collect::<Vec<_>>();
        if f.len() != 8 {
            return Err("Unknown predecessor columns".into());
        }
        for field in &mut f[1..] {
            if field != "-" {
                *field = base
                    .join(&*field)
                    .canonicalize()
                    .map_err(|e| e.to_string())?
                    .to_str()
                    .ok_or("UTF8 path")?
                    .to_owned();
            }
        }
        let a = area::read(Path::new(&f[2]))?;
        let a = if a.binding().area_ordinal == 233 {
            let bundle = ExplorationBundle::read(Path::new(&f[1]))?;
            let slot = a.binding().entity_slot;
            let entity_bytes = owned(
                6720 + usize::from(a.binding().area_ordinal),
                formats::entity_names::MAX_BYTES,
            )?;
            let candidate = area::convert(
                SourceBinding {
                    scene: a.binding().scene,
                    area_ordinal: a.binding().area_ordinal,
                    entity_slot: slot,
                },
                &entity_bytes,
                &names,
                &[Placement {
                    id: world_core::nation_mission::finale::RAHAL,
                    role: Role::Interactable,
                    home: Vec3::ZERO,
                    radius: 0.35,
                    height: 1.8,
                }],
                &collision(&bundle),
            )?;
            let extended =
                a.extend_source(&candidate, &[world_core::nation_mission::finale::RAHAL])?;
            let old_visual = area_presentation::read(Path::new(&f[4]), &a)?;
            let character = asset_cache::character::AnimatedCharacter::load_hume_appearances(&root)
                .map_err(|e| e.to_string())?;
            let mut bindings = old_visual.bindings().to_vec();
            bindings.push(area_presentation::Binding {
                id: world_core::nation_mission::finale::RAHAL,
                kind: area_presentation::Kind::BundledHume,
                model: 0,
                scale: 1.,
                yaw: 0.,
            });
            let visual = area_presentation::Definition::new_with_hume(
                &extended,
                old_visual.bat(),
                character.identity().map_err(|e| e.to_string())?,
                bindings,
            )?;
            let population_path = out.join("chateau-lightbringer.area");
            let visual_path = out.join("chateau-lightbringer.presentation");
            f[2] = population_path
                .to_str()
                .ok_or("UTF8 output path")?
                .to_owned();
            f[4] = visual_path.to_str().ok_or("UTF8 output path")?.to_owned();
            chateau_lightbringer = Some((extended.clone(), visual));
            extended
        } else {
            a
        };
        if a.binding().scene == KAZHAM {
            kazham_bundle = Some(ExplorationBundle::read(Path::new(&f[1]))?);
        }
        populations.push(a);
        rows.push(f.join("\t"));
    }
    if populations.len() != 74 || populations.iter().any(|a| a.binding().area_ordinal == 123) {
        return Err("Unexpected predecessor coverage".into());
    }
    let b = ExplorationBundle::read(&land.join("yuhtunga-raw.bin"))?;
    let source = world_core::landscapes::VERIFIED
        .iter()
        .find(|a| a.area == 123)
        .ok_or("Missing landscape identity")?;
    if b.zone != YUHTUNGA
        || b.zone
            != world_host::save::zone_identity(&read(&root.join(source.source), 128 * 1024 * 1024)?)
    {
        return Err("Yuhtunga landscape/source mismatch".into());
    }
    let w = collision(&b);
    let placements = [
        (0x0107b008, Vec3::new(-232., -0.6, 500.)),
        (0x0107b009, Vec3::new(-240., 0., 470.)),
        (0x0107b00a, Vec3::new(-230., -0.4, 480.)),
        (0x0107b00b, Vec3::new(-285., -8.225, 220.)),
        (0x0107b00c, Vec3::new(-280., -8.3, 220.)),
        (0x0107b00d, Vec3::new(-275., -8.3, 220.)),
    ]
    .into_iter()
    .map(|(id, p)| {
        let home = feet(&w, p)?;
        if [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y]
            .iter()
            .any(|d| {
                w.ground(Vec2::new(home.x, home.z) + *d * 0.3, home.y + 0.1)
                    .is_none_or(|g| (g.height - home.y).abs() > 0.1)
            })
        {
            return Err(format!("Actor lacks full-foot support {id:08x}"));
        }
        Ok(Placement {
            id,
            role: Role::Hostile,
            home,
            radius: 0.3,
            height: 1.8,
        })
    })
    .collect::<Result<Vec<_>, String>>()?;
    let entities = owned(6843, formats::entity_names::MAX_BYTES)?;
    let a = area::convert_with_spawn(
        SourceBinding {
            scene: b.zone,
            area_ordinal: 123,
            entity_slot: 6843,
        },
        &entities,
        &names,
        &placements,
        &w,
        Some(feet(&w, Vec3::new(-240., -0.3, 512.))?),
    )?;
    area::verify_sources(&a, &entities, &names)?;
    world_core::landscapes::validate(&a)?;
    world_core::enemies::builtin()?.validate_area(&a)?;
    let yuhtunga_loot = world_core::area_loot::Definition::new(
        &a,
        [0x0107b008, 0x0107b009, 0x0107b00b, 0x0107b00c]
            .into_iter()
            .map(|actor| world_core::area_loot::Drop {
                actor,
                material: world_core::area_loot::Material::Sleepshroom,
                count: 1,
            })
            .collect(),
    )?;
    let mandragora =
        asset_cache::creature::Creature::read(&models.join("mandragora.creature"))?.identity()?;
    let goblin =
        asset_cache::creature::Creature::read(&models.join("goblin.creature"))?.identity()?;
    if mandragora != 0xb23fb6a4b4afd9ca || goblin != 0x1cc7cdbc5996a550 {
        return Err("Unexpected inspected family rig".into());
    }
    let visual = area_presentation::Definition::new(
        &a,
        0,
        placements
            .iter()
            .map(|p| Binding {
                id: p.id,
                kind: Kind::RegisteredCreature,
                model: if matches!(p.id, 0x0107b00a | 0x0107b00d) {
                    goblin
                } else {
                    mandragora
                },
                scale: 1.,
                yaw: 0.,
            })
            .collect(),
    )?;
    let yb = ExplorationBundle::read(&land.join("yhoator-raw.bin"))?;
    let ys = world_core::landscapes::VERIFIED
        .iter()
        .find(|a| a.area == 124)
        .ok_or("Missing Yhoator landscape")?;
    if yb.zone != YHOATOR
        || yb.zone
            != world_host::save::zone_identity(&read(&root.join(ys.source), 128 * 1024 * 1024)?)
    {
        return Err("Yhoator landscape/source mismatch".into());
    }
    let yw = collision(&yb);
    let yp = [
        (0x0107c006, Vec3::new(-414., -8.5, 181.)),
        (0x0107c007, Vec3::new(-412., -8.5, 181.)),
        (0x0107c00e, Vec3::new(-410., -8.5, 181.)),
        (0x0107c00b, Vec3::new(-410., -8.1, 180.)),
        (0x0107c00c, Vec3::new(-405., -8.4, 180.)),
        (0x0107c011, Vec3::new(-400., -8.3, 180.)),
    ]
    .into_iter()
    .map(|(id, p)| {
        let home = feet(&yw, p)?;
        for d in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
            let g = yw
                .ground(Vec2::new(home.x, home.z) + d * 0.3, home.y + 0.1)
                .ok_or("Missing Yhoator actor footprint")?;
            if (g.height - home.y).abs() > 0.1 {
                return Err(format!("Yhoator actor lacks full-foot support {id:08x}"));
            }
        }
        Ok(Placement {
            id,
            role: Role::Hostile,
            home,
            radius: 0.3,
            height: 1.8,
        })
    })
    .collect::<Result<Vec<_>, String>>()?;
    let ye = owned(6844, formats::entity_names::MAX_BYTES)?;
    let ya = area::convert_with_spawn(
        SourceBinding {
            scene: yb.zone,
            area_ordinal: 124,
            entity_slot: 6844,
        },
        &ye,
        &names,
        &yp,
        &yw,
        Some(feet(&yw, Vec3::new(-434., -8.5, 178.))?),
    )?;
    area::verify_sources(&ya, &ye, &names)?;
    world_core::landscapes::validate(&ya)?;
    world_core::enemies::builtin()?.validate_area(&ya)?;
    let yhoator_loot = world_core::area_loot::Definition::new(
        &ya,
        [0x0107c006, 0x0107c007, 0x0107c00b, 0x0107c00c]
            .into_iter()
            .map(|actor| world_core::area_loot::Drop {
                actor,
                material: world_core::area_loot::Material::Sleepshroom,
                count: 1,
            })
            .collect(),
    )?;
    let yv = area_presentation::Definition::new(
        &ya,
        0,
        yp.iter()
            .map(|p| Binding {
                id: p.id,
                kind: Kind::RegisteredCreature,
                model: if matches!(p.id, 0x0107c00e | 0x0107c011) {
                    goblin
                } else {
                    mandragora
                },
                scale: 1.,
                yaw: 0.,
            })
            .collect(),
    )?;
    let mut tb = ExplorationBundle::read(&land.join("uggalepih-raw.bin"))?;
    let ts = world_core::landscapes::VERIFIED
        .iter()
        .find(|a| a.area == 159)
        .ok_or("Missing Temple landscape")?;
    if tb.zone != TEMPLE
        || tb.zone
            != world_host::save::zone_identity(&read(&root.join(ts.source), 128 * 1024 * 1024)?)
    {
        return Err("Temple landscape/source mismatch".into());
    }
    use world_core::nation_mission::finale::lightbringer::access;
    temple_access::close_temple_doors(&mut tb);
    let tw = collision(&tb);
    let te = owned(6879, formats::entity_names::MAX_BYTES)?;
    use world_core::nation_mission::finale::{
        FRAGMENTS, GUARDIAN, NIOS, NIO_TRIGGER, PRELATE_SUPPLIER,
    };
    let tp = [
        (PRELATE_SUPPLIER, Vec3::new(-140., 0., -60.)),
        (GUARDIAN, Vec3::new(-44., -0.5, -100.)),
        (NIOS[0], Vec3::new(-56., 17., -140.)),
        (NIOS[1], Vec3::new(-44., 17., -140.)),
        (FRAGMENTS[0], Vec3::new(-70., 17., -150.)),
        (FRAGMENTS[1], Vec3::new(-30., 17., -150.)),
        (FRAGMENTS[2], Vec3::new(-10., 17., -150.)),
        (NIO_TRIGGER, Vec3::new(-50., 17., -140.)),
    ]
    .into_iter()
    .chain(
        access::DOORS
            .into_iter()
            .flat_map(|d| [d.front, d.back].map(|id| (id, d.anchor(id)))),
    )
    .map(|(id, p)| {
        let home = feet(&tw, p)?;
        Ok(Placement {
            id,
            role: if access::door(TEMPLE, id).is_some()
                || FRAGMENTS.contains(&id)
                || id == NIO_TRIGGER
            {
                Role::Interactable
            } else {
                Role::Hostile
            },
            home,
            radius: 0.3,
            height: 1.8,
        })
    })
    .collect::<Result<Vec<_>, String>>()?;
    let doll =
        asset_cache::creature::Creature::read(&temple_models.join("doll.creature"))?.identity()?;
    let tonberry = asset_cache::creature::Creature::read(&temple_models.join("tonberry.creature"))?
        .identity()?;
    if doll != 0xd94c35162dd6363e || tonberry != 0x3b5f5c19ded072fe {
        return Err("Unexpected inspected Temple family rig".into());
    }
    let ta = area::convert_with_spawn(
        SourceBinding {
            scene: TEMPLE,
            area_ordinal: 159,
            entity_slot: 6879,
        },
        &te,
        &names,
        &tp,
        &tw,
        Some(feet(&tw, Vec3::new(180., 8., 38.))?),
    )?;
    area::verify_sources(&ta, &te, &names)?;
    world_core::landscapes::validate(&ta)?;
    world_core::enemies::builtin()?.validate_area(&ta)?;
    world_core::battle_group::builtin()?.validate_area(&ta)?;
    for door in access::DOORS {
        for actor in [door.front, door.back] {
            let start = feet(
                &tw,
                if actor == door.front {
                    door.outside
                } else {
                    door.inside
                },
            )?;
            let destination = feet(&tw, door.destination(actor))?;
            if obstacles(&ta)
                .iter()
                .any(|b| b.blocks(start) || b.blocks(destination))
            {
                return Err("Temple door endpoint overlaps a staged actor".into());
            }
            let npc = world_core::interaction::Npc {
                id: actor,
                name: "Door".into(),
                position: ta.actor(actor).unwrap().home,
                pages: vec!["Examine".into()],
            };
            if world_core::interaction::Conversation::nearest(&tw, start, &[npc]).is_none() {
                return Err(format!("Temple door latch cannot be examined: {actor:08x}"));
            }
            let mut player = Player::new(start);
            let input = if actor == door.front {
                Vec2::NEG_X
            } else {
                Vec2::X
            };
            for _ in 0..120 {
                player.tick_with_obstacles(&tw, input, 0., 1. / 60., &obstacles(&ta));
            }
            if (player.position.x > door.panel_x) != (actor == door.front) {
                return Err(format!(
                    "Temple closed door can be walked through: {actor:08x}"
                ));
            }
            let away = if actor == door.front {
                Vec2::NEG_X
            } else {
                Vec2::X
            };
            let mut walk_away = None;
            for direction in [away, Vec2::Y, Vec2::NEG_Y] {
                let mut attempt = Player::new(destination);
                for _ in 0..60 {
                    attempt.tick_with_obstacles(&tw, direction, 0., 1. / 60., &obstacles(&ta));
                }
                let stays_on_arrival_side =
                    (attempt.position.x > door.panel_x) == (actor == door.back);
                if attempt.distance_walked >= 2.5
                    && !attempt.motion.airborne()
                    && stays_on_arrival_side
                {
                    walk_away = Some(attempt.position);
                    break;
                }
            }
            let Some(away_position) = walk_away else {
                return Err(format!(
                    "Temple door arrival cannot walk away from {destination:?}: {actor:08x}"
                ));
            };
            println!(
                "PASS closed door{actor:08x}, examine{start:?}, checked arrival{destination:?}, walk-away{away_position:?}"
            );
        }
    }
    temple_access::append_temple_stairs(&mut tb)?;
    let stair_world = collision(&tb);
    let stair_start = feet(&stair_world, Vec3::new(28., 0., -141.))?;
    let stair_top = feet(&stair_world, Vec3::new(24.5, 2., -141.))?;
    let mut stair_player = Player::new(stair_start);
    let stair_direction = stair_top.xz() - stair_start.xz();
    let yaw = (-stair_direction.x).atan2(-stair_direction.y);
    for _ in 0..60 {
        stair_player.tick_with_obstacles(&stair_world, Vec2::Y, yaw, 1. / 60., &obstacles(&ta));
    }
    if stair_player.motion.airborne()
        || stair_player.position.x > 25.5
        || (stair_player.position.y - 2.).abs() > 0.6
    {
        return Err(format!(
            "Temple western stair motor crossing failed: {stair_start:?}->{:?}, target {stair_top:?}",
            stair_player.position
        ));
    }
    println!(
        "PASS Temple western four-step motor crossing {stair_start:?}->{:?}; native visual walk acceptance remains separate",
        stair_player.position
    );
    let descent_start = feet(&stair_world, Vec3::new(14., 2., -138.))?;
    let mut descent_player = Player::new(descent_start);
    for _ in 0..300 {
        descent_player.tick_with_obstacles(
            &stair_world,
            Vec2::Y,
            std::f32::consts::FRAC_PI_2,
            1. / 60.,
            &obstacles(&ta),
        );
    }
    if descent_player.motion.airborne() || descent_player.position.x > 9.5 {
        return Err(format!(
            "Temple western descent motor crossing failed: {descent_start:?}->{:?}",
            descent_player.position
        ));
    }
    println!("PASS Temple western descent motor crossing {descent_start:?}->{:?}; native visual walk acceptance remains separate", descent_player.position);
    let tv = area_presentation::Definition::new(
        &ta,
        0,
        tp.iter()
            .map(|p| Binding {
                id: p.id,
                kind: if p.role == Role::Interactable {
                    Kind::LandscapeAnchor
                } else {
                    Kind::RegisteredCreature
                },
                model: if p.role == Role::Interactable {
                    0
                } else if p.id == PRELATE_SUPPLIER {
                    tonberry
                } else {
                    doll
                },
                scale: 1.,
                yaw: 0.,
            })
            .collect(),
    )?;
    let tlocal = world_host::connections::Graph::parse(
        format!("FFXI_CONNECTIONS_V2\n{TEMPLE_EXITS}").as_bytes(),
    )?;
    for pair in tlocal.edges().as_chunks::<2>().0 {
        verify_exit(pair[0], (&yw, &ya), (&tw, &ta), pair[1])?;
        verify_exit(pair[1], (&tw, &ta), (&yw, &ya), pair[0])?;
    }
    let ylocal = world_host::connections::Graph::parse(
        format!("FFXI_CONNECTIONS_V2\n{YHOATOR_EXITS}").as_bytes(),
    )?;
    verify_exit(ylocal.edges()[0], (&w, &a), (&yw, &ya), ylocal.edges()[1])?;
    verify_exit(ylocal.edges()[1], (&yw, &ya), (&w, &a), ylocal.edges()[0])?;
    let kb = kazham_bundle.ok_or("Missing predecessor Kazham")?;
    let kw = collision(&kb);
    let ka = populations
        .iter()
        .find(|a| a.binding().scene == KAZHAM)
        .ok_or("Missing Kazham population")?;
    let local =
        world_host::connections::Graph::parse(format!("FFXI_CONNECTIONS_V2\n{EXITS}").as_bytes())?;
    verify_exit(local.edges()[0], (&kw, ka), (&w, &a), local.edges()[1])?;
    verify_exit(local.edges()[1], (&w, &a), (&kw, ka), local.edges()[0])?;
    populations.push(a.clone());
    populations.push(ya.clone());
    populations.push(ta.clone());
    let mut connections = String::from_utf8(read(&base.join("kazham.connections"), 1_048_576)?)
        .map_err(|e| e.to_string())?;
    if !connections.ends_with('\n') {
        connections.push('\n');
    }
    connections
        .push_str("# Private authored Kazham/Yuhtunga passages; local motor and arrival checks.\n");
    connections.push_str(EXITS);
    connections.push_str(YHOATOR_EXITS);
    connections.push_str(TEMPLE_EXITS);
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
    graph.validate_lightbringer_pack(&scenes)?;
    if !graph
        .inaccessible_from(world_host::connections::SANDORIA_CITY, &scenes)?
        .is_empty()
    {
        return Err("New area is structurally inaccessible".into());
    }
    std::fs::create_dir(&out).map_err(|e| e.to_string())?;
    std::fs::create_dir(out.join("models")).map_err(|e| e.to_string())?;
    if let Some((area, presentation)) = &chateau_lightbringer {
        area::write(&out.join("chateau-lightbringer.area"), area)?;
        area_presentation::write(&out.join("chateau-lightbringer.presentation"), presentation)?;
        println!("PASS source-bound Rahal interaction and cached Hume presentation in Chateau d'Oraguille");
    }
    for name in ["mandragora", "goblin"] {
        std::fs::hard_link(
            models.join(format!("{name}.creature")),
            out.join(format!("models/{name}.creature")),
        )
        .map_err(|e| e.to_string())?;
    }
    for name in ["doll", "tonberry"] {
        std::fs::hard_link(
            temple_models.join(format!("{name}.creature")),
            out.join(format!("models/{name}.creature")),
        )
        .map_err(|e| e.to_string())?;
    }
    for entry in std::fs::read_dir(&base).map_err(|e| e.to_string())? {
        let p = entry.map_err(|e| e.to_string())?.path();
        if p.extension().is_some_and(|s| s == "rules") {
            std::fs::hard_link(&p, out.join(p.file_name().ok_or("Marker name")?))
                .map_err(|e| e.to_string())?;
        }
    }
    let registry_path = out.join("yuhtunga.creatures");
    std::fs::write(&registry_path,format!("FFXI_CREATURES_V1\n{mandragora:016x}\tmodels/mandragora.creature\n{goblin:016x}\tmodels/goblin.creature\n")).map_err(|e|e.to_string())?;
    let registry = asset_cache::creature_registry::Registry::read(&registry_path)?;
    visual.validate_registry(&a, b.creature.as_ref(), Some(&b.character), &registry)?;
    area::write(&out.join("yuhtunga.area"), &a)?;
    area_presentation::write(&out.join("yuhtunga.presentation"), &visual)?;
    asset_cache::area_loot::write(&out.join("yuhtunga.loot"), &yuhtunga_loot)?;
    std::fs::hard_link(land.join("yuhtunga-raw.bin"), out.join("yuhtunga.bin"))
        .map_err(|e| e.to_string())?;
    rows.push(format!(
        "Yuhtunga Jungle\t{}\t{}\t-\t{}\t{}\t-\t{}",
        out.join("yuhtunga.bin").display(),
        out.join("yuhtunga.area").display(),
        out.join("yuhtunga.presentation").display(),
        out.join("yuhtunga.loot").display(),
        registry_path.display()
    ));
    yv.validate_registry(&ya, yb.creature.as_ref(), Some(&yb.character), &registry)?;
    area::write(&out.join("yhoator.area"), &ya)?;
    area_presentation::write(&out.join("yhoator.presentation"), &yv)?;
    asset_cache::area_loot::write(&out.join("yhoator.loot"), &yhoator_loot)?;
    std::fs::hard_link(land.join("yhoator-raw.bin"), out.join("yhoator.bin"))
        .map_err(|e| e.to_string())?;
    rows.push(format!(
        "Yhoator Jungle\t{}\t{}\t-\t{}\t{}\t-\t{}",
        out.join("yhoator.bin").display(),
        out.join("yhoator.area").display(),
        out.join("yhoator.presentation").display(),
        out.join("yhoator.loot").display(),
        registry_path.display()
    ));
    let temple_registry_path = out.join("uggalepih.creatures");
    std::fs::write(&temple_registry_path, format!("FFXI_CREATURES_V1\n{doll:016x}\tmodels/doll.creature\n{tonberry:016x}\tmodels/tonberry.creature\n")).map_err(|e|e.to_string())?;
    let temple_registry = asset_cache::creature_registry::Registry::read(&temple_registry_path)?;
    tv.validate_registry(
        &ta,
        tb.creature.as_ref(),
        Some(&tb.character),
        &temple_registry,
    )?;
    area::write(&out.join("uggalepih.area"), &ta)?;
    area_presentation::write(&out.join("uggalepih.presentation"), &tv)?;
    tb.write(&out.join("uggalepih.bin"))?;
    rows.push(format!(
        "Temple of Uggalepih\t{}\t{}\t-\t{}\t-\t-\t{}",
        out.join("uggalepih.bin").display(),
        out.join("uggalepih.area").display(),
        out.join("uggalepih.presentation").display(),
        temple_registry_path.display()
    ));
    std::fs::write(out.join("world-jungle.areas"), rows.join("\n") + "\n")
        .map_err(|e| e.to_string())?;
    std::fs::write(out.join("jungle.connections"), connections).map_err(|e| e.to_string())?;
    std::fs::write(
        out.join("lightbringer.rules"),
        world_core::nation_mission::finale::lightbringer::PACK_MARKER,
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(out.join("JUNGLE-STAGING.txt"),"Private Lightbringer approach stage, not a published checkpoint. Each jungle has two Mandragoras and one Goblin Smithy using source-checked identities and inspected owned family rigs. Stats/rewards/placements and loading planes are authored approximations. EXP and Goblin gil work; material drops, family moves/aggro and deeper camps remain unfinished. No profile writes or migration. Earlier catalog rows/populations unchanged. Temple traversal, Guardian/Prelate door collision panels and four two-sided latches, three fragment anchors, Nio room anchor, and four Temple hostile placements are private. Latches use checked local passage scenes; static door art does not animate. Enemy actions beyond the saved partial Doll specials, story population/service integration, migration and manual acceptance remain incomplete. Actual Lightbringer remains gated.\n").map_err(|e|e.to_string())?;
    println!(
        "PASS private jungle approach:77areas,188physical+2earned service links; source actors, model registry and local two-way motor checks; no human full-walk acceptance"
    );
    Ok(())
}
