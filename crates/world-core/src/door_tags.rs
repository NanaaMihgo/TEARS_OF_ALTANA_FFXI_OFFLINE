//! Which door model each door entity is, for the zones whose owned files do
//! not settle it: a LandSandBoat-derived table (`content/lsb/door-tags.tsv`).
//!
//! The entity-to-model binding is server data. The field door bake
//! (`asset_cache::field_doors`) joins by owned evidence where it can and by
//! entity order otherwise; in the zones this table covers it takes the
//! table's binding first. LandSandBoat's entity ids differ between client
//! versions, so a row names its entity by ordinal among the zone's entities
//! of the same name, and applies only when the install has as many entities
//! of that name as LandSandBoat does.
//!
//! A second table (`content/lsb/open-doors.tsv`) lists the doors that open to
//! whoever uses them: the bake locks a door the client gives an event of its
//! own, and LandSandBoat keeps nobody out of these.
use std::sync::OnceLock;

/// The LandSandBoat-derived table (data only).
pub const SOURCE: &str = include_str!("../content/lsb/door-tags.tsv");

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub zone: u16,
    /// The entity's owned name.
    pub name: String,
    /// Its place among the zone's entities of that name, in id order.
    pub ordinal: u16,
    /// How many entities of that name the zone has.
    pub count: u16,
    pub tag: [u8; 4],
    /// A lever: the tag of the door it opens. A switch plate (`*`): the
    /// tags of every gate of the zone. Empty for a door.
    pub opens: Vec<[u8; 4]>,
}

impl Row {
    /// Whether the row is a lever or a switch plate, not a door.
    pub fn is_lever(&self) -> bool {
        !self.opens.is_empty()
    }
}

/// The `opens` column of a switch plate.
const PLATE: &str = "*";

fn tag(s: &str) -> Result<[u8; 4], String> {
    let b = s.as_bytes();
    if b.len() != 4
        || b[0] != b'_'
        || !b[1..]
            .iter()
            .all(|c| c.is_ascii_digit() || c.is_ascii_lowercase())
    {
        return Err(format!("door-tags: bad tag {s:?}"));
    }
    Ok([b[0], b[1], b[2], b[3]])
}

/// Parse the table; anything it does not understand is refused.
pub fn parse(text: &str) -> Result<Vec<Row>, String> {
    let mut rows: Vec<Row> = Vec::new();
    let mut plates: Vec<usize> = Vec::new();
    for line in text
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let f: Vec<&str> = line.split('\t').collect();
        let [zone, name, ordinal, count, t, opens] = f[..] else {
            return Err(format!("door-tags: expected 6 columns: {line:?}"));
        };
        let number = |s: &str| {
            s.parse::<u16>()
                .map_err(|_| format!("door-tags: bad number {s:?}"))
        };
        let row = Row {
            zone: number(zone)?,
            name: name.to_string(),
            ordinal: number(ordinal)?,
            count: number(count)?,
            tag: tag(t)?,
            opens: match opens {
                "-" | PLATE => Vec::new(),
                o => vec![tag(o)?],
            },
        };
        if opens == PLATE {
            plates.push(rows.len());
        }
        if row.name.is_empty() || row.name.trim() != row.name || row.ordinal >= row.count {
            return Err(format!("door-tags: bad row {line:?}"));
        }
        if rows.iter().any(|r| {
            r.zone == row.zone
                && (r.tag == row.tag
                    || (r.name == row.name && (r.ordinal == row.ordinal || r.count != row.count)))
        }) {
            return Err(format!("door-tags: {line:?} repeats or contradicts a row"));
        }
        rows.push(row);
    }
    // A switch plate moves the zone's gates.
    for &at in &plates {
        let gates: Vec<[u8; 4]> = rows
            .iter()
            .enumerate()
            .filter(|(n, d)| {
                d.zone == rows[at].zone && !plates.contains(n) && d.name.ends_with("Gate")
            })
            .map(|(_, d)| d.tag)
            .collect();
        if gates.is_empty() {
            return Err(format!(
                "door-tags: zone {} plate {} has no gate to move",
                rows[at].zone,
                String::from_utf8_lossy(&rows[at].tag)
            ));
        }
        rows[at].opens = gates;
    }
    // A lever opens a door the same zone's rows name.
    for r in rows.iter().filter(|r| r.is_lever()) {
        if !r.opens.iter().all(|tag| {
            rows.iter()
                .any(|d| d.zone == r.zone && !d.is_lever() && d.tag == *tag)
        }) {
            return Err(format!(
                "door-tags: zone {} lever {} opens no listed door",
                r.zone,
                String::from_utf8_lossy(&r.tag)
            ));
        }
    }
    if rows.is_empty() {
        return Err("door-tags: no rows".into());
    }
    Ok(rows)
}

