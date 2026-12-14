//! ENGINE-AUTHORED: which entity each area-plan actor is, in a form that
//! survives a client update (`src/actor_identity.tsv`).
//!
//! An area plan names most actors by their entity id alone, and the bake
//! reads the actor's row and name from the install's entity-name table
//! (`world_plan`). A later client that inserts rows into a zone's table
//! moves the ids after them, so on that install an id can name another
//! entity, and a monster that shares its name with others cannot be found
//! again by name alone. This table carries, for every actor a plan names by
//! id, what identifies it without its number: the fingerprint of its name
//! (`world_core::area::fingerprint`; no text), and its rank among the
//! table's rows of that name (`rank` of `count`, in row order). On another
//! install the actor is the row of the same rank among that install's rows
//! of the same name when their count is unchanged ([`resolve`]), whatever
//! ids the rows were given.
//!
//! Derived from the reference install's entity-name tables by
//! `asset-cache` example `actor_identity`; the owned test checks the file
//! against them. It holds ids, fingerprints and counts only.
use formats::entity_names::{EntityName, EntityNames};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::OnceLock;
use world_core::area::fingerprint;

pub const MAGIC: &str = "FFXI_ACTOR_IDENTITY 2";
pub const TABLE: &str = include_str!("actor_identity.tsv");
pub const SOURCES_MAGIC: &str = "FFXI_NAME_SOURCES 1";
/// The reference install's name-table fingerprints ([`reference_sources`]).
pub const SOURCES: &str = include_str!("name_sources.tsv");

/// What identifies one actor of one entity-name table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Identity {
    /// The fingerprint of the actor's name bytes.
    pub name: u64,
    /// Its rank (from 0) among the table's [`named`] rows of that name.
    pub rank: u32,
    /// How many such rows the table holds.
    pub count: u32,
    /// Its row in the reference install's table: the row the population
    /// gives it on any install, so an area is numbered alike on every
    /// client (its field spawns carry reference rows too).
    pub row: u32,
}

/// How [`resolve`] found an actor's row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Found {
    /// Its id names a row of its name: the id is still its own.
    Id,
    /// The row of its rank among an unchanged count of rows of its name.
    Rank,
    /// The count of rows of its name changed: the row of its name whose id
    /// is nearest its own (the higher on a tie), not already taken (its own,
    /// when its id still names a row of its name, is [`Found::Id`]).
    Nearest,
}

/// The rows of `table` an actor can be: a real entity (id above 3) whose id
/// names that row only, with a name.
pub fn eligible(table: &EntityNames, r: &EntityName) -> bool {
    r.id > 3 && !r.name_bytes.is_empty() && table.candidates(r.id).count() == 1
}

/// The [`eligible`] rows of `table` whose name has fingerprint `name`, in
/// row order.
pub fn named<'a>(table: &'a EntityNames<'a>, name: u64) -> Vec<&'a EntityName<'a>> {
    let mut rows: Vec<_> = table
        .rows()
        .iter()
        .filter(|r| fingerprint(r.name_bytes) == name && eligible(table, r))
        .collect();
    rows.sort_by_key(|r| r.row);
    rows
}

/// The identity `id` has in `table`, when it names one [`eligible`] row.
pub fn of(table: &EntityNames, id: u32) -> Option<Identity> {
    let mut found = table.candidates(id);
    let r = found.next()?;
    if found.next().is_some() || !eligible(table, r) {
        return None;
    }
    let name = fingerprint(r.name_bytes);
    let rows = named(table, name);
    let rank = rows.iter().position(|x| x.row == r.row)?;
    Some(Identity {
        name,
        rank: rank as u32,
        count: rows.len() as u32,
        row: r.row as u32,
    })
}

