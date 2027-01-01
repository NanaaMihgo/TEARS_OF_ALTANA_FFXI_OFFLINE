//! `--check-areas` and `--check-content` geometry checks (re866).
//!
//! Every catalog row is checked exactly as the sequential loop did before
//! re866 (bundle body and checksum, avatar capabilities, content and policy
//! files, campaign rules, the live authority, nation homes and fresh starts,
//! session actors, walking and zone-line approaches and arrivals, service
//! arrivals and the HUD font), but the rows run on a bounded set of worker
//! threads and each row's report is buffered. The caller prints the rows of
//! each catalog in catalog order, so stdout (every PASS/GAP/FAIL line and
//! the failure that stops a run) is byte for byte the sequential output.
//!
//! A bundle named by several rows (the same file in several catalogs of one
//! `--check-content` run) is read and decoded once and every row that names
//! it is checked against that decode: the decode is deterministic, so this
//! only drops repeated reads of identical bytes.
use crate::world_menu::Choice;
use asset_cache::bundle::ExplorationBundle;
use glam::{Vec2, Vec3};
use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use world_host::connections::Graph;

/// Upper bound of the default worker count (each worker holds one decoded
/// bundle: v124's largest is 533 MB on disk).
pub(crate) const DEFAULT_MAX_JOBS: usize = 6;
/// Memory each default worker is budgeted (MemAvailable / this, at least 1).
const BYTES_PER_JOB: u64 = 2 << 30;

macro_rules! say {
    ($out:expr, $($arg:tt)*) => {
        writeln!($out, $($arg)*).expect("write to a String")
    };
}

/// Worker count: `FFXI_CHECK_JOBS` (1 is the sequential order of work), else
/// the available cores up to [`DEFAULT_MAX_JOBS`], fewer when the available
/// memory budgets fewer.
pub(crate) fn jobs() -> Result<usize, String> {
    if let Some(value) = std::env::var_os("FFXI_CHECK_JOBS") {
        return value
            .to_str()
            .and_then(|v| v.parse::<usize>().ok())
            .filter(|n| (1..=64).contains(n))
            .ok_or_else(|| "FFXI_CHECK_JOBS must be a number from 1 to 64".to_owned());
    }
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    Ok(default_jobs(cores, mem_available()))
}

fn default_jobs(cores: usize, available: Option<u64>) -> usize {
    let by_memory = available.map_or(DEFAULT_MAX_JOBS, |bytes| {
        usize::try_from(bytes / BYTES_PER_JOB).unwrap_or(usize::MAX)
    });
    cores.min(DEFAULT_MAX_JOBS).min(by_memory).max(1)
}

fn mem_available() -> Option<u64> {
    let text = std::fs::read_to_string("/proc/meminfo").ok()?;
    let line = text.lines().find(|l| l.starts_with("MemAvailable:"))?;
    let kb = line.split_whitespace().nth(1)?.parse::<u64>().ok()?;
    kb.checked_mul(1024)
}

/// What one row contributes to its catalog's closing campaign check.
pub(crate) struct RowData {
    zone: u64,
    area: world_core::area::Definition,
    shop: Option<world_core::area_shop::Definition>,
}

/// One row's buffered report: the decoded-capabilities line and its scene
/// (printed before the duplicate-scene check, as before), the rest of the
/// row's lines and its result.
pub(crate) struct RowOutcome {
    head: Option<(String, u64)>,
    rest: String,
    result: Result<RowData, String>,
}

/// One catalog of a run: its rows and its validated connection graph.
pub(crate) struct Catalog<'a> {
    pub choices: &'a [Choice],
    pub connections: Arc<Graph>,
}

/// The shared work: bundle groups, the rows' outcomes as workers finish them.
pub(crate) struct Rows<'a> {
    catalogs: &'a [Option<Catalog<'a>>],
    units: Vec<Unit>,
    next: AtomicUsize,
    abort: AtomicBool,
    done: Mutex<HashMap<(usize, usize), Finished>>,
    ready: Condvar,
}