/// The compiled-in table.
pub fn table() -> &'static [Row] {
    static TABLE: OnceLock<Vec<Row>> = OnceLock::new();
    TABLE.get_or_init(|| parse(SOURCE).expect("content/lsb/door-tags.tsv"))
}

/// The doors nobody is kept out of (data only).
pub const OPEN_SOURCE: &str = include_str!("../content/lsb/open-doors.tsv");

/// Parse the table of open doors: a zone and a tag a line.
pub fn parse_open(text: &str) -> Result<Vec<(u16, [u8; 4])>, String> {
    let mut rows = Vec::new();
    for line in text
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let bad = || format!("open-doors: bad row {line:?}");
        let (zone, door) = line.split_once('\t').ok_or_else(bad)?;
        let row = (zone.parse::<u16>().map_err(|_| bad())?, tag(door)?);
        if rows.last().is_some_and(|last| *last >= row) {
            return Err(format!("open-doors: {line:?} is out of order"));
        }
        rows.push(row);
    }
    Ok(rows)
}

/// Whether door `tag` of `zone` opens to whoever uses it.
pub fn open_to_all(zone: u16, tag: [u8; 4]) -> bool {
    static TABLE: OnceLock<Vec<(u16, [u8; 4])>> = OnceLock::new();
    TABLE
        .get_or_init(|| parse_open(OPEN_SOURCE).expect("content/lsb/open-doors.tsv"))
        .binary_search(&(zone, tag))
        .is_ok()
}

/// The zone's rows.
pub fn zone(zone: u16) -> impl Iterator<Item = &'static Row> {
    table().iter().filter(move |r| r.zone == zone)
}

/// Whether the table calls entity `name` of `zone_id` a door.
pub fn names(zone_id: u16, name: &str) -> bool {
    zone(zone_id).any(|r| !r.is_lever() && r.name == name)
}

