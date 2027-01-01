//! Checked identity ingest into a small scene-bound population sidecar. Retail
//! name tables never imply a live spawn; callers explicitly choose every actor
//! and author its placement, role and body dimensions.
use formats::entity_names::{AreaNames, EntityNames};
use glam::{Vec3, Vec3Swizzles};
use std::{fs::File, io::Read, path::Path};
use world_core::{
    area::{fingerprint, Actor, Binding, Definition, Role},
    collision::CollisionWorld,
};

/// Caller asserts the independently established scene/area association. The
/// checked name table must agree; names alone never identify terrain geometry.
#[derive(Clone, Copy, Debug)]
pub struct SourceBinding {
    pub scene: u64,
    pub area_ordinal: u16,
    pub entity_slot: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Placement {
    pub id: u32,
    /// X/Z is exact. Y selects support within 0.6m, never a distant/top floor.
    pub home: Vec3,
    pub radius: f32,
    pub height: f32,
    pub role: Role,
}

/// Full source comparison, also useful when inspecting an existing sidecar.
pub fn verify_sources(
    definition: &Definition,
    entity_bytes: &[u8],
    area_bytes: &[u8],
) -> Result<(), String> {
    let binding = definition.binding();
    if fingerprint(entity_bytes) != binding.entity_source
        || fingerprint(area_bytes) != binding.area_source
    {
        return Err("Area source fingerprint mismatch.".into());
    }
    let names = EntityNames::decode(entity_bytes).map_err(|e| e.to_string())?;
    let areas = AreaNames::decode(area_bytes).map_err(|e| e.to_string())?;
    let area = names
        .inferred_area(&areas)
        .ok_or("Unresolved source area association.")?;
    if area.ordinal != binding.area_ordinal {
        return Err("Area source association mismatch.".into());
    }
    for actor in definition.actors() {
        let row = unique_candidate(&names, actor.id)?;
        if row.row != actor.source_row as usize || row.name_bytes != actor.name.as_bytes() {
            return Err("Area actor differs from its unique source row.".into());
        }
    }
    Ok(())
}

fn unique_candidate<'a, 'b>(
    names: &'a EntityNames<'b>,
    id: u32,
) -> Result<&'a formats::entity_names::EntityName<'b>, String> {
    let mut matches = names.candidates(id);
    let row = matches.next().ok_or("Unknown area actor ID.")?;
    if matches.next().is_some() || id <= 3 || row.name_bytes.is_empty() {
        return Err("Ambiguous, reserved or unlabeled area actor ID.".into());
    }
    Ok(row)
}

pub fn convert(
    source: SourceBinding,
    entity_bytes: &[u8],
    area_bytes: &[u8],
    placements: &[Placement],
    world: &CollisionWorld,
) -> Result<Definition, String> {
    convert_with_spawn(source, entity_bytes, area_bytes, placements, world, None)
}

pub fn convert_with_spawn(
    source: SourceBinding,
    entity_bytes: &[u8],
    area_bytes: &[u8],
    placements: &[Placement],
    world: &CollisionWorld,
    spawn: Option<Vec3>,
) -> Result<Definition, String> {
    if (placements.is_empty() && spawn.is_none()) || placements.len() > world_core::area::MAX_ACTORS
    {
        return Err("Area placement count exceeds bounds.".into());
    }
    let names = EntityNames::decode(entity_bytes).map_err(|e| e.to_string())?;
    let areas = AreaNames::decode(area_bytes).map_err(|e| e.to_string())?;
    let area = names
        .inferred_area(&areas)
        .ok_or("Unresolved source area association.")?;
    if area.ordinal != source.area_ordinal {
        return Err(
            "Selected source names disagree with the asserted scene/area association.".into(),
        );
    }
    let mut actors = Vec::with_capacity(placements.len());
    for placement in placements {
        let row = unique_candidate(&names, placement.id)?;
        if !placement.home.is_finite() || placement.home.abs().max_element() > 1_000_000. {
            return Err("Invalid authored actor placement.".into());
        }
        let ground = world
            .ground(placement.home.xz(), placement.home.y + 0.6)
            .filter(|g| (g.height - placement.home.y).abs() <= 0.6)
            .ok_or("Authored actor placement has no nearby support.")?;
        actors.push(Actor {
            id: row.id,
            source_row: row.row as u32,
            name: String::from_utf8(row.name_bytes.to_vec()).map_err(|_| "Actor encoding")?,
            home: Vec3::new(placement.home.x, ground.height, placement.home.z),
            radius: placement.radius,
            height: placement.height,
            role: placement.role,
        });
    }
    let binding = Binding {
        scene: source.scene,
        area_ordinal: area.ordinal,
        entity_slot: source.entity_slot,
        entity_source: fingerprint(entity_bytes),
        area_source: fingerprint(area_bytes),
    };
    let definition = match spawn {
        Some(spawn) => Definition::new_with_spawn(binding, actors, spawn),
        None => Definition::new(binding, actors),
    }?;
    definition.validate_scene(source.scene, world)?;
    verify_sources(&definition, entity_bytes, area_bytes)?;
    Ok(definition)
}

pub fn read(path: &Path) -> Result<Definition, String> {
    let mut bytes = Vec::new();
    File::open(path)
        .map_err(|e| format!("Open area definition: {e}"))?
        .take(world_core::area::MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Read bounded area definition: {e}"))?;
    Definition::decode(&bytes)
}

/// Publish complete bytes exclusively; an existing path is never overwritten.
/// Temp/output must be in the same directory. Caller chooses a private cache
/// location outside the owned installation and repository.
pub fn write(path: &Path, definition: &Definition) -> Result<(), String> {
    write_payload(path, &definition.encode())
}

pub(crate) fn write_payload(path: &Path, bytes: &[u8]) -> Result<(), String> {
    #[cfg(unix)]
    use std::os::unix::fs::OpenOptionsExt;
    use std::{
        fs,
        fs::OpenOptions,
        io::Write,
        sync::atomic::{AtomicU64, Ordering},
    };
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let name = path
        .file_name()
        .ok_or("Area cache needs a filename.")?
        .to_string_lossy();
    let temp = path.with_file_name(format!(
        ".{name}.{}-{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    options.mode(0o600);
    let mut file = options
        .open(&temp)
        .map_err(|e| format!("Create private area temporary file: {e}"))?;
    let result = (|| -> std::io::Result<()> {
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::hard_link(&temp, path)?;
        Ok(())
    })();
    drop(file);
    let _ = fs::remove_file(&temp);
    result.map_err(|e| format!("Write area cache {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn entities() -> Vec<u8> {
        let mut b = Vec::new();
        for (id, name) in [
            (0u32, "none"),
            (0x106e001, "Fixture"),
            (0x106e002, "Other"),
            (0x106e003, "Ambiguous"),
            (0x106e003, "Alternative"),
            (0x106e004, ""),
        ] {
            let mut row = [0; 32];
            row[..name.len()].copy_from_slice(name.as_bytes());
            row[28..].copy_from_slice(&id.to_le_bytes());
            b.extend(row);
        }
        b
    }
    fn areas() -> Vec<u8> {
        // Synthetic indexed message envelope; no owned payload fixture.
        let rows: Vec<Vec<u8>> = (0..298)
            .map(|i| {
                let name = match i {
                    0 => "unknown",
                    100 => "West Ronfaure",
                    109 => "Pashhow Marshlands",
                    110 => "Rolanberry Fields",
                    133 => "",
                    297 => "Dynamis - Jeuno [D]",
                    _ => "Fixture area",
                };
                let mut row = vec![0; (41 + name.len()).next_multiple_of(4)];
                row[..16].copy_from_slice(&[1, 0, 0, 0, 12, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0]);
                row[40..40 + name.len()].copy_from_slice(name.as_bytes());
                row
            })
            .collect();
        let size: usize = rows.iter().map(Vec::len).sum();
        let mut b = vec![0; 64 + 298 * 8];
        b[..8].copy_from_slice(b"d_msg\0\0\0");
        for (at, value) in [
            (8, 1u32),
            (12, 3),
            (16, 3),
            (20, (b.len() + size) as u32),
            (24, 64),
            (28, 298 * 8),
            (36, size as u32),
            (40, 298),
            (44, 1),
        ] {
            b[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        let mut offset = 0;
        for (i, row) in rows.into_iter().enumerate() {
            let at = 64 + i * 8;
            b[at..at + 4].copy_from_slice(&(offset as u32).to_le_bytes());
            b[at + 4..at + 8].copy_from_slice(&(row.len() as u32).to_le_bytes());
            offset += row.len();
            b.extend(row);
        }
        b
    }
    fn floor() -> CollisionWorld {
        CollisionWorld::new([
            [[-10., 0., -10.], [-10., 0., 10.], [10., 0., 10.]],
            [[-10., 0., -10.], [10., 0., 10.], [10., 0., -10.]],
        ])
    }
    fn source() -> SourceBinding {
        SourceBinding {
            scene: 71,
            area_ordinal: 110,
            entity_slot: 6830,
        }
    }
    fn placement(id: u32) -> Placement {
        Placement {
            id,
            home: Vec3::new(2., 0.2, 3.),
            radius: 0.3,
            height: 1.8,
            role: Role::Hostile,
        }
    }
    #[test]
    fn ingest_retains_unique_source_identity_and_explicit_authored_policy() {
        let e = entities();
        let a = areas();
        let d = convert(source(), &e, &a, &[placement(0x106e001)], &floor()).unwrap();
        assert_eq!(d.binding().area_ordinal, 110);
        assert_eq!(d.actors()[0].source_row, 1);
        assert_eq!(d.actors()[0].home, Vec3::new(2., 0., 3.));
        assert_eq!(d.actors()[0].name, "Fixture");
        let wrong = SourceBinding {
            area_ordinal: 109,
            ..source()
        };
        assert!(convert(wrong, &e, &a, &[placement(0x106e001)], &floor()).is_err());
        let copy = Definition::decode(&d.encode()).unwrap();
        verify_sources(&copy, &e, &a).unwrap();
        let mut changed = e.clone();
        changed[32] = b'X';
        assert!(verify_sources(&copy, &changed, &a).is_err());
        let mut actors = d.actors().to_vec();
        actors[0].source_row = 2;
        let forged = Definition::new(d.binding(), actors).unwrap();
        assert!(verify_sources(&forged, &e, &a).is_err());
    }
    #[test]
    fn absent_ambiguous_empty_zero_and_unresolved_ids_do_not_spawn() {
        let e = entities();
        let a = areas();
        for id in [0, 0x106e003, 0x106e004, 0x106e005] {
            assert!(convert(source(), &e, &a, &[placement(id)], &floor()).is_err());
        }
        let mut mixed = e.clone();
        mixed[60..64].copy_from_slice(&0x106d001u32.to_le_bytes());
        assert!(convert(source(), &mixed, &a, &[placement(0x106d001)], &floor()).is_err());
        for mut p in [placement(0x106e001); 3].into_iter().enumerate() {
            match p.0 {
                0 => p.1.home.y = 10.,
                1 => p.1.home.x = 100.,
                _ => p.1.home.z = f32::NAN,
            }
            assert!(convert(source(), &e, &a, &[p.1], &floor()).is_err());
        }
    }
    #[test]
    fn exclusive_file_roundtrip_preserves_existing_output_and_rejects_oversize() {
        let d = convert(
            source(),
            &entities(),
            &areas(),
            &[placement(0x106e001)],
            &floor(),
        )
        .unwrap();
        let path = std::env::temp_dir().join(format!(
            "ffxi-area-test-{}-{}.bin",
            std::process::id(),
            d.identity()
        ));
        let _ = std::fs::remove_file(&path);
        write(&path, &d).unwrap();
        assert_eq!(read(&path).unwrap(), d);
        assert!(write(&path, &d).is_err());
        assert_eq!(read(&path).unwrap(), d);
        std::fs::write(&path, vec![0; world_core::area::MAX_BYTES + 1]).unwrap();
        assert!(read(&path).is_err());
        std::fs::remove_file(path).unwrap();
    }
}

#[cfg(test)]
mod town_vendor_owned_tests {
    use formats::entity_names::{
        AreaNames, EntityNames, AREA_MAX_BYTES, AREA_NAME_SLOT, MAX_BYTES,
    };

    /// re705/re707: every town shopkeeper (`content/npc/town-shops.tsv`) is
    /// the unique owned row of its id in its zone's entity-name table, under
    /// the same name. Returns early without FFXI_DATA_DIR.
    #[test]
    fn town_vendors_are_owned_entity_rows() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let read = |slot: usize, bound: usize| {
            let path = formats::ftable::FileTables::path_for(root, &tables.resolve(slot).unwrap());
            let bytes = std::fs::read(path).unwrap();
            assert!(bytes.len() <= bound);
            bytes
        };
        let area_bytes = read(AREA_NAME_SLOT, AREA_MAX_BYTES);
        let areas = AreaNames::decode(&area_bytes).unwrap();
        for v in world_core::town_vendors::vendors() {
            let bytes = read(
                formats::entity_names::zone_slot(u32::from(v.zone)) as usize,
                MAX_BYTES,
            );
            let names = EntityNames::decode(&bytes).unwrap();
            assert_eq!(
                names.inferred_area(&areas).unwrap().ordinal,
                v.zone,
                "{}",
                v.name
            );
            let rows: Vec<_> = names.candidates(v.id).collect();
            assert_eq!(rows.len(), 1, "{}", v.name);
            assert_eq!(rows[0].name_bytes, v.name.as_bytes(), "{}", v.name);
        }
    }

    /// re797: every maw's own block in its zone's owned event script holds
    /// the maw's warp event and, for a past maw, its add event; the "new"
    /// event 500 of Batallia Downs, Rolanberry Fields and Sauromugue
    /// Champaign (WotG mission 1) is in its zone's script. Returns early
    /// without FFXI_DATA_DIR.
    #[test]
    fn maw_events_are_in_their_owned_blocks() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let mut checked = 0;
        for maw in world_core::shadowreign::maws() {
            let slot = formats::event::script_file_id(u32::from(maw.zone)) as usize;
            let Some(found) = tables.resolve(slot) else {
                continue;
            };
            let bytes = std::fs::read(formats::ftable::FileTables::path_for(root, &found)).unwrap();
            let script = formats::event::script::ScriptFile::parse(&bytes).unwrap();
            let block = script
                .block(maw.id)
                .unwrap_or_else(|| panic!("{:#010x}", maw.id));
            let exact = |event: u16| block.entries.iter().any(|e| e.id == event);
            assert!(exact(maw.warp), "{} warp {}", maw.zone, maw.warp);
            if let Some(add) = maw.add {
                assert!(exact(add), "{} add {add}", maw.zone);
            }
            if let Some(new) = maw.new {
                assert!(
                    script.joining(new).next().is_some(),
                    "{} new {new}",
                    maw.zone
                );
            }
            checked += 1;
        }
        assert!(checked >= 12, "{checked}");
    }

    /// re803: every Abyssea maw, service NPC and Veridical Conflux of
    /// `abyssea.tsv` is its zone's owned entity of that name, and its own
    /// event block holds its event (the maws' 218/107/100 and 200, the
    /// surveyor's 2001 ..., the confluxes' 2132-2139); Joachim's quest events
    /// 324-327 are in Port Jeuno's script. Returns early without
    /// FFXI_DATA_DIR.
    #[test]
    fn abyssea_sites_are_owned_entities_with_their_owned_events() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let read = |slot: usize| {
            std::fs::read(formats::ftable::FileTables::path_for(
                root,
                &tables.resolve(slot).unwrap(),
            ))
            .unwrap()
        };
        let mut sites: Vec<(u16, u32, String, u16)> = Vec::new();
        for m in world_core::abyssea::maws() {
            sites.push((m.zone, m.id, "Cavernous Maw".into(), m.event));
        }
        for s in world_core::abyssea::services() {
            sites.push((s.zone, s.id, s.name.into(), s.event));
        }
        for c in world_core::abyssea::confluxes() {
            sites.push((
                c.zone,
                c.id,
                format!("Veridical Conflux #{:02}", c.n),
                c.event,
            ));
        }
        for (zone, id, name, event) in &sites {
            let bytes = read(formats::entity_names::zone_slot(u32::from(*zone)) as usize);
            let names = EntityNames::decode(&bytes).unwrap();
            let owned: Vec<_> = names.candidates(*id).collect();
            assert_eq!(owned.len(), 1, "{id:#010x}");
            assert_eq!(owned[0].name_bytes, name.as_bytes(), "{id:#010x}");
            let script = formats::event::script::ScriptFile::parse(&read(
                formats::event::script_file_id(u32::from(*zone)) as usize,
            ))
            .unwrap();
            let block = script
                .block(*id)
                .unwrap_or_else(|| panic!("{id:#010x} has no event block"));
            assert!(
                block.entries.iter().any(|e| e.id == *event),
                "{zone} {name} {event}"
            );
        }
        // re810: 18 maws, 36 service NPCs and 75 confluxes.
        assert_eq!(sites.len(), 129);
        let jeuno = formats::event::script::ScriptFile::parse(&read(
            formats::event::script_file_id(u32::from(world_core::abyssea::PORT_JEUNO)) as usize,
        ))
        .unwrap();
        for event in [324u16, 325, 326, 327] {
            assert!(jeuno.joining(event).next().is_some(), "246 {event}");
        }
    }

    /// re750: every LandSandBoat row the engine places (`lsb_npcs::rows`,
    /// after the owned-id map `content/npc/lsb-entities.tsv`) is the owned
    /// row of its id in its zone's entity-name table, under the same name;
    /// every Cavernous Maw `shadowreign` stands is too. Zones without an
    /// owned name table are skipped. Returns early without FFXI_DATA_DIR.
    /// Every point of the quests of several steps
    /// (`world_core::quest_log::points`) and every quest-log quest's
    /// monster is the unique owned row of its id, under its name; so is
    /// every treasure chest and coffer (`world_core::treasure`) and every
    /// Field Manual and Grounds Tome (`world_core::regimes`).
    #[test]
    fn quest_points_and_monsters_are_owned_entity_rows() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let named = |zone: u16, id: u32| -> Vec<String> {
            let found = tables
                .resolve(formats::entity_names::zone_slot(u32::from(zone)) as usize)
                .unwrap();
            let bytes = std::fs::read(formats::ftable::FileTables::path_for(root, &found)).unwrap();
            EntityNames::decode(&bytes)
                .unwrap()
                .candidates(id)
                .map(|r| String::from_utf8_lossy(r.name_bytes).into_owned())
                .collect()
        };
        for p in world_core::quest_log::points() {
            assert_eq!(named(p.zone, p.id), vec![p.shown.clone()], "{:#010x}", p.id);
        }
        for s in world_core::quest_spawns::table().unwrap() {
            if matches!(
                s.caller,
                world_core::quest_spawns::Caller::Quest(..)
                    | world_core::quest_spawns::Caller::Mission(_)
            ) {
                assert_eq!(named(s.zone, s.id), vec![s.name.clone()], "{:#010x}", s.id);
            }
        }
        // Every treasure chest and coffer (`world_core::treasure`) is the
        // unique owned row of its id under its kind's name, and the only
        // row of that name in its zone.
        for c in world_core::treasure::table() {
            assert_eq!(
                named(c.zone, c.id),
                vec![c.kind.name().to_owned()],
                "{:#010x}",
                c.id
            );
            let found = tables
                .resolve(formats::entity_names::zone_slot(u32::from(c.zone)) as usize)
                .unwrap();
            let bytes = std::fs::read(formats::ftable::FileTables::path_for(root, &found)).unwrap();
            let names = EntityNames::decode(&bytes).unwrap();
            let same = names
                .rows()
                .iter()
                .filter(|r| r.name_bytes == c.kind.name().as_bytes())
                .count();
            // Some areas have several rows of the name.
            assert!(same >= 1, "zone {}", c.zone);
        }
        // Every Field Manual and Grounds Tome (`world_core::regimes`).
        for b in world_core::regimes::books() {
            assert_eq!(
                named(b.zone, b.id),
                vec![b.kind.book().to_owned()],
                "{:#010x}",
                b.id
            );
        }
    }

    /// The points of the Assault promotion tests (`world_core::quest_log`'s
    /// `promotion` quests) stand on their zone's owned collision (under the
    /// scene's rule) within 2 m of their spot, where the authority places
    /// them. Returns early without FFXI_DATA_DIR.
    #[test]
    fn promotion_points_stand_on_owned_floor() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let mut checked = 0;
        for chain in world_core::quest_log::chains()
            .iter()
            .filter(|c| c.promotion)
        {
            for step in &chain.steps {
                let Some(p) = world_core::quest_log::points()
                    .iter()
                    .find(|p| p.zone == step.zone && p.name == step.target)
                else {
                    continue;
                };
                let dat = std::fs::read(formats::ftable::FileTables::path_for(
                    root,
                    &tables
                        .resolve(formats::ftable::zone_slot(u32::from(p.zone)))
                        .unwrap(),
                ))
                .unwrap();
                let mesh = crate::zone::terrain_mesh(&dat).unwrap();
                let scene = world_core::landscapes::VERIFIED
                    .iter()
                    .find(|l| l.area == p.zone)
                    .unwrap()
                    .scene;
                let world = world_core::collision::CollisionWorld::new(
                    mesh.indices
                        .as_chunks::<3>()
                        .0
                        .iter()
                        .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
                )
                .for_scene(scene);
                let at = glam::Vec3::new(p.at[0], -p.at[1], p.at[2]);
                let g = world.ground(glam::Vec2::new(at.x, at.z), at.y + 2.);
                assert!(
                    g.is_some_and(|g| (g.height - at.y).abs() <= 2.),
                    "{} {:#010x} at {at}: {:?}",
                    p.name,
                    p.id,
                    g.map(|g| g.height)
                );
                checked += 1;
            }
        }
        // The hoofprint twice, five wellsprings, Totoroon, the ??? and the
        // mushroom patch.
        assert_eq!(checked, 10);
    }

    /// The objects the quests' steps are examined at and those that call
    /// their monsters have a place to stand on their zone's owned collision
    /// (`world_core::quest_log::stand`, where the authority places them).
    /// Returns early without FFXI_DATA_DIR.
    #[test]
    fn quest_points_stand_on_owned_floor() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let mut worlds = std::collections::BTreeMap::new();
        let (mut checked, mut off) = (0, Vec::new());
        for p in world_core::quest_log::points().iter().filter(|p| {
            world_core::quest_log::chains()
                .iter()
                .flat_map(|c| &c.steps)
                .any(|s| {
                    s.zone == p.zone
                        && (s.target == p.name
                            || s.call.as_ref().is_some_and(|c| c.target == p.name))
                })
        }) {
            let Some(l) = world_core::landscapes::VERIFIED
                .iter()
                .find(|l| l.area == p.zone)
            else {
                off.push(format!("zone {} is not verified", p.zone));
                continue;
            };
            let world = worlds.entry(p.zone).or_insert_with(|| {
                let dat = std::fs::read(formats::ftable::FileTables::path_for(
                    root,
                    &tables
                        .resolve(formats::ftable::zone_slot(u32::from(p.zone)))
                        .unwrap(),
                ))
                .unwrap();
                let mesh = crate::zone::terrain_mesh(&dat).unwrap();
                world_core::collision::CollisionWorld::new(
                    mesh.indices
                        .as_chunks::<3>()
                        .0
                        .iter()
                        .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
                )
                .for_scene(l.scene)
            });
            let at = glam::Vec3::new(p.at[0], -p.at[1], p.at[2]);
            match world_core::quest_log::stand(world, p.at) {
                Some(on) if on.distance(at) > 2.1 => println!("{} {at} at {on}", p.name),
                Some(_) => {}
                None => off.push(format!("zone {} {} {:#010x} at {at}", p.zone, p.name, p.id)),
            }
            checked += 1;
        }
        assert!(off.is_empty(), "{off:#?}");
        assert!(checked >= 200, "{checked}");
    }

    /// Every monster a quest or mission calls up at its own row has a place
    /// near it that bears its body, beside those called with it
    /// (`world_core::quest_spawns::stand_about`): without one nobody comes.
    /// Returns early without FFXI_DATA_DIR.
    #[test]
    fn quest_monsters_have_footing_near_their_spots() {
        use world_core::quest_spawns::{self, Caller};
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let mut zones = std::collections::BTreeMap::<u16, Vec<_>>::new();
        for s in quest_spawns::table().unwrap() {
            if matches!(
                s.caller,
                Caller::Quest(..)
                    | Caller::CrystalWar(_)
                    | Caller::Wings(_)
                    | Caller::Adoulin(_)
                    | Caller::Rhapsodies(_)
                    | Caller::Mission(_)
            ) {
                zones.entry(s.zone).or_default().push(s);
            }
        }
        let (mut checked, mut moved, mut off) = (0, 0, Vec::new());
        for (zone, spawns) in zones {
            let l = world_core::landscapes::VERIFIED
                .iter()
                .find(|l| l.area == zone)
                .unwrap();
            let dat = std::fs::read(formats::ftable::FileTables::path_for(
                root,
                &tables
                    .resolve(formats::ftable::zone_slot(u32::from(zone)))
                    .unwrap(),
            ))
            .unwrap();
            let mesh = crate::zone::terrain_mesh(&dat).unwrap();
            let world = world_core::collision::CollisionWorld::new(
                mesh.indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
            )
            .for_scene(l.scene);
            let mut placed: Vec<(Caller, world_core::area::Actor)> = Vec::new();
            for s in spawns {
                let height = world
                    .ground(glam::Vec2::new(s.at.x, s.at.z), s.at.y + 2.)
                    .map_or(s.at.y, |g| g.height);
                let mut actor = s.actor(glam::Vec3::new(s.at.x, height, s.at.z));
                let beside: Vec<_> = placed
                    .iter()
                    .filter(|(c, _)| *c == s.caller)
                    .map(|(_, a)| a.clone())
                    .collect();
                checked += 1;
                match quest_spawns::stand_about(&world, &actor, &beside) {
                    Some(home) => {
                        moved += usize::from(home != actor.home);
                        actor.home = home;
                        placed.push((s.caller, actor));
                    }
                    None => off.push(format!("zone {zone} {} {:#010x} at {}", s.name, s.id, s.at)),
                }
            }
        }
        println!("{checked} monsters, {moved} beside their spots");
        assert!(off.is_empty(), "{off:#?}");
        assert!(checked >= 100, "{checked}");
    }

    /// The people, doors and marks of San d'Oria's nation missions, which the
    /// area plans (or LandSandBoat's rows) place.
    const SAN_DORIA_ACTORS: [u32; 73] = {
        use world_core::nation_mission::{self as nm, *};
        [
            nm::ENDRACION,
            nm::AMBROTIEN,
            nm::GRILAU,
            nm::TOMBSTONE,
            nm::ARNAU,
            nm::HUT_DOOR,
            nm::VICORPASSE,
            nm::RUILLONT,
            nm::SWORD_KEEPERS[0],
            nm::SWORD_KEEPERS[1],
            nm::SWORD_KEEPERS[2],
            nm::ZANTAVIAT,
            nm::LOST_DOCUMENT,
            nm::PAPAL_CHAMBERS,
            crystal_spring::CHALVATOT,
            appointment::GREAT_HALL,
            appointment::NELCABRIT,
            appointment::EMBASSY,
            appointment::ELEVATOR,
            appointment::BASEMENT_DOOR,
            appointment::SHORTCUT_DOOR,
            journey::HALVER,
            journey::SAVAE,
            journey::PIUS,
            journey::GROHM,
            journey::MOURICES,
            journey::KUPIPI,
            journey::UU_ZHOUMO,
            journey::SEAM,
            journey::LID,
            journey::UPPER_LEVER,
            journey::LOWER_LEVER,
            journey::DARK_CIRCLE,
            journey::BLACK_CIRCLE,
            rank_three::PRINCE_DOOR,
            rank_three::QUEMARICOND,
            rank_three::BLOCK_CODES[0],
            rank_three::BLOCK_CODES[1],
            rank_three::BLOCK_CODES[2],
            shadow_lord::ENTRANCE,
            finale::FOUNTAIN,
            finale::RAHAL,
            finale::GUARDIAN_DOOR,
            finale::PRELATE_DOOR,
            finale::FRAGMENTS[0],
            finale::FRAGMENTS[1],
            finale::FRAGMENTS[2],
            finale::NIO_TRIGGER,
            finale::TITAN_TRIGGER,
            finale::GARUDA_TRIGGER,
            finale::ISLAND_TRIGGER,
            finale::CIRCLE,
            magicite::AUDIENCE,
            magicite::BAUDIN,
            magicite::PAYA,
            magicite::MUCKVIX,
            magicite::ALDO,
            magicite::SATTAL,
            magicite::GHEBI,
            magicite::SILVER_OWL,
            magicite::DARK_WALL,
            magicite::QULUN_DOOR,
            magicite::HANDLE_LEFT,
            magicite::HANDLE_RIGHT,
            magicite::TORCH_STAND,
            rank_seven::FIELD_TRIGGER,
            rank_seven::SEWER_LID,
            rank_seven::CIRCLE,
            feiyin::ZEID,
            royal::DREAMROSE,
            royal::STONE_DOOR,
            royal::TOMB,
            royal::LASTHENES,
        ]
    };

    /// The marks, doors and people of every area plan, each at its place.
    fn planned() -> std::collections::BTreeMap<u32, glam::Vec3> {
        let world = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../scripts/game-recipe/world");
        let mut out = std::collections::BTreeMap::new();
        for entry in std::fs::read_dir(world).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|e| e != "area-plan") {
                continue;
            }
            for line in std::fs::read_to_string(&path).unwrap().lines() {
                let w: Vec<&str> = line.split_whitespace().collect();
                let [id, "interactable", x, y, z, ..] = w[..] else {
                    continue;
                };
                let id = u32::from_str_radix(id.trim_start_matches("0x"), 16).unwrap();
                let n = |v: &str| v.parse::<f32>().unwrap();
                out.insert(id, glam::Vec3::new(n(x), n(y), n(z)));
            }
        }
        out
    }

    /// Everybody and everything a nation mission names has a place of its own
    /// in the world: an area plan's or LandSandBoat's spot, or the engine's
    /// own, with the owned floor under it. Nobody is left to the ring round
    /// the area's entry, and nobody is missing or at the origin. Returns
    /// early without FFXI_DATA_DIR.
    #[test]
    fn every_nation_mission_actor_has_a_place() {
        use world_core::{lsb_npcs, nation_events as ne};
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let planned = planned();
        let mut zones =
            std::collections::BTreeMap::<u16, Vec<(u32, String, Option<[f32; 3]>)>>::new();
        for l in world_core::landscapes::VERIFIED {
            for n in ne::area_npcs(l.area) {
                let of = zones.entry(l.area).or_default();
                if of.iter().all(|(id, ..)| *id != n.id) {
                    of.push((n.id, n.name.to_owned(), n.home));
                }
            }
        }
        for id in SAN_DORIA_ACTORS {
            let of = zones.entry(((id >> 12) & 0xfff) as u16).or_default();
            if of.iter().all(|(o, ..)| *o != id) {
                of.push((id, "San d'Oria's".into(), None));
            }
        }
        let (mut checked, mut off) = (0, Vec::new());
        for (zone, actors) in zones {
            let Some(l) = world_core::landscapes::VERIFIED
                .iter()
                .find(|l| l.area == zone)
            else {
                off.push(format!("zone {zone} is not verified"));
                continue;
            };
            let dat = std::fs::read(formats::ftable::FileTables::path_for(
                root,
                &tables
                    .resolve(formats::ftable::zone_slot(u32::from(zone)))
                    .unwrap(),
            ))
            .unwrap();
            let mesh = crate::zone::terrain_mesh(&dat).unwrap();
            let world = world_core::collision::CollisionWorld::new(
                mesh.indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
            )
            .for_scene(l.scene);
            let on_floor = |at: glam::Vec3, reach: f32| {
                world
                    .ground(glam::Vec2::new(at.x, at.z), at.y + reach)
                    .filter(|g| (g.height - at.y).abs() <= reach)
                    .map(|g| glam::Vec3::new(at.x, g.height, at.z))
            };
            for (id, name, home) in actors {
                checked += 1;
                let plan = planned.get(&id).copied();
                // As `Authority::new_area` and `Definition::at_retail_spots`.
                let place = lsb_npcs::stand(&world, id)
                    .or_else(|| lsb_npcs::stand_post(&world, id))
                    .or_else(|| plan.and_then(|at| on_floor(at, 1.)))
                    .or_else(|| {
                        home.filter(|_| plan.is_none())
                            .and_then(|h| ne::home_stand(&world, h))
                    });
                match place {
                    Some(at) if at.x.abs() + at.z.abs() > 0.01 => {}
                    other => off.push(format!(
                        "zone {zone} {name} {id:#010x}: {other:?} (plan {plan:?}, home {home:?}, row {:?}, post {:?}, floor {:?})",
                        lsb_npcs::row(id).map(|r| r.position),
                        lsb_npcs::area_post(id).map(|p| p.position),
                        home.or(plan.map(|p| p.to_array())).map(|h| world
                            .ground(glam::Vec2::new(h[0], h[2]), h[1] + 8.)
                            .map(|g| g.height)),
                    )),
                }
            }
        }
        assert!(off.is_empty(), "{} of {checked}: {off:#?}", off.len());
        assert!(checked > 150, "{checked}");
    }

    /// Every event a nation mission plays is in its area's owned event file,
    /// and every mark and person of Bastok's and Windurst's is the owned
    /// entity of its name. Returns early without FFXI_DATA_DIR.
    #[test]
    fn nation_mission_events_and_names_are_owned() {
        use world_core::nation_events as ne;
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let read = |slot: usize| {
            let found = tables.resolve(slot).unwrap();
            std::fs::read(formats::ftable::FileTables::path_for(root, &found)).unwrap()
        };
        let mut events = std::collections::BTreeSet::<(u16, u16, Option<u32>)>::new();
        for line in &ne::LINES {
            for (_, step) in line.all_steps() {
                for t in step.trigger.events().iter().chain(step.reminders) {
                    events.insert((t.npc.zone, t.event, Some(t.npc.id)));
                }
            }
        }
        for (zone, event, _) in world_core::sandoria_events::scenes() {
            events.insert((zone, event, None));
        }
        let mut off = Vec::new();
        let mut scripts = std::collections::BTreeMap::new();
        for (zone, event, _) in &events {
            let script = scripts.entry(*zone).or_insert_with(|| {
                formats::event::script::ScriptFile::parse(&read(formats::event::script_file_id(
                    u32::from(*zone),
                ) as usize))
                .unwrap()
            });
            if script.joining(*event).next().is_none() {
                off.push(format!("zone {zone} has no event {event}"));
            }
        }
        let mut names = 0;
        for l in world_core::landscapes::VERIFIED {
            let npcs = ne::area_npcs(l.area);
            if npcs.is_empty() {
                continue;
            }
            let bytes = read(formats::entity_names::zone_slot(u32::from(l.area)) as usize);
            let owned = EntityNames::decode(&bytes).unwrap();
            for n in npcs {
                names += 1;
                let shown: Vec<_> = owned.candidates(n.id).map(|r| r.name_bytes).collect();
                if shown != [n.name.as_bytes()] {
                    off.push(format!(
                        "zone {} {} {:#010x} is {:?}",
                        l.area,
                        n.name,
                        n.id,
                        shown
                            .iter()
                            .map(|b| String::from_utf8_lossy(b))
                            .collect::<Vec<_>>()
                    ));
                }
            }
        }
        // What the ambassadors' doors of 3-3 say without the Delkfutt key.
        {
            use formats::event::text;
            use world_core::lsb_talk::{quote, resolve_line, Line};
            let bytes = read(formats::event::message_file_id_english(184) as usize);
            let said = text::MessageFile::parse(&bytes).unwrap();
            let line = |n: u32| -> Option<String> {
                let tokens = text::tokens(said.get(n as usize)?).ok()?;
                let shown = text::format(&tokens, &text::Context::default());
                Some(
                    shown
                        .pages
                        .iter()
                        .map(|(p, _)| p.replace('\n', " "))
                        .collect(),
                )
            };
            for door in ne::DELKFUTT_DOORS {
                let n = ne::DELKFUTT_SHUT.0;
                let quote = quote(door, n);
                assert!(quote.is_some());
                assert_eq!(resolve_line(n, quote, &line), Line::Verified(n));
            }
        }
        assert!(off.is_empty(), "{off:#?}");
        assert!(events.len() > 500 && names > 90, "{} {names}", events.len());
    }

    /// Every event a promotion test's step plays at a resident or point is
    /// joined by that actor's block of its owned event file (the zone's, or
    /// Whitegate's second table 1000 for a `table` step), so the viewer
    /// plays it; an arrival's event is in the zone's file. Returns early
    /// without FFXI_DATA_DIR.
    #[test]
    fn promotion_events_are_in_their_owned_blocks() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let script = |file: u16| {
            formats::event::script::ScriptFile::parse(
                &std::fs::read(formats::ftable::FileTables::path_for(
                    root,
                    &tables
                        .resolve(formats::event::script_file_id(u32::from(file)) as usize)
                        .unwrap(),
                ))
                .unwrap(),
            )
            .unwrap()
        };
        let mut checked = 0;
        for chain in world_core::quest_log::chains()
            .iter()
            .filter(|c| c.promotion)
        {
            for step in &chain.steps {
                let Some(event) = step.event else {
                    continue;
                };
                let file = script(step.table.unwrap_or(step.zone));
                if step.arrive {
                    assert!(
                        file.joining(event).next().is_some(),
                        "{} {event}",
                        step.zone
                    );
                    checked += 1;
                    continue;
                }
                let actor = world_core::lsb_npcs::rows()
                    .iter()
                    .find(|r| r.zone == step.zone && r.name == step.target)
                    .map(|r| r.id)
                    .or_else(|| {
                        world_core::quest_log::points()
                            .iter()
                            .find(|p| p.zone == step.zone && p.name == step.target)
                            .map(|p| p.id)
                    })
                    .unwrap();
                assert!(
                    file.joining(event).any(|(_, b)| b.actor == actor),
                    "{}: {} {event}",
                    chain.name,
                    step.target
                );
                checked += 1;
            }
        }
        // Superior Private to First Lieutenant's 41, and Captain's one.
        assert_eq!(checked, 42);
    }

    /// The quests that exist only in the client (`quest-chains.tsv`'s
    /// section of that name), as (log, id).
    const CLIENT_QUESTS: [(u8, u16); 8] = [
        (2, 49),
        (2, 95),
        (1, 76),
        (4, 11),
        (4, 97),
        (5, 1),
        (5, 200),
        (0, 118),
    ];

    /// Every point a client-only quest's step examines has its zone's owned
    /// collision (under the scene's rule) under its spot, at most 2 m above
    /// it or 3 m below it (The Firebloom Tree's fourth root stands 2.4 m up
    /// among the tree's roots), within reach of a character on the floor.
    /// Returns early without FFXI_DATA_DIR.
    #[test]
    fn client_quest_points_stand_on_owned_floor() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let mut seen = std::collections::BTreeSet::new();
        let mut failures = Vec::new();
        for (log, id) in CLIENT_QUESTS {
            let chain = world_core::quest_log::chain(log, id).unwrap();
            for step in &chain.steps {
                let Some(p) = world_core::quest_log::points()
                    .iter()
                    .find(|p| p.zone == step.zone && p.name == step.target)
                else {
                    continue;
                };
                if !seen.insert(p.id) {
                    continue;
                }
                let dat = std::fs::read(formats::ftable::FileTables::path_for(
                    root,
                    &tables
                        .resolve(formats::ftable::zone_slot(u32::from(p.zone)))
                        .unwrap(),
                ))
                .unwrap();
                let mesh = crate::zone::terrain_mesh(&dat).unwrap();
                let scene = world_core::landscapes::VERIFIED
                    .iter()
                    .find(|l| l.area == p.zone)
                    .unwrap()
                    .scene;
                let world = world_core::collision::CollisionWorld::new(
                    mesh.indices
                        .as_chunks::<3>()
                        .0
                        .iter()
                        .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
                )
                .for_scene(scene);
                let at = glam::Vec3::new(p.at[0], -p.at[1], p.at[2]);
                let g = world.ground(glam::Vec2::new(at.x, at.z), at.y + 2.);
                if !g.is_some_and(|g| (-2.0..=3.0).contains(&(at.y - g.height))) {
                    failures.push(format!(
                        "{} {:#010x} at {at}: {:?}",
                        p.name,
                        p.id,
                        g.map(|g| g.height)
                    ));
                }
            }
        }
        assert!(failures.is_empty(), "{failures:#?}");
        // The Iron Door, two rootprints, four roots, three spouts, the
        // Trunk and the Weathered Boat.
        assert_eq!(seen.len(), 12);
    }

    /// Every event a client-only quest's step plays at a resident or point
    /// is joined by that actor's block of the zone's owned event file (so
    /// the viewer plays it), and an arrival's event is in the zone's file;
    /// Awaheen's offer (`world_core::coin_exchange`) is joined by his
    /// block. Returns early without FFXI_DATA_DIR.
    #[test]
    fn client_quest_events_are_in_their_owned_blocks() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let script = |file: u16| {
            formats::event::script::ScriptFile::parse(
                &std::fs::read(formats::ftable::FileTables::path_for(
                    root,
                    &tables
                        .resolve(formats::event::script_file_id(u32::from(file)) as usize)
                        .unwrap(),
                ))
                .unwrap(),
            )
            .unwrap()
        };
        let actor_of = |zone: u16, name: &str| {
            world_core::lsb_npcs::rows()
                .iter()
                .find(|r| r.zone == zone && r.name == name)
                .map(|r| r.id)
                .or_else(|| {
                    world_core::quest_log::points()
                        .iter()
                        .find(|p| p.zone == zone && p.name == name)
                        .map(|p| p.id)
                })
                .unwrap()
        };
        let mut checked = 0;
        for (log, id) in CLIENT_QUESTS {
            let chain = world_core::quest_log::chain(log, id).unwrap();
            for step in &chain.steps {
                let Some(event) = step.event else {
                    continue;
                };
                let file = script(step.zone);
                if step.arrive {
                    assert!(
                        file.joining(event).next().is_some(),
                        "{} {event}",
                        step.zone
                    );
                } else {
                    let actor = actor_of(step.zone, &step.target);
                    assert!(
                        file.joining(event).any(|(_, b)| b.actor == actor),
                        "{}: {} {event}",
                        chain.name,
                        step.target
                    );
                }
                checked += 1;
            }
        }
        assert_eq!(checked, 35);
        for ex in world_core::coin_exchange::table() {
            let actor = actor_of(ex.zone, &ex.npc);
            assert!(script(ex.zone)
                .joining(ex.event)
                .any(|(_, b)| b.actor == actor));
        }
    }

    /// Unlocking a Myth's events (Lower Jeuno, `quest-chains.tsv`'s 20
    /// quests: Zalsuhm's 10086 and 10088, the answers 10091-10093 and the
    /// waiting 10087) and his default 10085 are each joined by Zalsuhm's
    /// block of the owned event file, so the viewer plays them. Returns
    /// early without FFXI_DATA_DIR.
    #[test]
    fn unlocking_a_myth_events_are_in_zalsuhms_owned_block() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        const LOWER_JEUNO: u16 = 245;
        let file = formats::event::script::ScriptFile::parse(
            &std::fs::read(formats::ftable::FileTables::path_for(
                root,
                &tables
                    .resolve(formats::event::script_file_id(u32::from(LOWER_JEUNO)) as usize)
                    .unwrap(),
            ))
            .unwrap(),
        )
        .unwrap();
        let zalsuhm = world_core::lsb_npcs::rows()
            .iter()
            .find(|r| r.zone == LOWER_JEUNO && r.name == "Zalsuhm")
            .unwrap()
            .id;
        let mut events = std::collections::BTreeSet::from([10085u16]);
        for row in world_core::weapon_points::rows() {
            let chain = world_core::quest_log::chain(3, row.quest).unwrap();
            for step in &chain.steps {
                assert_eq!((step.zone, step.target.as_str()), (LOWER_JEUNO, "Zalsuhm"));
                events.extend(step.event);
                if let Some(m) = step.myth {
                    events.extend(m.short);
                    events.insert(m.waiting);
                }
            }
        }
        assert_eq!(
            events.iter().copied().collect::<Vec<_>>(),
            [10085, 10086, 10087, 10088, 10091, 10092, 10093]
        );
        for event in events {
            assert!(
                file.joining(event).any(|(_, b)| b.actor == zalsuhm),
                "Zalsuhm {event}"
            );
        }
    }

    /// Every zone with training regimes (`world_core::regimes`) has a book
    /// that stands on its owned collision (the terrain mesh under the
    /// scene's rule) where the warp-site rule places it, so its pages can be
    /// read. Returns early without FFXI_DATA_DIR.
    #[test]
    fn regime_books_stand_on_owned_floor() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let zones: std::collections::BTreeSet<u16> = world_core::regimes::books()
            .iter()
            .map(|b| b.zone)
            .collect();
        let mut missing = Vec::new();
        let mut standing = 0;
        for zone in zones {
            let dat = std::fs::read(formats::ftable::FileTables::path_for(
                root,
                &tables
                    .resolve(formats::ftable::zone_slot(u32::from(zone)))
                    .unwrap(),
            ))
            .unwrap();
            let mesh = crate::zone::terrain_mesh(&dat).unwrap();
            let mut world = world_core::collision::CollisionWorld::new(
                mesh.indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
            );
            if let Some(l) = world_core::landscapes::VERIFIED
                .iter()
                .find(|l| l.area == zone)
            {
                world = world.for_scene(l.scene);
            }
            let stands = world_core::regimes::books()
                .iter()
                .filter(|b| b.zone == zone)
                .filter(|b| {
                    let site = world_core::warp_network::site_for(zone, b.id).unwrap();
                    world_core::warp_network::site_floor(&world, site.at).is_some()
                })
                .count();
            standing += stands;
            if stands == 0 {
                missing.push(zone);
            }
        }
        assert!(missing.is_empty(), "{missing:?}");
        assert!(standing > 0);
    }

    /// A Crystalline Prophecy (`world_core::acp`): each ???, Seed Afterglow
    /// and the Burning Circle is the unique owned row of its id under its
    /// name, and each marker stands on its zone's owned collision (the
    /// terrain mesh, under the scene's rule) as the authority places it
    /// (within 2 m of its spot); each field's Goblin and each Seed monster
    /// is the owned row of its id under its name, the Seed monsters on the
    /// floor at their spots. Returns early without FFXI_DATA_DIR.
    #[test]
    fn crystalline_prophecy_markers_are_owned_rows_on_owned_floor() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        use world_core::acp;
        let root = std::path::Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let read = |slot: usize| {
            std::fs::read(formats::ftable::FileTables::path_for(
                root,
                &tables.resolve(slot).unwrap(),
            ))
            .unwrap()
        };
        // (zone, id, owned name, spot when it stands on the floor).
        let mut rows: Vec<(u16, u32, String, Option<[f32; 3]>)> = vec![
            (
                acp::QUFIM_ISLAND,
                acp::QUFIM_QM,
                "???".into(),
                Some(acp::QUFIM_QM_AT),
            ),
            // The area plan places the Burning Circle.
            (
                acp::QUBIA_ARENA,
                acp::BURNING_CIRCLE,
                "Burning Circle".into(),
                None,
            ),
        ];
        for f in acp::FIELDS {
            rows.push((f.zone, f.qm, "???".into(), Some(f.qm_at)));
            let s = world_core::quest_spawns::spawn(f.monster).unwrap();
            rows.push((f.zone, f.monster, s.name.clone(), None));
        }
        for (id, at) in acp::AFTERGLOWS {
            rows.push((acp::FEIYIN, id, "Seed Afterglow".into(), Some(at)));
        }
        // The fights' monsters stand on the floor at their spots.
        for id in acp::MANDRAGORAS.iter().chain(&acp::SEED_BEASTMEN) {
            let s = world_core::quest_spawns::spawn(*id).unwrap();
            rows.push((s.zone, *id, s.name.clone(), Some([s.at.x, -s.at.y, s.at.z])));
        }
        for (zone, id, name, at) in rows {
            let bytes = read(formats::entity_names::zone_slot(u32::from(zone)) as usize);
            let names = EntityNames::decode(&bytes).unwrap();
            let owned: Vec<_> = names.candidates(id).collect();
            assert_eq!(owned.len(), 1, "{id:#010x}");
            assert_eq!(owned[0].name_bytes, name.as_bytes(), "{id:#010x}");
            let Some(at) = at else {
                continue;
            };
            let dat = read(formats::ftable::zone_slot(u32::from(zone)));
            let mesh = crate::zone::terrain_mesh(&dat).unwrap();
            let mut world = world_core::collision::CollisionWorld::new(
                mesh.indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
            );
            if let Some(l) = world_core::landscapes::VERIFIED
                .iter()
                .find(|l| l.area == zone)
            {
                world = world.for_scene(l.scene);
            }
            let at = glam::Vec3::new(at[0], -at[1], at[2]);
            let g = world.ground(glam::Vec2::new(at.x, at.z), at.y + 2.);
            assert!(
                g.is_some_and(|g| (g.height - at.y).abs() <= 2.),
                "zone {zone} {name} {id:#010x}: {:?}",
                g.map(|g| g.height)
            );
        }
    }

    /// The Sky (`world_core::sky`): each ??? the engine places is the unique
    /// owned row of its id named "???" and stands on its zone's owned
    /// collision (within `sky::FLOOR_REACH` of its spot); each monster a ???
    /// calls is the owned row of its id under its quest spawn name, with
    /// floor as near its spot (the authority stands it at the nearest spot
    /// that bears it); Despot and its placeholders (field spawn revision
    /// 22) are their owned rows on the owned floor. Returns early without
    /// FFXI_DATA_DIR.
    #[test]
    fn sky_markers_and_called_monsters_are_owned_rows_on_owned_floor() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        use world_core::sky;
        let root = std::path::Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let read = |slot: usize| {
            std::fs::read(formats::ftable::FileTables::path_for(
                root,
                &tables.resolve(slot).unwrap(),
            ))
            .unwrap()
        };
        let mut checked = 0;
        for zone in [
            sky::RUAUN_GARDENS,
            sky::VELUGANNON_PALACE,
            sky::SHRINE_OF_RUAVITAU,
        ] {
            let bytes = read(formats::entity_names::zone_slot(u32::from(zone)) as usize);
            let names = EntityNames::decode(&bytes).unwrap();
            let dat = read(formats::ftable::zone_slot(u32::from(zone)));
            let mesh = crate::zone::terrain_mesh(&dat).unwrap();
            let mut world = world_core::collision::CollisionWorld::new(
                mesh.indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
            );
            if let Some(l) = world_core::landscapes::VERIFIED
                .iter()
                .find(|l| l.area == zone)
            {
                world = world.for_scene(l.scene);
            }
            // Field spawn revision 22 (Despot and its placeholders, written
            // by hand): each is the owned row of its id under its name and
            // stands exactly on the owned floor at LandSandBoat's point.
            for s in world_core::field_spawns::zone_spawns(zone).filter(|s| s.revision == 22) {
                let owned: Vec<_> = names.candidates(s.id).collect();
                assert_eq!(owned.len(), 1, "{:#010x}", s.id);
                assert_eq!(owned[0].name_bytes, s.name.as_bytes(), "{:#010x}", s.id);
                let g = world.ground(glam::Vec2::new(s.home.x, s.home.z), s.home.y + 0.5);
                assert!(
                    g.is_some_and(|g| (g.height - s.home.y).abs() < 0.01),
                    "{:#010x}: {:?}",
                    s.id,
                    g.map(|g| g.height)
                );
                checked += 1;
            }
            let mut rows: Vec<(u32, String, glam::Vec3)> = sky::markers(zone)
                .map(|(id, at)| (id, "???".to_owned(), glam::Vec3::new(at[0], -at[1], at[2])))
                .collect();
            for s in world_core::quest_spawns::zone_spawns(zone)
                .filter(|s| s.caller == world_core::quest_spawns::Caller::Sky)
            {
                rows.push((s.id, s.name.clone(), s.at));
            }
            for (id, name, at) in rows {
                let owned: Vec<_> = names.candidates(id).collect();
                assert_eq!(owned.len(), 1, "{id:#010x}");
                assert_eq!(owned[0].name_bytes, name.as_bytes(), "{id:#010x}");
                let g = world.ground(glam::Vec2::new(at.x, at.z), at.y + 2.);
                assert!(
                    g.is_some_and(|g| (g.height - at.y).abs() <= sky::FLOOR_REACH),
                    "zone {zone} {name} {id:#010x}: {:?}",
                    g.map(|g| g.height)
                );
                checked += 1;
            }
        }
        // Nine ???, eleven called monsters, Despot and his sixteen
        // placeholders.
        assert_eq!(checked, 37);
    }

    /// Monsters' pets (`world_core::monster_pets`): each pet a master calls
    /// (a quest monster, caller `pet`) is the unique owned row of its id
    /// under its quest spawn name, and so is its master (a field spawn, a
    /// quest monster or a Zilart battlefield opponent). Returns early
    /// without FFXI_DATA_DIR.
    #[test]
    fn called_pets_and_their_masters_are_owned_rows() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let read = |slot: usize| {
            std::fs::read(formats::ftable::FileTables::path_for(
                root,
                &tables.resolve(slot).unwrap(),
            ))
            .unwrap()
        };
        // A field or quest monster, or an opponent the engine stages itself
        // (`monster_pets::staged`: a battlefield opponent or field hostile).
        let name_of = |id: u32| -> (u16, String) {
            if let Some(s) = world_core::field_spawns::spawn(id) {
                return (s.zone, s.name.clone());
            }
            if let Some(s) = world_core::quest_spawns::spawn(id) {
                return (s.zone, s.name.clone());
            }
            let zone = ((id >> 12) & 0xfff) as u16;
            let h = world_core::zilart_zones::battlefield_foes(zone)
                .iter()
                .chain(world_core::zilart_zones::hostiles(zone))
                .chain(world_core::promathia_zones::arena_opponents(zone))
                .chain(world_core::promathia_zones::field_hostiles(zone))
                .chain(world_core::aht_urhgan_zones::field_hostiles(zone))
                .find(|h| h.id == id)
                .unwrap_or_else(|| panic!("{id:#010x}"));
            (zone, h.name.to_owned())
        };
        let mut checked = 0;
        let mut tables = std::collections::BTreeMap::new();
        for row in world_core::monster_pets::rows()
            .iter()
            .filter(|r| r.call.is_some())
        {
            let (zone, pet_name) = name_of(row.pet);
            let bytes = tables.entry(zone).or_insert_with(|| {
                read(formats::entity_names::zone_slot(u32::from(zone)) as usize)
            });
            let names = EntityNames::decode(bytes).unwrap();
            for (id, name) in [(row.pet, pet_name), (row.master, name_of(row.master).1)] {
                let owned: Vec<_> = names.candidates(id).collect();
                assert_eq!(owned.len(), 1, "{id:#010x}");
                assert_eq!(owned[0].name_bytes, name.as_bytes(), "{id:#010x}");
            }
            checked += 1;
        }
        // Two Ark Angels' pets, six Qn'xzomit, 64 Caretakers, four staged
        // opponents' pets, Head Wind's two, Kirin's four gods, Jailer of
        // Love's 24 wave rows and 9 follow-up rows (27 minions), Koo Buzu's
        // elemental and the 728 field masters' pets
        // (`scripts/field-pets.py`); and the Assault missions' 19
        // (`world_core::assault`'s pet rows).
        assert_eq!(checked, 72 + 4 + 2 + 4 + 33 + 1 + 728 + 19);
    }

    /// The Sea (`world_core::sea`): each ??? the engine places is the unique
    /// owned row of its id named "???" and stands on its zone's owned
    /// collision (within `sea::FLOOR_REACH` of its spot); each monster a ???
    /// calls is the owned row of its id under its quest spawn name, with
    /// floor at its spot. Returns early without FFXI_DATA_DIR.
    #[test]
    fn sea_markers_and_called_monsters_are_owned_rows_on_owned_floor() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        use world_core::sea;
        let root = std::path::Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let read = |slot: usize| {
            std::fs::read(formats::ftable::FileTables::path_for(
                root,
                &tables.resolve(slot).unwrap(),
            ))
            .unwrap()
        };
        let mut checked = 0;
        for zone in [sea::AL_TAIEU, sea::GRAND_PALACE, sea::GARDEN] {
            let bytes = read(formats::entity_names::zone_slot(u32::from(zone)) as usize);
            let names = EntityNames::decode(&bytes).unwrap();
            let dat = read(formats::ftable::zone_slot(u32::from(zone)));
            let mesh = crate::zone::terrain_mesh(&dat).unwrap();
            let mut world = world_core::collision::CollisionWorld::new(
                mesh.indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
            );
            if let Some(l) = world_core::landscapes::VERIFIED
                .iter()
                .find(|l| l.area == zone)
            {
                world = world.for_scene(l.scene);
            }
            let mut rows: Vec<(u32, String, glam::Vec3)> = sea::markers(zone)
                .map(|(id, at)| (id, "???".to_owned(), glam::Vec3::new(at[0], -at[1], at[2])))
                .collect();
            for s in world_core::quest_spawns::zone_spawns(zone)
                .filter(|s| s.caller == world_core::quest_spawns::Caller::Sea)
            {
                rows.push((s.id, s.name.clone(), s.at));
            }
            // The dragoon Ix'aern's four spots bear him too.
            if zone == sea::GARDEN {
                for [x, y, z] in sea::DRG_SPOTS {
                    let g = world.ground(glam::Vec2::new(x, z), -y + 2.);
                    assert!(
                        g.is_some_and(|g| (g.height + y).abs() <= sea::FLOOR_REACH),
                        "{x} {z}: {:?}",
                        g.map(|g| g.height)
                    );
                }
            }
            for (id, name, at) in rows {
                let owned: Vec<_> = names.candidates(id).collect();
                assert_eq!(owned.len(), 1, "{id:#010x}");
                assert_eq!(owned[0].name_bytes, name.as_bytes(), "{id:#010x}");
                let g = world.ground(glam::Vec2::new(at.x, at.z), at.y + 2.);
                assert!(
                    g.is_some_and(|g| (g.height - at.y).abs() <= sea::FLOOR_REACH),
                    "zone {zone} {name} {id:#010x}: {:?}",
                    g.map(|g| g.height)
                );
                checked += 1;
            }
        }
        // Eight ???, eighteen called monsters.
        assert_eq!(checked, 26);
    }

    /// Abyssea's notorious monsters (`world_core::abyssea_nms`): each ???
    /// the engine places is the unique owned row of its id named "???" and
    /// stands on its area's owned collision (within
    /// `abyssea_nms::FLOOR_REACH` of its spot); each monster a ??? calls is
    /// the owned row of its id under its quest spawn name, with floor at its
    /// spot (the first ??? that calls it). Returns early without
    /// FFXI_DATA_DIR.
    #[test]
    fn abyssea_pops_and_called_monsters_are_owned_rows_on_owned_floor() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        use world_core::abyssea_nms as nms;
        let root = std::path::Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let read = |slot: usize| {
            std::fs::read(formats::ftable::FileTables::path_for(
                root,
                &tables.resolve(slot).unwrap(),
            ))
            .unwrap()
        };
        let mut checked = 0;
        let mut wrong = Vec::new();
        for zone in nms::AREAS {
            let bytes = read(formats::entity_names::zone_slot(u32::from(zone)) as usize);
            let names = EntityNames::decode(&bytes).unwrap();
            let dat = read(formats::ftable::zone_slot(u32::from(zone)));
            let mesh = crate::zone::terrain_mesh(&dat).unwrap();
            let mut world = world_core::collision::CollisionWorld::new(
                mesh.indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
            );
            if let Some(l) = world_core::landscapes::VERIFIED
                .iter()
                .find(|l| l.area == zone)
            {
                world = world.for_scene(l.scene);
            }
            let mut rows: Vec<(u32, String, glam::Vec3)> = nms::pops()
                .iter()
                .filter(|p| p.zone == zone)
                .map(|p| (p.id, "???".to_owned(), p.spot()))
                .collect();
            for s in world_core::quest_spawns::zone_spawns(zone)
                .filter(|s| s.caller == world_core::quest_spawns::Caller::Abyssea)
            {
                rows.push((s.id, s.name.clone(), s.at));
            }
            for (id, name, at) in rows {
                let owned: Vec<_> = names.candidates(id).collect();
                if owned.len() != 1 || owned[0].name_bytes != name.as_bytes() {
                    wrong.push(format!(
                        "{id:#010x} {name}: {:?}",
                        owned
                            .iter()
                            .map(|o| String::from_utf8_lossy(o.name_bytes).into_owned())
                            .collect::<Vec<_>>()
                    ));
                }
                let g = world.ground(glam::Vec2::new(at.x, at.z), at.y + 2.);
                if !g.is_some_and(|g| (g.height - at.y).abs() <= nms::FLOOR_REACH) {
                    wrong.push(format!(
                        "zone {zone} {name} {id:#010x}: floor {:?}",
                        g.map(|g| g.height)
                    ));
                }
                checked += 1;
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
        // 132 ??? and 114 called monsters.
        assert_eq!(checked, 246);
    }

    /// The field areas' ??? (`world_core::field_pops`), the monsters they call
    /// and the Voidwalkers (`world_core::voidwalker`): each is the unique
    /// owned row of its id under its name, with floor at its spot.
    #[test]
    fn the_fields_called_monsters_and_their_qms_are_the_owned_rows_with_floor() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        use world_core::{field_pops as fp, voidwalker as vw};
        let root = std::path::Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let read = |slot: usize| {
            std::fs::read(formats::ftable::FileTables::path_for(
                root,
                &tables.resolve(slot).unwrap(),
            ))
            .unwrap()
        };
        let mut checked = 0;
        let mut wrong = Vec::new();
        let mut zones: Vec<u16> = fp::pops()
            .iter()
            .map(|p| p.zone)
            .chain(vw::walkers().iter().map(|w| w.zone))
            .collect();
        zones.sort_unstable();
        zones.dedup();
        for zone in zones {
            let bytes = read(formats::entity_names::zone_slot(u32::from(zone)) as usize);
            let names = EntityNames::decode(&bytes).unwrap();
            let dat = read(formats::ftable::zone_slot(u32::from(zone)));
            let mesh = crate::zone::terrain_mesh(&dat).unwrap();
            let mut world = world_core::collision::CollisionWorld::new(
                mesh.indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
            );
            if let Some(l) = world_core::landscapes::VERIFIED
                .iter()
                .find(|l| l.area == zone)
            {
                world = world.for_scene(l.scene);
            }
            let mut rows: Vec<(u32, String, glam::Vec3)> = fp::markers(zone)
                .into_iter()
                .map(|(id, at)| {
                    let owned = names.candidates(id).next();
                    let name = owned.map_or(String::new(), |o| {
                        String::from_utf8_lossy(o.name_bytes).into_owned()
                    });
                    // A few bear their own name instead of ???.
                    let known = [
                        "???",
                        "Dampsoil",
                        "Stale Draft",
                        "FallenEgg",
                        "Rabbit Footprint",
                        "Scrawled Writing",
                        "Moblin Showman",
                        "Chamnaet Spring",
                        "Cradle of Rebirth",
                    ];
                    let name = if known.contains(&name.as_str()) {
                        name
                    } else {
                        "???".into()
                    };
                    (id, name, at)
                })
                .collect();
            for s in world_core::quest_spawns::zone_spawns(zone).filter(|s| {
                matches!(
                    s.caller,
                    world_core::quest_spawns::Caller::Field
                        | world_core::quest_spawns::Caller::Voidwalker
                )
            }) {
                rows.push((s.id, s.name.clone(), s.at));
            }
            for (id, name, at) in rows {
                let owned: Vec<_> = names.candidates(id).collect();
                if owned.len() != 1 || owned[0].name_bytes != name.as_bytes() {
                    wrong.push(format!(
                        "{id:#010x} {name}: {:?}",
                        owned
                            .iter()
                            .map(|o| String::from_utf8_lossy(o.name_bytes).into_owned())
                            .collect::<Vec<_>>()
                    ));
                }
                let g = world.ground(glam::Vec2::new(at.x, at.z), at.y + 2.);
                // A mimic comes up where its coffer stands, not here.
                if name != "Mimic" && !g.is_some_and(|g| (g.height - at.y).abs() <= fp::FLOOR_REACH)
                {
                    wrong.push(format!(
                        "zone {zone} {name} {id:#010x}: floor {:?}",
                        g.map(|g| g.height)
                    ));
                }
                checked += 1;
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
        assert!(checked > 300, "{checked}");
    }

    /// Garrison's attackers, the Pirate's Chart's three, the charts' ??? and
    /// the Strange Apparatuses (`world_core::side_systems`): each is the
    /// unique owned row of its id under its name, with floor at its spot.
    #[test]
    fn the_side_systems_monsters_and_objects_are_owned_rows_on_owned_floor() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        use world_core::side_systems::{charts, garrison, strange_apparatus};
        let root = std::path::Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let read = |slot: usize| {
            std::fs::read(formats::ftable::FileTables::path_for(
                root,
                &tables.resolve(slot).unwrap(),
            ))
            .unwrap()
        };
        let mut rows: Vec<(u16, u32, String, glam::Vec3)> = garrison::spawns()
            .chain(charts::spawns())
            .map(|s| (s.zone, s.id, s.name, s.at))
            .collect();
        for s in charts::SPOTS {
            rows.push((
                s.0,
                s.1,
                "???".into(),
                glam::Vec3::new(s.2[0], -s.2[1], s.2[2]),
            ));
        }
        for s in &strange_apparatus::table().sites {
            rows.push((
                s.zone,
                s.id,
                "Strange Apparatus".into(),
                glam::Vec3::new(s.at[0], -s.at[1], s.at[2]),
            ));
        }
        let mut zones: Vec<u16> = rows.iter().map(|r| r.0).collect();
        zones.sort_unstable();
        zones.dedup();
        let mut wrong = Vec::new();
        for zone in zones {
            let bytes = read(formats::entity_names::zone_slot(u32::from(zone)) as usize);
            let names = EntityNames::decode(&bytes).unwrap();
            let dat = read(formats::ftable::zone_slot(u32::from(zone)));
            let mesh = crate::zone::terrain_mesh(&dat).unwrap();
            let scene = world_core::landscapes::VERIFIED
                .iter()
                .find(|l| l.area == zone)
                .unwrap()
                .scene;
            let world = world_core::collision::CollisionWorld::new(
                mesh.indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
            )
            .for_scene(scene);
            for (_, id, name, at) in rows.iter().filter(|r| r.0 == zone) {
                let owned: Vec<_> = names.candidates(*id).collect();
                if owned.len() != 1 || owned[0].name_bytes != name.as_bytes() {
                    wrong.push(format!("{zone} {id:#010x} {name}: not the owned row"));
                }
                let g = world.ground(glam::Vec2::new(at.x, at.z), at.y + 2.);
                if !g.is_some_and(|g| (g.height - at.y).abs() <= 2.5) {
                    wrong.push(format!(
                        "{zone} {id:#010x} {name}: floor {:?} for {}",
                        g.map(|g| g.height),
                        at.y
                    ));
                }
            }
        }
        assert_eq!(rows.len(), 16 * 9 + 3 + 2 + 8);
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// Dynamis's statues and called monsters (`world_core::dynamis_spawns`):
    /// each monster is the unique owned row of its id under its name, with
    /// floor at its spot that bears its body (the authority's search: rings
    /// to 6 m); each ??? is the unique owned row of its id named "???" with
    /// floor within 2.5 m of its spot. The area's actors stay within the
    /// bound with every field spawn and every called monster standing.
    /// Returns early without FFXI_DATA_DIR.
    #[test]
    fn dynamis_statues_qms_and_called_monsters_are_owned_rows_on_owned_floor() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        use world_core::dynamis_spawns as ds;
        let root = std::path::Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let read = |slot: usize| {
            std::fs::read(formats::ftable::FileTables::path_for(
                root,
                &tables.resolve(slot).unwrap(),
            ))
            .unwrap()
        };
        let mut checked = 0;
        let mut wrong = Vec::new();
        for zone in [185u16, 186, 187, 188, 134, 135, 39, 40, 41, 42] {
            let bytes = read(formats::entity_names::zone_slot(u32::from(zone)) as usize);
            let names = EntityNames::decode(&bytes).unwrap();
            let dat = read(formats::ftable::zone_slot(u32::from(zone)));
            let mesh = crate::zone::terrain_mesh(&dat).unwrap();
            let scene = world_core::landscapes::VERIFIED
                .iter()
                .find(|l| l.area == zone)
                .unwrap()
                .scene;
            let world = world_core::collision::CollisionWorld::new(
                mesh.indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
            )
            .for_scene(scene);
            // The body search of `Authority::summon_quest_spawns`: rings of
            // half a metre to 6 m, feet within 0.1 m, nothing through a
            // 0.4 m body 1.9 m tall.
            let bears = |home: glam::Vec3| {
                let r = 0.4;
                [
                    glam::Vec3::ZERO,
                    glam::Vec3::X * r,
                    glam::Vec3::NEG_X * r,
                    glam::Vec3::Z * r,
                    glam::Vec3::NEG_Z * r,
                ]
                .into_iter()
                .all(|o| {
                    let feet = home + o;
                    world
                        .ground(glam::Vec2::new(feet.x, feet.z), home.y + 0.1)
                        .is_some_and(|hit| (hit.height - home.y).abs() <= 0.1)
                }) && world
                    .swept_sphere_hit(
                        home + glam::Vec3::Y * (r + 0.11),
                        home + glam::Vec3::Y * (1.9 - r),
                        r,
                    )
                    .is_none()
            };
            let stands = |at: glam::Vec3| {
                let Some(g) = world.ground(glam::Vec2::new(at.x, at.z), at.y + 2.) else {
                    return false;
                };
                let at = glam::Vec3::new(at.x, g.height, at.z);
                (0..=12u8).any(|ring| {
                    let d = f32::from(ring) * 0.5;
                    let steps = if ring == 0 { 1 } else { 8 * u32::from(ring) };
                    (0..steps).any(|k| {
                        let a = std::f32::consts::TAU * k as f32 / steps as f32;
                        let p = at + glam::Vec3::new(a.cos() * d, 0., a.sin() * d);
                        world
                            .ground(glam::Vec2::new(p.x, p.z), p.y + 2.)
                            .is_some_and(|g| {
                                (g.height - p.y).abs() <= 2.
                                    && bears(glam::Vec3::new(p.x, g.height, p.z))
                            })
                    })
                })
            };
            let mut seen = Vec::new();
            for q in ds::qms().iter().filter(|q| q.zone == zone) {
                if seen.contains(&q.id) {
                    continue;
                }
                seen.push(q.id);
                let owned: Vec<_> = names.candidates(q.id).collect();
                if owned.len() != 1 || owned[0].name_bytes != b"???" {
                    wrong.push(format!("??? {:#010x}", q.id));
                }
                let at = q.spot();
                let g = world.ground(glam::Vec2::new(at.x, at.z), at.y + 2.);
                if !g.is_some_and(|g| (g.height - at.y).abs() <= 2.5) {
                    wrong.push(format!("zone {zone} ??? {:#010x}: no floor", q.id));
                }
                checked += 1;
            }
            for m in ds::mobs().iter().filter(|m| m.zone == zone) {
                let owned: Vec<_> = names.candidates(m.id).collect();
                if owned.len() != 1 || owned[0].name_bytes != m.name.as_bytes() {
                    wrong.push(format!(
                        "{:#010x} {}: {:?}",
                        m.id,
                        m.name,
                        owned
                            .iter()
                            .map(|o| String::from_utf8_lossy(o.name_bytes).into_owned())
                            .collect::<Vec<_>>()
                    ));
                }
                // A ??? monster stands beside its ???.
                let at = match m.role {
                    ds::Role::Qm | ds::Role::Lord => ds::qms()
                        .iter()
                        .find(|q| q.monsters.contains(&m.id))
                        .unwrap()
                        .spot(),
                    _ => m.spot(),
                };
                if !stands(at) {
                    let g10 = world.ground(glam::Vec2::new(at.x, at.z), at.y + 10.);
                    let g2 = world.ground(glam::Vec2::new(at.x, at.z), at.y + 2.);
                    wrong.push(format!(
                        "zone {zone} {} {:#010x}: no floor at {at:?} g2 {:?} g10 {:?}",
                        m.name,
                        m.id,
                        g2.map(|g| g.height),
                        g10.map(|g| g.height)
                    ));
                }
                checked += 1;
            }
            let all = world_core::field_spawns::zone_spawns(zone).count()
                + world_core::quest_spawns::zone_spawns(zone).count();
            assert!(all + 32 <= world_core::area::MAX_ACTORS, "{zone}: {all}");
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
        // 40 ??? and 529 monsters.
        assert_eq!(checked, 40 + 529);
    }

    /// Nyzul Isle Investigation (`world_core::nyzul`): every floor monster
    /// is the unique owned row of its id under its name; the Sorrowful
    /// Sage, the Alzadaal Runic Seal, the Runes of Transfer and the Runic
    /// Lamps are their owned rows; every layout arrival, monster spot, lamp
    /// spot and boss spot has owned floor within 3 m (the authority's
    /// placement); Nyzul Isle's actors stay
    /// within the bound with every floor monster called. Returns early
    /// without FFXI_DATA_DIR.
    #[test]
    fn nyzul_isle_monsters_and_objects_are_owned_rows_on_owned_floor() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        use world_core::nyzul as nz;
        let root = std::path::Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let read = |slot: usize| {
            std::fs::read(formats::ftable::FileTables::path_for(
                root,
                &tables.resolve(slot).unwrap(),
            ))
            .unwrap()
        };
        let t = nz::tables();
        let mut wrong = Vec::new();
        let named = |zone: u16, id: u32, name: &str, wrong: &mut Vec<String>| {
            let bytes = read(formats::entity_names::zone_slot(u32::from(zone)) as usize);
            let names = EntityNames::decode(&bytes).unwrap();
            let owned: Vec<_> = names.candidates(id).collect();
            if owned.len() != 1 || owned[0].name_bytes != name.as_bytes() {
                wrong.push(format!("{zone} {id:#010x} {name}"));
            }
        };
        named(50, t.sage, "Sorrowful Sage", &mut wrong);
        named(72, t.seal, "Runic Seal", &mut wrong);
        let zone = world_core::landscapes::NYZUL_ISLE;
        let bytes = read(formats::entity_names::zone_slot(u32::from(zone)) as usize);
        let names = EntityNames::decode(&bytes).unwrap();
        let mut rows = 0;
        let objects = [(t.start.0, "Rune of Transfer")]
            .into_iter()
            .chain(t.runes.iter().map(|r| (*r, "Rune of Transfer")))
            .chain(t.lamps.iter().map(|l| (*l, "Runic Lamp")))
            // The Vending Box and the Armoury Crates
            // (`world_core::temporary_items`).
            .chain([(
                world_core::temporary_items::tables().vending.0,
                "Vending Box",
            )])
            .chain(
                world_core::temporary_items::tables()
                    .crates
                    .iter()
                    .map(|c| (*c, "Armoury Crate")),
            );
        for (id, name) in t.mobs.iter().map(|m| (m.id, m.name)).chain(objects) {
            let owned: Vec<_> = names.candidates(id).collect();
            if owned.len() != 1 || owned[0].name_bytes != name.as_bytes() {
                wrong.push(format!("77 {id:#010x} {name}"));
            }
            rows += 1;
        }
        assert_eq!(rows, 349 + 8 + 5);
        let dat = read(formats::ftable::zone_slot(u32::from(zone)));
        let mesh = crate::zone::terrain_mesh(&dat).unwrap();
        let scene = world_core::landscapes::VERIFIED
            .iter()
            .find(|l| l.area == zone)
            .unwrap()
            .scene;
        let world = world_core::collision::CollisionWorld::new(
            mesh.indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
        )
        .for_scene(scene);
        let floor = |at: glam::Vec3| {
            world
                .ground(glam::Vec2::new(at.x, at.z), at.y + 3.)
                .is_some_and(|g| (g.height - at.y).abs() <= 3.)
        };
        let mut spots = 0;
        let mut check = |what: String, at: [f32; 3], wrong: &mut Vec<String>| {
            spots += 1;
            if !floor(nz::engine(at)) {
                let e = nz::engine(at);
                let near: Vec<_> = (0..8)
                    .filter_map(|k| {
                        let a = k as f32 * std::f32::consts::TAU / 8.;
                        let p = e + glam::Vec3::new(a.cos() * 3., 0., a.sin() * 3.);
                        world
                            .ground(glam::Vec2::new(p.x, p.z), e.y + 20.)
                            .map(|g| g.height)
                    })
                    .collect();
                wrong.push(format!("{what} {at:?}: no floor (round it: {near:?})"));
            }
        };
        for (n, l) in t.layouts.iter().enumerate() {
            check(format!("layout {n}"), *l, &mut wrong);
        }
        for (n, layout) in t.points.iter().enumerate() {
            for p in layout {
                check(format!("layout {} point", n + 1), *p, &mut wrong);
            }
        }
        for (n, layout) in t.lamp_spots.iter().enumerate() {
            for p in layout {
                check(format!("layout {} lamp", n + 1), *p, &mut wrong);
            }
        }
        check("boss rampart".into(), t.boss_spots.0, &mut wrong);
        check("boss".into(), t.boss_spots.1, &mut wrong);
        check("entry rune".into(), t.start.1, &mut wrong);
        check(
            "vending box".into(),
            world_core::temporary_items::tables().vending.1,
            &mut wrong,
        );
        let entry = t.entry.position;
        check("entry".into(), [entry.x, -entry.y, entry.z], &mut wrong);
        assert!(wrong.is_empty(), "{wrong:#?}");
        assert_eq!(spots, 18 + 792 + 109 + 5);
        let all = world_core::field_spawns::zone_spawns(zone).count()
            + world_core::quest_spawns::zone_spawns(zone).count();
        assert!(all + 32 <= world_core::area::MAX_ACTORS, "{zone}: {all}");
    }

    /// A Moogle Kupo d'Etat (`world_core::amk`): every speaker and marker is
    /// the unique owned row of its id under its name, and every marker
    /// stands on its zone's owned collision as the authority places it
    /// (within 2 m of its spot). Returns early without FFXI_DATA_DIR.
    #[test]
    fn moogle_kupo_detat_speakers_are_owned_rows_and_markers_on_owned_floor() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        use world_core::amk as a;
        let root = std::path::Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let read = |slot: usize| {
            std::fs::read(formats::ftable::FileTables::path_for(
                root,
                &tables.resolve(slot).unwrap(),
            ))
            .unwrap()
        };
        let mut rows: Vec<(u16, u32, &str, Option<glam::Vec3>)> = vec![
            (
                a::UPPER_JEUNO,
                a::INCONSPICUOUS_DOOR,
                "Inconspicuous Door",
                None,
            ),
            (a::WINDURST_WALLS, a::SHANTOTTO, "Shantotto", None),
            (
                a::OUTER_HORUTOTO_RUINS,
                a::PLANAR_QM,
                "???",
                Some(a::PLANAR_QM_AT),
            ),
            (
                a::SEA_SERPENT_GROTTO,
                a::SHADY_SCONCE,
                "Shady Sconce",
                Some(a::SHADY_SCONCE_AT),
            ),
            (
                a::SEA_SERPENT_GROTTO,
                a::WATERFALL_BASIN,
                "Waterfall Basin",
                Some(a::WATERFALL_BASIN_AT),
            ),
            (
                a::QUICKSAND_CAVES,
                a::GOBLIN_GEOLOGIST,
                "Goblin Geologist",
                Some(a::GOBLIN_GEOLOGIST_AT),
            ),
            (
                a::CHAMBER_OF_ORACLES,
                a::SHIMMERING_CIRCLES[0],
                "Shimmering Circle",
                None,
            ),
            (
                a::CHAMBER_OF_ORACLES,
                a::SHIMMERING_CIRCLES[1],
                "Shimmering Circle",
                Some(a::SHIMMERING_CIRCLE_AT),
            ),
        ];
        for (id, at) in a::MARKERS {
            rows.push((a::QUICKSAND_CAVES, id, "???", Some(at)));
        }
        let mut misses = Vec::new();
        for (zone, id, name, at) in rows {
            let bytes = read(formats::entity_names::zone_slot(u32::from(zone)) as usize);
            let names = EntityNames::decode(&bytes).unwrap();
            let owned: Vec<_> = names.candidates(id).collect();
            assert_eq!(owned.len(), 1, "{id:#010x}");
            assert_eq!(owned[0].name_bytes, name.as_bytes(), "{id:#010x}");
            let Some(at) = at else {
                continue;
            };
            let dat = read(formats::ftable::zone_slot(u32::from(zone)));
            let mesh = crate::zone::terrain_mesh(&dat).unwrap();
            let mut world = world_core::collision::CollisionWorld::new(
                mesh.indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
            );
            if let Some(l) = world_core::landscapes::VERIFIED
                .iter()
                .find(|l| l.area == zone)
            {
                world = world.for_scene(l.scene);
            }
            let g = world.ground(glam::Vec2::new(at.x, at.z), at.y + 2.);
            if !g.is_some_and(|g| (g.height - at.y).abs() <= 2.) {
                misses.push((zone, id, g.map(|g| g.height)));
            }
        }
        assert!(
            misses.is_empty(),
            "markers off the owned floor: {misses:x?}"
        );
    }

    /// A Shantotto Ascension (`world_core::asa`): every speaker, marker and
    /// Cloister prime is the unique owned row of its id under its name, and
    /// every marker (Trodden Snow, the protocrystals) stands on its zone's
    /// owned collision as the authority places it (within 2 m of its spot).
    /// Returns early without FFXI_DATA_DIR.
    #[test]
    fn shantotto_ascension_speakers_are_owned_rows_and_markers_on_owned_floor() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        use world_core::asa as a;
        let root = std::path::Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let read = |slot: usize| {
            std::fs::read(formats::ftable::FileTables::path_for(
                root,
                &tables.resolve(slot).unwrap(),
            ))
            .unwrap()
        };
        let mut rows: Vec<(u16, u32, &str, Option<glam::Vec3>)> = vec![
            (a::PORT_WINDURST, a::KUROIDO_MOIDO, "Kuroido-Moido", None),
            (a::SOUTHERN_SAN_DORIA, a::FAULPIE, "Faulpie", None),
            (a::BASTOK_MINES, a::ABD_AL_RAZIQ, "Abd-al-Raziq", None),
            (
                a::QUFIM_ISLAND,
                a::TRODDEN_SNOW,
                "Trodden Snow",
                Some(a::TRODDEN_SNOW_AT),
            ),
        ];
        for c in &a::CLOISTERS {
            rows.push((c.zone, c.protocrystal, c.protocrystal_name, Some(c.at)));
            rows.push((c.zone, c.prime, c.prime_name, None));
        }
        let mut misses = Vec::new();
        for (zone, id, name, at) in rows {
            let bytes = read(formats::entity_names::zone_slot(u32::from(zone)) as usize);
            let names = EntityNames::decode(&bytes).unwrap();
            let owned: Vec<_> = names.candidates(id).collect();
            assert_eq!(owned.len(), 1, "{id:#010x}");
            assert_eq!(owned[0].name_bytes, name.as_bytes(), "{id:#010x}");
            let Some(at) = at else {
                continue;
            };
            let dat = read(formats::ftable::zone_slot(u32::from(zone)));
            let mesh = crate::zone::terrain_mesh(&dat).unwrap();
            let mut world = world_core::collision::CollisionWorld::new(
                mesh.indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
            );
            if let Some(l) = world_core::landscapes::VERIFIED
                .iter()
                .find(|l| l.area == zone)
            {
                world = world.for_scene(l.scene);
            }
            let g = world.ground(glam::Vec2::new(at.x, at.z), at.y + 2.);
            if !g.is_some_and(|g| (g.height - at.y).abs() <= 2.) {
                misses.push((zone, id, g.map(|g| g.height)));
            }
        }
        assert!(
            misses.is_empty(),
            "markers off the owned floor: {misses:x?}"
        );
    }

    /// Rhapsodies of Vana'diel (`world_core::rov`): every speaker, marker
    /// and monster is the unique owned row of its id under its name, and
    /// every marker (the Oaken Door, the telepoints, the Confluence, the
    /// ???) and monster spot stands on its zone's owned collision as the
    /// authority places it (within 2 m of its spot). Returns early without
    /// FFXI_DATA_DIR.
    #[test]
    fn rhapsodies_speakers_are_owned_rows_and_markers_on_owned_floor() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        use world_core::rov as r;
        let root = std::path::Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let read = |slot: usize| {
            std::fs::read(formats::ftable::FileTables::path_for(
                root,
                &tables.resolve(slot).unwrap(),
            ))
            .unwrap()
        };
        let mut rows: Vec<(u16, u32, &str, Option<glam::Vec3>)> = vec![
            (r::SELBINA, r::NAILLINA, "Naillina", None),
            (r::SELBINA, r::ABELARD, "Abelard", None),
            (r::SELBINA, r::PACOMART, "Pacomart", None),
            (r::MHAURA, r::NUMI_ADALIGO, "Numi Adaligo", None),
            (r::MHAURA, r::EKOKOKO, "Ekokoko", None),
            (r::MHAURA, r::TONASAV, "Tonasav", None),
            (r::NORG, r::HEILLAL, "Heillal", None),
            (
                r::UPPER_JEUNO,
                r::MARBLE_BRIDGE_DOOR,
                "Door:\"Marble Bridge\"",
                None,
            ),
            (
                r::AHT_URHGAN_WHITEGATE,
                r::IMPERIAL_WHITEGATE,
                "Imperial Whitegate",
                None,
            ),
            (r::AHT_URHGAN_WHITEGATE, r::NADEEY, "Nadeey", None),
        ];
        for zone in r::zones() {
            for (id, name, at) in r::markers(zone) {
                rows.push((zone, id, name, Some(at)));
            }
        }
        for (id, name) in [
            (r::OPHIOTAURUS, "Ophiotaurus"),
            (r::SIREN, "Siren"),
            (r::CETUS, "Cetus"),
        ] {
            let s = world_core::quest_spawns::spawn(id).unwrap();
            rows.push((s.zone, id, name, Some(s.at)));
        }
        // The Walk of Echoes' Ornate Door and Grauberg [S]'s two ??? (2-17,
        // 2-18), and Cetus; Misareaux Coast's ??? and the Granite Door (2-20
        // to 2-25).
        assert_eq!(rows.len(), 10 + 1 + 3 + 1 + 1 + 1 + 6 + 3 + 3 + 2);
        let mut misses = Vec::new();
        for (zone, id, name, at) in rows {
            let bytes = read(formats::entity_names::zone_slot(u32::from(zone)) as usize);
            let names = EntityNames::decode(&bytes).unwrap();
            let owned: Vec<_> = names.candidates(id).collect();
            assert_eq!(owned.len(), 1, "{id:#010x}");
            assert_eq!(owned[0].name_bytes, name.as_bytes(), "{id:#010x}");
            let Some(at) = at else {
                continue;
            };
            let dat = read(formats::ftable::zone_slot(u32::from(zone)));
            let mesh = crate::zone::terrain_mesh(&dat).unwrap();
            let mut world = world_core::collision::CollisionWorld::new(
                mesh.indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
            );
            if let Some(l) = world_core::landscapes::VERIFIED
                .iter()
                .find(|l| l.area == zone)
            {
                world = world.for_scene(l.scene);
            }
            let g = world.ground(glam::Vec2::new(at.x, at.z), at.y + 2.);
            if !g.is_some_and(|g| (g.height - at.y).abs() <= 2.) {
                misses.push((zone, id, at, g.map(|g| g.height)));
            }
        }
        assert!(
            misses.is_empty(),
            "markers off the owned floor: {misses:x?}"
        );
    }

    /// Every harvesting, excavation, logging and mining point
    /// (`world_core::helm`) is the unique owned row of its id, under its
    /// kind's shown name, and each area places points on the zone's owned
    /// collision (the terrain mesh, under the scene's rule) at its spots.
    /// Returns early without FFXI_DATA_DIR.
    #[test]
    fn helm_points_are_owned_entity_rows_on_owned_floor() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let read = |slot: usize| {
            std::fs::read(formats::ftable::FileTables::path_for(
                root,
                &tables.resolve(slot).unwrap(),
            ))
            .unwrap()
        };
        let mut zones: Vec<u16> = world_core::helm::areas().iter().map(|a| a.zone).collect();
        zones.sort_unstable();
        zones.dedup();
        let (mut rows, mut placed) = (0, 0);
        let mut bare = Vec::new();
        for zone in zones {
            let bytes = read(formats::entity_names::zone_slot(u32::from(zone)) as usize);
            let names = EntityNames::decode(&bytes).unwrap();
            for a in world_core::helm::areas().iter().filter(|a| a.zone == zone) {
                for id in &a.points {
                    let owned: Vec<_> = names.candidates(*id).collect();
                    assert_eq!(owned.len(), 1, "{id:#010x}");
                    assert_eq!(owned[0].name_bytes, a.kind.shown().as_bytes(), "{id:#010x}");
                    rows += 1;
                }
            }
            let dat = read(formats::ftable::zone_slot(u32::from(zone)));
            let mesh = crate::zone::terrain_mesh(&dat).unwrap();
            let mut world = world_core::collision::CollisionWorld::new(
                mesh.indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
            );
            let scene = world_core::landscapes::VERIFIED
                .iter()
                .find(|l| l.area == zone)
                .unwrap()
                .scene;
            world = world.for_scene(scene);
            let field = world_core::helm::Field::new(zone, |s| world_core::helm::floor(&world, s));
            for a in world_core::helm::areas().iter().filter(|a| a.zone == zone) {
                let n = field.points().iter().filter(|p| p.kind == a.kind).count();
                if n == 0 {
                    bare.push((zone, a.kind));
                }
                placed += n;
            }
        }
        assert_eq!(rows, 197);
        // 184 of the 197 stand on the terrain mesh (the rest have fewer
        // standable spots than points).
        assert!(bare.is_empty(), "{bare:?}");
        assert!(placed >= 180, "{placed}");
    }

    /// Every orb battlefield monster (`world_core::bcnm`) is the unique
    /// owned row of its id under its name, its spot has floor on the arena's
    /// owned collision (the terrain mesh, under the scene's rule) and the
    /// fight's entrance actor is an owned row of the zone. Returns early
    /// without FFXI_DATA_DIR.
    #[test]
    fn orb_battlefield_monsters_are_owned_rows_on_owned_floor() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let read = |slot: usize| {
            std::fs::read(formats::ftable::FileTables::path_for(
                root,
                &tables.resolve(slot).unwrap(),
            ))
            .unwrap()
        };
        let mut checked = 0;
        let mut bad = Vec::new();
        for zone in world_core::bcnm::ARENAS {
            let bytes = read(formats::entity_names::zone_slot(u32::from(zone)) as usize);
            let names = EntityNames::decode(&bytes).unwrap();
            let dat = read(formats::ftable::zone_slot(u32::from(zone)));
            let mesh = crate::zone::terrain_mesh(&dat).unwrap();
            let scene = world_core::landscapes::VERIFIED
                .iter()
                .find(|l| l.area == zone)
                .unwrap()
                .scene;
            let world = world_core::collision::CollisionWorld::new(
                mesh.indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
            )
            .for_scene(scene);
            for f in world_core::bcnm::table().iter().filter(|f| f.zone == zone) {
                if names.candidates(f.circle).count() != 1 {
                    bad.push(format!("{} entrance", f.key));
                }
                for (m, at) in f.mobs.iter().zip(f.spots()) {
                    let owned: Vec<_> = names.candidates(m.id).collect();
                    if owned.len() != 1 || owned[0].name_bytes != m.name.as_bytes() {
                        bad.push(format!("{} {:#010x} name", f.key, m.id));
                    }
                    let g = world.ground(glam::Vec2::new(at.x, at.z), at.y + 2.);
                    if g.is_none_or(|g| (g.height - at.y).abs() >= 3.) {
                        bad.push(format!("{} {:#010x} floor", f.key, m.id));
                    }
                    checked += 1;
                }
                // The character's place in the arena (the authority's
                // search: 6 to 12 yalms from the monsters' middle, on its
                // floor) exists.
                let c = f.centre();
                let Some(g) = world.ground(glam::Vec2::new(c.x, c.z), c.y + 2.) else {
                    bad.push(format!("{} middle", f.key));
                    continue;
                };
                let centre = glam::Vec3::new(c.x, g.height, c.z);
                let placed = [8f32, 10., 6., 12.].into_iter().any(|r| {
                    (0..16).any(|b| {
                        let a = b as f32 * std::f32::consts::TAU / 16.;
                        let p = centre + glam::Vec3::new(a.cos(), 0., a.sin()) * r;
                        world
                            .ground(glam::Vec2::new(p.x, p.z), p.y + 0.6)
                            .is_some_and(|g| {
                                (g.height - p.y).abs() <= 0.6
                                    && world.can_stand(glam::Vec3::new(p.x, g.height, p.z), 0.3)
                            })
                    })
                });
                if !placed {
                    bad.push(format!("{} place", f.key));
                }
            }
            // The arena's crate, and its entrance where the engine puts one.
            for (z, id, [x, y, z_at]) in world_core::bcnm::CRATES {
                if z == zone
                    && world
                        .ground(glam::Vec2::new(x, z_at), -y + 2.)
                        .is_none_or(|g| (g.height + y).abs() > 3.)
                {
                    bad.push(format!("crate {id:#010x}"));
                }
            }
            for (z, id, _, [x, y, z_at]) in world_core::bcnm::ENTRANCES {
                if z == zone
                    && !world
                        .ground(glam::Vec2::new(x, z_at), y + 2.)
                        .is_some_and(|g| {
                            (g.height - y).abs() < 1.
                                && world.can_stand(glam::Vec3::new(x, g.height, z_at), 0.3)
                        })
                {
                    bad.push(format!("entrance {id:#010x}"));
                }
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
        assert_eq!(checked, 303);
    }

    /// Every Assault mission's monster (`world_core::assault`) is the unique
    /// owned row of its id under its name, with floor on its instance
    /// area's owned collision (under the scene's rule) within 3 m below or
    /// above its spot; every Runic Seal, armband giver and Rune of Release is an owned
    /// row; each mission's start and exit have floor under them. Returns
    /// early without FFXI_DATA_DIR.
    #[test]
    fn assault_monsters_and_markers_are_owned_rows_on_owned_floor() {
        use world_core::assault as asl;
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let read = |slot: usize| {
            std::fs::read(formats::ftable::FileTables::path_for(
                root,
                &tables.resolve(slot).unwrap(),
            ))
            .unwrap()
        };
        let world_of = |zone: u16| {
            let dat = read(formats::ftable::zone_slot(u32::from(zone)));
            let mesh = crate::zone::terrain_mesh(&dat).unwrap();
            let scene = world_core::landscapes::VERIFIED
                .iter()
                .find(|l| l.area == zone)
                .unwrap()
                .scene;
            world_core::collision::CollisionWorld::new(
                mesh.indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
            )
            .for_scene(scene)
        };
        let mut zones: Vec<u16> = asl::tables()
            .missions
            .iter()
            .flat_map(|m| [m.zone, m.exit.zone])
            .chain(asl::tables().staging.iter().map(|s| s.zone))
            .collect();
        zones.sort_unstable();
        zones.dedup();
        let (mut mobs, mut markers, mut helpers, mut companions) = (0, 0, 0, 0);
        let mut objects = 0;
        let mut failures = Vec::new();
        for zone in zones {
            let bytes = read(formats::entity_names::zone_slot(u32::from(zone)) as usize);
            let names = EntityNames::decode(&bytes).unwrap();
            let world = world_of(zone);
            let floor = |at: glam::Vec3, reach: f32| {
                world
                    .ground(glam::Vec2::new(at.x, at.z), at.y + 2.)
                    .is_some_and(|g| (g.height - at.y).abs() <= reach)
            };
            for (id, name, at) in asl::markers(zone) {
                let owned: Vec<_> = names.candidates(id).collect();
                assert_eq!(owned.len(), 1, "{id:#010x}");
                assert_eq!(owned[0].name_bytes, name.as_bytes(), "{id:#010x}");
                // The authority places a marker on the floor within 3 m
                // below its spot.
                if !floor(at, 3.) {
                    failures.push(format!("{name} {id:#010x} at {at}"));
                }
                markers += 1;
            }
            for m in asl::tables().missions.iter() {
                if m.start.zone == zone && !floor(m.start.position, 2.5) {
                    failures.push(format!("mission {} start", m.id));
                }
                if m.exit.zone == zone && !floor(m.exit.position, 2.5) {
                    failures.push(format!("mission {} exit", m.id));
                }
                if m.zone != zone {
                    continue;
                }
                // Each mission's own rune place (Requiem moves Periqia's).
                if !floor(m.rune_at, 3.) {
                    failures.push(format!("mission {} rune at {}", m.id, m.rune_at));
                }
                // A helper's mission's helper and points (Orichalcum
                // Survey's Mulwahah and Mining Points), on the floor within
                // 3 m as the authority stands them.
                let helper = m.helper.iter().map(|h| (h.id, h.name, h.at));
                let veins = m.veins.iter().map(|v| (v.id, "Mining Point", v.at));
                for (id, name, at) in helper.chain(veins) {
                    let owned: Vec<_> = names.candidates(id).collect();
                    assert_eq!(owned.len(), 1, "{id:#010x}");
                    assert_eq!(owned[0].name_bytes, name.as_bytes(), "{id:#010x}");
                    let at = glam::Vec3::new(at[0], -at[1], at[2]);
                    if !floor(at, 3.) {
                        failures.push(format!("mission {} {name} {id:#010x} at {at}", m.id));
                    }
                    helpers += 1;
                }
                // Its escort and NPC allies, owned rows on the floor within
                // 3 m as the authority stands them.
                let escort = m.escort.iter().map(|e| (e.id, e.name, e.at));
                let allies = m.allies.iter().map(|a| (a.id, a.name, a.at));
                for (id, name, at) in escort.chain(allies) {
                    let owned: Vec<_> = names.candidates(id).collect();
                    assert_eq!(owned.len(), 1, "{id:#010x}");
                    assert_eq!(owned[0].name_bytes, name.as_bytes(), "{id:#010x}");
                    let at = glam::Vec3::new(at[0], -at[1], at[2]);
                    if !floor(at, 3.) {
                        failures.push(format!("mission {} {name} {id:#010x} at {at}", m.id));
                    }
                    companions += 1;
                }
                // Its gates and hatches, owned rows on the floor within 3 m
                // as the authority stands them; its warping monsters' posts
                // with floor there.
                let gates = m.gates.iter().map(|g| (g.id, g.name, g.at));
                let hatches = m.hatches.iter().map(|h| (h.id, h.name, h.at));
                let finds = m.finds.iter().map(|f| (f.id, f.name, f.at));
                for (id, name, at) in gates.chain(hatches).chain(finds) {
                    let owned: Vec<_> = names.candidates(id).collect();
                    assert_eq!(owned.len(), 1, "{id:#010x}");
                    assert_eq!(owned[0].name_bytes, name.as_bytes(), "{id:#010x}");
                    let at = glam::Vec3::new(at[0], -at[1], at[2]);
                    if !floor(at, 3.) {
                        failures.push(format!("mission {} {name} {id:#010x} at {at}", m.id));
                    }
                    objects += 1;
                }
                for p in &m.posts {
                    let at = glam::Vec3::new(p.at[0], -p.at[1], p.at[2]);
                    if !floor(at, 3.) {
                        failures.push(format!("mission {} post at {at}", m.id));
                    }
                    objects += 1;
                }
                for o in &m.mobs {
                    let owned: Vec<_> = names.candidates(o.id).collect();
                    assert_eq!(owned.len(), 1, "{:#010x}", o.id);
                    assert_eq!(owned[0].name_bytes, o.name.as_bytes(), "{:#010x}", o.id);
                    // A pet or form joins at its master's or former's row.
                    let j = asl::joins_at(m, o);
                    let at = glam::Vec3::new(j[0], -j[1], j[2]);
                    // The authority stands it on the floor under it; Lebros
                    // Cavern's Brittle Rocks are LandSandBoat's door spots, 2.7 m
                    // above their floor.
                    if !floor(at, 3.) {
                        failures.push(format!(
                            "mission {} {} {:#010x} at {at}: floor {:?}",
                            m.id,
                            o.name,
                            o.id,
                            world
                                .ground(glam::Vec2::new(at.x, at.z), at.y + 8.)
                                .map(|g| g.height)
                        ));
                    }
                    mobs += 1;
                }
            }
        }
        assert!(failures.is_empty(), "{failures:?}");
        // Leujaoam Cleansing's 15 worms, Shanarha Grass Conservation's 20
        // Conies, Imperial Code's 26 and Bloody Rondo's Count Dracula; the
        // Azouph Isle seal and Nareema, Leujaoam's rune; Excavation Duty's
        // 22 and the Halvung seal, Waudeen and Lebros's rune; Preemptive
        // Strike's 20 and the Mamool Ja seal, Daswil and the Training
        // Grounds' rune; Lamia No.13's 4 and the Ilrusi seal, Meyaada and
        // Ilrusi Atoll's rune; Requiem's 18 and the Dvucca Isle seal,
        // Nahshib and Periqia's rune; Orichalcum Survey's eight Qiqirn
        // Miners, Mulwahah and nine Mining Points; Seagull Grounded's 17
        // and Excaliace; Red versus Blue's 18 and its nine allies; Troll
        // Fugitives' 15 and Wamoura Farm Raid's 17 (Lebros Cavern),
        // Extermination's 20 and Golden Salvage's eight fish and twelve
        // chests (Ilrusi Atoll), each at its own rune place; the eight
        // missions whose start the table's rule chooses: Sagelord
        // Elimination's 15, Marids in the Mist's 23, The Susanoo Shuffle's
        // Orochi, Better Than One's Black Shuck, Shooting Down the Baron's 6,
        // Stop the Bloodshed's 38, The Price is Right's King Goldemar and
        // Bellerophon's Bliss's 2; then the fight rules' and pets'
        // monsters: Wamoura Farm Raid's four Wamoura, Sagelord
        // Elimination's five lizards, Better Than One's six Nocuous
        // Infernos and The Price is Right's five weapons; and Imperial Agent
        // Rescue's 14 (eleven Warders, three lizards), with its three gates
        // and three hatches, and Sagelord Molaal Ja's three posts and the
        // Black Baron's four; Saving Private Ryaaf's 23 and its three
        // captives, and Building Bridges' four switches; Supplies
        // Recovery's ten Imps and its two Immortals; Siegemaster
        // Assassination's eight Old Trolls, The Double Agent's nine Puks and
        // its 26 Qiqirn Spies, Operation: Snake Eyes' 12 (placed by the
        // table's rule), Defuse the Threat's seven Qiqirn Miners and 15
        // Qiqirn Mines, Wake the Puppet's six Maymun, Azure Experiments'
        // ten Lamiae, Evade and Escape's three Dahaks and three switches
        // (placed likewise); Deserter's 21 (LandSandBoat's rows); Egg
        // Conservation's six Qiqirn Egglers, Blitzkrieg's 26 and Operation:
        // Black Pearl's 20, Demolition Duty's eight Imps and five wrecks,
        // Searat Salvation's five Qiqirn Divers (placed by the rule); the
        // find missions Counting Sheep to Desperately Seeking Cephalopods:
        // 70 monsters (Lebros Supplies' Erucas and the Qiqirn Pecheurs at
        // LandSandBoat's rows, the rest placed) and 67 finds; Escort
        // Professor Chanoix's 16 (placed) and the professor; Azure
        // Ailments' 62 (placed) and Garjham.
        assert_eq!(
            (mobs, markers, helpers, companions, objects),
            (
                62 + 8
                    + 22
                    + 20
                    + 4
                    + 18
                    + 17
                    + 18
                    + 15
                    + 17
                    + 20
                    + 20
                    + 87
                    + 4
                    + 5
                    + 6
                    + 5
                    + 14
                    + 23
                    + 10
                    + 8
                    + 9
                    + 12
                    + 7
                    + 10
                    + 3
                    + 21
                    + 6
                    + 26
                    + 20
                    + 8
                    + 70
                    + 16
                    + 62,
                3 + 3 + 3 + 3 + 3,
                10,
                1 + 9 + 2 + 1,
                3 + 3 + 3 + 4 + 3 + 4 + 26 + 15 + 6 + 3 + 5 + 5 + 67 + 1
            )
        );
    }

    /// Every Assault escort (`world_core::assault`'s `escort` rows) walks
    /// each of its drawn routes to the goal on its instance area's owned
    /// collision, followed 6 m behind, with the engine's own step rule
    /// (`world_core::escort`); left alone, it runs down its escape to the
    /// end; each message it says is a line of the zone's owned message
    /// file. Returns early without FFXI_DATA_DIR.
    #[test]
    fn assault_escorts_walk_their_routes_on_owned_floor() {
        use world_core::assault as asl;
        use world_core::escort as esc;
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let read = |slot: usize| {
            std::fs::read(formats::ftable::FileTables::path_for(
                root,
                &tables.resolve(slot).unwrap(),
            ))
            .unwrap()
        };
        let mut walked = 0;
        for m in asl::tables().missions.iter() {
            let Some(e) = m.escort.as_ref() else {
                continue;
            };
            let dat = read(formats::ftable::zone_slot(u32::from(m.zone)));
            let mesh = crate::zone::terrain_mesh(&dat).unwrap();
            let scene = world_core::landscapes::VERIFIED
                .iter()
                .find(|l| l.area == m.zone)
                .unwrap()
                .scene;
            let world = world_core::collision::CollisionWorld::new(
                mesh.indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
            )
            .for_scene(scene);
            let floor = |at: glam::Vec3| {
                world
                    .ground(glam::Vec2::new(at.x, at.z), at.y + esc::STEP_HEIGHT)
                    .map(|g| g.height)
            };
            let spot = e.spot();
            let start = world
                .ground(glam::Vec2::new(spot.x, spot.z), spot.y + 3.)
                .map(|g| glam::Vec3::new(spot.x, g.height, spot.z))
                .unwrap();
            // Every drawn route (each seed draws its legs).
            let mut routes = Vec::new();
            for seed in 0..64u64 {
                let r = e.route(seed).unwrap();
                if !routes.contains(&r.line) {
                    routes.push(r.line.clone());
                    let mut w = esc::Walker::new(e.id, start, 100, e.react, e.speed, seed);
                    let mut arrived = false;
                    for _ in 0..30 * 60 * 60 {
                        let behind = glam::Vec3::new(w.heading.sin(), 0., w.heading.cos()) * -6.;
                        let events = w.tick(&r, w.position + behind, false, &floor);
                        if events.contains(&esc::Event::Arrived) {
                            arrived = true;
                            break;
                        }
                    }
                    let goal = *r.line.last().unwrap();
                    assert!(
                        arrived,
                        "mission {} seed {seed}: stopped at {} ({:?}), goal {goal}",
                        m.id, w.position, w.phase
                    );
                    walked += 1;
                }
            }
            // Left alone after 20 s of walking, it escapes.
            let r = e.route(0).unwrap();
            let mut w = esc::Walker::new(e.id, start, 100, e.react, e.speed, 0);
            for _ in 0..20 * 60 {
                let behind = glam::Vec3::new(w.heading.sin(), 0., w.heading.cos()) * -6.;
                w.tick(&r, w.position + behind, false, &floor);
            }
            let away = w.position + glam::Vec3::new(500., 0., 500.);
            let mut escaped = false;
            for _ in 0..10 * 60 * 60 {
                if w.tick(&r, away, false, &floor)
                    .contains(&esc::Event::Escaped)
                {
                    escaped = true;
                    break;
                }
            }
            assert!(escaped, "mission {}: run stopped at {}", m.id, w.position);
            // Its lines are the zone's owned messages.
            let bytes = read(formats::event::message_file_id_english(u32::from(m.zone)) as usize);
            let file = formats::event::text::MessageFile::parse(&bytes).unwrap();
            for (_, message) in &e.says {
                let raw = file.get(*message as usize).unwrap();
                assert!(!raw.is_empty(), "{} {message}", e.name);
            }
        }
        // Seagull Grounded: two rooms of each of three pairs and two forks.
        assert_eq!(walked, 16);
    }

    /// The Assault missions whose start no source holds, by the rule of
    /// `content/lsb/assault.tsv`'s header (ENGINE-AUTHORED).
    const CHOSEN_STARTS: [u8; 27] = [
        10, 13, 15, 16, 17, 18, 20, 22, 24, 25, 26, 28, 29, 30, 33, 34, 35, 36, 37, 38, 39, 40, 44,
        45, 46, 49, 50,
    ];

    /// The rule that chooses an unscripted mission's start on the owned
    /// collision of `zone` (under the scene's rule), checked against the
    /// table: the mission's own `entrance` row if the floor walked from it
    /// (`world_core::navigation::Reach`: a 2 m grid, each step taken by the
    /// walking physics) reaches every target and every post a warping
    /// monster of the mission stands at; else the area's `entrance`
    /// nearest the targets' middle whose floor reaches them all; else,
    /// when none does, the cell of the floor walked from the first target
    /// whose walked distance is nearest 40 m (ties: least x, then z). The
    /// Rune of Release stands at the start. Every target and post is then
    /// reached from the start. Returns early without FFXI_DATA_DIR.
    fn unscripted_starts(zone: u16) {
        use glam::Vec3Swizzles;
        use world_core::assault as asl;
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let dat = std::fs::read(formats::ftable::FileTables::path_for(
            root,
            &tables
                .resolve(formats::ftable::zone_slot(u32::from(zone)))
                .unwrap(),
        ))
        .unwrap();
        let mesh = crate::zone::terrain_mesh(&dat).unwrap();
        let scene = world_core::landscapes::VERIFIED
            .iter()
            .find(|l| l.area == zone)
            .unwrap()
            .scene;
        let world = world_core::collision::CollisionWorld::new(
            mesh.indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
        )
        .for_scene(scene);
        let fills = crate::reach_fills::Fills::new(&world);
        let feet = |at: glam::Vec3, above: f32| {
            world
                .ground(glam::Vec2::new(at.x, at.z), at.y + above)
                .map(|g| glam::Vec3::new(at.x, g.height, at.z))
        };
        let mut checked = 0;
        for m in asl::tables()
            .missions
            .iter()
            .filter(|m| m.zone == zone && CHOSEN_STARTS.contains(&m.id))
        {
            // A find mission's targets are its finds, a disguise mission's
            // its look-alikes.
            let targets: Vec<glam::Vec3> = m
                .mobs
                .iter()
                .filter(|o| o.role.counts() || o.role == asl::Role::Disguised)
                .map(|o| o.at)
                .chain(m.finds.iter().map(|f| f.at))
                .map(|a| {
                    let at = glam::Vec3::new(a[0], -a[1], a[2]);
                    feet(at, 3.).unwrap()
                })
                .collect();
            let middle = targets.iter().sum::<glam::Vec3>() / targets.len() as f32;
            let mut entrances: Vec<_> = asl::tables()
                .entrances
                .iter()
                .filter(|e| e.zone == zone)
                .filter_map(|e| Some((e.mission, feet(e.at.position, 2.5)?)))
                .collect();
            entrances.sort_by(|a, b| {
                (a.0 != m.id)
                    .cmp(&(b.0 != m.id))
                    .then(a.1.distance(middle).total_cmp(&b.1.distance(middle)))
            });
            // A warping monster's posts are reached too (its fight rules
            // stand it there).
            let posts: Vec<glam::Vec3> = m
                .posts
                .iter()
                .map(|p| feet(glam::Vec3::new(p.at[0], -p.at[1], p.at[2]), 3.).unwrap())
                .collect();
            let need: Vec<glam::Vec3> = targets.iter().chain(&posts).copied().collect();
            let reaches = |from: glam::Vec3| {
                let r = fills.around(from, &[], &need, 3000., 400_000);
                need.iter().all(|t| r.distance_to(*t).is_some())
            };
            let chosen = entrances
                .iter()
                .map(|e| e.1)
                .find(|at| reaches(*at))
                .unwrap_or_else(|| {
                    let r = fills.around(targets[0], &[], &[], 60., 100_000);
                    r.cells()
                        .min_by(|a, b| {
                            (a.1 - 40.)
                                .abs()
                                .total_cmp(&(b.1 - 40.).abs())
                                .then(a.0.x.total_cmp(&b.0.x))
                                .then(a.0.z.total_cmp(&b.0.z))
                        })
                        .unwrap()
                        .0
                });
            let start = m.start.position;
            assert!(
                start.xz().distance(chosen.xz()) < 0.01 && (start.y - chosen.y).abs() < 2.5,
                "mission {} starts at {start}, the rule's {chosen}",
                m.id
            );
            assert!(m.rune_at.distance(start) < 0.01, "mission {} rune", m.id);
            assert!(reaches(feet(start, 2.5).unwrap()), "mission {}", m.id);
            checked += 1;
        }
        assert!(checked > 0);
    }

    /// Imperial Agent Rescue on the Training Grounds' owned collision
    /// (under the scene's rule, riser landing rule 2), its gates' doorways
    /// closed as in play (`assault::Gate::doorway`, on the floor under each
    /// gate as the authority stands it): the floor walked from its start
    /// (LandSandBoat's instance row) and from its rune comes within 7 m of
    /// every gate (3 m inside a gate-striking move's reach, so a Warder
    /// drawn there can strike it), and within 3.5 m of no pot hatch; with one gate
    /// broken (its doorway open), the walk from the start reaches the hatch
    /// behind it and no other. Returns early without FFXI_DATA_DIR.
    #[test]
    fn assault_imperial_agent_rescue_gates_open_the_way_to_the_hatches() {
        use glam::Vec3Swizzles;
        use world_core::assault as asl;
        use world_core::navigation::Reach;
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let m = asl::mission(11).unwrap();
        assert!(!m.held);
        let root = std::path::Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let dat = std::fs::read(formats::ftable::FileTables::path_for(
            root,
            &tables
                .resolve(formats::ftable::zone_slot(u32::from(m.zone)))
                .unwrap(),
        ))
        .unwrap();
        let mesh = crate::zone::terrain_mesh(&dat).unwrap();
        let scene = world_core::landscapes::VERIFIED
            .iter()
            .find(|l| l.area == m.zone)
            .unwrap()
            .scene;
        let world = world_core::collision::CollisionWorld::new(
            mesh.indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
        )
        .for_scene(scene);
        assert!(world.sloped_landings());
        let fills = crate::reach_fills::Fills::new(&world);
        let feet = |at: glam::Vec3| {
            world
                .ground(glam::Vec2::new(at.x, at.z), at.y + 2.5)
                .map(|g| glam::Vec3::new(at.x, g.height, at.z))
                .unwrap()
        };
        let engine = |a: [f32; 3]| glam::Vec3::new(a[0], -a[1], a[2]);
        let near = |r: &Reach, at: glam::Vec3, within: f32| {
            r.cells()
                .any(|(c, _)| c.xz().distance(at.xz()) <= within && (c.y - at.y).abs() <= 3.)
        };
        // Each gate's doorway, on the floor its object stands on (the
        // authority's: the floor within 3 m under 2 m above its place).
        let doorways: Vec<world_core::field_doors::Door> = m
            .gates
            .iter()
            .map(|g| {
                let at = engine(g.at);
                let floor = world
                    .ground(glam::Vec2::new(at.x, at.z), at.y + 2.)
                    .filter(|f| (f.height - at.y).abs() <= 3.)
                    .unwrap();
                g.doorway(glam::Vec3::new(at.x, floor.height, at.z))
            })
            .collect();
        let bodies = |open: Option<u32>| -> Vec<world_core::collision::BodyObstacle> {
            doorways
                .iter()
                .filter(|d| Some(d.id) != open)
                .flat_map(world_core::field_doors::Door::obstacles)
                .collect()
        };
        let gates: Vec<glam::Vec3> = m.gates.iter().map(|g| engine(g.at)).collect();
        let hatches: Vec<glam::Vec3> = m.hatches.iter().map(|h| engine(h.at)).collect();
        let start = feet(m.start.position);
        let standing = bodies(None);
        for from in [start, feet(m.rune_at)] {
            let r = fills.around(from, &standing, &[], 1500., 400_000);
            for g in &gates {
                assert!(near(&r, *g, asl::GATE_REACH - 3.), "from {from}: gate {g}");
            }
            for h in &hatches {
                assert!(!near(&r, *h, 3.5), "from {from}: hatch {h}");
            }
        }
        for gate in &m.gates {
            let r = fills.around(start, &bodies(Some(gate.id)), &[], 1500., 400_000);
            for (h, at) in m.hatches.iter().zip(&hatches) {
                assert_eq!(
                    near(&r, *at, 3.5),
                    h.gate == gate.id,
                    "gate {:#010x} broken: hatch {:#010x}",
                    gate.id,
                    h.id
                );
            }
        }
    }

    #[test]
    fn assault_leujaoam_sanctum_unscripted_starts_reach_their_targets() {
        unscripted_starts(world_core::landscapes::LEUJAOAM_SANCTUM);
    }

    #[test]
    fn assault_training_grounds_unscripted_starts_reach_their_targets() {
        unscripted_starts(world_core::landscapes::MAMOOL_JA_TRAINING_GROUNDS);
    }

    #[test]
    fn assault_lebros_cavern_unscripted_starts_reach_their_targets() {
        unscripted_starts(world_core::landscapes::LEBROS_CAVERN);
    }

    #[test]
    fn assault_periqia_unscripted_starts_reach_their_targets() {
        unscripted_starts(world_core::landscapes::PERIQIA);
    }

    #[test]
    fn assault_ilrusi_atoll_unscripted_starts_reach_their_targets() {
        unscripted_starts(world_core::landscapes::ILRUSI_ATOLL);
    }

    /// Every carried (not held) Assault mission of `zone`, on the zone's
    /// owned collision under the scene's rule: the character's reach from
    /// its start (`world_core::navigation::Reach::by_player`: 1 m cells,
    /// each step the straight walking-physics step or the player's body
    /// run, drops off ledges taken one way) comes within 3 m of every
    /// place the mission needs: each monster that stands as the run opens
    /// (targets, bosses, guards, ambushes and mimic chests; not the pets
    /// and forms, which join beside their master or former), each gate,
    /// hatch (with every gate broken; the gates' doorways are walked by
    /// `assault_imperial_agent_rescue_gates_open_the_way_to_the_hatches`),
    /// helper, mining point, escort, ally and warping monster's post, and
    /// the Rune of Release. Where the way to a place takes a drop, the
    /// floor from the last drop's landing also reaches the rune, so a drop
    /// never strands the character. Missions sharing a start share one
    /// fill, and places past the same drop share its landing's proof.
    /// Returns the missions checked; none without FFXI_DATA_DIR.
    fn assault_missions_reach_what_they_need(zone: u16) -> Vec<u8> {
        use world_core::assault as asl;
        use world_core::navigation::Reach;
        let Some(root) = owned_tests::reference() else {
            return Vec::new();
        };
        let root = std::path::Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let dat = std::fs::read(formats::ftable::FileTables::path_for(
            root,
            &tables
                .resolve(formats::ftable::zone_slot(u32::from(zone)))
                .unwrap(),
        ))
        .unwrap();
        let mesh = crate::zone::terrain_mesh(&dat).unwrap();
        let scene = world_core::landscapes::VERIFIED
            .iter()
            .find(|l| l.area == zone)
            .unwrap()
            .scene;
        let world = world_core::collision::CollisionWorld::new(
            mesh.indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
        )
        .for_scene(scene);
        // The floor under a place, as the authority stands it (within 3 m
        // below or above), else the place.
        let feet = |at: glam::Vec3| {
            world
                .ground(glam::Vec2::new(at.x, at.z), at.y + 3.)
                .filter(|g| (g.height - at.y).abs() <= 3.)
                .map_or(at, |g| glam::Vec3::new(at.x, g.height, at.z))
        };
        let engine = |a: [f32; 3]| feet(glam::Vec3::new(a[0], -a[1], a[2]));
        // A gate stands in a doorway, on the floor the authority stands it
        // on (within 3 m under 2 m above its row; not the lintel above).
        let doorway = |a: [f32; 3]| {
            let at = glam::Vec3::new(a[0], -a[1], a[2]);
            world
                .ground(glam::Vec2::new(at.x, at.z), at.y + 2.)
                .filter(|g| (g.height - at.y).abs() <= 3.)
                .map_or(at, |g| glam::Vec3::new(at.x, g.height, at.z))
        };
        let fills = crate::reach_fills::Fills::new(&world);
        let fill = |from: glam::Vec3, goals: &[glam::Vec3]| {
            fills.by_player(from, &[], goals, 1., (4000., 1_500_000))
        };
        // Each start's missions and what they need.
        // A mission, a place it needs (named) and where it stands.
        type Need = (u8, String, glam::Vec3);
        let mut starts: Vec<(glam::Vec3, Vec<Need>)> = Vec::new();
        let mut checked = Vec::new();
        for m in asl::tables()
            .missions
            .iter()
            .filter(|m| m.zone == zone && !m.held)
        {
            let mut need: Vec<(u8, String, glam::Vec3)> = Vec::new();
            for o in &m.mobs {
                if !matches!(o.role, asl::Role::Pet | asl::Role::Form) {
                    need.push((m.id, format!("{} {:#010x}", o.name, o.id), engine(o.at)));
                }
            }
            for g in &m.gates {
                need.push((m.id, format!("{} {:#010x}", g.name, g.id), doorway(g.at)));
            }
            let objects = m.hatches.iter().map(|h| (h.name, h.id, h.at));
            let objects = objects.chain(m.finds.iter().map(|f| (f.name, f.id, f.at)));
            let objects = objects.chain(m.helper.iter().map(|h| (h.name, h.id, h.at)));
            let objects = objects.chain(m.veins.iter().map(|v| ("Mining Point", v.id, v.at)));
            let objects = objects.chain(m.escort.iter().map(|e| (e.name, e.id, e.at)));
            let objects = objects.chain(m.allies.iter().map(|a| (a.name, a.id, a.at)));
            let objects = objects.chain(m.posts.iter().map(|p| ("post", p.mob, p.at)));
            let objects = objects.chain(m.goal.iter().map(|g| ("goal", 0, *g)));
            for (name, id, at) in objects {
                need.push((m.id, format!("{name} {id:#010x}"), engine(at)));
            }
            need.push((m.id, "Rune of Release".into(), feet(m.rune_at)));
            let start = feet(m.start.position);
            match starts.iter_mut().find(|s| s.0.distance(start) < 0.01) {
                Some(s) => s.1.extend(need),
                None => starts.push((start, need)),
            }
            checked.push(m.id);
        }
        let mut failures = Vec::new();
        // Each rune and the drops' landings whose missions end there.
        let mut back: Vec<(glam::Vec3, Vec<(u8, glam::Vec3)>)> = Vec::new();
        // Whether the character walks back from a landing to its start
        // (below), worked out once for each landing: many places lie past
        // the same drop.
        let mut walked_back: Vec<(glam::Vec3, glam::Vec3, bool)> = Vec::new();
        for (start, need) in &starts {
            let goals: Vec<glam::Vec3> = need.iter().map(|n| n.2).collect();
            let r = fill(*start, &goals);
            for (id, name, at) in need {
                if r.distance_to(*at).is_none() {
                    failures.push(format!("mission {id}: {name} at {at} from {start}"));
                } else if let Some(&(_, l)) = r.drops_to(*at).first() {
                    let rune = feet(asl::mission(*id).unwrap().rune_at);
                    // Back to the start, where the start reaches the rune
                    // without a drop: walked back along the start's floor,
                    // or the character's way toward the start (near).
                    if r.distance_to(rune).is_some() && r.drops_to(rune).is_empty() && {
                        match walked_back.iter().find(|w| (w.0, w.1) == (*start, l)) {
                            Some(w) => w.2,
                            None => {
                                let walks = r.walks_back(&world, l, &[])
                                    || fills
                                        .by_player_toward(l, *start, &[], 1., (400., 60_000))
                                        .distance_to(*start)
                                        .is_some();
                                walked_back.push((*start, l, walks));
                                walks
                            }
                        }
                    } {
                        continue;
                    }
                    let landing = (*id, l);
                    match back.iter_mut().find(|b| b.0.distance(rune) < 0.01) {
                        Some(b) if b.1.contains(&landing) => {}
                        Some(b) => b.1.push(landing),
                        None => back.push((rune, vec![landing])),
                    }
                }
            }
        }
        // From each landing, its mission's rune: walked back along the
        // floor walked from the rune (the 2 m walking-physics fill), or
        // walked on along the floor walked from the landing, or walked
        // back to a landing shown to reach it, else the character's reach
        // filled from the landing toward the rune.
        for (rune, landings) in &back {
            let goals: Vec<glam::Vec3> = landings.iter().map(|l| l.1).collect();
            let walked = fills.around(*rune, &[], &goals, 4000., 400_000);
            // The fills from landings already shown to reach the rune.
            let mut filled: Vec<Reach> = Vec::new();
            for (id, l) in landings {
                if walked.walks_back(&world, *l, &[]) {
                    continue;
                }
                if fills
                    .around(*l, &[], &[*rune], 4000., 400_000)
                    .walks_to(&world, *rune, &[])
                {
                    continue;
                }
                if filled.iter().any(|f| f.walks_back(&world, *l, &[])) {
                    continue;
                }
                // Half the cell where 1 m steps over the only way, such as
                // the narrow top of a rubble heap.
                let way = [1., 0.5].into_iter().find_map(|cell| {
                    let f = fills.by_player_toward(*l, *rune, &[], cell, (4000., 1_500_000));
                    f.distance_to(*rune).is_some().then_some(f)
                });
                if let Some(f) = way {
                    filled.push(f);
                    continue;
                }
                failures.push(format!(
                    "mission {id}: no way from the drop at {l} to the rune at {rune}"
                ));
            }
        }
        assert!(failures.is_empty(), "{failures:#?}");
        checked
    }

    /// Each instance area's carried missions, in table order.
    const LEUJAOAM_CARRIED: [u8; 10] = [1, 4, 8, 10, 2, 9, 6, 7, 5, 3];
    const TRAINING_GROUNDS_CARRIED: [u8; 10] = [12, 13, 18, 20, 11, 15, 17, 14, 16, 19];
    const LEBROS_CARRIED: [u8; 10] = [21, 23, 27, 30, 25, 24, 28, 29, 22, 26];
    const PERIQIA_CARRIED: [u8; 10] = [32, 31, 34, 36, 40, 33, 35, 38, 37, 39];
    const ILRUSI_CARRIED: [u8; 10] = [42, 43, 41, 50, 48, 44, 45, 46, 47, 49];

    #[test]
    fn assault_leujaoam_sanctum_missions_reach_what_they_need() {
        let checked =
            assault_missions_reach_what_they_need(world_core::landscapes::LEUJAOAM_SANCTUM);
        if owned_tests::reference().is_some() {
            assert_eq!(checked, LEUJAOAM_CARRIED);
        }
    }

    #[test]
    fn assault_training_grounds_missions_reach_what_they_need() {
        let checked = assault_missions_reach_what_they_need(
            world_core::landscapes::MAMOOL_JA_TRAINING_GROUNDS,
        );
        if owned_tests::reference().is_some() {
            assert_eq!(checked, TRAINING_GROUNDS_CARRIED);
        }
    }

    #[test]
    fn assault_lebros_cavern_missions_reach_what_they_need() {
        let checked = assault_missions_reach_what_they_need(world_core::landscapes::LEBROS_CAVERN);
        if owned_tests::reference().is_some() {
            assert_eq!(checked, LEBROS_CARRIED);
        }
    }

    #[test]
    fn assault_periqia_missions_reach_what_they_need() {
        let checked = assault_missions_reach_what_they_need(world_core::landscapes::PERIQIA);
        if owned_tests::reference().is_some() {
            assert_eq!(checked, PERIQIA_CARRIED);
        }
    }

    #[test]
    fn assault_ilrusi_atoll_missions_reach_what_they_need() {
        let checked = assault_missions_reach_what_they_need(world_core::landscapes::ILRUSI_ATOLL);
        if owned_tests::reference().is_some() {
            assert_eq!(checked, ILRUSI_CARRIED);
        }
    }

    /// Every Limbus sector monster (`world_core::limbus_sectors`) is the
    /// unique owned row of its id under its name and its spot has floor on
    /// the zone's owned collision (under the scene's rule, within 2.5 m, at
    /// the place or within 4 m of it as the authority sets it:
    /// `limbus_sectors::nudges`); every crate is an owned Armoury Crate row
    /// with floor under it the same way, and so is every spot a crate may be
    /// drawn to and every post a monster may be drawn to; every floor's
    /// arrival and both exits have a standable spot by the authority's
    /// search (the floor under the place, then the spot, else rings of 2 to
    /// 8 m: floor within 0.6 m, a 0.3 m body), and every gate's box has floor
    /// within its height band; every entry is its owned row. Returns early
    /// without FFXI_DATA_DIR.
    #[test]
    fn limbus_sectors_stand_on_owned_rows_and_floor() {
        use world_core::limbus_sectors as ls;
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let read = |slot: usize| {
            std::fs::read(formats::ftable::FileTables::path_for(
                root,
                &tables.resolve(slot).unwrap(),
            ))
            .unwrap()
        };
        let (mut mobs, mut crates, mut places) = (0, 0, 0);
        let mut failures = Vec::new();
        for s in ls::sectors() {
            let bytes = read(formats::entity_names::zone_slot(u32::from(s.zone)) as usize);
            let names = EntityNames::decode(&bytes).unwrap();
            let dat = read(formats::ftable::zone_slot(u32::from(s.zone)));
            let mesh = crate::zone::terrain_mesh(&dat).unwrap();
            let scene = world_core::landscapes::VERIFIED
                .iter()
                .find(|l| l.area == s.zone)
                .unwrap()
                .scene;
            let world = world_core::collision::CollisionWorld::new(
                mesh.indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
            )
            .for_scene(scene);
            let ground = |at: glam::Vec3, reach: f32| {
                world
                    .ground(glam::Vec2::new(at.x, at.z), at.y + 2.)
                    .filter(|g| (g.height - at.y).abs() <= reach)
            };
            // A monster's or crate's place, or the nearest floor within 4 m
            // (`limbus_sectors::nudges`, as the authority sets them).
            let placed = |at: glam::Vec3, reach: f32| {
                ls::nudges().any(|d| ground(at + glam::Vec3::new(d.x, 0., d.y), reach).is_some())
            };
            // A gate's box: floor within its height band.
            let gate_floor = |at: glam::Vec3| {
                world
                    .ground(glam::Vec2::new(at.x, at.z), at.y + ls::GATE_BAND)
                    .is_some_and(|g| (g.height - at.y).abs() <= ls::GATE_BAND)
            };
            let stands = |at: glam::Vec3| {
                // The authority sets the place on the floor under it.
                let Some(g) = world.ground(glam::Vec2::new(at.x, at.z), at.y + 2.) else {
                    return false;
                };
                let at = glam::Vec3::new(at.x, g.height, at.z);
                std::iter::once(glam::Vec3::ZERO)
                    .chain([2f32, 4., 6., 8.].into_iter().flat_map(|r| {
                        (0..16).map(move |b| {
                            let a = b as f32 * std::f32::consts::TAU / 16.;
                            glam::Vec3::new(a.cos(), 0., a.sin()) * r
                        })
                    }))
                    .any(|o| {
                        let p = at + o;
                        world
                            .ground(glam::Vec2::new(p.x, p.z), p.y + 0.6)
                            .is_some_and(|g| {
                                (g.height - p.y).abs() <= 0.6
                                    && world.can_stand(glam::Vec3::new(p.x, g.height, p.z), 0.3)
                            })
                    })
            };
            for m in &s.mobs {
                let owned: Vec<_> = names.candidates(m.id).collect();
                assert_eq!(owned.len(), 1, "{:#010x}", m.id);
                assert_eq!(owned[0].name_bytes, m.name.as_bytes(), "{:#010x}", m.id);
                if !placed(ls::engine(m.at), 2.5) {
                    failures.push(format!("{} monster {:#010x}", s.key, m.id));
                }
                mobs += 1;
            }
            for c in &s.crates {
                let owned: Vec<_> = names.candidates(c.id).collect();
                assert_eq!(owned.len(), 1, "{:#010x}", c.id);
                assert_eq!(owned[0].name_bytes, b"Armoury Crate", "{:#010x}", c.id);
                if !placed(ls::engine(c.at), 2.5) {
                    failures.push(format!("{} crate {:#010x}", s.key, c.id));
                }
                crates += 1;
            }
            for f in 1..=s.floors.len() as u8 {
                if !stands(s.arrival(f).unwrap()) {
                    failures.push(format!("{} floor {f} arrival", s.key));
                }
                if let Some((_, g)) = s.gate(f) {
                    if !gate_floor(g) {
                        failures.push(format!("{} floor {f} gate", s.key));
                    }
                }
                places += 1;
            }
            for (kind, at) in [("win", s.win), ("lose", s.lose)] {
                if !stands(ls::engine(at)) {
                    failures.push(format!("{} {kind} exit", s.key));
                }
                places += 1;
            }
            for (i, at) in s.spots.iter().enumerate() {
                if !placed(ls::engine(*at), 2.5) {
                    failures.push(format!("{} spot {i}", s.key));
                }
                places += 1;
            }
            // And every post a monster may be drawn to.
            for (i, at) in s.posts.iter().enumerate() {
                if !placed(ls::engine(*at), 2.5) {
                    failures.push(format!("{} post {i}", s.key));
                }
                places += 1;
            }
        }
        // Each entry is the owned row of its id under its name.
        for e in ls::entries() {
            let bytes = read(formats::entity_names::zone_slot(u32::from(e.zone)) as usize);
            let names = EntityNames::decode(&bytes).unwrap();
            let owned: Vec<_> = names.candidates(e.id).collect();
            assert_eq!(owned.len(), 1, "{:#010x}", e.id);
            assert_eq!(owned[0].name_bytes, e.name.as_bytes(), "{:#010x}", e.id);
        }
        assert!(failures.is_empty(), "{failures:#?}");
        // NW, SW, SE, NE, Central and CS Apollyon, Temenos's Northern,
        // Western and Eastern Towers and Central Temenos's 1st to 4th Floors
        // and Basement.
        assert_eq!((mobs, crates, places), (436, 154, 88));
    }

    #[test]
    fn lsb_rows_are_owned_entity_rows() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let mut by_zone: std::collections::BTreeMap<u16, Vec<&world_core::lsb_npcs::Row>> =
            Default::default();
        for r in world_core::lsb_npcs::rows() {
            by_zone.entry(r.zone).or_default().push(r);
        }
        let (mut checked, mut zones) = (0, 0);
        for (zone, rows) in by_zone {
            let Some(found) =
                tables.resolve(formats::entity_names::zone_slot(u32::from(zone)) as usize)
            else {
                continue;
            };
            let bytes = std::fs::read(formats::ftable::FileTables::path_for(root, &found)).unwrap();
            let Ok(names) = EntityNames::decode(&bytes) else {
                continue;
            };
            zones += 1;
            for r in rows {
                let owned: Vec<_> = names.candidates(r.id).collect();
                assert_eq!(owned.len(), 1, "{:#010x} {}", r.id, r.name);
                assert_eq!(owned[0].name_bytes, r.name.as_bytes(), "{:#010x}", r.id);
                checked += 1;
            }
        }
        assert!(
            zones >= 30 && checked > 3000,
            "{zones} zones, {checked} rows"
        );
        // re797: every maw of the table (today's and the [S] twins) is its
        // zone's owned "Cavernous Maw" row.
        for maw in world_core::shadowreign::maws() {
            let bytes = std::fs::read(formats::ftable::FileTables::path_for(
                root,
                &tables
                    .resolve(formats::entity_names::zone_slot(u32::from(maw.zone)) as usize)
                    .unwrap(),
            ))
            .unwrap();
            let names = EntityNames::decode(&bytes).unwrap();
            let owned: Vec<_> = names.candidates(maw.id).collect();
            assert_eq!(owned.len(), 1, "{:#010x}", maw.id);
            assert_eq!(owned[0].name_bytes, b"Cavernous Maw", "{:#010x}", maw.id);
        }
    }

    /// re752: every field spawn (`world_core::field_spawns`, LandSandBoat's
    /// and the spread) is the owned row of its id in its zone's entity-name
    /// table, under its name and source row, and its home is floor of the
    /// zone's owned collision (the terrain mesh of the zone's DAT, under the
    /// scene's own rule): ground within 0.3 m below the feet, where the
    /// motion rules let its body stand. Returns early without FFXI_DATA_DIR.
    #[test]
    fn field_spawns_are_owned_rows_on_owned_floor() {
        use glam::{Vec2, Vec3Swizzles};
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let read = |slot: usize| {
            std::fs::read(formats::ftable::FileTables::path_for(
                root,
                &tables.resolve(slot).unwrap(),
            ))
            .unwrap()
        };
        let spawns = world_core::field_spawns::table().unwrap();
        let mut zones: Vec<u16> = spawns.iter().map(|s| s.zone).collect();
        zones.dedup();
        let (mut checked, mut failures) = (0, Vec::new());
        for zone in zones {
            let bytes = read(formats::entity_names::zone_slot(u32::from(zone)) as usize);
            let names = EntityNames::decode(&bytes).unwrap();
            let dat = read(formats::ftable::zone_slot(u32::from(zone)));
            let mesh = crate::zone::terrain_mesh(&dat).unwrap();
            let mut world = world_core::collision::CollisionWorld::new(
                mesh.indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
            );
            if let Some(l) = world_core::landscapes::VERIFIED
                .iter()
                .find(|l| l.area == zone)
            {
                world = world.for_scene(l.scene);
            }
            for s in world_core::field_spawns::zone_spawns(zone) {
                let rows: Vec<_> = names.candidates(s.id).collect();
                assert_eq!(rows.len(), 1, "{:#010x} {}", s.id, s.name);
                assert_eq!(rows[0].name_bytes, s.name.as_bytes(), "{:#010x}", s.id);
                assert_eq!(rows[0].row as u32, s.source_row, "{:#010x}", s.id);
                let ground = world.ground(Vec2::new(s.home.x, s.home.z), s.home.y + 0.3);
                if !ground.is_some_and(|g| (g.height - s.home.y).abs() <= 0.3)
                    || !world_core::area_motion::stands(&world, s.radius, s.height, s.home)
                {
                    failures.push(format!(
                        "{zone} {:#010x} {} {:?}",
                        s.id,
                        s.name,
                        s.home.xz()
                    ));
                }
                checked += 1;
            }
        }
        assert!(
            failures.is_empty(),
            "{} of {checked}: {failures:?}",
            failures.len()
        );
        assert!(checked > 1000, "{checked}");
    }

    /// Every treasure chest and coffer (`world_core::treasure`) has a place
    /// of LandSandBoat's with floor on its zone's owned collision (the
    /// terrain mesh under the scene's rule), so its marker stands in the
    /// area. Returns early without FFXI_DATA_DIR.
    #[test]
    fn treasure_containers_stand_on_owned_floor() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let mut missing = Vec::new();
        for c in world_core::treasure::table() {
            let dat = std::fs::read(formats::ftable::FileTables::path_for(
                root,
                &tables
                    .resolve(formats::ftable::zone_slot(u32::from(c.zone)))
                    .unwrap(),
            ))
            .unwrap();
            let mesh = crate::zone::terrain_mesh(&dat).unwrap();
            let mut world = world_core::collision::CollisionWorld::new(
                mesh.indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
            );
            if let Some(l) = world_core::landscapes::VERIFIED
                .iter()
                .find(|l| l.area == c.zone)
            {
                world = world.for_scene(l.scene);
            }
            if c.stand(&world).is_none() {
                missing.push((c.zone, c.kind));
            }
        }
        assert!(missing.is_empty(), "{missing:?}");
    }

    /// re707/re710: every authored shop spot stands on the zone's owned
    /// collision (the terrain mesh the play files carry): floor within
    /// 0.3 m, a body fits there and has head room. Its authored customer spot
    /// is standable floor at the same level (0.3 m), within the authority's
    /// talk/buy range (2.5 m) and in its sight line (the collision segment
    /// 1 m over both feet, as `shop_range_blocker` tests it), the shopkeeper
    /// faces it (within 35 degrees), and it lies on the zone's walkable
    /// network (walked backwards from it over the faces and steps the player
    /// controller takes, normal.y >= 0.65, rises up to 0.5 m and drops up to
    /// 1 m, 2,000 cells (500 m² of floor) reach it, so it is
    /// not a closed pocket: the upstairs shops are reached by their stair
    /// ramps). In the zone's drawn mesh as the client draws it there (the
    /// placed models with the sub-area the client's box follow has loaded
    /// there, `zone::entered_sub_area`, `zone::drawn_mesh`; where the boxes do
    /// not decide it, both with no interior and with every interior loaded,
    /// re718), neither body stands inside
    /// a drawn shape, and a
    /// `counter` shopkeeper has a level drawn counter between itself and the
    /// customer (`town_vendors::across_counter`); an `open` one has nothing
    /// drawn in between. Returns early without FFXI_DATA_DIR.
    #[test]
    fn town_vendor_spots_stand_on_owned_collision_within_reach() {
        use glam::{Vec2, Vec3};
        use world_core::town_vendors as tv;
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let read = |slot: usize| {
            std::fs::read(formats::ftable::FileTables::path_for(
                root,
                &tables.resolve(slot).unwrap(),
            ))
            .unwrap()
        };
        let literal = std::fs::read(root.join("ROM/0/75.DAT")).unwrap();
        let calibration = std::fs::read(root.join("ROM/0/126.DAT")).unwrap();
        let mut zones: Vec<u16> = tv::vendors()
            .iter()
            .filter(|v| v.spot.is_some())
            .map(|v| v.zone)
            .collect();
        zones.sort_unstable();
        zones.dedup();
        let (mut checked, mut counters) = (0, 0);
        let mut failures: Vec<String> = Vec::new();
        macro_rules! check {
            ($cond:expr, $($fmt:tt)+) => {
                let held: bool = $cond;
                if !held {
                    failures.push(format!($($fmt)+));
                }
            };
        }
        for zone in zones {
            let bytes = read(formats::ftable::zone_slot(u32::from(zone)));
            let mesh = crate::zone::terrain_mesh(&bytes).unwrap();
            let world = world_core::collision::CollisionWorld::new(
                mesh.indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
            );
            // The drawn world as the client draws it at each shop (re718): the
            // zone's model with the sub-area the client's own box follow has
            // loaded there (`zone::entered_sub_area`). Where the boxes do not
            // decide it (open floor: the slot keeps whatever was entered
            // last), the shop must hold both with no interior and with every
            // interior loaded (every stand-in hidden). One world per set of
            // loaded areas.
            let boxes = formats::sub_area::zone_boxes(&bytes).unwrap();
            let mut areas: Vec<u16> = boxes.iter().map(|b| b.area).filter(|a| *a != 0).collect();
            areas.sort_unstable();
            areas.dedup();
            let loaded = |s: &tv::Spot| -> Vec<Vec<u16>> {
                let c = world
                    .ground(s.customer, s.position.y + 0.3)
                    .map_or(Vec3::new(s.customer.x, s.position.y, s.customer.y), |g| {
                        Vec3::new(s.customer.x, g.height, s.customer.y)
                    });
                match crate::zone::entered_sub_area(&boxes, &world, c, 20_000) {
                    Some(area) => vec![area.into_iter().collect()],
                    None => vec![Vec::new(), areas.clone()],
                }
            };
            let mut drawn_worlds = std::collections::HashMap::new();
            for set in tv::area_vendors(zone)
                .filter_map(|v| v.spot.as_ref().map(loaded))
                .flatten()
            {
                drawn_worlds.entry(set.clone()).or_insert_with(|| {
                    let files: Vec<(u16, Vec<u8>)> = set
                        .iter()
                        .map(|a| (*a, read(formats::event::sub_area_file(*a) as usize)))
                        .collect();
                    let subs: Vec<(u16, &[u8])> =
                        files.iter().map(|(a, f)| (*a, f.as_slice())).collect();
                    let mesh =
                        crate::zone::drawn_mesh(&bytes, &literal, &calibration, &subs).unwrap();
                    tv::drawn_world(
                        mesh.indices
                            .as_chunks::<3>()
                            .0
                            .iter()
                            .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
                    )
                });
            }
            let walk = |from: Vec3, limit: usize| -> usize {
                let key = |p: Vec2| ((p.x * 2.).round() as i32, (p.y * 2.).round() as i32);
                let mut seen = std::collections::HashSet::new();
                let start = Vec2::new((from.x * 2.).round() / 2., (from.z * 2.).round() / 2.);
                seen.insert(key(start));
                let mut todo = std::collections::VecDeque::from([(start, from.y)]);
                while let Some((p, h)) = todo.pop_front() {
                    if seen.len() >= limit {
                        break;
                    }
                    for n in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
                        let q = p + n * 0.5;
                        if seen.contains(&key(q)) {
                            continue;
                        }
                        // Walked backwards: from q the player reaches this
                        // cell by a rise of at most 0.5 m or a drop of at
                        // most 1 m.
                        let Some(g) = world.ground(q, h + 1.0) else {
                            continue;
                        };
                        if g.height < h - 0.5
                            || g.normal.y < 0.65
                            || !world.can_stand(Vec3::new(q.x, g.height, q.y), 0.3)
                        {
                            continue;
                        }
                        seen.insert(key(q));
                        todo.push_back((q, g.height));
                    }
                }
                seen.len()
            };
            for v in tv::area_vendors(zone) {
                let Some(spot) = v.spot else {
                    continue;
                };
                check!(
                    tv::spot_stands(&world, &spot),
                    "{} does not stand at {:?}",
                    v.name,
                    spot.position
                );
                // The feet on the collision floor (within 0.3 m of the
                // authored height, as `spot_stands` holds).
                let p = world
                    .ground(
                        Vec2::new(spot.position.x, spot.position.z),
                        spot.position.y + 0.3,
                    )
                    .map_or(spot.position, |g| {
                        Vec3::new(spot.position.x, g.height, spot.position.z)
                    });
                let Some(g) = world.ground(spot.customer, p.y + 0.3) else {
                    failures.push(format!("{}: no floor for the customer", v.name));
                    continue;
                };
                let c = Vec3::new(spot.customer.x, g.height, spot.customer.y);
                check!(
                    (c.y - p.y).abs() <= 0.3 && g.normal.y > 0.85 && world.can_stand(c, 0.3),
                    "{}: the customer cannot stand at {c:?}",
                    v.name
                );
                check!(c.distance(p) <= 2.5, "{}: customer out of range", v.name);
                check!(
                    world.segment_hit(p + Vec3::Y, c + Vec3::Y).is_none(),
                    "{}: customer out of sight",
                    v.name
                );
                let to = c - p;
                let facing = Vec2::new(spot.heading.sin(), spot.heading.cos());
                check!(
                    facing.dot(Vec2::new(to.x, to.z).normalize()) >= 35f32.to_radians().cos(),
                    "{} does not face the customer",
                    v.name
                );
                for set in loaded(&spot) {
                    let drawn = &drawn_worlds[&set];
                    check!(
                        tv::drawn_clear(drawn, p, 0.3) && tv::drawn_clear(drawn, c, 0.3),
                        "{}: a body stands inside a drawn shape (areas {set:?})",
                        v.name
                    );
                    if spot.behind_counter {
                        check!(
                            tv::across_counter(drawn, p, c),
                            "{}: no drawn counter before the customer (areas {set:?})",
                            v.name
                        );
                    } else {
                        let n = (to.length() / 0.1).ceil() as usize;
                        check!(
                            (1..n).all(|k| {
                                let q = p + to * (k as f32 / n as f32);
                                tv::drawn_rise(drawn, Vec3::new(q.x, p.y, q.z)).is_none()
                            }),
                            "{}: something drawn stands before the customer (areas {set:?})",
                            v.name
                        );
                    }
                }
                if spot.behind_counter {
                    counters += 1;
                }
                let reached = walk(c, 2000);
                check!(
                    reached >= 2000,
                    "{}: the customer spot {c:?} reaches only {reached} cells",
                    v.name
                );
                checked += 1;
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
        // re718: all 53 have a spot (Whitegate's three at their stalls), 52
        // behind a drawn counter (Croumangue keeps his owned pose).
        assert_eq!(
            checked,
            tv::vendors().iter().filter(|v| v.spot.is_some()).count()
        );
        assert!(
            checked >= 53 && counters >= 52,
            "{checked} spots, {counters} counters"
        );
    }
}

