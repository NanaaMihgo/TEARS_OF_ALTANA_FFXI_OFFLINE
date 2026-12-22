//! Text plans of the area catalog's row files: only the authored fields of an
//! area's population (`.area`), presentation, objective, loot and shop, and
//! the bakes that make each binary file from its plan, the owned install and
//! the row's zone bundle (`world_plan` example; `scripts/game-recipe/world/`).
//!
//! What a plan holds and what the bake reads instead:
//!
//! * population (`FFXI_AREA_PLAN 1`): the area ordinal, the entity-name slot
//!   when it is not the zone's own, the explicit spawn (exact, or with its
//!   height written `~<hint>`, grounded on the floor within 0.6 m of the
//!   hint as an actor is), and per actor its id,
//!   role, X/Z, a floor hint, radius and height, in file order. The bake
//!   reads each actor's name and source row from the install's entity-name
//!   table (the id's unique row), its height from the bundle's collision (the
//!   floor within 0.6 m of the hint, as `area::convert` grounds), the scene
//!   from the bundle and both source fingerprints from the install's tables.
//!   `field-spawns` appends the zone's field spawns (`world_core::field_spawns`).
//! * presentation (`FFXI_PRESENTATION_PLAN 1`): per actor its kind, rig
//!   reference, scale and yaw. The bundled bat/creature and Hume identities
//!   come from the bundle, registered rigs' identities from the rig files the
//!   area's creature registry names.
//! * objective, loot and shop plans: their whole content. Every population
//!   identity a file binds to and every checksum is recomputed.
//!
//! Two rows of the shipped catalog bind their population to an earlier client
//! revision's entity-name table; no install can give those fingerprints, so a
//! plan may pin them (`entity-revision`), mark the actors bound to this
//! install's table (`current`) and give an actor's row and name when this
//! install's table no longer holds them (`row=` and `name=`).
use crate::actor_identity as identity;
use crate::area_presentation::{self as presentation, Kind};
use formats::entity_names::{zone_slot, AreaNames, EntityNames};
use glam::{Vec3, Vec3Swizzles};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use world_core::{
    area::{fingerprint, Actor, Binding, Definition as Area, Role},
    area_loot, area_objective, area_shop,
    collision::CollisionWorld,
};

pub const AREA: &str = "FFXI_AREA_PLAN 1";
pub const PRESENTATION: &str = "FFXI_PRESENTATION_PLAN 1";
pub const OBJECTIVE: &str = "FFXI_OBJECTIVE_PLAN 1";
pub const LOOT: &str = "FFXI_LOOT_PLAN 1";
pub const SHOP: &str = "FFXI_SHOP_PLAN 1";
/// No plan is larger (a 384-actor population is about 25 KiB).
pub const MAX_PLAN: usize = 128 * 1024;

/// The install's two name tables a population binds to: the area's
/// entity-name table (its slot) and the area-name table.
#[derive(Clone, Copy)]
pub struct Names<'a> {
    pub entities: &'a [u8],
    pub areas: &'a [u8],
}

fn number(s: &str) -> Result<u32, String> {
    match s.strip_prefix("0x") {
        Some(hex) => u32::from_str_radix(hex, 16),
        None => s.parse(),
    }
    .map_err(|e| format!("number {s:?}: {e}"))
}
fn hex64(s: &str) -> Result<u64, String> {
    if s.len() != 16 {
        return Err(format!("{s:?}: expected 16 hex digits"));
    }
    u64::from_str_radix(s, 16).map_err(|e| format!("{s:?}: {e}"))
}
fn float(s: &str) -> Result<f32, String> {
    let v: f32 = s.parse().map_err(|e| format!("number {s:?}: {e}"))?;
    if !v.is_finite() {
        return Err(format!("number {s:?} is not finite"));
    }
    Ok(v)
}

/// The plan's lines after its first (which must be `magic`), without blank
/// lines and `#` comment lines.
fn lines<'a>(text: &'a str, magic: &str) -> Result<Vec<(usize, &'a str)>, String> {
    if text.len() > MAX_PLAN {
        return Err("plan exceeds 128 KiB".into());
    }
    let mut all = text.lines().enumerate();
    match all.next() {
        Some((_, first)) if first.trim_end() == magic => {}
        _ => return Err(format!("the plan's first line must be {magic:?}")),
    }
    Ok(all
        .map(|(n, l)| (n + 1, l.trim_end()))
        .filter(|(_, l)| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
        .collect())
}
fn at<T>(line: usize, r: Result<T, String>) -> Result<T, String> {
    r.map_err(|e| format!("line {line}: {e}"))
}

// --------------------------------------------------------------------------
// Population

fn unique<'a>(
    names: &'a EntityNames<'a>,
    id: u32,
) -> Option<&'a formats::entity_names::EntityName<'a>> {
    let mut rows = names.candidates(id);
    let row = rows.next()?;
    (rows.next().is_none() && id > 3 && !row.name_bytes.is_empty()).then_some(row)
}

/// The table revisions world_core's rules bind an area's population to, when
/// they name them (the Zilart, Promathia and Aht Urhgan zones, Norg and the
/// regional areas check `entity_source`, the regional areas `area_source`
/// too): (entity-name table, area-name table). A bake keeps these on any
/// install, so a later client whose tables differ elsewhere (rows appended
/// for other NPCs or new areas) gives the area the identity it has on the
/// install they were measured on, as long as the area's own rows (each
/// actor's row and name, which the population holds and the rules check)
/// are unchanged. On that install they are the tables' own fingerprints, so
/// its bakes are unchanged. A plan's `entity-revision`/`area-revision`
/// takes precedence.
pub fn ruled_sources(ordinal: u16, slot: u32) -> (Option<u64>, Option<u64>) {
    use world_core::{aht_urhgan_zones, norg, promathia_zones, regional_content, zilart_zones};
    if let Some(r) = regional_content::region(ordinal) {
        return if r.entity_slot == slot {
            (Some(r.entity_source), Some(r.area_source))
        } else {
            (None, None)
        };
    }
    let entities = zilart_zones::zone(ordinal)
        .filter(|z| z.entity_slot() == slot)
        .map(|z| z.entity_source)
        .or_else(|| {
            promathia_zones::zone(ordinal)
                .filter(|z| z.entity_slot() == slot)
                .map(|z| z.entity_source)
        })
        .or_else(|| {
            aht_urhgan_zones::zone(ordinal)
                .filter(|z| z.entity_slot() == slot)
                .map(|z| z.entity_source)
        })
        .or_else(|| {
            (ordinal == norg::AREA && slot == zone_slot(u32::from(ordinal)))
                .then_some(norg::ENTITY_SOURCE)
        });
    (entities, None)
}

/// The floor `area::convert` grounds a placement on: the highest collision
/// within 0.6 m of the hint.
pub fn floor(world: &CollisionWorld, home: Vec3, hint: f32) -> Option<f32> {
    world
        .ground(home.xz(), hint + 0.6)
        .filter(|g| (g.height - hint).abs() <= 0.6)
        .map(|g| g.height)
}

/// The shortest floor hint that grounds back on `home.y` (whole metres, then
/// up to three decimals, then the height itself); `=<y>` when the collision
/// does not hold the actor's height at all (kept exact, not grounded).
fn floor_hint(world: &CollisionWorld, home: Vec3) -> String {
    for decimals in 0..=3 {
        let hint = format!("{:.*}", decimals, home.y);
        if hint.parse::<f32>().ok().and_then(|h| floor(world, home, h)) == Some(home.y) {
            return hint;
        }
    }
    if floor(world, home, home.y) == Some(home.y) {
        return format!("{}", home.y);
    }
    format!("={}", home.y)
}

fn sources_of(area: &Area, actors: &[Actor]) -> BTreeMap<u32, Binding> {
    actors
        .iter()
        .filter(|a| area.actor_binding(a.id) != area.binding())
        .map(|a| (a.id, area.actor_binding(a.id)))
        .collect()
}

/// How many of the population's actors the plan lists: the rest are the
/// zone's field spawns (`world_core::field_spawns::extend` of the listed
/// ones gives the whole population back), or none.
fn listed(area: &Area) -> Result<usize, String> {
    let n = area.actors().len();
    let all = sources_of(area, area.actors());
    if world_core::field_spawns::zone_spawns(area.binding().area_ordinal)
        .next()
        .is_none()
    {
        return Ok(n);
    }
    for k in 0..n {
        let base = &area.actors()[..k];
        let sources = sources_of(area, base);
        if (k == 0 && area.spawn().is_none()) || sources.len() != all.len() {
            continue;
        }
        let Ok(base) =
            Area::with_actor_sources(area.binding(), base.to_vec(), area.spawn(), sources)
        else {
            continue;
        };
        if world_core::field_spawns::extend(&base)?.as_ref() == Some(area) {
            return Ok(k);
        }
    }
    Ok(n)
}

/// The population's plan. Fails when a field cannot be written as authored
/// data (an actor source bound to neither the population's tables nor this
/// install's).
pub fn export_area(area: &Area, world: &CollisionWorld, names: Names) -> Result<String, String> {
    let table = EntityNames::decode(names.entities).map_err(|e| e.to_string())?;
    let b = area.binding();
    let current = Binding {
        entity_source: fingerprint(names.entities),
        area_source: fingerprint(names.areas),
        ..b
    };
    let mut out = format!("{AREA}\n");
    out += "# Authored population (world_core::area). The bake reads each actor's name and\n";
    out += "# source row from the install, its height from the bundle's collision (the floor\n";
    out += "# within 0.6 m of the hint), the scene and the source fingerprints.\n";
    let _ = writeln!(out, "ordinal {}", b.area_ordinal);
    if b.entity_slot != zone_slot(u32::from(b.area_ordinal)) {
        let _ = writeln!(out, "slot {}", b.entity_slot);
    }
    if let Some(s) = area.spawn() {
        let _ = writeln!(out, "spawn {} {} {}", s.x, s.y, s.z);
    }
    if b.entity_source != current.entity_source {
        let _ = writeln!(out, "entity-revision {:016x}", b.entity_source);
    }
    if b.area_source != current.area_source {
        let _ = writeln!(out, "area-revision {:016x}", b.area_source);
    }
    out += "# id role x floor z radius height [current] [row=N name=...]\n";
    let k = listed(area)?;
    for a in &area.actors()[..k] {
        let source = area.actor_binding(a.id);
        let role = match a.role {
            Role::Hostile => "hostile",
            Role::Interactable => "interactable",
        };
        let _ = write!(
            out,
            "0x{:08x} {role} {} {} {} {} {}",
            a.id,
            a.home.x,
            floor_hint(world, a.home),
            a.home.z,
            a.radius,
            a.height
        );
        if source != b {
            if source != current {
                return Err(format!(
                    "actor {:#010x} is bound to a source revision that is neither the population's nor this install's",
                    a.id
                ));
            }
            out += " current";
        }
        let derived = unique(&table, a.id)
            .is_some_and(|r| r.row as u32 == a.source_row && r.name_bytes == a.name.as_bytes());
        if !derived {
            let _ = write!(out, " row={} name={}", a.source_row, a.name);
        }
        out.push('\n');
    }
    if k < area.actors().len() {
        out += "field-spawns\n";
    }
    Ok(out)
}