/// The tag (and, for a lever, the door tags it opens) of each of the zone's
/// entities the table names. `names` are the zone's entity rows (id, name)
/// in id order; a name whose count differs from the table's is left out.
pub fn bind(zone_id: u16, names: &[(u32, String)]) -> Vec<(u32, &'static Row)> {
    let mut out = Vec::new();
    for row in zone(zone_id) {
        let same: Vec<u32> = names
            .iter()
            .filter(|(id, n)| *id != 0 && *n == row.name)
            .map(|(id, _)| *id)
            .collect();
        if same.len() == usize::from(row.count) {
            out.push((same[usize::from(row.ordinal)], row));
        }
    }
    out.sort_by_key(|(id, _)| *id);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_parses_and_names_the_dungeons() {
        let rows = table();
        let zones: std::collections::BTreeSet<u16> = rows.iter().map(|r| r.zone).collect();
        assert_eq!(
            zones.into_iter().collect::<Vec<_>>(),
            [50, 54, 85, 167, 172, 191, 192, 194, 195, 196, 198, 200, 204, 240, 242]
        );
        // Bostaunieux Oubliette's one way down.
        assert!(names(167, "Sewer Lid"));
        // Gusgen Mines: six oak doors, each with its own lever.
        let levers: Vec<_> = zone(196).filter(|r| r.is_lever()).collect();
        assert_eq!(levers.len(), 6);
        assert!(levers.iter().all(|r| r.name == "Lever" && r.count == 6));
        assert_eq!(
            zone(196)
                .filter(|r| r.name == "Iron-framed Oak Door")
                .count(),
            6
        );
        // The Eldieme Necropolis: eight switch plates, each of which moves
        // all twenty gates (and not the Cermet Door).
        let plates: Vec<_> = zone(195).filter(|r| r.is_lever()).collect();
        assert_eq!(plates.len(), 8);
        assert!(plates
            .iter()
            .all(|r| r.name.ends_with("Plate") && r.opens.len() == 20));
        assert_eq!(zone(195).filter(|r| r.name.ends_with("Gate")).count(), 20);
        assert!(names(195, "Cermet Door") && !names(195, "East Plate"));
        // Garlaige Citadel: the three Banishing Gates, no lever.
        assert_eq!(zone(200).count(), 3);
        assert!(names(200, "Banishing Gate #3"));
        // The Maze of Shakhrami: the two doors by name, not by entity order.
        let maze: Vec<_> = zone(198).map(|r| (r.name.as_str(), &r.tag)).collect();
        assert_eq!(maze, [("Cermet Door", b"_5i1"), ("Iron Door", b"_5i0")]);
    }

    /// The doors entity order ties to a neighbour's model: the Walahra
    /// Temple's was the Ironbound Gate's, which is locked, and the Starway
    /// Stairway's the Vestal Chamber's.
    #[test]
    fn town_doors_carry_their_own_names() {
        let tag = |z: u16, name: &str| {
            let mut rows = zone(z).filter(|r| r.name == name).map(|r| r.tag);
            rows.next().unwrap()
        };
        assert_eq!(tag(50, "Door: Walahra Temple"), *b"_1e3");
        assert_eq!(tag(50, "Door: Chamber of Passage"), *b"_1e4");
        assert_eq!(tag(242, "Door:Starway Stairway"), *b"_6q1");
        assert_eq!(tag(242, "Door:Vestal Chamber"), *b"_6q2");
    }

    #[test]
    fn open_doors_are_listed_by_zone_and_tag() {
        // Norg's second Oaken Door; its first is Gilgamesh's, kept shut.
        assert!(open_to_all(252, *b"_701") && !open_to_all(252, *b"_700"));
        assert!(open_to_all(138, *b"_3u5") && !open_to_all(99, *b"_2r1"));
        for bad in [
            "252",
            "252\t701",
            "x\t_701",
            "252\t_701\n252\t_701",
            "3\t_0a1\n2\t_0a1",
        ] {
            assert!(parse_open(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn the_parser_refuses_what_it_does_not_understand() {
        for bad in [
            "196\tLever\t0\t1\t_5ga",
            "196\tLever\t1\t1\t_5ga\t-",
            "196\tLever\t0\t1\t5ga_\t-",
            "196\tLever\t0\t1\t_5ga\t_5g0",
            "196\tDoor\t0\t2\t_5g0\t-\n196\tDoor\t0\t2\t_5g1\t-",
            "196\tDoor\t0\t2\t_5g0\t-\n196\tDoor\t1\t3\t_5g1\t-",
            "196\tDoor\t0\t1\t_5g0\t-\n196\tGate\t0\t1\t_5g0\t-",
            "x\tDoor\t0\t1\t_5g0\t-",
            // A switch plate without a gate to move.
            "195\tPlate\t0\t1\t_5fl\t*",
            "195\tCermet Door\t0\t1\t_5ft\t-\n195\tPlate\t0\t1\t_5fl\t*",
            "",
        ] {
            assert!(parse(bad).is_err(), "{bad:?}");
        }
        assert!(parse("196\tDoor\t0\t1\t_5g0\t-\n196\tLever\t0\t1\t_5ga\t_5g0").is_ok());
    }

    #[test]
    fn rows_bind_by_name_and_ordinal_whatever_the_entity_ids() {
        // An install whose ids are one lower than LandSandBoat's.
        let names: Vec<(u32, String)> = [
            (0x010c_61fe, "Cermet Door"),
            (0x010c_61ff, "Strange Apparatus"),
            (0x010c_6216, "Iron Door"),
        ]
        .into_iter()
        .map(|(id, n)| (id, n.to_string()))
        .collect();
        let bound: Vec<(u32, [u8; 4])> = bind(198, &names)
            .into_iter()
            .map(|(id, r)| (id, r.tag))
            .collect();
        assert_eq!(bound, [(0x010c_61fe, *b"_5i1"), (0x010c_6216, *b"_5i0")]);
        // Another count of that name on this client: that name is left out.
        let mut more = names.clone();
        more.push((0x010c_6220, "Iron Door".into()));
        let bound = bind(198, &more);
        assert_eq!(bound.len(), 1);
        assert_eq!(bound[0].1.name, "Cermet Door");
        assert!(bind(100, &names).is_empty());
    }
}