#[cfg(test)]
mod warp_network_owned_tests {
    //! re751: the teleport sites, arrivals, area names and menu text
    //! (`world_core::warp_network`) against the owned data. Each returns early
    //! without FFXI_DATA_DIR. The drawn-mesh clearance of every arrival is
    //! the `warp_survey check drawn` attestation (too slow for a test: it
    //! builds every zone's drawn mesh).
    use formats::entity_names::{AreaNames, EntityNames, AREA_NAME_SLOT};
    use world_core::warp_network as wn;

    fn owned() -> Option<(std::path::PathBuf, formats::ftable::FileTables)> {
        let root = std::path::PathBuf::from(owned_tests::reference()?);
        let tables = formats::ftable::FileTables::open(&root).unwrap();
        Some((root, tables))
    }
    fn read(root: &std::path::Path, tables: &formats::ftable::FileTables, slot: usize) -> Vec<u8> {
        std::fs::read(formats::ftable::FileTables::path_for(
            root,
            &tables.resolve(slot).unwrap(),
        ))
        .unwrap()
    }

    /// Every site of a carried area is the unique owned row of its id in its
    /// zone's entity-name table, under the same name.
    #[test]
    fn warp_sites_are_owned_entity_rows() {
        let Some((root, tables)) = owned() else {
            return;
        };
        let mut checked = 0;
        for s in wn::sites().iter().filter(|s| wn::carried(s.at.zone)) {
            let bytes = read(
                &root,
                &tables,
                formats::entity_names::zone_slot(u32::from(s.at.zone)) as usize,
            );
            let names = EntityNames::decode(&bytes).unwrap();
            let rows: Vec<_> = names.candidates(s.id).collect();
            assert_eq!(rows.len(), 1, "{} {:08x}", s.name, s.id);
            assert_eq!(rows[0].name_bytes, s.name.as_bytes(), "{:08x}", s.id);
            checked += 1;
        }
        assert!(checked >= 200, "{checked}");
    }

