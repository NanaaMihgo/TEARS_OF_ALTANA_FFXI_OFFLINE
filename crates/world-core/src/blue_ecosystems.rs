//! The ecosystem of each Blue Magic spell, and how one ecosystem stands
//! against another (monster correlation).
use std::collections::BTreeMap;
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/lsb/blue-ecosystems.tsv");

/// Each ecosystem with the one it is strong against. Undead and arcana,
/// dragons and demons, luminians and luminions are strong against each other.
const STRONG: [(&str, &str); 13] = [
    ("beast", "lizard"),
    ("lizard", "vermin"),
    ("vermin", "plantoid"),
    ("plantoid", "beast"),
    ("aquan", "amorph"),
    ("amorph", "bird"),
    ("bird", "aquan"),
    ("undead", "arcana"),
    ("arcana", "undead"),
    ("dragon", "demon"),
    ("demon", "dragon"),
    ("luminian", "luminion"),
    ("luminion", "luminian"),
];

fn parse(source: &'static str) -> Result<BTreeMap<u16, &'static str>, String> {
    let mut out = BTreeMap::new();
    for line in source.lines().filter(|l| !l.starts_with('#')) {
        let bad = || format!("blue-ecosystems.tsv: {line}");
        let mut f = line.split('\t');
        let (Some(id), Some(_), Some(kind), None) = (f.next(), f.next(), f.next(), f.next()) else {
            return Err(bad());
        };
        let id = id.parse().map_err(|_| bad())?;
        if out.insert(id, kind).is_some() {
            return Err(bad());
        }
    }
    Ok(out)
}

/// The ecosystem of the spell with this native id.
pub fn of(spell: u16) -> Option<&'static str> {
    static DATA: OnceLock<BTreeMap<u16, &'static str>> = OnceLock::new();
    DATA.get_or_init(|| parse(SOURCE).expect("blue ecosystem table"))
        .get(&spell)
        .copied()
}

/// 1 when `own` is strong against `other`, -1 when it is the weak side of a
/// circle, 0 otherwise.
pub fn strength(own: &str, other: &str) -> i32 {
    if STRONG.contains(&(own, other)) {
        1
    } else if STRONG.contains(&(other, own)) {
        -1
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_circles_and_the_table_hold() {
        assert!(parse("1\ta").is_err() && parse("1\ta\tbeast\n1\tb\tbird").is_err());
        assert_eq!(strength("beast", "lizard"), 1);
        assert_eq!(strength("lizard", "beast"), -1);
        assert_eq!(strength("undead", "arcana"), 1);
        assert_eq!(strength("arcana", "undead"), 1);
        assert_eq!(strength("beast", "bird"), 0);
        let known: Vec<_> = crate::lsb_mobs::tables()
            .unwrap()
            .species
            .values()
            .map(|s| s.ecosystem.as_str())
            .collect();
        for (_, kind) in parse(SOURCE).unwrap() {
            assert!(known.contains(&kind), "{kind}");
        }
        // Sprout Smack is a mandragora's.
        let smack = crate::blue_catalog::BLUE_MAGIC
            .iter()
            .find(|s| s.name == "Sprout Smack")
            .unwrap();
        assert_eq!(of(smack.native), Some("plantoid"));
    }
}