/// Bake a population plan: `scene` is the bundle's zone identity, `world`
/// its collision. Every listed actor must resolve.
pub fn bake_area(
    text: &str,
    scene: u64,
    world: &CollisionWorld,
    names: Names,
) -> Result<Area, String> {
    bake_area_inner(text, scene, world, names, None)
}

/// A listed actor [`bake_area_leaving_out`] left out of the population.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeftOut {
    pub id: u32,
    /// The plan line that lists it; 0 for a field spawn (`field-spawns`).
    pub line: usize,
    pub reason: String,
}

/// A listed actor [`bake_area_leaving_out`] found again on an install whose
/// entity-name table numbers it differently: by its identity
/// (`actor_identity`: its name and its rank among the rows of that name) or,
/// with none, by its LandSandBoat name (`world_core::lsb_npcs`, the copied
/// npc_list). The actor keeps its id (the engine's rules and tables name
/// it); its row and name are that row's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resolved {
    pub id: u32,
    /// The plan line that lists it.
    pub line: usize,
    /// The id of the row it was found at in this install's table.
    pub install_id: u32,
    pub row: u32,
    pub name: String,
    pub how: How,
}

/// How a [`Resolved`] actor was found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    /// Its rank among an unchanged count of rows of its name.
    Rank,
    /// The count of rows of its name changed: the nearest of them.
    Nearest,
    /// Its LandSandBoat name (an actor the identity table does not list).
    LandSandBoat,
}
impl How {
    pub fn word(self) -> &'static str {
        match self {
            How::Rank => "by its rank among the rows of its name",
            How::Nearest => "by the nearest row of its name (their count changed)",
            How::LandSandBoat => "by its LandSandBoat name",
        }
    }
}

/// The name LandSandBoat gives `id`: a town NPC's (`lsb_npcs::row`, an
/// underscore read as a space), else a field NPC's (`lsb_npcs::field_name`).
fn expected_name(id: u32) -> Option<String> {
    world_core::lsb_npcs::row(id)
        .map(|r| r.name.replace('_', " "))
        .or_else(|| world_core::lsb_npcs::field_name(id).map(str::to_owned))
}

/// The row of `table` named as LandSandBoat names `id`. A town NPC's name
/// must name exactly one row. A field NPC's name may name several (two
/// books of one zone share a name): the row whose id is nearest `id` is
/// taken, the higher on a tie (a later client inserts rows, which moves ids
/// up), leaving out the rows other listed actors keep by id (`settled`) and
/// the rows already given to an actor (`taken`, by row number).
fn by_name<'a>(
    table: &'a EntityNames<'a>,
    id: u32,
    settled: &BTreeSet<u32>,
    taken: &BTreeSet<u32>,
) -> Option<&'a formats::entity_names::EntityName<'a>> {
    let wanted = expected_name(id)?;
    let named =
        |r: &&formats::entity_names::EntityName| r.id > 3 && r.name_bytes == wanted.as_bytes();
    if world_core::lsb_npcs::row(id).is_some() {
        let mut rows = table.rows().iter().filter(named);
        let row = rows.next()?;
        return rows.next().is_none().then_some(row);
    }
    table
        .rows()
        .iter()
        .filter(named)
        .filter(|r| r.id == id || !settled.contains(&r.id))
        .filter(|r| !taken.contains(&(r.row as u32)))
        .filter(|r| table.candidates(r.id).count() == 1)
        .min_by_key(|r| (r.id.abs_diff(id), std::cmp::Reverse(r.id)))
}

/// [`bake_area`] for an install that may differ from the one the plans were
/// written against. A listed actor the identity table lists
/// (`actor_identity`) is the install's row of its name and rank there: when
/// that is not the row its id names (a later client's inserted rows moved
/// the ids), it keeps its id, takes that row and name, and is returned
/// as [`Resolved`]. An actor the table does not list, or whose name the
/// install no longer holds, whose id is not one named row of the install's
/// entity-name table (a patched table renamed, removed or duplicated it) is
/// looked for by its LandSandBoat name ([`by_name`]): found once, it keeps
/// its id and takes that row and name, and is returned
/// as [`Resolved`]. Otherwise, or when its id is in `leave_out` (the
/// caller's: e.g. its rig did not bake; a field spawn `field-spawns` adds is
/// left out too), it is left out of the population instead of failing the
/// area, and returned with the reason. An actor the plan gives its row and
/// name (`row=`/`name=`) never needs the table. With nothing resolved or
/// left out the population is exactly [`bake_area`]'s.
pub fn bake_area_leaving_out(
    text: &str,
    scene: u64,
    world: &CollisionWorld,
    names: Names,
    leave_out: &BTreeMap<u32, String>,
) -> Result<(Area, Vec<LeftOut>, Vec<Resolved>), String> {
    let (mut left, mut resolved) = (Vec::new(), Vec::new());
    let area = bake_area_inner(
        text,
        scene,
        world,
        names,
        Some((leave_out, &mut left, &mut resolved)),
    )?;
    Ok((area, left, resolved))
}

/// A plan's text without the lines that name a left-out actor first (the
/// presentation's and loot's per-actor rows) or as an objective `target`.
/// The first (magic) line and every other line are kept as they are.
pub fn without_actors(text: &str, ids: &BTreeSet<u32>) -> String {
    let mut out = String::with_capacity(text.len());
    for (n, line) in text.split_inclusive('\n').enumerate() {
        let words: Vec<_> = line.split_whitespace().collect();
        let named = match words.as_slice() {
            ["target", id] => number(id).ok(),
            [id, ..] => number(id).ok(),
            _ => None,
        };
        if n == 0 || !named.is_some_and(|id| ids.contains(&id)) {
            out += line;
        }
    }
    out
}

/// ENGINE-AUTHORED: an objective plan for an install on which some listed
/// actors were left out (`left`). The plan loses their `target` lines
/// ([`without_actors`]); when none is left, the hostile actors nearest the
/// giver stand in, as many as the plan listed, so the area keeps a hunt of
/// the plan's count and reward. Returns the plan text and the stand-ins
/// (empty when the plan kept a target of its own). Fails, naming the cause,
/// when the giver itself was left out or the area has no hostile actor.
pub fn objective_on_this_install(
    text: &str,
    area: &Area,
    left: &BTreeSet<u32>,
) -> Result<(String, Vec<u32>), String> {
    let targets = |t: &str| {
        t.lines()
            .filter(|l| matches!(l.split_whitespace().next(), Some("target")))
            .count()
    };
    let mut kept = without_actors(text, left);
    let listed = targets(text);
    let giver = text
        .lines()
        .find_map(|l| match l.split_whitespace().collect::<Vec<_>>()[..] {
            ["giver", id] => number(id).ok(),
            _ => None,
        })
        .ok_or("the plan names no giver")?;
    let home = area
        .actor(giver)
        .ok_or_else(|| {
            format!("the giver {giver:#010x} is not in this install's population (left out)")
        })?
        .home;
    if left.is_empty() || listed == 0 || targets(&kept) > 0 {
        return Ok((kept, Vec::new()));
    }
    let mut hostile: Vec<_> = area
        .actors()
        .iter()
        .filter(|a| a.role == Role::Hostile)
        .map(|a| (a.home.distance_squared(home), a.id))
        .collect();
    hostile.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let stand_ins: Vec<u32> = hostile.iter().take(listed).map(|h| h.1).collect();
    if stand_ins.is_empty() {
        return Err("every target was left out and the area has no other hostile actor".into());
    }
    if !kept.ends_with('\n') {
        kept.push('\n');
    }
    for id in &stand_ins {
        let _ = writeln!(kept, "target 0x{id:08x}");
    }
    Ok((kept, stand_ins))
}

type LeaveOut<'a> = Option<(
    &'a BTreeMap<u32, String>,
    &'a mut Vec<LeftOut>,
    &'a mut Vec<Resolved>,
)>;

