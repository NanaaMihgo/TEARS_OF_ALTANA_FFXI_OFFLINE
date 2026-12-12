//! `--rebase-saves <previous catalog> <catalog>`, and the `--previous
//! <catalog>` option of `--check-saves`: move every character's journal from
//! the areas of a previous build to the same areas of this build, where a
//! build from a patched install gave them other identities
//! (`world_host::source_rebase`).
//!
//! For each record a journal holds whose area identity this build's catalog
//! does not have, the area of that identity in the previous catalog is paired
//! with this catalog's area of the same scene, area ordinal and name-table
//! slot; `world_host::journal::Store::rebase_sources` then moves the records
//! (one revision per journal, after an exact backup of it). All or nothing:
//! every journal is tried in memory first, and when one cannot move, none
//! is written. Only the areas some save refers to are read
//! with their collision.
use asset_cache::{area, area_loot, area_objective, area_shop, bundle::ExplorationBundle};
use std::collections::BTreeSet;
use std::path::Path;
use world_core::collision::CollisionWorld;
use world_host::source_rebase::{Change, Pair};

/// One area of a catalog with its services.
pub struct Built {
    pub bundle: String,
    pub area: world_core::area::Definition,
    pub objective: Option<world_core::area_objective::Definition>,
    pub loot: Option<world_core::area_loot::Definition>,
    pub shop: Option<world_core::area_shop::Definition>,
}

/// Every area of a catalog (rows without area content are skipped).
pub fn read(catalog: &Path) -> Result<Vec<Built>, String> {
    let mut out = Vec::new();
    for choice in crate::area_catalog::read(catalog)? {
        let Some(paths) = choice.area_paths() else {
            continue;
        };
        let at = |e: String| format!("{}: {e}", choice.name);
        let def = area::read(Path::new(&paths.population)).map_err(at)?;
        let objective = paths
            .objective
            .as_ref()
            .map(|p| area_objective::read(Path::new(p), &def))
            .transpose()
            .map_err(at)?;
        let loot = paths
            .loot
            .as_ref()
            .map(|p| area_loot::read(Path::new(p), &def))
            .transpose()
            .map_err(at)?;
        let shop = paths
            .shop
            .as_ref()
            .map(|p| area_shop::read(Path::new(p), &def))
            .transpose()
            .map_err(at)?;
        out.push(Built {
            bundle: paths.bundle.clone(),
            area: def,
            objective,
            loot,
            shop,
        });
    }
    Ok(out)
}

/// The scene's collision as a bundle gives it.
fn bundle_collision(bundle: &str) -> Result<CollisionWorld, String> {
    let bundle = ExplorationBundle::read(Path::new(bundle))?;
    Ok(CollisionWorld::new(
        bundle
            .terrain
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
    ))
}

/// A previous build's area, the same area of this build, and its collision.
pub struct Pending<'a> {
    pub before: &'a Built,
    pub after: &'a Built,
    pub collision: CollisionWorld,
}
impl Pending<'_> {
    pub fn change(&self) -> Change<'_> {
        Change {
            before: &self.before.area,
            after: &self.after.area,
            collision: &self.collision,
            objective: Pair {
                before: self.before.objective.as_ref(),
                after: self.after.objective.as_ref(),
            },
            loot: Pair {
                before: self.before.loot.as_ref(),
                after: self.after.loot.as_ref(),
            },
            shop: Pair {
                before: self.before.shop.as_ref(),
                after: self.after.shop.as_ref(),
            },
        }
    }
}

/// The changes for the saved areas `visited` (scene, area identity) that
/// this build (`current`) does not hold: each paired with the previous
/// build's area of that identity. A saved area neither build holds is left
/// for the continue check to report.
pub fn pending<'a>(
    previous: &'a [Built],
    current: &'a [Built],
    visited: &BTreeSet<(u64, u64)>,
    collision: &dyn Fn(&str) -> Result<CollisionWorld, String>,
) -> Result<Vec<Pending<'a>>, String> {
    let mut out = Vec::new();
    for &(scene, identity) in visited {
        let held = |b: &&Built| b.area.binding().scene == scene;
        if current
            .iter()
            .filter(held)
            .any(|b| b.area.identity() == identity)
        {
            continue;
        }
        let Some(before) = previous
            .iter()
            .filter(held)
            .find(|b| b.area.identity() == identity)
        else {
            continue;
        };
        let key = |b: &Built| {
            let k = b.area.binding();
            (k.scene, k.area_ordinal, k.entity_slot)
        };
        let mut same = current.iter().filter(|b| key(b) == key(before));
        let (Some(after), None) = (same.next(), same.next()) else {
            continue;
        };
        out.push(Pending {
            before,
            after,
            collision: collision(&after.bundle)?,
        });
    }
    Ok(out)
}