    /// Every site of a carried area has walkable floor under it on the
    /// zone's owned collision (within 1.5 m) and every arrival stands there
    /// (`warp_network::arrival`: floor within 0.3 m, a 0.3 m body, head room).
    #[test]
    fn warp_sites_and_arrivals_stand_on_owned_collision() {
        let Some((root, tables)) = owned() else {
            return;
        };
        let mut zones: Vec<u16> = wn::sites()
            .iter()
            .map(|s| s.at.zone)
            .chain(wn::destinations().iter().map(|d| d.arrival.zone))
            .filter(|z| wn::carried(*z))
            .collect();
        zones.sort_unstable();
        zones.dedup();
        let (mut sites, mut arrivals) = (0, 0);
        let mut failures = Vec::new();
        for zone in zones {
            let bytes = read(&root, &tables, formats::ftable::zone_slot(u32::from(zone)));
            let mesh = crate::zone::terrain_mesh(&bytes).unwrap();
            let world = world_core::collision::CollisionWorld::new(
                mesh.indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
            );
            for s in wn::sites().iter().filter(|s| s.at.zone == zone) {
                if wn::site_floor(&world, s.at).is_none() {
                    failures.push(format!("{zone} site {}", s.name));
                }
                sites += 1;
            }
            for d in wn::destinations().iter().filter(|d| d.arrival.zone == zone) {
                if wn::warp_arrival(&world, d).is_none() {
                    failures.push(format!(
                        "{zone} arrival {} (index {:#x})",
                        d.label, d.key.index
                    ));
                }
                arrivals += 1;
            }
        }
        assert!(failures.is_empty(), "{failures:#?}");
        assert!(sites >= 200 && arrivals >= 180, "{sites} {arrivals}");
    }