fn bake_area_inner(
    text: &str,
    scene: u64,
    world: &CollisionWorld,
    names: Names,
    mut leave: LeaveOut,
) -> Result<Area, String> {
    let table = EntityNames::decode(names.entities).map_err(|e| e.to_string())?;
    let areas = AreaNames::decode(names.areas).map_err(|e| e.to_string())?;
    let (mut ordinal, mut slot, mut spawn) = (None, None, None);
    let (mut entity_revision, mut area_revision, mut grow) = (None, None, false);
    let mut rows = Vec::new();
    let mut taken = BTreeSet::new();
    for (n, line) in lines(text, AREA)? {
        let f: Vec<_> = line.split_whitespace().collect();
        if grow {
            return Err(format!("line {n}: field-spawns must be the last line"));
        }
        match (f[0], f.len()) {
            ("ordinal", 2) => ordinal = Some(at(n, number(f[1]))?),
            ("slot", 2) => slot = Some(at(n, number(f[1]))?),
            ("spawn", 4) => {
                let (x, z) = (at(n, float(f[1]))?, at(n, float(f[3]))?);
                // `~<y>`: the floor within 0.6 m of the hint, so a start a
                // source gives slightly above the floor stands on it.
                let y = match f[2].strip_prefix('~') {
                    Some(hint) => {
                        let hint = at(n, float(hint))?;
                        floor(world, Vec3::new(x, hint, z), hint)
                            .ok_or_else(|| format!("line {n}: no floor within 0.6 m of the hint"))?
                    }
                    None => at(n, float(f[2]))?,
                };
                spawn = Some(Vec3::new(x, y, z))
            }
            ("entity-revision", 2) => entity_revision = Some(at(n, hex64(f[1]))?),
            ("area-revision", 2) => area_revision = Some(at(n, hex64(f[1]))?),
            ("field-spawns", 1) => grow = true,
            (_, 7..) => rows.push((n, line)),
            _ => return Err(format!("line {n}: unknown plan line {line:?}")),
        }
    }
    let ordinal = u16::try_from(ordinal.ok_or("the plan names no ordinal")?)
        .map_err(|_| "ordinal exceeds u16")?;
    match table.inferred_area(&areas) {
        Some(a) if a.ordinal == ordinal => {}
        _ => return Err("the install's entity-name table is not this area's".into()),
    }
    let entity_slot = slot.unwrap_or(zone_slot(u32::from(ordinal)));
    let (ruled_entities, ruled_areas) = ruled_sources(ordinal, entity_slot);
    // Every other area keeps the reference install's tables as its identity
    // (`actor_identity::reference_sources`): a client update that changes a
    // name table (one NPC added anywhere in the zone, one new zone) changes
    // neither the area nor what world_core's rules check of it. Its actors'
    // rows and names are still this install's, found by their identity.
    let (reference_entities, reference_areas) = identity::reference_sources(entity_slot);
    let binding = Binding {
        scene,
        area_ordinal: ordinal,
        entity_slot,
        entity_source: entity_revision
            .or(ruled_entities)
            .or(reference_entities)
            .unwrap_or(fingerprint(names.entities)),
        area_source: area_revision
            .or(ruled_areas)
            .or(reference_areas)
            .unwrap_or(fingerprint(names.areas)),
    };
    let current = Binding {
        entity_source: fingerprint(names.entities),
        area_source: fingerprint(names.areas),
        ..binding
    };
    // The listed actors this install's table names by id as they are (their
    // identity's row, else the name LandSandBoat gives them, or they have
    // neither): their rows are theirs.
    let settled: BTreeSet<u32> = rows
        .iter()
        .filter_map(|(_, l)| number(l.split_whitespace().next()?).ok())
        .filter(|id| match identity::lookup(entity_slot, *id) {
            Some(want) => matches!(
                identity::resolve(&table, *id, want, &BTreeSet::new()),
                Some((_, identity::Found::Id))
            ),
            None => unique(&table, *id)
                .is_some_and(|r| expected_name(*id).is_none_or(|n| r.name_bytes == n.as_bytes())),
        })
        .collect();
    // Whether the plan's sources are a revision of their own, which a
    // `current` actor is read against.
    let revised =
        entity_revision.or(ruled_entities).is_some() || area_revision.or(ruled_areas).is_some();
    let mut actors = Vec::with_capacity(rows.len());
    let mut sources = BTreeMap::new();
    for (n, line) in rows {
        let (head, name) = match line.find(" name=") {
            Some(i) => (&line[..i], Some(&line[i + 6..])),
            None => (line, None),
        };
        let f: Vec<_> = head.split_whitespace().collect();
        let id = at(n, number(f[0]))?;
        let role = match f[1] {
            "hostile" => Role::Hostile,
            "interactable" => Role::Interactable,
            r => return Err(format!("line {n}: unknown role {r:?}")),
        };
        let (x, z) = (at(n, float(f[2]))?, at(n, float(f[4]))?);
        let y = match f[3].strip_prefix('=') {
            Some(exact) => at(n, float(exact))?,
            None => {
                let hint = at(n, float(f[3]))?;
                floor(world, Vec3::new(x, hint, z), hint)
                    .ok_or_else(|| format!("line {n}: no floor within 0.6 m of the hint"))?
            }
        };
        let (mut row, mut is_current) = (None, false);
        for flag in &f[7..] {
            match flag.split_once('=') {
                None if *flag == "current" => is_current = true,
                Some(("row", r)) => row = Some(at(n, number(r))?),
                _ => return Err(format!("line {n}: unknown actor flag {flag:?}")),
            }
        }
        if let Some((wanted, left, _)) = leave.as_mut() {
            if let Some(reason) = wanted.get(&id) {
                left.push(LeftOut {
                    id,
                    line: n,
                    reason: reason.clone(),
                });
                continue;
            }
        }
        let (source_row, name) = match (row, name) {
            (Some(row), Some(name)) => (row, name.to_owned()),
            (None, None) => {
                // On another install (a tolerant bake) an actor the identity
                // table lists is the row of its name and rank there.
                let want = leave
                    .is_some()
                    .then(|| identity::lookup(entity_slot, id))
                    .flatten();
                let known = want.and_then(|want| identity::resolve(&table, id, want, &taken));
                let mut found = known.map(|k| k.0);
                if let (Some((r, how)), Some((_, _, resolved))) = (known, leave.as_mut()) {
                    if how != identity::Found::Id {
                        resolved.push(Resolved {
                            id,
                            line: n,
                            install_id: r.id,
                            row: r.row as u32,
                            name: String::from_utf8_lossy(r.name_bytes).into_owned(),
                            how: match how {
                                identity::Found::Rank => How::Rank,
                                _ => How::Nearest,
                            },
                        });
                    }
                }
                // Why the identity found nothing, for the row if the
                // LandSandBoat name finds nothing either.
                let missing = leave
                    .is_some()
                    .then(|| identity::lookup(entity_slot, id))
                    .flatten()
                    .filter(|_| known.is_none())
                    .map(|want| identity::why_missing(&table, want));
                if known.is_none() {
                    found = unique(&table, id);
                    // On another install the id may name another NPC (a
                    // later client's inserted row moved the ids after it): a
                    // row that is not the name LandSandBoat gives the actor
                    // is looked for by that name, and kept as it is when the
                    // name is not in the table.
                    let other = leave.is_some()
                        && found.is_some_and(|r| {
                            expected_name(id).is_some_and(|n| r.name_bytes != n.as_bytes())
                        })
                        && by_name(&table, id, &settled, &taken).is_some();
                    if other {
                        found = None;
                    }
                    if let (None, Some((_, left, resolved))) = (found, leave.as_mut()) {
                        found = by_name(&table, id, &settled, &taken);
                        let Some(r) = found else {
                            left.push(LeftOut {
                                id,
                                line: n,
                                reason: missing.clone().unwrap_or_else(|| {
                                    "not one named row of the install's entity-name table, nor its LandSandBoat name".into()
                                }),
                            });
                            continue;
                        };
                        resolved.push(Resolved {
                            id,
                            line: n,
                            install_id: r.id,
                            row: r.row as u32,
                            name: String::from_utf8_lossy(r.name_bytes).into_owned(),
                            how: How::LandSandBoat,
                        });
                    }
                }
                let r = found.ok_or_else(|| {
                    format!("line {n}: {id:#010x} is not one named row of the install's table")
                })?;
                taken.insert(r.row as u32);
                // An actor its identity found keeps the reference install's
                // row (`actor_identity`): the area is numbered alike on every
                // client, as its field spawns are; the install's row only
                // finds the entity (its name, and its id for the events).
                let row = match (want, known) {
                    (Some(want), Some(_)) => want.row,
                    _ => r.row as u32,
                };
                (
                    row,
                    String::from_utf8(r.name_bytes.to_vec()).map_err(|_| "actor name encoding")?,
                )
            }
            _ => return Err(format!("line {n}: row= and name= go together")),
        };
        if is_current {
            if !revised {
                return Err(format!(
                    "line {n}: `current` needs an entity-revision or area-revision"
                ));
            }
            // On an install whose tables are the plan's own revision (an
            // older or other client), a `current` actor is an ordinary one.
            if current != binding {
                sources.insert(id, current);
            }
        }
        actors.push(Actor {
            id,
            source_row,
            name,
            home: Vec3::new(x, y, z),
            radius: at(n, float(f[5]))?,
            height: at(n, float(f[6]))?,
            role,
        });
    }
    let mut area = Area::with_actor_sources(binding, actors, spawn, sources)?;
    if grow {
        area = world_core::field_spawns::extend(&area)?
            .ok_or("field-spawns: the zone has no field spawns to add")?;
        // A field spawn the caller leaves out (its rig did not bake).
        if let Some((wanted, left, _)) = leave.as_mut() {
            let drop: BTreeSet<u32> = area
                .actors()
                .iter()
                .map(|a| a.id)
                .filter(|id| wanted.contains_key(id))
                .collect();
            if !drop.is_empty() {
                let keep: Vec<Actor> = area
                    .actors()
                    .iter()
                    .filter(|a| !drop.contains(&a.id))
                    .cloned()
                    .collect();
                let sources = sources_of(&area, &keep);
                area = Area::with_actor_sources(area.binding(), keep, area.spawn(), sources)?;
                left.extend(drop.into_iter().map(|id| LeftOut {
                    id,
                    line: 0,
                    reason: wanted[&id].clone(),
                }));
            }
        }
    }
    area.validate_scene(scene, world)?;
    world_core::landscapes::validate(&area)?;
    Ok(area)
}

// --------------------------------------------------------------------------
// Presentation

