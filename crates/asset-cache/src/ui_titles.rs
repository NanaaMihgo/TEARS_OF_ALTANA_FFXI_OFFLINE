//! re846: private title-name cache (`FFXIUITT`): the owned English title
//! names ([`formats::title_names`], slot 55704) by title id, as the Titles
//! page, the status window and the log draw them. Text as the item cache
//! keeps it ([`crate::ui_items::text`]: printable ASCII and the client's
//! codes). No owned bytes are embedded here.
use std::{fs::File, io::Read, path::Path};
use world_core::area::fingerprint;

pub const MAX_BYTES: usize = 1 << 20;
pub const MAX_NAME: usize = 64;
const VERSION: u32 = 1;

fn rules() -> u64 {
    fingerprint(b"owned-titles-v1:slot-55704:row-is-title-id:ascii-gaiji-colour-codes")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Titles {
    /// Fingerprint of the owned table.
    pub source: u64,
    /// `(id, name)`, ids ascending and unique.
    pub names: Vec<(u16, String)>,
}

impl Titles {
    pub fn name(&self, id: u16) -> Option<&str> {
        self.names
            .binary_search_by_key(&id, |(i, _)| *i)
            .ok()
            .map(|i| self.names[i].1.as_str())
    }

    fn validate(&self) -> Result<(), String> {
        if self.source == 0
            || !self.names.windows(2).all(|w| w[0].0 < w[1].0)
            || self
                .names
                .iter()
                .any(|(id, n)| *id == 0 || n.is_empty() || n.len() > MAX_NAME)
        {
            return Err("Invalid title cache.".into());
        }
        Ok(())
    }

    pub fn encode(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        let mut b = Vec::new();
        b.extend(b"FFXIUITT");
        b.extend(VERSION.to_le_bytes());
        b.extend(self.source.to_le_bytes());
        b.extend(rules().to_le_bytes());
        b.extend((self.names.len() as u32).to_le_bytes());
        for (id, n) in &self.names {
            b.extend(id.to_le_bytes());
            b.push(n.len() as u8);
            b.extend(n.as_bytes());
        }
        b.extend(fingerprint(&b).to_le_bytes());
        Ok(b)
    }

    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let bad = || "Invalid title cache extent/header/rules/checksum.".to_string();
        if b.len() > MAX_BYTES || b.len() < 40 {
            return Err(bad());
        }
        let (body, sum) = b.split_at(b.len() - 8);
        if fingerprint(body).to_le_bytes() != sum || &body[..8] != b"FFXIUITT" {
            return Err(bad());
        }
        let u32_at = |o: usize| u32::from_le_bytes(body[o..o + 4].try_into().unwrap());
        let u64_at = |o: usize| u64::from_le_bytes(body[o..o + 8].try_into().unwrap());
        if u32_at(8) != VERSION || u64_at(20) != rules() {
            return Err(bad());
        }
        let source = u64_at(12);
        let count = u32_at(28) as usize;
        let mut at = 32;
        let mut names = Vec::with_capacity(count.min(4096));
        for _ in 0..count {
            let head = body.get(at..at + 3).ok_or_else(bad)?;
            let id = u16::from_le_bytes([head[0], head[1]]);
            let n = usize::from(head[2]);
            let name = body.get(at + 3..at + 3 + n).ok_or_else(bad)?;
            names.push((id, String::from_utf8(name.to_vec()).map_err(|_| bad())?));
            at += 3 + n;
        }
        if at != body.len() {
            return Err(bad());
        }
        let t = Self { source, names };
        t.validate()?;
        Ok(t)
    }
}

/// The cache from the owned table's bytes.
pub fn convert(table: &[u8]) -> Result<Titles, String> {
    let rows = formats::title_names::decode(table).map_err(|e| e.to_string())?;
    let names = rows
        .into_iter()
        .map(|(id, n)| (id, crate::ui_items::text(&n)))
        .filter(|(_, n)| !n.is_empty() && n.len() <= MAX_NAME)
        .collect();
    let t = Titles {
        source: fingerprint(table),
        names,
    };
    t.validate()?;
    Ok(t)
}

pub fn read(path: &Path) -> Result<Titles, String> {
    let mut b = Vec::new();
    File::open(path)
        .map_err(|e| format!("Open title cache: {e}"))?
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut b)
        .map_err(|e| format!("Read bounded title cache: {e}"))?;
    Titles::decode(&b)
}

pub fn write(path: &Path, titles: &Titles) -> Result<(), String> {
    crate::area::write_payload(path, &titles.encode()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_cache_round_trips_and_refuses_damage() {
        let t = Titles {
            source: 7,
            names: vec![(1, "Fodderchief Flayer".into()), (601, "Knight".into())],
        };
        let b = t.encode().unwrap();
        assert_eq!(Titles::decode(&b).unwrap(), t);
        assert_eq!(t.name(601), Some("Knight"));
        assert_eq!(t.name(2), None);
        for i in 0..b.len() {
            let mut bad = b.clone();
            bad[i] ^= 1;
            assert!(Titles::decode(&bad).is_err(), "byte {i}");
        }
    }

    /// With the owned install (`FFXI_DATA_DIR`): the owned table's rows are
    /// LandSandBoat's title ids, name for name.
    #[test]
    fn owned_title_rows_are_landsandboat_ids() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let root = std::path::Path::new(&root);
        let ft = formats::ftable::FileTables::open(root).unwrap();
        let r = ft.resolve(formats::title_names::SLOT).unwrap();
        let bytes = std::fs::read(formats::ftable::FileTables::path_for(root, &r)).unwrap();
        let t = convert(&bytes).unwrap();
        assert_eq!(t.name(601), Some("Knight of the Swiftwing Griffin"));
        assert_eq!(t.name(610), Some("Battle of Jeuno Veteran"));
        assert_eq!(t.name(850), Some("Potation Pathfinder"));
        let norm = |s: &str| {
            s.chars()
                .filter(char::is_ascii_alphanumeric)
                .collect::<String>()
                .to_ascii_uppercase()
        };
        let mut checked = 0;
        for (id, name) in &t.names {
            if let Some(lsb) = world_core::titles::lsb_name(*id) {
                assert_eq!(norm(name), norm(lsb), "title {id}");
                checked += 1;
            }
        }
        assert!(checked > 1000, "{checked}");
        for a in world_core::titles::awards() {
            assert!(t.name(a.title).is_some(), "{a:?}");
        }
    }
}
