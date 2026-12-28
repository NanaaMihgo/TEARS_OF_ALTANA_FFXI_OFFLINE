//! Private key-item cache (`FFXIUIKI`): the owned English key items
//! ([`formats::key_item::book`], slot 55695) by category, with their
//! descriptions, as the Key Items window shows them. Text as the item cache
//! keeps it ([`crate::ui_items::text`]). No owned bytes are embedded here.
use std::{fs::File, io::Read, path::Path};
use world_core::area::fingerprint;

pub const MAX_BYTES: usize = 4 << 20;
const VERSION: u32 = 1;

fn rules() -> u64 {
    fingerprint(b"owned-key-items-v1:slot-55695:category-row-ends-its-members:ascii-gaiji")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub id: u16,
    pub category: u8,
    pub name: String,
    /// Its description, one line per line of the original.
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyItems {
    /// Fingerprint of the owned table.
    pub source: u64,
    pub categories: Vec<String>,
    /// In the table's order, which is the window's.
    pub entries: Vec<Entry>,
}

impl KeyItems {
    pub fn get(&self, id: u16) -> Option<&Entry> {
        self.entries.iter().find(|e| e.id == id)
    }

    fn validate(&self) -> Result<(), String> {
        let mut ids: Vec<u16> = self.entries.iter().map(|e| e.id).collect();
        ids.sort_unstable();
        if self.source == 0
            || self.categories.is_empty()
            || self.categories.len() > 64
            || self.entries.is_empty()
            || self.entries.len() > usize::from(u16::MAX)
            || ids.first() == Some(&0)
            || ids.windows(2).any(|w| w[0] == w[1])
            || self
                .categories
                .iter()
                .any(|c| c.is_empty() || c.len() > 255)
            || self.entries.iter().any(|e| {
                usize::from(e.category) >= self.categories.len()
                    || e.name.is_empty()
                    || e.name.len() > 255
                    || e.text.len() > 4096
            })
        {
            return Err("Invalid key-item cache.".into());
        }
        Ok(())
    }

    pub fn encode(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        let mut b = Vec::new();
        b.extend(b"FFXIUIKI");
        b.extend(VERSION.to_le_bytes());
        b.extend(self.source.to_le_bytes());
        b.extend(rules().to_le_bytes());
        b.push(self.categories.len() as u8);
        for c in &self.categories {
            b.push(c.len() as u8);
            b.extend(c.as_bytes());
        }
        b.extend((self.entries.len() as u16).to_le_bytes());
        for e in &self.entries {
            b.extend(e.id.to_le_bytes());
            b.push(e.category);
            b.push(e.name.len() as u8);
            b.extend(e.name.as_bytes());
            b.extend((e.text.len() as u16).to_le_bytes());
            b.extend(e.text.as_bytes());
        }
        b.extend(fingerprint(&b).to_le_bytes());
        Ok(b)
    }

    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let bad = || "Invalid key-item cache extent/header/rules/checksum.".to_string();
        if b.len() > MAX_BYTES || b.len() < 39 {
            return Err(bad());
        }
        let (body, sum) = b.split_at(b.len() - 8);
        if fingerprint(body).to_le_bytes() != sum || &body[..8] != b"FFXIUIKI" {
            return Err(bad());
        }
        struct Read<'a>(&'a [u8]);
        impl<'a> Read<'a> {
            fn take(&mut self, n: usize) -> Option<&'a [u8]> {
                let (head, rest) = self.0.split_at_checked(n)?;
                self.0 = rest;
                Some(head)
            }
            fn byte(&mut self) -> Option<u8> {
                self.take(1).map(|b| b[0])
            }
            fn word(&mut self) -> Option<u16> {
                self.take(2).map(|b| u16::from_le_bytes([b[0], b[1]]))
            }
            fn text(&mut self, n: usize) -> Option<String> {
                String::from_utf8(self.take(n)?.to_vec()).ok()
            }
        }
        let mut r = Read(&body[8..]);
        let read = |r: &mut Read| -> Option<Self> {
            let version = u32::from_le_bytes(r.take(4)?.try_into().ok()?);
            let source = u64::from_le_bytes(r.take(8)?.try_into().ok()?);
            let kept = u64::from_le_bytes(r.take(8)?.try_into().ok()?);
            if version != VERSION || kept != rules() {
                return None;
            }
            let mut categories = Vec::new();
            for _ in 0..r.byte()? {
                let n = r.byte()?;
                categories.push(r.text(n.into())?);
            }
            let mut entries = Vec::new();
            for _ in 0..r.word()? {
                let (id, category, n) = (r.word()?, r.byte()?, r.byte()?);
                let name = r.text(n.into())?;
                let n = r.word()?;
                let text = r.text(n.into())?;
                entries.push(Entry {
                    id,
                    category,
                    name,
                    text,
                });
            }
            r.0.is_empty().then_some(Self {
                source,
                categories,
                entries,
            })
        };
        let book = read(&mut r).ok_or_else(bad)?;
        book.validate()?;
        Ok(book)
    }
}