/// The row of `table` that is the actor `id` with identity `want`, and how
/// it was found. `taken` holds rows (by row number) already given to other
/// actors; a [`Found::Nearest`] row is never one of them.
pub fn resolve<'a>(
    table: &'a EntityNames<'a>,
    id: u32,
    want: Identity,
    taken: &std::collections::BTreeSet<u32>,
) -> Option<(&'a EntityName<'a>, Found)> {
    let rows = named(table, want.name);
    if let Some(r) = rows.iter().find(|r| r.id == id) {
        if rows.len() as u32 == want.count && rows[want.rank as usize].id == id {
            return Some((r, Found::Id));
        }
    }
    if rows.len() as u32 == want.count {
        return Some((rows[want.rank as usize], Found::Rank));
    }
    rows.into_iter()
        .filter(|r| !taken.contains(&(r.row as u32)))
        .min_by_key(|r| (r.id.abs_diff(id), std::cmp::Reverse(r.id)))
        .map(|r| {
            (
                r,
                if r.id == id {
                    Found::Id
                } else {
                    Found::Nearest
                },
            )
        })
}

/// Why [`resolve`] found no row for identity `want` in `table`, in words
/// for a compatibility row (no name).
pub fn why_missing(table: &EntityNames, want: Identity) -> String {
    let rows = table
        .rows()
        .iter()
        .filter(|r| fingerprint(r.name_bytes) == want.name)
        .count();
    match rows {
        0 => "no row of the install's entity-name table holds its name".into(),
        n => format!(
            "the {n} row(s) holding its name share their ids with other rows (the reference install has {} of that name)",
            want.count
        ),
    }
}

/// The table, by (entity-name slot, id).
pub type Table = BTreeMap<(u32, u32), Identity>;

/// Parses `text` (the [`TABLE`] format: the magic line, `#` comments, then
/// `slot id name rank count row`, the id and name in hex).
pub fn parse(text: &str) -> Result<Table, String> {
    let mut lines = text.lines();
    if lines.next() != Some(MAGIC) {
        return Err(format!("the actor identity table does not start {MAGIC:?}"));
    }
    let mut out = Table::new();
    for (n, line) in lines.enumerate() {
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        let bad = || format!("actor identity line {}: {line:?}", n + 2);
        let f: Vec<_> = line.split('\t').collect();
        let [slot, id, name, rank, count, row] = f.as_slice() else {
            return Err(bad());
        };
        let hex = |s: &str| u64::from_str_radix(s.trim_start_matches("0x"), 16).map_err(|_| bad());
        let dec = |s: &str| s.parse::<u32>().map_err(|_| bad());
        let identity = Identity {
            name: hex(name)?,
            rank: dec(rank)?,
            count: dec(count)?,
            row: dec(row)?,
        };
        if identity.rank >= identity.count {
            return Err(bad());
        }
        let key = (dec(slot)?, u32::try_from(hex(id)?).map_err(|_| bad())?);
        if out.insert(key, identity).is_some() {
            return Err(format!("{}: listed twice", bad()));
        }
    }
    Ok(out)
}

/// The in-tree table, parsed once.
pub fn table() -> Result<&'static Table, String> {
    static DATA: OnceLock<Result<Table, String>> = OnceLock::new();
    DATA.get_or_init(|| parse(TABLE))
        .as_ref()
        .map_err(Clone::clone)
}

/// The identity the in-tree table gives `id` of entity-name slot `slot`.
pub fn lookup(slot: u32, id: u32) -> Option<Identity> {
    table().ok()?.get(&(slot, id)).copied()
}

/// The entity-name slot an area plan reads (its `slot`, else its zone's)
/// and the actors it names by id (every actor line without `row=`).
pub fn plan_actors(plan: &str) -> Result<(u32, Vec<u32>), String> {
    let word = |key: &str| {
        plan.lines()
            .find_map(|l| l.strip_prefix(key))
            .map(str::trim)
    };
    let slot = match (word("slot "), word("ordinal ")) {
        (Some(s), _) => s.parse().map_err(|_| "plan slot")?,
        (None, Some(o)) => formats::entity_names::zone_slot(o.parse().map_err(|_| "plan ordinal")?),
        _ => return Err("the plan names no ordinal".into()),
    };
    let ids = plan
        .lines()
        .skip(1)
        .filter(|l| l.split_whitespace().count() >= 7 && !l.contains(" row="))
        .filter_map(|l| {
            let id = l.split_whitespace().next()?;
            u32::from_str_radix(id.strip_prefix("0x")?, 16).ok()
        })
        .collect();
    Ok((slot, ids))
}