type Finished = std::thread::Result<RowOutcome>;

/// One bundle file (or one row without content paths) and the rows naming it.
struct Unit {
    bundle: Option<String>,
    rows: Vec<(usize, usize)>,
}

/// Groups the rows of every prepared catalog by bundle file, in order of
/// first use (catalog order, then row order).
fn units(catalogs: &[Option<Catalog>]) -> Vec<Unit> {
    let mut units: Vec<Unit> = Vec::new();
    let mut by_bundle = HashMap::new();
    for (k, catalog) in catalogs.iter().enumerate() {
        let Some(catalog) = catalog else { continue };
        for (r, choice) in catalog.choices.iter().enumerate() {
            match choice.area_paths() {
                Some(paths) => {
                    let index = *by_bundle.entry(paths.bundle.clone()).or_insert_with(|| {
                        units.push(Unit {
                            bundle: Some(paths.bundle),
                            rows: Vec::new(),
                        });
                        units.len() - 1
                    });
                    units[index].rows.push((k, r));
                }
                None => units.push(Unit {
                    bundle: None,
                    rows: vec![(k, r)],
                }),
            }
        }
    }
    units
}

/// Runs `body` while `jobs` workers check the rows of `catalogs` (a `None`
/// catalog failed its preparation and has no rows checked). `body` prints
/// each catalog with [`Rows::check`]; when it returns, the workers stop
/// after their current row.
pub(crate) fn with_rows<R>(
    catalogs: &[Option<Catalog>],
    avatars: &asset_cache::avatar::Registry,
    jobs: usize,
    body: impl FnOnce(&Rows) -> R,
) -> R {
    let rows = Rows {
        catalogs,
        units: units(catalogs),
        next: AtomicUsize::new(0),
        abort: AtomicBool::new(false),
        done: Mutex::new(HashMap::new()),
        ready: Condvar::new(),
    };
    std::thread::scope(|scope| {
        for _ in 0..jobs.clamp(1, rows.units.len().max(1)) {
            scope.spawn(|| rows.work(avatars));
        }
        // Workers stop at the next row however `body` ends (a resumed worker
        // panic included), so the scope's join never waits on unneeded rows.
        struct Stop<'b>(&'b AtomicBool);
        impl Drop for Stop<'_> {
            fn drop(&mut self) {
                self.0.store(true, Ordering::SeqCst);
            }
        }
        let _stop = Stop(&rows.abort);
        body(&rows)
    })
}

impl Rows<'_> {
    fn work(&self, avatars: &asset_cache::avatar::Registry) {
        loop {
            if self.abort.load(Ordering::SeqCst) {
                return;
            }
            let Some(unit) = self.units.get(self.next.fetch_add(1, Ordering::SeqCst)) else {
                return;
            };
            let bundle = unit
                .bundle
                .as_ref()
                .map(|path| ExplorationBundle::read(std::path::Path::new(path)));
            for &(k, r) in &unit.rows {
                if self.abort.load(Ordering::SeqCst) {
                    return;
                }
                let catalog = self.catalogs[k].as_ref().expect("prepared catalog");
                let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    check_row(
                        &catalog.choices[r],
                        bundle.as_ref(),
                        avatars,
                        &catalog.connections,
                    )
                }));
                self.done.lock().unwrap().insert((k, r), outcome);
                self.ready.notify_all();
            }
        }
    }

    fn take(&self, k: usize, r: usize) -> RowOutcome {
        let mut done = self.done.lock().unwrap();
        loop {
            if let Some(finished) = done.remove(&(k, r)) {
                drop(done);
                match finished {
                    Ok(outcome) => return outcome,
                    Err(panic) => std::panic::resume_unwind(panic),
                }
            }
            done = self.ready.wait(done).unwrap();
        }
    }

    /// The `--check-areas` report of catalog `k` on stdout, in row order,
    /// then its campaign check: exactly the sequential loop's lines.
    pub(crate) fn check(&self, k: usize) -> Result<(), String> {
        let catalog = self.catalogs[k].as_ref().expect("prepared catalog");
        let choices = catalog.choices;
        let mut zones = HashSet::new();
        let mut checked_areas = Vec::new();
        let mut mission_areas = Vec::new();
        let mut mission_shops = Vec::new();
        if choices
            .iter()
            .any(|c| c.area.as_ref().is_some_and(|p| p.special_available))
        {
            world_core::special_abilities::validate_definition()?;
            println!(
                "PASS special catalog: exact rules sidecar and complete Royal/control dependencies; normal creation enabled"
            );
        }
        for (r, choice) in choices.iter().enumerate() {
            let outcome = self.take(k, r);
            if let Some((line, zone)) = &outcome.head {
                print!("{line}");
                if !zones.insert(*zone) {
                    return Err("Actual-area catalog has duplicate scene identities.".into());
                }
            }
            print!("{}", outcome.rest);
            let row = outcome.result?;
            mission_areas.push(row.area);
            if let Some(shop) = row.shop {
                mission_shops.push((row.zone, shop));
            }
            checked_areas.push((choice.name.as_str(), row.zone));
        }
        if std::env::var_os("FFXI_CAMPAIGN").is_some() {
            crate::catalog_check::campaign(
                choices,
                &catalog.connections,
                &mission_areas,
                &mission_shops,
                &checked_areas,
            )?;
        }
        Ok(())
    }
}