/// The creature rigs a presentation may name: a reference, the rig's path in
/// the package and its fingerprint (`scripts/game-recipe/world-rigs.tsv`, by
/// `<source>@<export rule>`, and `event-creatures.tsv`, by
/// `events/creatures/<file>`).
#[derive(Default)]
pub struct Rigs {
    rows: Vec<(String, String, u64)>,
}
impl Rigs {
    /// `world_rigs` is the recipe (`world-rigs.tsv`) or a package's
    /// `rigs.keys` ([`crate::rig_recipe::Keys`]): what each rig key resolved
    /// to on the install the package was built from, so a rig whose model
    /// file a patch changed is found at the path it was baked to.
    pub fn parse(world_rigs: &str, event_rigs: &str) -> Result<Self, String> {
        let mut rows = Vec::new();
        let keyed = world_rigs.starts_with(crate::rig_recipe::KEYS_HEADER);
        if keyed {
            for k in crate::rig_recipe::Keys::parse(world_rigs)?.0 {
                rows.push((k.key, k.path, k.actual));
            }
        }
        for line in world_rigs
            .lines()
            .filter(|l| !keyed && !l.starts_with('#') && !l.is_empty())
        {
            let f: Vec<_> = line.split('\t').collect();
            if f.len() != 4 {
                return Err(format!("world rigs: expected 4 columns: {line:?}"));
            }
            rows.push((format!("{}@{}", f[2], f[3]), f[1].to_owned(), hex64(f[0])?));
        }
        for line in event_rigs
            .lines()
            .filter(|l| !l.starts_with('#') && !l.is_empty())
        {
            let f: Vec<_> = line.split('\t').collect();
            if f[0] == "identity" {
                continue;
            }
            if f.len() < 2 {
                return Err(format!("event rigs: expected identity and file: {line:?}"));
            }
            let path = format!("events/creatures/{}", f[1]);
            rows.push((path.clone(), path, hex64(f[0])?));
        }
        Ok(Self { rows })
    }
    /// The reference of the rig with this fingerprint: its world-rigs.tsv row
    /// when both tables give it (as the area registries name it).
    pub fn reference(&self, fingerprint: u64) -> Option<&str> {
        self.rows
            .iter()
            .find(|r| r.2 == fingerprint)
            .map(|r| r.0.as_str())
    }
    /// The package path of the rig a reference names.
    pub fn path(&self, reference: &str) -> Option<&str> {
        self.rows
            .iter()
            .find(|r| r.0 == reference)
            .map(|r| r.1.as_str())
    }
}

fn kind_word(kind: Kind) -> &'static str {
    match kind {
        Kind::BundledBat => "bat",
        Kind::AuthoredBook => "authored-book",
        Kind::BundledCreature => "creature",
        Kind::BundledHume => "hume",
        Kind::BundledHumeAlternate => "hume-alternate",
        Kind::RegisteredCreature => "creature:",
        Kind::BundledHumeHostile => "hume-hostile",
        Kind::RegisteredCreatureNpc => "npc-creature:",
        Kind::LandscapeAnchor => "landscape",
    }
}

/// The presentation's plan; `reference` names a registered rig by its
/// fingerprint.
pub fn export_presentation(
    def: &presentation::Definition,
    reference: impl Fn(u64) -> Option<String>,
) -> Result<String, String> {
    let mut out = format!("{PRESENTATION}\n");
    out += "# Authored actor visuals (asset_cache::area_presentation): id kind scale yaw.\n";
    out += "# creature:<rig> / npc-creature:<rig> name a rig of world-rigs.tsv (<source>@<rule>)\n";
    out += "# or event-creatures.tsv (events/creatures/<file>); the bake reads its identity\n";
    out += "# from the baked rig, and the bat and Hume identities from the bundle.\n";
    for b in def.bindings() {
        let mut kind = kind_word(b.kind).to_owned();
        if kind.ends_with(':') {
            kind += &reference(b.model)
                .ok_or_else(|| format!("no rig row gives fingerprint {:016x}", b.model))?;
        }
        let _ = writeln!(out, "0x{:08x} {kind} {} {}", b.id, b.scale, b.yaw);
    }
    Ok(out)
}

/// Bake a presentation plan. `bat` and `hume` give the bundle's creature and
/// character identities (asked for only when a binding uses them), `rig` the
/// identity of a referenced rig.
pub fn bake_presentation(
    text: &str,
    area: &Area,
    bat: impl FnOnce() -> Result<u64, String>,
    hume: impl FnOnce() -> Result<u64, String>,
    rig: impl Fn(&str) -> Result<u64, String>,
) -> Result<presentation::Definition, String> {
    let mut bindings = Vec::new();
    for (n, line) in lines(text, PRESENTATION)? {
        let f: Vec<_> = line.split_whitespace().collect();
        if f.len() != 4 {
            return Err(format!("line {n}: expected id kind scale yaw"));
        }
        let (kind, model) = match f[1] {
            "bat" => (Kind::BundledBat, 0),
            "creature" => (Kind::BundledCreature, 0),
            "authored-book" => (Kind::AuthoredBook, 0),
            "landscape" => (Kind::LandscapeAnchor, 0),
            "hume" => (Kind::BundledHume, 0),
            "hume-alternate" => (Kind::BundledHumeAlternate, 0),
            "hume-hostile" => (Kind::BundledHumeHostile, 0),
            k => match k
                .strip_prefix("creature:")
                .map(|r| (Kind::RegisteredCreature, r))
                .or_else(|| {
                    k.strip_prefix("npc-creature:")
                        .map(|r| (Kind::RegisteredCreatureNpc, r))
                }) {
                Some((kind, reference)) => (kind, at(n, rig(reference))?),
                None => return Err(format!("line {n}: unknown kind {k:?}")),
            },
        };
        bindings.push(presentation::Binding {
            id: at(n, number(f[0]))?,
            kind,
            model,
            scale: at(n, float(f[2]))?,
            yaw: at(n, float(f[3]))?,
        });
    }
    let bat = if bindings
        .iter()
        .any(|b| matches!(b.kind, Kind::BundledBat | Kind::BundledCreature))
    {
        bat()?
    } else {
        0
    };
    let hume = if bindings.iter().any(|b| {
        matches!(
            b.kind,
            Kind::BundledHume | Kind::BundledHumeAlternate | Kind::BundledHumeHostile
        )
    }) {
        hume()?
    } else {
        0
    };
    presentation::Definition::new_with_hume(area, bat, hume, bindings)
}

/// The field spawns a population plan grows by (`field-spawns`, as
/// `world_core::field_spawns::extend` adds them) that its presentation plan
/// has no line for. Without one the area does not bake.
pub fn field_spawns_without_look(area: &str, presentation: &str) -> Result<Vec<u32>, String> {
    let (mut ordinal, mut grow) = (None, false);
    let (mut ids, mut rows) = (BTreeSet::new(), BTreeSet::new());
    for (n, line) in lines(area, AREA)? {
        let f: Vec<_> = line.split_whitespace().collect();
        match f[0] {
            "ordinal" if f.len() == 2 => ordinal = Some(at(n, number(f[1]))?),
            "field-spawns" => grow = true,
            _ if f.len() >= 7 => {
                let id = at(n, number(f[0]))?;
                let row = f[7..].iter().find_map(|w| w.strip_prefix("row="));
                ids.insert(id);
                rows.insert(match row {
                    Some(row) => at(n, number(row))?,
                    None => id & 0xfff,
                });
            }
            _ => {}
        }
    }
    let zone = u16::try_from(ordinal.ok_or("the plan names no ordinal")?)
        .map_err(|_| "ordinal exceeds u16")?;
    let mut added = Vec::new();
    if grow {
        for s in world_core::field_spawns::zone_spawns(zone) {
            if ids.len() + added.len() < world_core::area::MAX_ACTORS
                && !ids.contains(&s.id)
                && rows.insert(s.source_row)
            {
                added.push(s.id);
            }
        }
    }
    let mut shown = BTreeSet::new();
    for (n, line) in lines(presentation, PRESENTATION)? {
        let id = line.split_whitespace().next().unwrap_or_default();
        shown.insert(at(n, number(id))?);
    }
    added.retain(|id| !shown.contains(id));
    Ok(added)
}

/// The presentation plan with a line for each of `ids`, field spawns without
/// one: the rig and scale of the monster model table, in id order.
pub fn with_field_looks(presentation: &str, ids: &[u32], rigs: &Rigs) -> Result<String, String> {
    let models = crate::monster_models::table()?;
    let (mut head, mut rows) = (String::new(), BTreeMap::new());
    for line in presentation.lines() {
        match line.split_whitespace().next().map(number) {
            Some(Ok(id)) => {
                rows.insert(id, line.to_owned());
            }
            _ => {
                head += line;
                head.push('\n');
            }
        }
    }
    for id in ids {
        let spawn = world_core::field_spawns::spawn(*id).ok_or("not a field spawn")?;
        let model = crate::monster_models::lookup_field(
            &models,
            &spawn.name,
            crate::monster_models::field_model(*id),
        )
        .ok_or_else(|| format!("{id:#010x} {}: no monster model row", spawn.name))?;
        let rig = rigs.reference(model.identity).ok_or_else(|| {
            format!(
                "{id:#010x} {}: no rig row gives fingerprint {:016x}",
                spawn.name, model.identity
            )
        })?;
        rows.insert(*id, format!("0x{id:08x} creature:{rig} {} 0", model.scale));
    }
    for line in rows.values() {
        head += line;
        head.push('\n');
    }
    Ok(head)
}

// --------------------------------------------------------------------------
// Objective, loot, shop

pub fn export_objective(def: &area_objective::Definition) -> String {
    let mut out = format!("{OBJECTIVE}\n");
    out += "# Authored objective (world_core::area_objective): giver, kills required,\n";
    out += "# EXP reward, the equipment reward flag and the target actors.\n";
    let _ = writeln!(out, "giver 0x{:08x}", def.giver());
    let _ = writeln!(out, "required {}", def.required());
    let _ = writeln!(out, "reward {}", def.reward());
    if def.equipment_reward() {
        out += "equipment-reward\n";
    }
    for t in def.targets() {
        let _ = writeln!(out, "target 0x{t:08x}");
    }
    out
}

pub fn bake_objective(text: &str, area: &Area) -> Result<area_objective::Definition, String> {
    let (mut giver, mut required, mut reward, mut equipment) = (None, None, None, false);
    let mut targets = Vec::new();
    for (n, line) in lines(text, OBJECTIVE)? {
        let f: Vec<_> = line.split_whitespace().collect();
        match (f[0], f.len()) {
            ("giver", 2) => giver = Some(at(n, number(f[1]))?),
            ("required", 2) => {
                required =
                    Some(u16::try_from(at(n, number(f[1]))?).map_err(|_| "required exceeds u16")?)
            }
            ("reward", 2) => reward = Some(at(n, number(f[1]))?),
            ("equipment-reward", 1) => equipment = true,
            ("target", 2) => targets.push(at(n, number(f[1]))?),
            _ => return Err(format!("line {n}: unknown plan line {line:?}")),
        }
    }
    let def = area_objective::Definition::new(
        area,
        giver.ok_or("the plan names no giver")?,
        targets,
        required.ok_or("the plan names no required count")?,
        reward.ok_or("the plan names no reward")?,
    )?;
    if equipment {
        def.with_equipment_reward()
    } else {
        Ok(def)
    }
}