    /// re906: the Bastok route's undrawn quest markers stand on the zone's
    /// owned collision (as `authority::crystal_war_actions::markers` places
    /// them: floor within 2 m of the spot), or they would not be placed.
    #[test]
    fn the_bastok_route_markers_stand_on_owned_collision() {
        use world_core::crystal_war::{Actor, ROWS};
        let Some((root, tables)) = owned() else {
            return;
        };
        let mut failures = Vec::new();
        let mut checked = 0;
        for r in ROWS.iter().filter(|r| {
            matches!(
                r.actor,
                Actor::Sarcophagus
                    | Actor::RedAxe
                    | Actor::Monument
                    | Actor::StonehousedAdit
                    | Actor::SolitaryAnt
                    | Actor::VunkerlQuestMarker
                    | Actor::BeastmanEnsign
                    | Actor::Hoarfang
            )
        }) {
            let at = r.marker.unwrap();
            let bytes = read(
                &root,
                &tables,
                formats::ftable::zone_slot(u32::from(r.zone)),
            );
            let mesh = crate::zone::terrain_mesh(&bytes).unwrap();
            let world = world_core::collision::CollisionWorld::new(
                mesh.indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
            );
            let g = world.ground(glam::Vec2::new(at[0], at[2]), at[1] + 2.);
            if !g.is_some_and(|g| (g.height - at[1]).abs() <= 2.) {
                failures.push(format!(
                    "{} {:?} ground {:?}",
                    r.name,
                    at,
                    g.map(|g| g.height)
                ));
            }
            checked += 1;
        }
        assert_eq!(checked, 8);
        assert!(failures.is_empty(), "{failures:#?}");
    }