/// One row, checked as the sequential loop checked it; `bundle` is the
/// row's decoded bundle (`None` when the row has no content paths).
fn check_row(
    choice: &Choice,
    bundle: Option<&Result<ExplorationBundle, String>>,
    avatars: &asset_cache::avatar::Registry,
    connections: &Arc<Graph>,
) -> RowOutcome {
    let mut head = None;
    let mut rest = String::new();
    let result = check_row_into(choice, bundle, avatars, connections, &mut head, &mut rest);
    RowOutcome { head, rest, result }
}

fn check_row_into(
    choice: &Choice,
    bundle: Option<&Result<ExplorationBundle, String>>,
    avatars: &asset_cache::avatar::Registry,
    connections: &Arc<Graph>,
    head: &mut Option<(String, u64)>,
    out: &mut String,
) -> Result<RowData, String> {
    let paths = choice
        .area_paths()
        .ok_or("Actual-area catalog is missing content paths.")?;
    let bundle = bundle
        .expect("a row with content paths has its bundle")
        .as_ref()
        .map_err(Clone::clone)?;
    let capabilities = avatars.capabilities(bundle.zone, &bundle.character)?;
    *head = Some((
        format!(
            "PASS decoded avatar capabilities scene={:016x} identity={:016x}\n",
            bundle.zone,
            capabilities.identity()
        ),
        bundle.zone,
    ));
    let content = crate::area_scene::Content::read(
        &paths,
        bundle.creature.as_ref(),
        Some(&bundle.character),
    )?;
    if let Some(name) = std::env::var_os("FFXI_CAMPAIGN") {
        world_core::campaign::Campaign::parse(
            name.to_str().ok_or("FFXI_CAMPAIGN must be UTF-8.")?,
        )?;
        crate::catalog_check::area_rules(&content.area)?;
        say!(out, "PASS campaign enemy references area={:?}", choice.name);
    }
    let area = content.area.as_ref().clone();
    let shop = content.shop.as_ref().map(|shop| shop.as_ref().clone());
    let mut authority = content.authority(&bundle.terrain, bundle.zone)?;
    if std::env::var_os("FFXI_CAMPAIGN").is_some() {
        if let Some(campaign) =
            crate::catalog_check::nation_home(bundle.zone, &authority.state().collision)?
        {
            if authority.state().spawn.to_array() != campaign.start().home {
                return Err(format!(
                    "campaign.{} home differs from the live area spawn {:?}",
                    campaign.key(),
                    authority.state().spawn
                ));
            }
            say!(
                out,
                "PASS campaign.{} home standing clearance area={:?} home={:?} spawn={:?}",
                campaign.key(),
                choice.name,
                campaign.start().home,
                authority.state().spawn
            );
            crate::catalog_check::nation_fresh_start(
                campaign,
                || content.authority(&bundle.terrain, bundle.zone),
                connections.clone(),
            )?;
            say!(
                out,
                "PASS campaign.{} fresh character: created from its saved nation (configured sandoria) at the home, own mission line, home job station, save and fresh-host continue; scratch profile removed",
                campaign.key()
            );
        }
    }
    // Every actor the catalog's policies put in the area, session
    // actors included, must resolve a presentation exactly as the
    // scene loader resolves it, or the area cannot be entered.
    let (mut figures, mut objects) = (0, 0);
    for npc in &authority.state().npcs {
        match crate::area_scene::npc_visual(
            Some(&content.presentation),
            authority.state().area.as_deref(),
            npc.id,
        )
        .map_err(|e| {
            format!(
                "{e} area={:?} actor={:#010x} {:?}",
                choice.name, npc.id, npc.name
            )
        })? {
            crate::area_scene::NpcVisual::SessionFigure => figures += 1,
            crate::area_scene::NpcVisual::SessionObject => objects += 1,
            crate::area_scene::NpcVisual::Bound(_) | crate::area_scene::NpcVisual::Unbound => {}
        }
    }
    if figures + objects > 0 {
        say!(
            out,
            "PASS session-actor presentation area={:?} figures={figures} objects={objects}",
            choice.name
        );
    }
    let initial = authority.checkpoint();
    for exit in connections
        .edges()
        .iter()
        .filter(|e| e.source() == bundle.zone)
    {
        let approach = exit.source_approach_hint();
        let ground = authority
            .state()
            .collision
            .ground(Vec2::new(approach.x, approach.z), approach.y + 1.)
            .ok_or("Connection source approach has no supported ground.")?;
        if (ground.height - approach.y).abs() > 1. {
            return Err("Connection source approach exceeds its height band.".into());
        }
        let position = Vec3::new(approach.x, ground.height, approach.z);
        if !authority.state().collision.can_stand(position, 0.3) {
            return Err("Connection source approach has no standing clearance.".into());
        }
        say!(
            out,
            "PASS walking source approach scene={:016x} destination={:016x} position={position:?}; authored geometry",
            exit.source(),
            exit.destination()
        );
    }
    for exit in connections
        .edges()
        .iter()
        .filter(|e| e.destination() == bundle.zone)
    {
        let (mut position, heading, _) = exit.arrival_hint();
        let ground = authority
            .state()
            .collision
            .ground(Vec2::new(position.x, position.z), position.y + 1.)
            .ok_or("Connection arrival has no supported ground.")?;
        if (ground.height - position.y).abs() > 1. {
            return Err("Connection arrival exceeds its height band.".into());
        }
        position.y = ground.height;
        let mut check = initial.clone();
        check.position = position;
        check.heading = heading;
        authority.restore(check.clone())?;
        say!(
            out,
            "PASS walking arrival source={:016x} destination={:016x} position={position:?}; authored geometry",
            exit.source(),
            exit.destination()
        );
    }
    // Owned zone lines (re701): each trigger can be walked into
    // and each arrival stands outside every trigger here.
    for (exit, line) in connections.zone_lines() {
        let collision = &authority.state().collision;
        if exit.source() == bundle.zone {
            let reachable = line.footprint().any(|p| {
                collision
                    .ground(p, line.centre.y + line.scale.y * 0.5)
                    .is_some_and(|g| g.height >= line.centre.y - line.scale.y * 0.5)
            });
            if !reachable {
                return Err(format!(
                    "Zone line {} has no walkable ground at its trigger.",
                    line.tag_text()
                ));
            }
            say!(
                out,
                "PASS zone line trigger scene={:016x} destination={:016x} line={} centre={:?}; owned geometry",
                exit.source(),
                exit.destination(),
                line.tag_text(),
                line.centre
            );
        }
        if exit.destination() == bundle.zone {
            let (position, heading, _) = line.arrival_pose();
            let ground = collision
                .ground(Vec2::new(position.x, position.z), position.y + 1.)
                .ok_or("Zone line arrival has no supported ground.")?;
            if (ground.height - position.y).abs() > 1. {
                return Err("Zone line arrival exceeds its height band.".into());
            }
            if let Some((_, other)) = connections
                .zone_lines()
                .find(|(_, o)| o.source == bundle.zone && o.contains(position))
            {
                return Err(format!(
                    "Zone line {} arrives inside trigger {}.",
                    line.tag_text(),
                    other.tag_text()
                ));
            }
            let mut check = initial.clone();
            check.position = Vec3::new(position.x, ground.height, position.z);
            check.heading = heading;
            authority.restore(check)?;
            say!(
                out,
                "PASS zone line arrival source={:016x} destination={:016x} marker={} position={position:?}; owned geometry",
                exit.source(),
                exit.destination(),
                line.marker_text()
            );
        }
    }
    authority.restore(initial.clone())?;
    for actor in content.area.actors() {
        // From either side of it.
        for from in [Vec3::ZERO, Vec3::X * 1000.] {
            let Some((destination, heading)) =
                world_core::nation_mission::appointment::service_destination(
                    bundle.zone,
                    actor.id,
                    from,
                )
            else {
                break;
            };
            authority.relocate_within_area(destination, heading)?;
            authority.restore(initial.clone())?;
            say!(
                out,
                "PASS tower key-service arrival actor={:#010x}; no item trade performed",
                actor.id
            );
        }
    }
    for actor in content.area.actors() {
        for destination in
            world_core::nation_mission::magicite::service_arrivals(bundle.zone, actor.id)
                .into_iter()
                .chain(world_core::nation_mission::feiyin::door_destination(
                    bundle.zone,
                    actor.id,
                ))
                .chain(world_core::nation_mission::shadow_lord::door_destination(
                    bundle.zone,
                    actor.id,
                ))
                .chain(world_core::limit_break::crests::service_arrivals(
                    bundle.zone,
                    actor.id,
                ))
                .chain(world_core::nation_mission::royal::service_arrivals(
                    bundle.zone,
                    actor.id,
                ))
                .chain(
                    world_core::nation_mission::rank_seven::world::service_arrivals(
                        bundle.zone,
                        actor.id,
                    ),
                )
        {
            authority.relocate_within_area(destination, 0.)?;
            authority.restore(initial.clone())?;
            say!(
                out,
                "PASS mission door/handle arrival actor={:#010x}; no quest/items changed",
                actor.id
            );
        }
    }
    if content.stars_available {
        if let Some(arena) = world_core::limit_break::stars::world::for_scene(bundle.zone) {
            for destination in [arena.lobby, arena.arrival] {
                authority.relocate_within_area(destination, arena.heading)?;
                authority.restore(initial.clone())?;
                say!(
                    out,
                    "PASS Stars lobby/solo arrival scene={:016x}; no testimony spent",
                    bundle.zone
                );
            }
        }
    }
    if content.kazham_available {
        if let Some(outbound) =
            world_core::kazham::Route::for_area(content.area.binding().area_ordinal)
        {
            let (position, heading, _) =
                world_host::Host::airship_arrival_hint(&authority, outbound.reverse())?;
            let mut check = initial.clone();
            check.position = position;
            check.heading = heading;
            authority.restore(check.clone())?;
            authority.restore(initial.clone())?;
            say!(
                out,
                "PASS earned airship dock arrival scene={:016x} position={position:?}; no pass/fare/resources changed",
                bundle.zone
            );
        }
    }
    crate::make_hud(bundle.font.clone())?;
    say!(
        out,
        "PASS area={:?} scene={:016x} population={:016x} objective={:016x} presentation={:016x} actors={} loot={} shop={} source_reads=false",
        choice.name,
        bundle.zone,
        content.area.identity(),
        content
            .objective
            .as_ref()
            .map_or(0, |objective| objective.identity()),
        content.presentation.identity(),
        authority.state().npcs.len(),
        content.loot.is_some(),
        content.shop.is_some()
    );
    Ok(RowData {
        zone: bundle.zone,
        area,
        shop,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choice(name: &str, bundle: Option<&str>) -> Choice {
        Choice {
            name: name.into(),
            path: bundle.unwrap_or("legacy.bin").into(),
            area: bundle.map(|_| {
                crate::area_scene::Paths::parse(
                    ["x.bin", "x.area", "-", "x.presentation"]
                        .map(String::from)
                        .to_vec(),
                )
                .unwrap()
            }),
        }
    }

    #[test]
    fn units_group_one_bundle_across_catalogs_in_first_use_order() {
        let a = [
            choice("A", Some("/p/a.bin")),
            choice("B", Some("/p/b.bin")),
            choice("L", None),
        ];
        let b = [
            choice("B2", Some("/p/b.bin")),
            choice("C", Some("/p/c.bin")),
        ];
        let graph = Arc::new(Graph::default());
        let catalogs = [
            Some(Catalog {
                choices: &a,
                connections: graph.clone(),
            }),
            None,
            Some(Catalog {
                choices: &b,
                connections: graph,
            }),
        ];
        let units = units(&catalogs);
        let got = units
            .iter()
            .map(|u| (u.bundle.as_deref(), u.rows.clone()))
            .collect::<Vec<_>>();
        assert_eq!(
            got,
            vec![
                (Some("/p/a.bin"), vec![(0, 0)]),
                (Some("/p/b.bin"), vec![(0, 1), (2, 0)]),
                (None, vec![(0, 2)]),
                (Some("/p/c.bin"), vec![(2, 1)]),
            ]
        );
    }

    #[test]
    fn default_jobs_bounded_by_cores_cap_and_memory() {
        assert_eq!(default_jobs(16, None), DEFAULT_MAX_JOBS);
        assert_eq!(default_jobs(2, None), 2);
        assert_eq!(default_jobs(16, Some(5 << 30)), 2);
        assert_eq!(default_jobs(16, Some(1 << 20)), 1);
        assert_eq!(default_jobs(0, Some(64 << 30)), 1);
    }

    /// Rows without content paths fail in order on every worker count, and
    /// the failing row's buffered lines are empty (the sequential loop
    /// failed before printing anything for it).
    #[test]
    fn rows_report_in_catalog_order_on_any_worker_count() {
        let rows = [choice("L1", None), choice("L2", None)];
        let avatars = asset_cache::avatar::Registry::default();
        for jobs in [1, 2, 8] {
            let catalogs = [Some(Catalog {
                choices: &rows,
                connections: Arc::new(Graph::default()),
            })];
            let (first, second) = with_rows(&catalogs, &avatars, jobs, |rows| {
                let first = rows.take(0, 0);
                let second = rows.take(0, 1);
                (first, second)
            });
            for outcome in [first, second] {
                assert!(outcome.head.is_none() && outcome.rest.is_empty());
                assert_eq!(
                    outcome.result.err().as_deref(),
                    Some("Actual-area catalog is missing content paths.")
                );
            }
        }
    }

    #[test]
    fn a_missing_bundle_fails_its_row_before_the_head_line() {
        let rows = [choice("P", Some("/nonexistent/re866/p.bin"))];
        let avatars = asset_cache::avatar::Registry::default();
        let catalogs = [Some(Catalog {
            choices: &rows,
            connections: Arc::new(Graph::default()),
        })];
        // A missing bundle is an ordinary row failure, not a panic.
        let outcome = with_rows(&catalogs, &avatars, 2, |rows| rows.take(0, 0));
        assert!(outcome.head.is_none());
        assert!(outcome
            .result
            .err()
            .is_some_and(|e| e.contains("read bundle /nonexistent/re866/p.bin")));
    }
}
