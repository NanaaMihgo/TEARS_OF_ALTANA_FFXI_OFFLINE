//! re794: the owned merit menu text (`merits.ui`, `FFXI_UI_MERITS`).
//!
//! The English merit table of the install (logical slot 55686, a `d_msg`
//! file of 4,098 one-string rows) holds, for each LandSandBoat merit id, its
//! name at row `id` and its help at row `id + 1` ("Max HP" / "Adjust your
//! maximum HP by 10 points."), and for each category its name and help at
//! rows `2 + 2k` and `3 + 2k`, where `k` is the category id / 0x40 - 1 (a
//! job's group 2 shares its group 1 rows: "Warrior" / "Adjust various
//! abilities for WAR lv.75 or above."). The cache keeps those rows for the
//! 274 merits and 50 categories of `world_core::retail_merits`, in its order,
//! so the viewer never reads the install. Text keeps printable ASCII and line
//! breaks; any other byte becomes a space. The reference install (2019)
//! predates 20 of LandSandBoat's merits (Animus Solace/Misery, BLM and RDM
//! group 2 after the spell merits, Con Anima/Brio, Yonin/Innin Effect,
//! the NIN magic rows): their rows are empty and the viewer shows their
//! LandSandBoat names.
use std::path::Path;
use world_core::area::fingerprint;
use world_core::retail_merits;

pub const SLOT: usize = 55686;
const MAGIC: &[u8; 8] = b"FFXIMERT";
const VERSION: u32 = 1;
const MAX_BYTES: usize = 1 << 20;
const MAX_TEXT: usize = 512;

fn rules() -> u64 {
    fingerprint(
        &[
            b"owned-merit-text-v1:slot55686:merit-row-id-help-id+1:category-row-2+2k-help-3+2k:group2-shares-group1:ascii-and-newlines\0"
                .as_slice(),
            &retail_merits::identity().to_le_bytes(),
        ]
        .concat(),
    )
}

/// One name and its help text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub help: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MeritText {
    /// By `retail_merits` category index.
    pub categories: Vec<Entry>,
    /// By `retail_merits` merit index.
    pub merits: Vec<Entry>,
}

fn clean(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|&b| match b {
            b'\n' => '\n',
            0x20..=0x7e => b as char,
            _ => ' ',
        })
        .collect::<String>()
        .trim()
        .to_string()
}