/// The cache from the owned table's bytes.
pub fn convert(table: &[u8]) -> Result<KeyItems, String> {
    let book = formats::key_item::book(table).map_err(|e| e.to_string())?;
    let out = KeyItems {
        source: fingerprint(table),
        categories: book
            .categories
            .iter()
            .map(|c| crate::ui_items::text(c))
            .collect(),
        entries: book
            .entries
            .iter()
            .filter_map(|e| {
                let lines: Vec<String> = e
                    .text
                    .split(|b| *b == b'\n')
                    .map(crate::ui_items::text)
                    .collect();
                Some(Entry {
                    id: u16::try_from(e.id).ok()?,
                    category: u8::try_from(e.category).ok()?,
                    name: crate::ui_items::text(&e.name),
                    text: lines.join("\n").trim_matches('\n').to_owned(),
                })
            })
            .filter(|e| !e.name.is_empty())
            .collect(),
    };
    out.validate()?;
    Ok(out)
}

pub fn read(path: &Path) -> Result<KeyItems, String> {
    let mut b = Vec::new();
    File::open(path)
        .map_err(|e| format!("Open key-item cache: {e}"))?
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut b)
        .map_err(|e| format!("Read bounded key-item cache: {e}"))?;
    KeyItems::decode(&b)
}

pub fn write(path: &Path, items: &KeyItems) -> Result<(), String> {
    crate::area::write_payload(path, &items.encode()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_item_cache_round_trips_and_refuses_damage() {
        let entry = |id, category, name: &str| Entry {
            id,
            category,
            name: name.into(),
            text: "One line.\nAnother.".into(),
        };
        let k = KeyItems {
            source: 7,
            categories: vec!["First".into(), "Second".into()],
            entries: vec![entry(9, 0, "a letter"), entry(2, 1, "a map")],
        };
        let b = k.encode().unwrap();
        assert_eq!(KeyItems::decode(&b).unwrap(), k);
        assert_eq!(k.get(2).unwrap().category, 1);
        for i in 0..b.len() {
            let mut bad = b.clone();
            bad[i] ^= 1;
            assert!(KeyItems::decode(&bad).is_err(), "byte {i}");
        }
    }

    /// With the owned install: the maps the engine sells are in one category,
    /// which holds nothing the engine calls a letter.
    #[test]
    fn owned_maps_share_a_category_and_have_descriptions() {
        let Some(root) = owned_tests::install() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let ft = formats::ftable::FileTables::open(root).unwrap();
        let r = ft.resolve(formats::key_item::SLOT).unwrap();
        let bytes = std::fs::read(formats::ftable::FileTables::path_for(root, &r)).unwrap();
        let book = convert(&bytes).unwrap();
        let of = |id: u16| book.get(id).unwrap_or_else(|| panic!("key item {id}"));
        let maps: Vec<u8> = world_core::map_vendors::key_items()
            .map(|id| of(id as u16).category)
            .collect();
        assert!(maps.len() > 50 && maps.windows(2).all(|w| w[0] == w[1]));
        assert_ne!(of(1).category, maps[0]);
        assert!(!of(1).text.is_empty());
        assert_eq!(KeyItems::decode(&book.encode().unwrap()).unwrap(), book);
    }
}