pub fn export_loot(def: &area_loot::Definition) -> String {
    let mut out = format!("{LOOT}\n");
    out += "# Authored drops (world_core::area_loot): actor material-item-id count.\n";
    for d in def.offers() {
        let _ = writeln!(out, "0x{:08x} {} {}", d.actor, d.material as u32, d.count);
    }
    out
}

pub fn bake_loot(text: &str, area: &Area) -> Result<area_loot::Definition, String> {
    let mut offers = Vec::new();
    for (n, line) in lines(text, LOOT)? {
        let f: Vec<_> = line.split_whitespace().collect();
        if f.len() != 3 {
            return Err(format!("line {n}: expected actor material count"));
        }
        offers.push(area_loot::Drop {
            actor: at(n, number(f[0]))?,
            material: at(n, area_loot::Material::decode(at(n, number(f[1]))?))?,
            count: u16::try_from(at(n, number(f[2]))?).map_err(|_| "count exceeds u16")?,
        });
    }
    area_loot::Definition::new(area, offers)
}

/// The rules identity a shop file binds (bytes 24..32).
fn shop_rules(bytes: &[u8]) -> u64 {
    u64::from_le_bytes(bytes[24..32].try_into().unwrap())
}

pub fn export_shop(def: &area_shop::Definition, area: &Area) -> Result<String, String> {
    let mut out = format!("{SHOP}\n");
    out += "# Authored shop (world_core::area_shop): the shopkeeper, then item buy sell.\n";
    out += "# `rules` keeps a historical rules identity the engine still accepts.\n";
    let _ = writeln!(out, "actor 0x{:08x}", def.actor());
    let fresh = area_shop::Definition::new(area, def.actor(), def.offers().to_vec())?;
    let saved = shop_rules(&def.encode());
    if saved != shop_rules(&fresh.encode()) {
        let _ = writeln!(out, "rules {saved:016x}");
    }
    for o in def.offers() {
        let _ = writeln!(out, "{} {} {}", o.item as u32, o.buy, o.sell);
    }
    Ok(out)
}