/// Read the owned rows of the install's merit table.
pub fn bake(install: &Path) -> Result<MeritText, String> {
    let tables = formats::ftable::FileTables::open(install).map_err(|e| e.to_string())?;
    let file = tables
        .resolve(SLOT)
        .ok_or("The merit table slot is not owned")?;
    let bytes = std::fs::read(formats::ftable::FileTables::path_for(install, &file))
        .map_err(|e| format!("Read the merit table: {e}"))?;
    let table = formats::message::MessageTable::decode(&bytes).map_err(|e| e.to_string())?;
    let row = |i: usize| -> Result<String, String> {
        let s = table
            .strings(i)
            .and_then(|s| s.first().copied())
            .ok_or_else(|| format!("Merit table row {i} is not a string row"))?;
        Ok(clean(s))
    };
    let c = retail_merits::catalog();
    let categories = c
        .categories
        .iter()
        .map(|k| {
            Ok(Entry {
                name: row(k.text_row())?,
                help: row(k.text_row() + 1)?,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let merits = c
        .merits
        .iter()
        .map(|m| {
            Ok(Entry {
                name: row(m.text_row())?,
                help: row(m.text_row() + 1)?,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let text = MeritText { categories, merits };
    check(&text)?;
    Ok(text)
}

fn check(t: &MeritText) -> Result<(), String> {
    let c = retail_merits::catalog();
    if t.categories.len() != c.categories.len()
        || t.merits.len() != c.merits.len()
        || t.categories
            .iter()
            .chain(&t.merits)
            .any(|e| e.name.len() > MAX_TEXT || e.help.len() > MAX_TEXT)
        || t.categories.iter().any(|e| e.name.is_empty())
    {
        return Err("Merit text does not match the merit table".into());
    }
    Ok(())
}

pub fn encode(t: &MeritText) -> Result<Vec<u8>, String> {
    check(t)?;
    let mut b = Vec::new();
    b.extend(MAGIC);
    b.extend(VERSION.to_le_bytes());
    b.extend(rules().to_le_bytes());
    for e in t.categories.iter().chain(&t.merits) {
        for s in [&e.name, &e.help] {
            b.extend((s.len() as u16).to_le_bytes());
            b.extend(s.as_bytes());
        }
    }
    b.extend(fingerprint(&b).to_le_bytes());
    Ok(b)
}

pub fn decode(b: &[u8]) -> Result<MeritText, String> {
    if b.len() < 28 || b.len() > MAX_BYTES {
        return Err("Merit text cache size".into());
    }
    let (body, sum) = b.split_at(b.len() - 8);
    if fingerprint(body).to_le_bytes() != sum
        || &body[..8] != MAGIC
        || body[8..12] != VERSION.to_le_bytes()
        || body[12..20] != rules().to_le_bytes()
    {
        return Err("Unknown or changed merit text cache".into());
    }
    let mut at = 20;
    let mut next = || -> Result<String, String> {
        let n = u16::from_le_bytes(
            body.get(at..at + 2)
                .ok_or("Truncated merit text")?
                .try_into()
                .unwrap(),
        ) as usize;
        let s = body.get(at + 2..at + 2 + n).ok_or("Truncated merit text")?;
        at += 2 + n;
        String::from_utf8(s.to_vec()).map_err(|_| "Merit text is not text".to_string())
    };
    let c = retail_merits::catalog();
    let mut entry = || -> Result<Entry, String> {
        Ok(Entry {
            name: next()?,
            help: next()?,
        })
    };
    let categories = (0..c.categories.len())
        .map(|_| entry())
        .collect::<Result<Vec<_>, _>>()?;
    let merits = (0..c.merits.len())
        .map(|_| entry())
        .collect::<Result<Vec<_>, _>>()?;
    let t = MeritText { categories, merits };
    check(&t)?;
    if encode(&t)? != b {
        return Err("Noncanonical merit text cache".into());
    }
    Ok(t)
}

pub fn read(path: &Path) -> Result<MeritText, String> {
    let b = std::fs::read(path).map_err(|e| format!("Read merit text cache: {e}"))?;
    decode(&b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> MeritText {
        let c = retail_merits::catalog();
        MeritText {
            categories: c
                .categories
                .iter()
                .map(|k| Entry {
                    name: k.key.clone(),
                    help: "help".into(),
                })
                .collect(),
            merits: c
                .merits
                .iter()
                .map(|m| Entry {
                    name: m.fallback_name(),
                    help: String::new(),
                })
                .collect(),
        }
    }

    #[test]
    fn the_cache_round_trips_and_refuses_changes() {
        let t = sample();
        let b = encode(&t).unwrap();
        assert_eq!(decode(&b).unwrap(), t);
        let mut bad = b.clone();
        bad[30] ^= 1;
        assert!(decode(&bad).is_err());
    }

    /// Owned data (FFXI_DATA_DIR): the install's names are the retail ones.
    #[test]
    fn owned_merit_text_names_every_merit_and_category() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let t = bake(Path::new(&root)).unwrap();
        let name = |key: &str| &t.merits[retail_merits::index(key).unwrap()].name;
        assert_eq!(name("max_hp"), "Max HP");
        assert_eq!(name("warriors_charge"), "Warrior's Charge");
        assert_eq!(name("sange"), "Sange");
        assert_eq!(name("convergence"), "Convergence");
        assert_eq!(name("no_foot_rise"), "No Foot Rise");
        assert_eq!(name("requiescat"), "Requiescat");
        let war = retail_merits::by_key("berserk_recast").category;
        assert_eq!(t.categories[war].name, "Warrior");
        assert!(t.categories[0]
            .help
            .starts_with("Adjust your maximum HP and MP."));
        assert!(name("animus_solace").is_empty(), "newer than the install");
        let empty = t.merits.iter().filter(|e| e.name.is_empty()).count();
        assert_eq!(empty, 20);
        assert_eq!(decode(&encode(&t).unwrap()).unwrap(), t);
    }
}