/// The table for `plans` (each plan's text) on an install whose
/// entity-name table of a slot `entities` gives: every actor a plan names by
/// id that names one [`eligible`] row there.
pub fn survey(
    plans: &[String],
    mut entities: impl FnMut(u32) -> Result<Vec<u8>, String>,
) -> Result<Table, String> {
    let mut out = Table::new();
    let mut by_slot: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for plan in plans {
        let (slot, ids) = plan_actors(plan)?;
        by_slot.entry(slot).or_default().extend(ids);
    }
    for (slot, ids) in by_slot {
        let bytes = entities(slot)?;
        let table = EntityNames::decode(&bytes).map_err(|e| format!("slot {slot}: {e}"))?;
        for id in ids {
            if let Some(i) = of(&table, id) {
                out.insert((slot, id), i);
            }
        }
    }
    Ok(out)
}

/// The reference install's name tables, by fingerprint: the area-name
/// table's and the entity-name table of each slot an area plan reads.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sources {
    pub areas: u64,
    pub entities: BTreeMap<u32, u64>,
}

/// Parses `text` (the [`SOURCES`] format: the magic line, `#` comments,
/// `areas <hex>`, then `<slot> <hex>` lines, tab-separated).
pub fn parse_sources(text: &str) -> Result<Sources, String> {
    let mut lines = text.lines();
    if lines.next() != Some(SOURCES_MAGIC) {
        return Err(format!(
            "the name source table does not start {SOURCES_MAGIC:?}"
        ));
    }
    let mut out = Sources::default();
    let mut areas = None;
    for line in lines.filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let bad = || format!("name source line {line:?}");
        let (key, fp) = line.split_once('\t').ok_or_else(bad)?;
        let fp = u64::from_str_radix(fp, 16).map_err(|_| bad())?;
        if key == "areas" {
            areas = Some(fp);
        } else if out
            .entities
            .insert(key.parse().map_err(|_| bad())?, fp)
            .is_some()
        {
            return Err(format!("{}: listed twice", bad()));
        }
    }
    out.areas = areas.ok_or("the name source table has no areas line")?;
    Ok(out)
}

/// The [`SOURCES`] text for `sources`.
pub fn render_sources(sources: &Sources) -> String {
    let mut out = String::new();
    out += SOURCES_MAGIC;
    out += "\n# Tears of Altana: the reference install's name tables, by fingerprint\n";
    out += "# (asset_cache::actor_identity::reference_sources). ENGINE-AUTHORED by\n";
    out += "# `cargo run -p asset-cache --example actor_identity sources`. An area baked\n";
    out += "# on any install keeps these as its identity, so a client update that changes\n";
    out += "# a name table elsewhere does not change the area or the rules' checks.\n";
    out += "# Columns: entity-name slot (or `areas`, the area-name table)  fingerprint (hex)\n";
    let _ = writeln!(out, "areas\t{:016x}", sources.areas);
    for (slot, fp) in &sources.entities {
        let _ = writeln!(out, "{slot}\t{fp:016x}");
    }
    out
}

/// The in-tree [`SOURCES`], parsed once.
pub fn sources() -> Result<&'static Sources, String> {
    static DATA: OnceLock<Result<Sources, String>> = OnceLock::new();
    DATA.get_or_init(|| parse_sources(SOURCES))
        .as_ref()
        .map_err(Clone::clone)
}

/// The fingerprints the reference install's tables have, for an area that
/// reads entity-name slot `slot`: of that table and of the area-name table.
/// Both `None` for a slot no area plan reads.
pub fn reference_sources(slot: u32) -> (Option<u64>, Option<u64>) {
    match sources().map(|s| (s.entities.get(&slot).copied(), s.areas)) {
        Ok((Some(entities), areas)) => (Some(entities), Some(areas)),
        _ => (None, None),
    }
}