/// Rebase every character's journal in `root` from the `previous` catalog's
/// areas to `current`'s. One line per character; whether none failed.
pub fn rebase(root: &Path, previous: &[Built], current: &[Built]) -> (bool, Vec<String>) {
    rebase_with(root, previous, current, &bundle_collision)
}

fn rebase_with(
    root: &Path,
    previous: &[Built],
    current: &[Built],
    collision: &dyn Fn(&str) -> Result<CollisionWorld, String>,
) -> (bool, Vec<String>) {
    let mut out = Vec::new();
    let entry = world_host::identity::CharacterEntry::load(root);
    let profiles = entry.view().profiles.clone();
    drop(entry);
    let mut stores = Vec::new();
    let mut visited = BTreeSet::new();
    let mut ok = true;
    for profile in &profiles {
        let loaded = world_host::journal::Store::new(root, profile)
            .and_then(|store| store.load().map(|journal| (store, journal)));
        match loaded {
            Ok((store, journal)) => {
                if let Some(journal) = journal {
                    visited.extend(journal.visited_worlds().map(|s| (s.zone, s.area_identity)));
                }
                stores.push(Some(store));
            }
            Err(e) => {
                ok = false;
                out.push(format!("FAIL rebase {}: {e}", profile.name));
                stores.push(None);
            }
        }
    }
    let pending = match pending(previous, current, &visited, collision) {
        Ok(p) => p,
        Err(e) => {
            out.push(format!("FAIL rebase: {e}"));
            return (false, out);
        }
    };
    let changes: Vec<_> = pending.iter().map(Pending::change).collect();
    // All or nothing: every journal is tried in memory first, and none is
    // written unless all of them can move (or have nothing to move).
    for (profile, store) in profiles.iter().zip(&stores) {
        if let Some(Err(e)) = store.as_ref().map(|s| s.check_rebase(&changes)) {
            ok = false;
            out.push(format!("FAIL rebase {}: {e}", profile.name));
        }
    }
    if !ok {
        out.push("FAIL rebase: no save was changed".into());
        return (false, out);
    }
    for (profile, store) in profiles.iter().zip(&stores) {
        let Some(store) = store else {
            continue;
        };
        match store.rebase_sources(&changes) {
            Ok(true) => out.push(format!(
                "REBASED save {}: its saved areas moved to this build's (journal backed up)",
                profile.name
            )),
            Ok(false) => out.push(format!("PASS rebase {}: nothing to move", profile.name)),
            Err(e) => {
                ok = false;
                out.push(format!("FAIL rebase {}: {e}", profile.name));
            }
        }
    }
    (ok, out)
}

