//! ENGINE-AUTHORED: where the early authored camps stood.
//!
//! The area plans first placed some of each field area's monsters by hand,
//! in groups beside the area's entry. Those monsters now stand at
//! LandSandBoat's spawn points (the plans' own rows). An area's identity
//! covers every actor's home, so a save made before the move is bound to
//! the old homes. This table keeps them (`content/npc/camp-relocations.tsv`:
//! the plans' former rows, the engine's own placements) so that such a save
//! can be recognised and its monsters moved (`world_host::source_rebase`,
//! the viewer's `camp_relocation`).
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/npc/camp-relocations.tsv");
const MAGIC: &str = "FFXI_CAMP_RELOCATIONS 1";

/// One monster's former placement: the plan's `x`, floor hint and `z`. Its
/// home was the floor within 0.6 m of the hint.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Former {
    pub zone: u16,
    pub id: u32,
    pub x: f32,
    pub floor: f32,
    pub z: f32,
}

pub fn parse(text: &str) -> Result<Vec<Former>, String> {
    let mut lines = text.lines();
    if lines.next() != Some(MAGIC) {
        return Err("Camp relocation table: unknown header.".into());
    }
    let mut rows: Vec<Former> = Vec::new();
    for (n, line) in lines.enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let bad = |what: &str| format!("Camp relocation table line {}: {what}", n + 2);
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() != 5 {
            return Err(bad("expected 5 columns"));
        }
        let zone: u16 = f[0].parse().map_err(|_| bad("zone"))?;
        let id = f[1]
            .strip_prefix("0x")
            .and_then(|h| u32::from_str_radix(h, 16).ok())
            .ok_or_else(|| bad("id"))?;
        let number = |s: &str| {
            s.parse::<f32>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or_else(|| bad("coordinate"))
        };
        if (id >> 12) & 0xfff != u32::from(zone) || id & 0xff00_0000 != 0x0100_0000 {
            return Err(bad("the id is not an entity of its zone"));
        }
        if rows.iter().any(|r| r.id == id) {
            return Err(bad("duplicate id"));
        }
        rows.push(Former {
            zone,
            id,
            x: number(f[2])?,
            floor: number(f[3])?,
            z: number(f[4])?,
        });
    }
    if rows.is_empty() {
        return Err("Camp relocation table has no rows.".into());
    }
    Ok(rows)
}

/// The compiled table.
pub fn table() -> &'static [Former] {
    static TABLE: OnceLock<Vec<Former>> = OnceLock::new();
    TABLE.get_or_init(|| parse(SOURCE).expect("the compiled camp relocation table parses"))
}

/// The former placements of `zone`'s monsters.
pub fn of_zone(zone: u16) -> impl Iterator<Item = &'static Former> {
    table().iter().filter(move |r| r.zone == zone)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_compiled_table_parses_and_names_each_monster_once() {
        let rows = table();
        assert_eq!(rows.len(), 213);
        assert_eq!(of_zone(100).count(), 8);
        assert!(of_zone(100).all(|r| r.zone == 100));
        assert_eq!(of_zone(230).count(), 0);
    }

    #[test]
    fn the_parser_refuses_what_it_does_not_understand() {
        let ok = format!("{MAGIC}\n# note\n100\t0x01064006\t-139\t60\t235\n");
        assert_eq!(
            parse(&ok).unwrap(),
            [Former {
                zone: 100,
                id: 0x0106_4006,
                x: -139.,
                floor: 60.,
                z: 235.
            }]
        );
        for bad in [
            "FFXI_CAMP_RELOCATIONS 2\n100\t0x01064006\t-139\t60\t235\n".to_string(),
            format!("{MAGIC}\n"),
            format!("{MAGIC}\n100\t0x01064006\t-139\t60\n"),
            format!("{MAGIC}\n101\t0x01064006\t-139\t60\t235\n"),
            format!("{MAGIC}\n100\t01064006\t-139\t60\t235\n"),
            format!("{MAGIC}\n100\t0x01064006\t-139\tnan\t235\n"),
            format!("{ok}100\t0x01064006\t1\t2\t3\n"),
        ] {
            assert!(parse(&bad).is_err(), "{bad:?}");
        }
    }
}