/// The [`Sources`] of an install for `plans`: the area-name table `areas`
/// and the entity-name table of each slot a plan reads (`entities`).
pub fn survey_sources(
    plans: &[String],
    areas: &[u8],
    mut entities: impl FnMut(u32) -> Result<Vec<u8>, String>,
) -> Result<Sources, String> {
    let mut out = Sources {
        areas: fingerprint(areas),
        ..Sources::default()
    };
    for plan in plans {
        let (slot, _) = plan_actors(plan)?;
        if let std::collections::btree_map::Entry::Vacant(e) = out.entities.entry(slot) {
            e.insert(fingerprint(&entities(slot)?));
        }
    }
    Ok(out)
}

/// The [`TABLE`] text for `rows`.
pub fn render(rows: &Table) -> String {
    let mut out = String::new();
    out += MAGIC;
    out += "\n# Tears of Altana: what identifies each actor an area plan names by id";
    out += " (asset_cache::actor_identity).\n";
    out += "# ENGINE-AUTHORED from the reference install's entity-name tables by\n";
    out += "# `cargo run -p asset-cache --example actor_identity`; no names, only\n";
    out += "# the fingerprint of each name and the actor's rank among its zone's rows of it.\n";
    out += "# Columns: slot  id (hex)  name fingerprint (hex)  rank  count  row\n";
    for ((slot, id), i) in rows {
        let _ = writeln!(
            out,
            "{slot}\t{id:#010x}\t{:016x}\t{}\t{}\t{}",
            i.name, i.rank, i.count, i.row
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// An entity-name table of `(id, name)` rows (`formats::entity_names`
    /// layout: 28 name bytes and a little-endian id per row).
    fn table(rows: &[(u32, &str)]) -> Vec<u8> {
        let mut out = b"none".to_vec();
        out.resize(32, 0);
        for (id, name) in rows {
            let mut n = [0u8; 28];
            n[..name.len()].copy_from_slice(name.as_bytes());
            out.extend_from_slice(&n);
            out.extend_from_slice(&id.to_le_bytes());
        }
        out
    }

    #[test]
    fn the_in_tree_table_parses() {
        super::table().unwrap();
    }

    #[test]
    fn an_inserted_row_moves_ids_but_rank_finds_each_same_named_actor() {
        let before = table(&[(0x10, "Bat"), (0x11, "Crab"), (0x12, "Bat"), (0x13, "Bat")]);
        let after = table(&[
            (0x10, "Bat"),
            (0x11, "New"),
            (0x12, "Crab"),
            (0x13, "Bat"),
            (0x14, "Bat"),
        ]);
        let (b, a) = (
            EntityNames::decode(&before).unwrap(),
            EntityNames::decode(&after).unwrap(),
        );
        for (id, now) in [(0x10, 0x10), (0x11, 0x12), (0x12, 0x13), (0x13, 0x14)] {
            let want = of(&b, id).unwrap();
            let (r, how) = resolve(&a, id, want, &BTreeSet::new()).unwrap();
            assert_eq!(r.id, now, "{id:#x}");
            assert_eq!(how, if id == now { Found::Id } else { Found::Rank });
        }
    }

    #[test]
    fn a_changed_count_takes_the_nearest_untaken_row_of_the_name() {
        let before = table(&[(0x10, "Bat"), (0x11, "Bat")]);
        let after = table(&[(0x10, "Bat"), (0x11, "Bat"), (0x12, "Bat")]);
        let (b, a) = (
            EntityNames::decode(&before).unwrap(),
            EntityNames::decode(&after).unwrap(),
        );
        let want = of(&b, 0x11).unwrap();
        let (r, how) = resolve(&a, 0x11, want, &BTreeSet::new()).unwrap();
        assert_eq!((r.id, how), (0x11, Found::Id));
        let (r, how) = resolve(&a, 0x11, want, &BTreeSet::from([r.row as u32])).unwrap();
        assert_eq!((r.id, how), (0x12, Found::Nearest));
        // A name the install no longer holds finds nothing.
        let gone = table(&[(0x10, "Crab")]);
        assert!(resolve(
            &EntityNames::decode(&gone).unwrap(),
            0x11,
            want,
            &BTreeSet::new()
        )
        .is_none());
    }

    #[test]
    fn owned_table_is_the_reference_installs() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../scripts/game-recipe/world");
        let mut paths: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|x| x == "area-plan"))
            .collect();
        paths.sort();
        let plans: Vec<String> = paths
            .iter()
            .map(|p| std::fs::read_to_string(p).unwrap())
            .collect();
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let rows = survey(&plans, |slot| {
            let found = tables.resolve(slot as usize).ok_or("slot")?;
            std::fs::read(formats::ftable::FileTables::path_for(root, &found))
                .map_err(|e| e.to_string())
        })
        .unwrap();
        let areas = std::fs::read(formats::ftable::FileTables::path_for(
            root,
            &tables
                .resolve(formats::entity_names::AREA_NAME_SLOT)
                .unwrap(),
        ))
        .unwrap();
        let sources = survey_sources(&plans, &areas, |slot| {
            let found = tables.resolve(slot as usize).ok_or("slot")?;
            std::fs::read(formats::ftable::FileTables::path_for(root, &found))
                .map_err(|e| e.to_string())
        })
        .unwrap();
        assert!(
            render_sources(&sources) == SOURCES,
            "src/name_sources.tsv is not the reference install's: regenerate it with \
             `cargo run -p asset-cache --example actor_identity sources`"
        );
        assert!(
            render(&rows) == TABLE,
            "src/actor_identity.tsv is not the reference install's: regenerate it with \
             `cargo run -p asset-cache --example actor_identity`"
        );
    }

    /// On the reference install's own tables, a client update that inserts a
    /// row at the start of each zone's table and moves every later id up by
    /// one: every listed actor is found again at its entity's new row.
    #[test]
    fn owned_every_listed_actor_survives_an_inserted_row() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let tables = formats::ftable::FileTables::open(root).unwrap();
        let mut slots: BTreeMap<u32, Vec<(u32, Identity)>> = BTreeMap::new();
        for ((slot, id), i) in super::table().unwrap() {
            slots.entry(*slot).or_default().push((*id, *i));
        }
        let mut moved = 0;
        for (slot, actors) in slots {
            let bytes = std::fs::read(formats::ftable::FileTables::path_for(
                root,
                &tables.resolve(slot as usize).unwrap(),
            ))
            .unwrap();
            let before = EntityNames::decode(&bytes).unwrap();
            let first = before
                .rows()
                .iter()
                .map(|r| r.id)
                .filter(|id| *id > 3)
                .min()
                .unwrap();
            let mut after = bytes[..32].to_vec();
            let mut inserted = [0u8; 32];
            inserted[..8].copy_from_slice(b"Inserted");
            inserted[28..].copy_from_slice(&first.to_le_bytes());
            after.extend(inserted);
            for row in bytes[32..].chunks(32) {
                let mut row = row.to_vec();
                let id = u32::from_le_bytes(row[28..].try_into().unwrap());
                if id >= first {
                    row[28..].copy_from_slice(&(id + 1).to_le_bytes());
                }
                after.extend(row);
            }
            let after = EntityNames::decode(&after).unwrap();
            for (id, want) in actors {
                let was = before.candidates(id).next().unwrap();
                let (r, how) = resolve(&after, id, want, &BTreeSet::new())
                    .unwrap_or_else(|| panic!("slot {slot} {id:#010x} not found"));
                assert_eq!(
                    (r.row, r.name_bytes, how),
                    (was.row + 1, was.name_bytes, Found::Rank),
                    "slot {slot} {id:#010x}"
                );
                moved += 1;
            }
        }
        assert!(moved > 700, "{moved}");
    }

    #[test]
    fn the_table_renders_and_parses_back() {
        let mut rows = Table::new();
        rows.insert(
            (7, 0x0100_1234),
            Identity {
                name: 0xfeed,
                rank: 1,
                count: 3,
                row: 9,
            },
        );
        assert_eq!(parse(&render(&rows)).unwrap(), rows);
        assert!(parse("FFXI_ACTOR_IDENTITY 2\n7\t0x1\t1\t3\t3\t4\n").is_err());
        let sources = Sources {
            areas: 9,
            entities: BTreeMap::from([(6722, 0xabc)]),
        };
        assert_eq!(parse_sources(&render_sources(&sources)).unwrap(), sources);
        super::sources().unwrap();
    }
}