    /// The menu area names are the owned area-name table's.
    #[test]
    fn warp_area_names_are_owned() {
        let Some((root, tables)) = owned() else {
            return;
        };
        let bytes = read(&root, &tables, AREA_NAME_SLOT);
        let areas = AreaNames::decode(&bytes).unwrap();
        let mut n = 0;
        for d in wn::destinations() {
            let name = wn::area_name(d.arrival.zone).unwrap();
            assert_eq!(
                areas.get(d.arrival.zone),
                Some(name.as_bytes()),
                "{}",
                d.label
            );
            n += 1;
        }
        assert!(n >= 200);
    }

    /// re871: every row of the area-name table (the warp menus' and the
    /// event text's area names) is the owned area-name table's name.
    #[test]
    fn every_area_name_row_is_owned() {
        let Some((root, tables)) = owned() else {
            return;
        };
        let bytes = read(&root, &tables, AREA_NAME_SLOT);
        let areas = AreaNames::decode(&bytes).unwrap();
        let mut n = 0;
        for line in wn::AREA_NAMES_SOURCE
            .lines()
            .filter(|l| !l.starts_with('#') && !l.is_empty())
        {
            let (zone, name) = line.split_once('\t').unwrap();
            let zone: u16 = zone.parse().unwrap();
            assert_eq!(
                areas.get(zone).map(String::from_utf8_lossy),
                Some(name.into()),
                "{zone}"
            );
            n += 1;
        }
        assert!(n >= 160, "{n}");
    }

    /// re907: every undrawn Seekers of Adoulin chapter-3 talk target (re871's
    /// and re907's Signs of a Struggle) is the unique owned row of its id in
    /// its zone's entity-name table, under its name.
    #[test]
    fn soa_chapter_three_actors_are_owned_rows() {
        let Some((root, tables)) = owned() else {
            return;
        };
        use world_core::soa::{chapter_three, chapter_three_late};
        for (zone, id, name, _) in chapter_three::ACTORS
            .iter()
            .chain(chapter_three_late::ACTORS.iter())
        {
            let bytes = read(
                &root,
                &tables,
                formats::entity_names::zone_slot(u32::from(*zone)) as usize,
            );
            let names = EntityNames::decode(&bytes).unwrap();
            let rows: Vec<_> = names.candidates(*id).collect();
            assert_eq!(rows.len(), 1, "{id:#010x} {name}");
            assert_eq!(rows[0].name_bytes, name.as_bytes(), "{id:#010x}");
        }
    }
}