pub fn bake_shop(text: &str, area: &Area) -> Result<area_shop::Definition, String> {
    let (mut actor, mut rules) = (None, None);
    let mut offers = Vec::new();
    for (n, line) in lines(text, SHOP)? {
        let f: Vec<_> = line.split_whitespace().collect();
        match (f[0], f.len()) {
            ("actor", 2) => actor = Some(at(n, number(f[1]))?),
            ("rules", 2) => rules = Some(at(n, hex64(f[1]))?),
            (_, 3) => offers.push(area_shop::Offer {
                item: at(n, world_core::inventory::Item::decode(at(n, number(f[0]))?))?,
                buy: at(n, number(f[1]))?,
                sell: at(n, number(f[2]))?,
            }),
            _ => return Err(format!("line {n}: unknown plan line {line:?}")),
        }
    }
    let def = area_shop::Definition::new(area, actor.ok_or("the plan names no actor")?, offers)?;
    let Some(rules) = rules else {
        return Ok(def);
    };
    // A historical rules identity: the same offers bound to it, accepted
    // only as the engine's reader accepts it.
    let mut bytes = def.encode();
    bytes[24..32].copy_from_slice(&rules.to_le_bytes());
    let end = bytes.len() - 8;
    let check = fingerprint(&bytes[..end]);
    bytes[end..].copy_from_slice(&check.to_le_bytes());
    area_shop::Definition::decode(&bytes, area)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entities() -> Vec<u8> {
        let mut b = Vec::new();
        for (id, name) in [
            (0u32, "none"),
            (0x1003001, "Fixture"),
            (0x1003002, "Other"),
            (0x1003003, "Giver"),
            (0x1003004, "Ambiguous"),
            (0x1003004, "Alternative"),
        ] {
            let mut row = [0; 32];
            row[..name.len()].copy_from_slice(name.as_bytes());
            row[28..].copy_from_slice(&id.to_le_bytes());
            b.extend(row);
        }
        b
    }
    /// A synthetic indexed area-name envelope (no owned payload), naming
    /// area 3 as the fixture entities' area.
    fn areas() -> Vec<u8> {
        let rows: Vec<Vec<u8>> = (0..298)
            .map(|i| {
                let name = match i {
                    0 => "unknown",
                    3 => "Fixture zone",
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
    /// Two floors: the ground at y=0 and a deck at y=3 over x > 0.
    fn world() -> CollisionWorld {
        CollisionWorld::new([
            [[-10., 0., -10.], [-10., 0., 10.], [10., 0., 10.]],
            [[-10., 0., -10.], [10., 0., 10.], [10., 0., -10.]],
            [[1., 3., -10.], [1., 3., 10.], [10., 3., 10.]],
            [[1., 3., -10.], [10., 3., 10.], [10., 3., -10.]],
        ])
    }
    fn actor(id: u32, row: u32, name: &str, home: Vec3, role: Role) -> Actor {
        Actor {
            id,
            source_row: row,
            name: name.into(),
            home,
            radius: 0.3,
            height: 1.8,
            role,
        }
    }
    fn population(entities: &[u8], areas: &[u8]) -> Area {
        Area::new_with_spawn(
            Binding {
                scene: 71,
                area_ordinal: 3,
                entity_slot: 6723,
                entity_source: fingerprint(entities),
                area_source: fingerprint(areas),
            },
            vec![
                actor(
                    0x1003001,
                    1,
                    "Fixture",
                    Vec3::new(-5., 0., 2.25),
                    Role::Hostile,
                ),
                actor(
                    0x1003002,
                    2,
                    "Other",
                    Vec3::new(5., 3., -4.125),
                    Role::Hostile,
                ),
                actor(
                    0x1003003,
                    3,
                    "Giver",
                    Vec3::new(-5., 0., -5.),
                    Role::Interactable,
                ),
            ],
            Vec3::new(-2., 0., 0.5),
        )
        .unwrap()
    }

    #[test]
    fn a_patched_table_leaves_out_one_actor_and_nothing_else() {
        let (e, a) = (entities(), areas());
        let names = Names {
            entities: &e,
            areas: &a,
        };
        let area = population(&e, &a);
        let plan = export_area(&area, &world(), names).unwrap();
        let none = BTreeMap::new();
        // Nothing to leave out: exactly the strict bake (the reference
        // install's outputs are unchanged).
        let (same, left, _) = bake_area_leaving_out(&plan, 71, &world(), names, &none).unwrap();
        assert!(left.is_empty());
        assert_eq!(same.encode(), area.encode());
        // A later table renamed "Other"'s row to an id the plan does not
        // name: the strict bake refuses, the tolerant one leaves it out.
        let patched: Vec<u8> = {
            let mut p = e.clone();
            let at = 2 * 32 + 28;
            p[at..at + 4].copy_from_slice(&0x1003009u32.to_le_bytes());
            p
        };
        let names = Names {
            entities: &patched,
            areas: &a,
        };
        assert!(bake_area(&plan, 71, &world(), names).is_err());
        let (fewer, left, _) = bake_area_leaving_out(&plan, 71, &world(), names, &none).unwrap();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].id, 0x1003002);
        assert!(left[0].reason.contains("entity-name table"));
        assert_eq!(
            fewer.actors().iter().map(|a| a.id).collect::<Vec<_>>(),
            [0x1003001, 0x1003003]
        );
        // The caller's own reasons (a rig that did not bake) too.
        let rig = BTreeMap::from([(0x1003001, "its rig did not bake".to_owned())]);
        let names = Names {
            entities: &e,
            areas: &a,
        };
        let (fewer, left, _) = bake_area_leaving_out(&plan, 71, &world(), names, &rig).unwrap();
        assert_eq!(
            (left[0].id, left[0].reason.as_str()),
            (0x1003001, "its rig did not bake")
        );
        assert_eq!(fewer.actors().len(), 2);
        // The other plans drop the left-out actor's rows.
        let presentation =
            format!("{PRESENTATION}\n# c\n0x01003001 bat 1 0\n0x01003003 hume 1 0\n");
        let ids = BTreeSet::from([0x1003001]);
        assert_eq!(
            without_actors(&presentation, &ids),
            format!("{PRESENTATION}\n# c\n0x01003003 hume 1 0\n")
        );
        let objective = format!(
            "{OBJECTIVE}\ngiver 0x01003003\nrequired 1\ntarget 0x01003001\ntarget 0x01003002\n"
        );
        assert_eq!(
            without_actors(&objective, &ids),
            format!("{OBJECTIVE}\ngiver 0x01003003\nrequired 1\ntarget 0x01003002\n")
        );
    }

    #[test]
    fn a_field_npc_a_later_client_renumbered_is_found_by_its_landsandboat_name() {
        // A field NPC of the copied LandSandBoat names (in-tree data) whose
        // zone has a verified landscape, in a synthetic name table.
        let (id, wanted) = world_core::lsb_npcs::FIELD_NAMES
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| {
                let (id, name) = l.split_once('\t')?;
                Some((u32::from_str_radix(id.strip_prefix("0x")?, 16).ok()?, name))
            })
            .next()
            .unwrap();
        let zone = (id >> 12) & 0xfff;
        let a = areas();
        let table = |rows: &[(u32, &str)]| {
            let mut b = Vec::new();
            for (id, name) in [(0u32, "none")].iter().chain(rows) {
                let mut row = [0; 32];
                row[..name.len()].copy_from_slice(name.as_bytes());
                row[28..].copy_from_slice(&id.to_le_bytes());
                b.extend(row);
            }
            b
        };
        let scene = world_core::landscapes::VERIFIED
            .iter()
            .find(|d| u32::from(d.area) == zone)
            .map_or(71, |d| d.scene);
        let plan = format!(
            "{AREA}\nordinal {zone}\nspawn -2 0 0.5\n0x{id:08x} interactable -5 0 -5 0.3 1.8\n"
        );
        let none = BTreeMap::new();
        let bake = |e: &[u8]| {
            let names = Names {
                entities: e,
                areas: &a,
            };
            bake_area_leaving_out(&plan, scene, &world(), names, &none).unwrap()
        };
        // The install the plan was written against: nothing to resolve.
        let (_, left, resolved) = bake(&table(&[(id, wanted), (id + 1, wanted)]));
        assert!(left.is_empty() && resolved.is_empty());
        // A later client: the id is a blank row, and two rows after it hold
        // the name. The nearest is taken.
        let (area, left, resolved) = bake(&table(&[(id, ""), (id + 1, wanted), (id + 2, wanted)]));
        assert!(left.is_empty());
        assert_eq!(resolved[0].install_id, id + 1);
        assert_eq!(
            (area.actors()[0].id, area.actors()[0].name.as_str()),
            (id, wanted)
        );
        // The id now names somebody else, and the NPC is one higher.
        let (area, _, resolved) = bake(&table(&[(id, "Somebody else"), (id + 1, wanted)]));
        assert_eq!(resolved[0].install_id, id + 1);
        assert_eq!(area.actors()[0].name, wanted);
        // The id names somebody else and the name is nowhere: kept as it is.
        let (area, left, resolved) = bake(&table(&[(id, "Somebody else")]));
        assert!(left.is_empty() && resolved.is_empty());
        assert_eq!(area.actors()[0].name, "Somebody else");
    }

    #[test]
    fn an_objective_whose_targets_were_all_left_out_takes_the_nearest_hostiles() {
        let (e, a) = (entities(), areas());
        let area = population(&e, &a);
        let plan = format!(
            "{OBJECTIVE}\ngiver 0x01003003\nrequired 1\nreward 100\ntarget 0x01003008\ntarget 0x01003001\n"
        );
        // Nothing left out, or a target of its own kept: no stand-in.
        let none = BTreeSet::new();
        assert_eq!(
            objective_on_this_install(&plan, &area, &none).unwrap(),
            (plan.clone(), vec![])
        );
        let one = BTreeSet::from([0x1003008]);
        let (text, stand_ins) = objective_on_this_install(&plan, &area, &one).unwrap();
        assert!(stand_ins.is_empty());
        assert_eq!(bake_objective(&text, &area).unwrap().targets(), [0x1003001]);
        // Every listed target left out: the hostile nearest the giver.
        let gone =
            format!("{OBJECTIVE}\ngiver 0x01003003\nrequired 1\nreward 100\ntarget 0x01003008\n");
        let (text, stand_ins) = objective_on_this_install(&gone, &area, &one).unwrap();
        assert_eq!(stand_ins, [0x1003001]);
        assert_eq!(bake_objective(&text, &area).unwrap().targets(), [0x1003001]);
        // The giver left out: refused with the cause.
        let no_giver = gone.replace("0x01003003", "0x01003009");
        let why = objective_on_this_install(&no_giver, &area, &one).unwrap_err();
        assert!(why.contains("giver"), "{why}");
    }

    #[test]
    fn an_actor_whose_id_moved_is_found_again_by_its_landsandboat_name() {
        // A town NPC of the copied LandSandBoat npc_list (in-tree data), in
        // a synthetic name table of its zone.
        let npc = world_core::lsb_npcs::rows()
            .iter()
            .find(|r| {
                r.zone > 0
                    && r.zone < 256
                    && r.zone != 133
                    && r.id >> 12 == 0x1000 | u32::from(r.zone)
                    && world_core::lsb_npcs::row(r.id) == Some(r)
                    && !r.name.is_empty()
                    && r.name.len() < 28
                    && r.name.is_ascii()
            })
            .expect("a town NPC");
        let wanted = npc.name.replace('_', " ");
        let table = |rows: &[(u32, &str)]| {
            let mut b = Vec::new();
            for (id, name) in [(0u32, "none")].iter().chain(rows) {
                let mut row = [0; 32];
                row[..name.len()].copy_from_slice(name.as_bytes());
                row[28..].copy_from_slice(&id.to_le_bytes());
                b.extend(row);
            }
            b
        };
        let a = areas();
        let scene = world_core::landscapes::VERIFIED
            .iter()
            .find(|d| d.area == npc.zone)
            .map_or(71, |d| d.scene);
        let plan = format!(
            "{AREA}\nordinal {}\nspawn -2 0 0.5\n0x{:08x} interactable -5 0 -5 0.3 1.8\n",
            npc.zone, npc.id
        );
        let none = BTreeMap::new();
        let bake = |e: &[u8]| {
            let names = Names {
                entities: e,
                areas: &a,
            };
            (
                bake_area(&plan, scene, &world(), names),
                bake_area_leaving_out(&plan, scene, &world(), names, &none),
            )
        };
        // The install the plan was written against: its id is its row.
        let reference = table(&[(npc.id, &wanted), (npc.id + 1, "Neighbour")]);
        let (strict, tolerant) = bake(&reference);
        let strict = strict.unwrap();
        let (same, left, resolved) = tolerant.unwrap();
        assert_eq!(same, strict);
        assert!(left.is_empty() && resolved.is_empty());
        // A later client numbers the NPC one higher: the strict bake
        // refuses, the tolerant one finds its name once and keeps its id.
        let moved = table(&[(npc.id + 1, &wanted), (npc.id + 2, "Neighbour")]);
        let (strict, tolerant) = bake(&moved);
        assert!(strict.is_err());
        let (area, left, resolved) = tolerant.unwrap();
        assert!(left.is_empty());
        assert_eq!(
            resolved,
            [Resolved {
                id: npc.id,
                line: 4,
                install_id: npc.id + 1,
                row: 1,
                name: wanted.clone(),
                how: How::LandSandBoat,
            }]
        );
        assert_eq!(area.actors()[0].id, npc.id);
        assert_eq!(area.actors()[0].name, wanted);
        // A name the table holds twice, or not at all: left out.
        for rows in [
            vec![(npc.id + 1, wanted.as_str()), (npc.id + 2, wanted.as_str())],
            vec![(npc.id + 1, "Somebody else")],
        ] {
            let (_, tolerant) = bake(&table(&rows));
            let (area, left, resolved) = tolerant.unwrap();
            assert!(area.actors().is_empty() && resolved.is_empty());
            assert_eq!(left[0].id, npc.id);
        }
    }

    #[test]
    fn a_later_clients_appended_area_binds_its_population() {
        // Area-name row 299 exists only in a later client's (synthetic) table.
        let a = formats::entity_names::synthetic_area_names(300, false);
        let mut e = vec![0u8; 32];
        e[..4].copy_from_slice(b"none");
        let mut row = [0u8; 32];
        row[..7].copy_from_slice(b"Fixture");
        row[28..].copy_from_slice(&0x112b001u32.to_le_bytes());
        e.extend(row);
        let names = Names {
            entities: &e,
            areas: &a,
        };
        let plan = format!("{AREA}\nordinal 299\nslot 9\n0x0112b001 hostile -5 0 2 0.3 1.8\n");
        let area = bake_area(&plan, 71, &world(), names).unwrap();
        assert_eq!(area.binding().area_ordinal, 299);
        assert_eq!(area.actors()[0].name, "Fixture");
    }

    #[test]
    fn population_plan_holds_only_authored_fields_and_bakes_back_exactly() {
        let (e, a) = (entities(), areas());
        let names = Names {
            entities: &e,
            areas: &a,
        };
        let area = population(&e, &a);
        let plan = export_area(&area, &world(), names).unwrap();
        // No name, source row, scene or fingerprint in the plan; the deck
        // actor's floor hint is whole metres.
        for absent in ["Fixture", "Other", "Giver", "71", "6723"] {
            assert!(!plan.contains(absent), "{absent} in {plan}");
        }
        assert!(
            plan.contains("0x01003002 hostile 5 3 -4.125 0.3 1.8\n"),
            "{plan}"
        );
        assert!(!plan.contains("revision") && !plan.contains("field-spawns"));
        let baked = bake_area(&plan, 71, &world(), names).unwrap();
        assert_eq!(baked.encode(), area.encode());
        // The floor comes from the collision, the name from the table.
        let moved = plan.replace("5 3 -4.125", "5 2.5 -4.125");
        assert_eq!(bake_area(&moved, 71, &world(), names).unwrap(), area);
        let ground = plan.replace("5 3 -4.125", "5 0.2 -4.125");
        assert_ne!(bake_area(&ground, 71, &world(), names).unwrap(), area);
        // An exact spawn above the floor is refused; `~` grounds it on the
        // floor within 0.6 m of its hint.
        assert!(plan.contains("\nspawn -2 0 0.5\n"), "{plan}");
        let above = plan.replace("\nspawn -2 0 0.5\n", "\nspawn -2 0.06 0.5\n");
        assert!(bake_area(&above, 71, &world(), names).is_err());
        let hinted = plan.replace("\nspawn -2 0 0.5\n", "\nspawn -2 ~0.06 0.5\n");
        assert_eq!(bake_area(&hinted, 71, &world(), names).unwrap(), area);
        let high = plan.replace("\nspawn -2 0 0.5\n", "\nspawn -2 ~0.7 0.5\n");
        assert!(bake_area(&high, 71, &world(), names).is_err());
        // Another scene, an id the table does not hold once, a bad first line.
        assert_ne!(bake_area(&plan, 72, &world(), names).unwrap(), area);
        assert!(bake_area(
            &plan.replace("0x01003002", "0x01003004"),
            71,
            &world(),
            names
        )
        .is_err());
        assert!(bake_area(
            &plan.replacen(AREA, "FFXI_AREA_PLAN 2", 1),
            71,
            &world(),
            names
        )
        .is_err());
        // A changed install table changes the fingerprints, not the plan.
        let mut other = e.clone();
        other[32 + 7] = b'2';
        let names2 = Names {
            entities: &other,
            areas: &a,
        };
        let rebound = bake_area(&plan, 71, &world(), names2).unwrap();
        assert_eq!(rebound.actors()[0].name, "Fixture2");
        assert_ne!(
            rebound.binding().entity_source,
            area.binding().entity_source
        );
    }

    #[test]
    fn earlier_revision_sources_and_names_are_pinned() {
        let (e, a) = (entities(), areas());
        let names = Names {
            entities: &e,
            areas: &a,
        };
        let now = population(&e, &a);
        // The population bound to an earlier table, where 0x1003001 was
        // "Old book" at row 9; 0x1003002 joined from this install's table.
        let old = Binding {
            entity_source: 0x1234,
            ..now.binding()
        };
        let mut actors = now.actors().to_vec();
        actors[0].name = "Old book".into();
        actors[0].source_row = 9;
        let area = Area::with_actor_sources(
            old,
            actors,
            now.spawn(),
            [(0x1003002, now.binding())].into_iter().collect(),
        )
        .unwrap();
        assert_eq!(area.encode()[8], 3);
        let plan = export_area(&area, &world(), names).unwrap();
        assert!(
            plan.contains("entity-revision 0000000000001234\n"),
            "{plan}"
        );
        assert!(plan.contains(" row=9 name=Old book\n"), "{plan}");
        assert!(
            plan.contains("0x01003002 hostile 5 3 -4.125 0.3 1.8 current\n"),
            "{plan}"
        );
        assert_eq!(
            bake_area(&plan, 71, &world(), names).unwrap().encode(),
            area.encode()
        );
        // `current` needs a pinned revision.
        let bare = now.encode();
        let plan = export_area(&now, &world(), names).unwrap();
        let marked = plan.replace("-4.125 0.3 1.8\n", "-4.125 0.3 1.8 current\n");
        assert!(bake_area(&marked, 71, &world(), names).is_err());
        assert_eq!(
            bake_area(&plan, 71, &world(), names).unwrap().encode(),
            bare
        );
        // On an install whose table is the plan's own revision, a `current`
        // actor is an ordinary one: the same area as without the mark.
        let own = marked.replacen(
            "\nspawn ",
            &format!("\nentity-revision {:016x}\nspawn ", fingerprint(&e)),
            1,
        );
        assert_ne!(own, marked, "{marked}");
        assert_eq!(bake_area(&own, 71, &world(), names).unwrap().encode(), bare);
    }

    #[test]
    fn exact_heights_off_the_collision_are_kept_exact() {
        let (e, a) = (entities(), areas());
        let names = Names {
            entities: &e,
            areas: &a,
        };
        let w = world();
        let area = population(&e, &a);
        // floor_hint falls back to `=y` when nothing grounds back on it.
        assert_eq!(floor_hint(&w, Vec3::new(-5., 0.05, 0.)), "=0.05");
        assert_eq!(floor_hint(&w, Vec3::new(5., 3., 0.)), "3");
        let plan = export_area(&area, &w, names).unwrap();
        let exact = plan.replace("-5 0 2.25", "-5 =0 2.25");
        assert_eq!(bake_area(&exact, 71, &w, names).unwrap(), area);
    }

    fn rigs() -> Rigs {
        Rigs::parse(
            "# comment\n00000000000000aa\tmodels/00000000000000aa.creature\tROM/1/2.DAT\towned\n",
            "# comment\nidentity\tfile\tkey\texported\n00000000000000bb\tgoblin.creature\tGoblin\tgoblin-1.creature\n",
        )
        .unwrap()
    }

    #[test]
    fn a_package_rig_keys_file_names_the_rig_an_install_gave() {
        // The model file changed: the key now names the rig baked under its
        // own fingerprint; a key the install could not give has no row.
        let rigs = Rigs::parse(
            "FFXI_RIG_KEYS_V1\n\
             ROM/1/2.DAT@owned\t00000000000000aa\t00000000000000ac\tmodels/00000000000000ac.creature\n",
            "identity\tfile\tkey\texported\n00000000000000bb\tgoblin.creature\tGoblin\tgoblin-1.creature\n",
        )
        .unwrap();
        assert_eq!(
            rigs.path("ROM/1/2.DAT@owned"),
            Some("models/00000000000000ac.creature")
        );
        assert_eq!(rigs.reference(0xac), Some("ROM/1/2.DAT@owned"));
        assert_eq!(
            rigs.path("events/creatures/goblin.creature"),
            Some("events/creatures/goblin.creature")
        );
        assert_eq!(
            Rigs::parse("FFXI_RIG_KEYS_V1\n", "")
                .unwrap()
                .path("ROM/1/2.DAT@owned"),
            None
        );
        assert!(Rigs::parse("FFXI_RIG_KEYS_V1\nbad\n", "").is_err());
    }

    #[test]
    fn presentation_plan_names_rigs_by_recipe_and_takes_identities_from_rigs_and_bundle() {
        let (e, a) = (entities(), areas());
        let area = population(&e, &a);
        let rigs = rigs();
        let def = presentation::Definition::new_with_hume(
            &area,
            0,
            0x77,
            vec![
                presentation::Binding {
                    id: 0x1003001,
                    kind: Kind::RegisteredCreature,
                    model: 0xaa,
                    scale: 1.25,
                    yaw: -0.5,
                },
                presentation::Binding {
                    id: 0x1003002,
                    kind: Kind::RegisteredCreature,
                    model: 0xbb,
                    scale: 1.,
                    yaw: 0.,
                },
                presentation::Binding {
                    id: 0x1003003,
                    kind: Kind::BundledHume,
                    model: 0,
                    scale: 1.,
                    yaw: std::f32::consts::PI,
                },
            ],
        )
        .unwrap();
        let plan = export_presentation(&def, |f| rigs.reference(f).map(str::to_owned)).unwrap();
        assert!(
            plan.contains("0x01003001 creature:ROM/1/2.DAT@owned 1.25 -0.5\n"),
            "{plan}"
        );
        assert!(
            plan.contains("creature:events/creatures/goblin.creature 1 0\n"),
            "{plan}"
        );
        assert!(!plan.contains("aa ") && !plan.contains("77"));
        let identity = |r: &str| match rigs.path(r) {
            Some("models/00000000000000aa.creature") => Ok(0xaa),
            Some("events/creatures/goblin.creature") => Ok(0xbb),
            _ => Err(format!("no rig {r}")),
        };
        let baked = bake_presentation(&plan, &area, || Err("no bat".into()), || Ok(0x77), identity)
            .unwrap();
        assert_eq!(baked.encode(), def.encode());
        // A new bundle character gives a new identity from the same plan.
        let other = bake_presentation(&plan, &area, || Ok(1), || Ok(0x78), identity).unwrap();
        assert_eq!(other.hume(), 0x78);
        assert!(
            bake_presentation(&plan, &area, || Ok(1), || Ok(0x77), |_| Err("x".into())).is_err()
        );
        assert!(export_presentation(&def, |_| None).is_err());
    }

    #[test]
    fn objective_loot_and_shop_plans_round_trip_and_rebind() {
        let (e, a) = (entities(), areas());
        let area = population(&e, &a);
        let objective =
            area_objective::Definition::new(&area, 0x1003003, vec![0x1003002, 0x1003001], 3, 120)
                .unwrap();
        let plan = export_objective(&objective);
        assert_eq!(
            bake_objective(&plan, &area).unwrap().encode(),
            objective.encode()
        );
        let loot = area_loot::Definition::new(
            &area,
            vec![area_loot::Drop {
                actor: 0x1003001,
                material: area_loot::Material::RabbitHide,
                count: 2,
            }],
        )
        .unwrap();
        let plan = export_loot(&loot);
        assert_eq!(plan.lines().last(), Some("0x01003001 856 2"));
        assert_eq!(bake_loot(&plan, &area).unwrap().encode(), loot.encode());
        let shop = area_shop::Definition::new(
            &area,
            0x1003003,
            vec![area_shop::Offer {
                item: world_core::inventory::Item::BatWing,
                buy: 0,
                sell: 15,
            }],
        )
        .unwrap();
        let plan = export_shop(&shop, &area).unwrap();
        assert!(!plan.contains("\nrules "));
        assert_eq!(bake_shop(&plan, &area).unwrap().encode(), shop.encode());
        // A population revision rebinds all three without a plan change.
        let mut actors = area.actors().to_vec();
        actors[0].home.x = -6.;
        let moved = Area::new_with_spawn(area.binding(), actors, area.spawn().unwrap()).unwrap();
        assert_eq!(
            bake_shop(&plan, &moved).unwrap().population(),
            moved.identity()
        );
        assert!(bake_loot("FFXI_LOOT_PLAN 1\n0x01003003 856 1\n", &area).is_err());
        assert!(bake_objective("FFXI_OBJECTIVE_PLAN 1\ngiver 0x01003003\n", &area).is_err());
        // An unknown rules identity is refused by the engine's reader.
        let pinned = plan.replacen("\nactor", "\nrules 0123456789abcdef\nactor", 1);
        assert!(bake_shop(&pinned, &area).is_err());
    }

    /// Monsters' pets (`world_core::monster_pets`) join their area beside
    /// their masters: every area with a called pet keeps room for its
    /// plan's population, all its field spawns and all its quest monsters
    /// (pets among them) at once, with 16 actors to spare
    /// (`world_core::area::MAX_ACTORS`; `scripts/field-pets.py` leaves out
    /// a pet that would pass it).
    /// Every field spawn an area grows by has its look in the area's
    /// presentation plan, and every rig a plan names is in the area's
    /// registry: without either the game build stops at the area.
    /// `world_plan looks` writes missing lines.
    #[test]
    fn every_field_spawn_has_a_look_its_area_registers() {
        let recipe =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/game-recipe");
        let read = |name: &str| std::fs::read_to_string(recipe.join(name)).unwrap();
        let creatures = read("world-creatures.tsv");
        let registered: BTreeSet<(&str, &str)> = creatures
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| {
                let f: Vec<_> = l.split('\t').collect();
                (f.len() == 3).then(|| (f[0], f[2]))
            })
            .collect();
        let (mut areas, mut bad) = (0, Vec::new());
        for line in read("world/world.areas").lines().skip(1) {
            let c: Vec<_> = line.split('\t').collect();
            if line.starts_with('#') || c.len() != 8 {
                continue;
            }
            let area = read(&format!("world/{}-plan", c[2]));
            let looks = match c[4] {
                "-" => format!("{PRESENTATION}\n"),
                name => read(&format!("world/{name}-plan")),
            };
            areas += 1;
            let missing = field_spawns_without_look(&area, &looks).unwrap();
            if !missing.is_empty() {
                bad.push(format!("{}: {} without a look", c[2], missing.len()));
            }
            for (_, l) in lines(&looks, PRESENTATION).unwrap() {
                let kind = l.split_whitespace().nth(1).unwrap();
                if let Some((_, rig)) = kind.split_once("creature:") {
                    if !registered.contains(&(c[7], rig)) {
                        bad.push(format!("{}: {rig} is not in {}", c[2], c[7]));
                    }
                }
            }
        }
        assert!(areas > 200, "{areas}");
        bad.dedup();
        assert!(bad.is_empty(), "{} faults: {bad:#?}", bad.len());
    }

    #[test]
    fn areas_with_called_pets_stay_within_the_actor_bound() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../scripts/game-recipe/world");
        let mut plans = std::collections::BTreeMap::new();
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|e| e != "area-plan") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            let (mut ordinal, mut actors) = (None, 0);
            for line in text.lines().filter(|l| !l.starts_with('#')) {
                let f: Vec<&str> = line.split_whitespace().collect();
                match f.as_slice() {
                    ["ordinal", n] => ordinal = Some(n.parse::<u16>().unwrap()),
                    f if f.len() >= 7 => actors += 1,
                    _ => {}
                }
            }
            assert!(plans.insert(ordinal.unwrap(), actors).is_none());
        }
        let mut zones: Vec<u16> = world_core::monster_pets::rows()
            .iter()
            .filter(|r| r.call.is_some())
            .map(|r| ((r.pet >> 12) & 0xfff) as u16)
            .collect();
        zones.sort_unstable();
        zones.dedup();
        assert!(zones.len() > 60);
        for zone in zones {
            let plan = plans
                .get(&zone)
                .copied()
                .unwrap_or_else(|| panic!("{zone}"));
            let all = plan
                + world_core::field_spawns::zone_spawns(zone).count()
                + world_core::quest_spawns::zone_spawns(zone).count();
            assert!(all + 16 <= world_core::area::MAX_ACTORS, "{zone}: {all}");
        }
    }

    #[test]
    fn rules_keep_their_table_revisions_on_a_patched_install() {
        let (e, a) = (entities(), areas());
        // A regional area (both tables ruled) and a Zilart zone (the entity
        // table ruled), each with one actor in a synthetic table of its own.
        let region = world_core::regional_content::regions().unwrap()[0];
        let zilart = world_core::zilart_zones::ZONES[0];
        for (ordinal, slot, ruled) in [
            (
                region.ordinal,
                region.entity_slot,
                (Some(region.entity_source), Some(region.area_source)),
            ),
            (
                zilart.area,
                zilart.entity_slot(),
                (Some(zilart.entity_source), None),
            ),
        ] {
            assert_eq!(ruled_sources(ordinal, slot), ruled);
            // Another slot is not the rules' binding.
            assert_eq!(ruled_sources(ordinal, slot + 1), (None, None));
            let id = 0x0100_0000 | u32::from(ordinal) << 12 | 1;
            let mut table = e[..32].to_vec();
            let mut row = [0; 32];
            row[..7].copy_from_slice(b"Fixture");
            row[28..].copy_from_slice(&id.to_le_bytes());
            table.extend(row);
            let scene = world_core::landscapes::VERIFIED
                .iter()
                .find(|d| d.area == ordinal)
                .map_or(71, |d| d.scene);
            let mut plan = format!(
                "{AREA}\nordinal {ordinal}\nspawn -2 0 0.5\n0x{id:08x} interactable -5 0 -5 0.3 1.8\n"
            );
            if slot != zone_slot(u32::from(ordinal)) {
                plan = plan.replacen("\nspawn", &format!("\nslot {slot}\nspawn"), 1);
            }
            let names = Names {
                entities: &table,
                areas: &a,
            };
            let area = bake_area(&plan, scene, &world(), names).unwrap();
            assert_eq!(
                area.binding().entity_source,
                ruled.0.unwrap_or(fingerprint(&table))
            );
            // The area-name table no rule names is the reference install's.
            assert_eq!(
                area.binding().area_source,
                ruled
                    .1
                    .or(crate::actor_identity::reference_sources(slot).1)
                    .unwrap_or(fingerprint(&a))
            );
            // A plan's own revision still wins.
            let pinned = plan.replacen("\nspawn", "\nentity-revision 0000000000001234\nspawn", 1);
            let area = bake_area(&pinned, scene, &world(), names).unwrap();
            assert_eq!(area.binding().entity_source, 0x1234);
        }
        // An area no rule names binds to the install's tables.
        assert_eq!(ruled_sources(3, 6723), (None, None));
        // An area a plan bakes that no rule names (Port Jeuno, the Kazham
        // passage clerk's stop) keeps the reference install's tables on a
        // patched install: world_core's rules check it against them.
        let ordinal = 246;
        let slot = zone_slot(u32::from(ordinal));
        let (Some(reference), Some(reference_areas)) =
            crate::actor_identity::reference_sources(slot)
        else {
            panic!("no area plan reads Port Jeuno's table");
        };
        assert_eq!(ruled_sources(ordinal, slot), (None, None));
        let id = 0x0100_0000 | u32::from(ordinal) << 12 | 1;
        let mut table = e[..32].to_vec();
        let mut row = [0; 32];
        row[..7].copy_from_slice(b"Fixture");
        row[28..].copy_from_slice(&id.to_le_bytes());
        table.extend(row);
        let scene = world_core::landscapes::VERIFIED
            .iter()
            .find(|d| d.area == ordinal)
            .map_or(71, |d| d.scene);
        let plan = format!(
            "{AREA}\nordinal {ordinal}\nspawn -2 0 0.5\n0x{id:08x} interactable -5 0 -5 0.3 1.8\n"
        );
        let names = Names {
            entities: &table,
            areas: &a,
        };
        let area = bake_area(&plan, scene, &world(), names).unwrap();
        assert_eq!(
            (area.binding().entity_source, area.binding().area_source),
            (reference, reference_areas)
        );
        assert_ne!(reference, fingerprint(&table));
    }

    /// On the owned install the revisions the rules name are the install's
    /// own tables (so its bakes are unchanged by keeping them). Returns early
    /// without FFXI_DATA_DIR.
    #[test]
    fn owned_ruled_sources_are_the_install_tables() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let slot = |slot: u32| {
            std::fs::read(formats::ftable::FileTables::path_for(
                root,
                &tables.resolve(slot as usize).unwrap(),
            ))
            .unwrap()
        };
        let areas = fingerprint(&slot(formats::entity_names::AREA_NAME_SLOT as u32));
        let mut checked = 0;
        for ordinal in 1..1000u16 {
            for entity_slot in [zone_slot(u32::from(ordinal))]
                .into_iter()
                .chain(world_core::regional_content::region(ordinal).map(|r| r.entity_slot))
            {
                let (e, a) = ruled_sources(ordinal, entity_slot);
                if let Some(e) = e {
                    assert_eq!(e, fingerprint(&slot(entity_slot)), "area {ordinal}");
                    checked += 1;
                }
                if let Some(a) = a {
                    assert_eq!(a, areas, "area {ordinal}");
                }
            }
        }
        assert!(checked > 20, "{checked}");
    }

    /// Every area plan whose zone bundle is a plain `bake-zone`
    /// (`scripts/game-recipe/world-bundles.tsv`: the bundle's collision is the
    /// zone file's terrain as `zone::terrain_mesh` reads it) bakes on the
    /// owned collision as `world_plan bake` does: its entry stands on the
    /// floor, unobstructed and clear of every actor, and every actor stands on
    /// floor (`Area::validate_scene`). A plan whose entry misses the floor
    /// otherwise fails only in the full game build. Returns early without
    /// FFXI_DATA_DIR.
    #[test]
    fn owned_plain_zone_plans_bake_on_owned_collision() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let recipe =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/game-recipe");
        let read = |p: std::path::PathBuf| std::fs::read_to_string(p).unwrap();
        let plain: BTreeMap<String, String> = read(recipe.join("world-bundles.tsv"))
            .lines()
            .filter(|l| !l.starts_with('#') && !l.is_empty())
            .filter_map(|l| {
                let c: Vec<&str> = l.split('\t').collect();
                (c.len() == 3 && c[2] == "bake-zone").then(|| (c[0].into(), c[1].into()))
            })
            .collect();
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let slot = |slot: usize| {
            std::fs::read(formats::ftable::FileTables::path_for(
                root,
                &tables.resolve(slot).unwrap(),
            ))
            .unwrap()
        };
        let areas = slot(formats::entity_names::AREA_NAME_SLOT);
        let reflection = fingerprint(b"FFXI engine world: upward Y reflection v1");
        let (mut checked, mut failed) = (0, Vec::new());
        for line in read(recipe.join("world/world.areas")).lines().skip(1) {
            let c: Vec<&str> = line.split('\t').collect();
            let Some(dat) = c.get(1).and_then(|b| plain.get(*b)) else {
                continue;
            };
            let plan = read(recipe.join(format!("world/{}-plan", c[2])));
            let word = |key: &str| {
                plan.lines()
                    .find_map(|l| l.strip_prefix(key))
                    .map(|v| v.trim().parse::<u32>().unwrap())
            };
            let entities = slot(
                word("slot ")
                    .unwrap_or_else(|| formats::entity_names::zone_slot(word("ordinal ").unwrap()))
                    as usize,
            );
            let bytes = std::fs::read(root.join(dat)).unwrap();
            let mesh = crate::zone::terrain_mesh(&bytes).unwrap();
            let world = CollisionWorld::new(
                mesh.indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
            );
            let names = Names {
                entities: &entities,
                areas: &areas,
            };
            let scene = fingerprint(&bytes) ^ reflection;
            match bake_area(&plan, scene, &world, names) {
                Err(e) => failed.push(format!("{}: {e}", c[2])),
                // On the install the plans were written against the tolerant
                // bake resolves nothing by name and leaves nothing out: its
                // files are the strict bake's byte for byte.
                Ok(strict) => {
                    match bake_area_leaving_out(&plan, scene, &world, names, &BTreeMap::new()) {
                        Ok((same, left, resolved))
                            if same.encode() == strict.encode()
                                && left.is_empty()
                                && resolved.is_empty() => {}
                        other => failed.push(format!("{}: tolerant bake {other:?}", c[2])),
                    }
                }
            }
            checked += 1;
        }
        assert!(checked > 70, "{checked}");
        assert!(failed.is_empty(), "{failed:#?}");
    }
}
