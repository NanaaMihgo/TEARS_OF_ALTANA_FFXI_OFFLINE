//! Blue Magic learning sources (`content/campaign/blue-sources.txt`): which
//! monster family teaches each spell, and which of this engine's enemy keys
//! belong to each family. Spell families are community data from an
//! era-faithful level-75 reference; enemy bindings are authored. Blue Mage
//! stays gated.
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/campaign/blue-sources.txt");
/// Authored offline learn chance per eligible defeat (percent).
pub const LEARN_PERCENT: u64 = 25;

#[derive(Debug)]
struct Sources {
    spells: Vec<(u16, String)>,
    enemies: Vec<(String, String)>,
}

fn sources() -> Result<&'static Sources, String> {
    static DATA: OnceLock<Result<Sources, String>> = OnceLock::new();
    DATA.get_or_init(|| parse(SOURCE))
        .as_ref()
        .map_err(Clone::clone)
}

fn parse(source: &str) -> Result<Sources, String> {
    let mut lines = source
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'));
    if lines.next() != Some("FFXI_BLUE_SOURCES 1") {
        return Err("Unknown Blue Magic source revision".into());
    }
    let mut out = Sources {
        spells: Vec::new(),
        enemies: Vec::new(),
    };
    for line in lines {
        let f: Vec<_> = line.split(' ').collect();
        match f.as_slice() {
            ["spell", native, family] => {
                let native: u16 = native.parse().map_err(|_| "Invalid Blue Magic source")?;
                if crate::blue_catalog::by_native(native).is_none()
                    || out.spells.iter().any(|(n, _)| *n == native)
                {
                    return Err(format!("Invalid Blue Magic source spell {native}"));
                }
                out.spells.push((native, family.to_string()));
            }
            ["enemy", key, family] => {
                if out.enemies.iter().any(|(k, _)| k == key)
                    || !out.spells.iter().any(|(_, f)| f == family)
                {
                    return Err(format!("Invalid Blue Magic enemy binding {key}"));
                }
                out.enemies.push((key.to_string(), family.to_string()));
            }
            _ => return Err("Invalid Blue Magic source row".into()),
        }
    }
    Ok(out)
}

pub fn validate_definition() -> Result<(), String> {
    let s = sources()?;
    let catalog = crate::enemies::builtin()?;
    for (key, _) in &s.enemies {
        if !catalog.has_key(key) {
            return Err(format!("Blue Magic binding names no enemy {key}"));
        }
    }
    Ok(())
}

/// The family that teaches `native`, if the source is settled.
pub fn family(native: u16) -> Option<&'static str> {
    sources()
        .ok()?
        .spells
        .iter()
        .find(|(n, _)| *n == native)
        .map(|(_, f)| f.as_str())
}
/// The Blue Magic family of an enemy key, if bound.
pub fn enemy_family(key: &str) -> Option<&'static str> {
    sources()
        .ok()?
        .enemies
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, f)| f.as_str())
}
/// Spells this enemy can teach at `level` that the book lacks, lowest level
/// (then native) first.
pub fn learnable(key: &str, level: u8, book: &crate::blue_set::Book) -> Vec<u16> {
    let Some(family) = enemy_family(key) else {
        return Vec::new();
    };
    crate::blue_catalog::BLUE_MAGIC
        .iter()
        .filter(|s| s.level <= level && !book.knows(s.native))
        .filter(|s| self::family(s.native) == Some(family))
        .map(|s| s.native)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blue_sources_cover_100_spells_and_bind_real_enemy_keys() {
        validate_definition().unwrap();
        let s = sources().unwrap();
        assert_eq!(s.spells.len(), 100);
        assert_eq!(family(513), Some("Uragnite"));
        assert_eq!(enemy_family("ronfaure.rabbit.young"), Some("Rabbit"));
        let book = crate::blue_set::Book::default();
        let foot_kick = crate::blue_catalog::BLUE_MAGIC
            .iter()
            .find(|s| s.name == "Foot Kick")
            .unwrap()
            .native;
        assert_eq!(
            learnable("ronfaure.rabbit.young", 1, &book),
            vec![foot_kick]
        );
        // Wild Carrot (30) joins at level 30.
        assert_eq!(learnable("ronfaure.rabbit.young", 30, &book).len(), 2);
        assert!(learnable("ronfaure.rabbit.young", 0, &book).is_empty());
        assert!(learnable("feiyin.archlich", 75, &book).is_empty());
        // Seven census rows stay without a settled source.
        let unsettled = crate::blue_catalog::BLUE_MAGIC
            .iter()
            .filter(|s| family(s.native).is_none())
            .count();
        assert_eq!(unsettled, 7);
    }
}