/// `--rebase-saves`: the saves folder is `FFXI_SAVE_DIR` (or the default).
pub fn run(previous: &Path, current: &Path) -> Result<bool, String> {
    let (previous, current) = (read(previous)?, read(current)?);
    let root = world_host::save::SaveStore::default_root();
    let (ok, lines) = rebase(&root, &previous, &current);
    lines.iter().for_each(|l| println!("{l}"));
    Ok(ok)
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::{Vec2, Vec3};
    use std::path::PathBuf;
    use std::sync::Arc;
    use world_core::area::{Actor, Binding, Definition, Role};
    use world_core::authority::Authority;
    use world_host::save::{Camera, SaveStore};
    use world_host::transport::Client;

    /// A new, empty saves folder of the test's own.
    struct Dir(PathBuf);
    impl Dir {
        fn new(label: &str) -> Self {
            let root = std::env::temp_dir().join(format!(
                "ffxi-save-rebase-{label}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            std::fs::create_dir(&root).unwrap();
            Self(root)
        }
    }
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn built(area: Definition) -> Built {
        Built {
            bundle: String::new(),
            area,
            objective: None,
            loot: None,
            shop: None,
        }
    }

    fn authority(area: &Definition, world: CollisionWorld) -> Authority {
        let center = area.spawn().map_or(Vec2::ZERO, |s| Vec2::new(s.x, s.z));
        Authority::new_area(world, center, area.binding().scene, Arc::new(area.clone())).unwrap()
    }

    /// A character created and saved in `area`, as the play front end does.
    fn save_in(root: &Path, area: &Definition, world: CollisionWorld) {
        save_as(root, "Lion", area, world)
    }
    fn save_as(root: &Path, name: &str, area: &Definition, world: CollisionWorld) {
        let store = SaveStore::new(root, area.binding().scene);
        let mut client =
            Client::fixture_shared(authority(area, world), root.to_path_buf(), store.clone())
                .unwrap();
        if name != "Lion" {
            // A second character of the roster.
            client.create_character(name.into()).unwrap();
        }
        client.enter(name.into()).unwrap();
        let camera = Camera {
            yaw: 0.3,
            pitch: 0.35,
            distance: 6.,
        };
        client.save(&store, camera).unwrap();
    }

    /// Whether the character continues in `area`, as the title's Continue
    /// (and `--check-saves`) does.
    fn continues(root: &Path, area: &Definition, world: CollisionWorld) -> Result<(), String> {
        let store = SaveStore::new(root, area.binding().scene);
        let mut client = Client::fixture_shared(authority(area, world), root.to_path_buf(), store)?;
        client.select_character(0)?;
        client.continue_saved().map(|_| ())
    }

    /// Save in `before`, refuse to continue in `after` until the saves are
    /// rebased from `before`'s build, then continue there.
    fn prove(
        label: &str,
        before: &Definition,
        after: &Definition,
        world: &dyn Fn() -> CollisionWorld,
    ) {
        let saves = Dir::new(label);
        save_in(&saves.0, before, world());
        assert!(continues(&saves.0, before, world()).is_ok());
        assert!(continues(&saves.0, after, world()).is_err());
        let (previous, current) = ([built(before.clone())], [built(after.clone())]);
        let loader = |_: &str| Ok(world());
        let (ok, lines) = rebase_with(&saves.0, &previous, &current, &loader);
        assert!(ok, "{lines:?}");
        assert!(lines[0].starts_with("REBASED save Lion"), "{lines:?}");
        continues(&saves.0, after, world()).unwrap();
        // Moved once: a second run has nothing to move.
        let (ok, again) = rebase_with(&saves.0, &previous, &current, &loader);
        assert!(ok && again[0].starts_with("PASS rebase Lion"), "{again:?}");
    }

    fn floor() -> CollisionWorld {
        CollisionWorld::new([
            [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
            [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
        ])
    }

    #[test]
    fn a_save_continues_after_a_rebuild_from_a_patched_name_table() {
        let actor = |id, row, name: &str, x| Actor {
            id,
            source_row: row,
            name: name.into(),
            home: Vec3::new(x, 0., 6.),
            radius: 0.3,
            height: 1.2,
            role: Role::Interactable,
        };
        let binding = Binding {
            scene: 0x5eed_0000_0000_0002,
            area_ordinal: 230,
            entity_slot: 6950,
            entity_source: 91,
            area_source: 92,
        };
        let before = Definition::new_with_spawn(
            binding,
            vec![
                actor(0x0110_6001, 1, "Clerk", 4.),
                actor(0x0110_6002, 2, "Guard", -4.),
            ],
            Vec3::ZERO,
        )
        .unwrap();
        // A patched table: rows appended (another fingerprint) and the clerk
        // renamed on a moved row; the guard left out (its id is gone).
        let after = Definition::new_with_spawn(
            Binding {
                entity_source: 93,
                ..binding
            },
            vec![actor(0x0110_6001, 7, "Head Clerk", 4.)],
            Vec3::ZERO,
        )
        .unwrap();
        prove("synthetic", &before, &after, &floor);
        // Another body is not the same area: refused, the save untouched.
        let moved = Definition::new_with_spawn(
            binding,
            vec![Actor {
                height: 1.4,
                ..actor(0x0110_6001, 1, "Clerk", 4.)
            }],
            Vec3::ZERO,
        )
        .unwrap();
        let saves = Dir::new("refused");
        save_in(&saves.0, &before, floor());
        let journal = std::fs::read_dir(&saves.0)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e == "journeys"))
            .collect::<Vec<_>>();
        let bytes = std::fs::read(&journal[0]).unwrap();
        let loader = |_: &str| Ok(floor());
        let (ok, lines) = rebase_with(
            &saves.0,
            &[built(before.clone())],
            &[built(moved.clone())],
            &loader,
        );
        assert!(!ok && lines[0].starts_with("FAIL rebase Lion"), "{lines:?}");
        assert_eq!(std::fs::read(&journal[0]).unwrap(), bytes);
        assert!(continues(&saves.0, &before, floor()).is_ok());
        // All or nothing: a second character in an area that can move is
        // not moved either while the first one's cannot.
        let other = Definition::new_with_spawn(
            Binding {
                scene: 0x5eed_0000_0000_0003,
                ..binding
            },
            vec![actor(0x0110_6001, 1, "Clerk", 4.)],
            Vec3::ZERO,
        )
        .unwrap();
        let other_after = Definition::new_with_spawn(
            Binding {
                entity_source: 93,
                ..other.binding()
            },
            vec![actor(0x0110_6001, 7, "Head Clerk", 4.)],
            Vec3::ZERO,
        )
        .unwrap();
        save_as(&saves.0, "Mog", &other, floor());
        let files = |dir: &Path| {
            let mut all = std::fs::read_dir(dir)
                .unwrap()
                .map(|e| {
                    let p = e.unwrap().path();
                    let bytes = std::fs::read(&p).unwrap_or_default();
                    (p, bytes)
                })
                .collect::<Vec<_>>();
            all.sort();
            all
        };
        let held = files(&saves.0);
        let (ok, lines) = rebase_with(
            &saves.0,
            &[built(before.clone()), built(other.clone())],
            &[built(moved.clone()), built(other_after.clone())],
            &loader,
        );
        assert!(!ok, "{lines:?}");
        assert!(
            lines.iter().any(|l| l.starts_with("FAIL rebase Lion")),
            "{lines:?}"
        );
        assert_eq!(lines.last().unwrap(), "FAIL rebase: no save was changed");
        assert_eq!(files(&saves.0), held);
    }

    /// The owned install end to end: a plain zone's population plan baked
    /// from the install, then from a synthetic patched view of it (its
    /// entity-name table with a row appended, and with one listed actor's row
    /// renamed), with saves in a new folder of the test's own. A character
    /// saved in the first build is refused by the second until the saves are
    /// rebased, then continues there. Returns early without FFXI_DATA_DIR.
    #[test]
    fn owned_saves_continue_after_a_rebuild_from_a_patched_install() {
        use asset_cache::world_plan::{bake_area, Names};
        use formats::entity_names::{zone_slot, EntityNames, AREA_NAME_SLOT, ROW_SIZE};
        let Some(install) = owned_tests::reference() else {
            return;
        };
        let install = Path::new(&install);
        let recipe = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/game-recipe");
        let read = |p: PathBuf| std::fs::read_to_string(p).unwrap();
        let plain: std::collections::BTreeMap<String, String> =
            read(recipe.join("world-bundles.tsv"))
                .lines()
                .filter(|l| !l.starts_with('#') && !l.is_empty())
                .filter_map(|l| {
                    let c: Vec<&str> = l.split('\t').collect();
                    (c.len() == 3 && c[2] == "bake-zone").then(|| (c[0].into(), c[1].into()))
                })
                .collect();
        let tables = formats::ftable::FileTables::open(install).unwrap();
        let slot = |slot: usize| {
            std::fs::read(formats::ftable::FileTables::path_for(
                install,
                &tables.resolve(slot).unwrap(),
            ))
            .unwrap()
        };
        let areas = slot(AREA_NAME_SLOT);
        let reflection =
            world_core::area::fingerprint(b"FFXI engine world: upward Y reflection v1");
        // The first plain zone whose plan has an entry and at least two
        // actors of its own (not only field spawns).
        let (plan, dat) = read(recipe.join("world/world.areas"))
            .lines()
            .skip(1)
            .find_map(|line| {
                let c: Vec<&str> = line.split('\t').collect();
                let dat = plain.get(*c.get(1)?)?;
                let plan = read(recipe.join(format!("world/{}-plan", c[2])));
                let listed = plan.lines().filter(|l| l.starts_with("0x")).count();
                (plan.contains("\nspawn ") && listed >= 2 && !plan.contains("\nslot "))
                    .then(|| (plan, dat.clone()))
            })
            .expect("a plain zone plan with an entry and actors");
        let ordinal: u32 = plan
            .lines()
            .find_map(|l| l.strip_prefix("ordinal "))
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        let entities = slot(zone_slot(ordinal) as usize);
        let bytes = std::fs::read(install.join(&dat)).unwrap();
        let mesh = asset_cache::zone::terrain_mesh(&bytes).unwrap();
        let world = || {
            CollisionWorld::new(
                mesh.indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
            )
        };
        let scene = world_core::area::fingerprint(&bytes) ^ reflection;
        let bake = |entities: &[u8]| {
            bake_area(
                &plan,
                scene,
                &world(),
                Names {
                    entities,
                    areas: &areas,
                },
            )
            .unwrap()
        };
        let reference = bake(&entities);
        // A later client appends a row to the zone's table...
        let table = EntityNames::decode(&entities).unwrap();
        let last = table.rows().iter().map(|r| r.id).max().unwrap();
        let mut appended = entities.clone();
        let mut row = [0u8; ROW_SIZE];
        row[..8].copy_from_slice(b"Newcomer");
        row[28..].copy_from_slice(&(last + 1).to_le_bytes());
        appended.extend(row);
        let patched = bake(&appended);
        assert_ne!(patched.identity(), reference.identity());
        assert_eq!(patched.actors(), reference.actors());
        prove("owned-appended", &reference, &patched, &world);
        // ...or renames a listed actor's row.
        let first = reference.actors()[0].source_row as usize;
        let mut renamed = entities.clone();
        renamed[first * ROW_SIZE..first * ROW_SIZE + 28].fill(0);
        renamed[first * ROW_SIZE..first * ROW_SIZE + 7].copy_from_slice(b"Renamed");
        let patched = bake(&renamed);
        assert_eq!(patched.actors()[0].name, "Renamed");
        prove("owned-renamed", &reference, &patched, &world);
    }
}
