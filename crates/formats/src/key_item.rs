//! re781: the owned English key-item table (logical slot 55695,
//! `ROM/175/35.DAT` in the English install), a `d_msg` file of fixed
//! 700-byte rows. Each row holds seven fields ([`crate::message::Field`]):
//! the key-item id, an article code, two empty strings, the singular and
//! plural in-text names and the description. Row 0 is a header row
//! ("in-text name").
//!
//! Article codes (the word event text puts before the name for its `6`
//! key-item segment): 1 "the" (Zeruhn report, Kindred report), 2 "a"
//! (letter to the consuls, Kindred crest), 3 "an" (Orcish hut key, old
//! ring), 4 "some" (clock tower oil, cold medicine). Reading of the owned
//! names: LIKELY.
use crate::message::{Field, MessageTable};
use crate::{FormatError, FormatResult};

/// The English key-item table's logical slot.
pub const SLOT: usize = 55695;

/// One key item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyItem {
    pub id: u32,
    pub article: u32,
    /// Singular in-text name, client encoding.
    pub name: Vec<u8>,
}

impl KeyItem {
    /// The English article word for [`Self::article`], if known.
    pub fn article_word(&self) -> Option<&'static str> {
        match self.article {
            1 => Some("the"),
            2 => Some("a"),
            3 => Some("an"),
            4 => Some("some"),
            _ => None,
        }
    }
}

/// One key item with what the Key Items window shows of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub id: u32,
    /// Index into [`Book::categories`].
    pub category: usize,
    /// Singular in-text name, client encoding.
    pub name: Vec<u8>,
    /// The description (lines end in 0x0A), client encoding.
    pub text: Vec<u8>,
}

/// The table by category, in its own order (the window's order).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Book {
    pub categories: Vec<Vec<u8>>,
    pub entries: Vec<Entry>,
}

/// The whole table with its categories. A row of id 0 whose name starts with
/// `-` ends a category and names it: the rows since the last such row are
/// its members ("-Magical Maps" follows the maps). CONFIRMED by the owned
/// table: every map, mount and claim slip precedes its category's row.
/// Rows after the last category row are refused.
pub fn book(bytes: &[u8]) -> FormatResult<Book> {
    let table = MessageTable::decode(bytes)?;
    let mut book = Book {
        categories: Vec::new(),
        entries: Vec::new(),
    };
    let mut named = 0;
    for row in 1..table.len() {
        let Some(fields) = table.fields(row) else {
            continue;
        };
        let [Field::Number(id), Field::Number(_), _, _, Field::Text(name), rest @ ..] =
            fields.as_slice()
        else {
            continue;
        };
        if *id == 0 {
            if let Some(category) = name.strip_prefix(b"-") {
                book.categories.push(category.to_vec());
                named = book.entries.len();
            }
        } else if !name.is_empty() {
            let text = match rest {
                [_, Field::Text(text), ..] => text.to_vec(),
                _ => Vec::new(),
            };
            book.entries.push(Entry {
                id: *id,
                category: book.categories.len(),
                name: name.to_vec(),
                text,
            });
        }
    }
    if book.categories.is_empty() || named != book.entries.len() {
        return Err(FormatError::InvalidMessage("key items: categories"));
    }
    Ok(book)
}

/// Every key item of the table (the header row and malformed rows are
/// skipped; a table with no key item is refused).
pub fn decode(bytes: &[u8]) -> FormatResult<Vec<KeyItem>> {
    let table = MessageTable::decode(bytes)?;
    let mut out = Vec::new();
    for row in 1..table.len() {
        let Some(fields) = table.fields(row) else {
            continue;
        };
        if let [Field::Number(id), Field::Number(article), _, _, Field::Text(name), ..] =
            fields.as_slice()
        {
            if !name.is_empty() {
                out.push(KeyItem {
                    id: *id,
                    article: *article,
                    name: name.to_vec(),
                });
            }
        }
    }
    if out.is_empty() {
        return Err(FormatError::InvalidMessage("key items: no key item row"));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A one-row fixed table in the owned shape (header row, then one key
    /// item), inverted as the English file is.
    fn table(rows: &[(u32, u32, &str)]) -> Vec<u8> {
        const SIZE: usize = 700;
        let mut body = Vec::new();
        for (id, article, name) in rows {
            let mut r = vec![0u8; SIZE];
            r[..4].copy_from_slice(&7u32.to_le_bytes());
            let offsets = [60u32, 64, 68, 100, 132, 200, 300];
            for (k, o) in offsets.iter().enumerate() {
                r[4 + 8 * k..8 + 8 * k].copy_from_slice(&o.to_le_bytes());
                let flag = u32::from(k < 2);
                r[8 + 8 * k..12 + 8 * k].copy_from_slice(&flag.to_le_bytes());
            }
            r[60..64].copy_from_slice(&id.to_le_bytes());
            r[64..68].copy_from_slice(&article.to_le_bytes());
            for o in &offsets[2..] {
                r[*o as usize..*o as usize + 4].copy_from_slice(&1u32.to_le_bytes());
            }
            r[160..160 + name.len()].copy_from_slice(name.as_bytes());
            body.extend(r);
        }
        let mut b = vec![0u8; 64];
        b[..8].copy_from_slice(b"d_msg\0\0\0");
        for (offset, value) in [
            (8, 0x10001u32),
            (12, 3),
            (16, 3),
            (20, (64 + body.len()) as u32),
            (24, 64),
            (28, 0),
            (32, SIZE as u32),
            (36, body.len() as u32),
            (40, rows.len() as u32),
            (44, 1),
        ] {
            b[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        }
        b.extend(body.iter().map(|v| v ^ 255));
        b
    }

    #[test]
    fn a_category_row_names_the_rows_before_it() {
        let b = table(&[
            (0, 3, "in-text name"),
            (7, 1, "one"),
            (3, 1, "two"),
            (0, 2, "-First"),
            (9, 1, "three"),
            (0, 2, "-Second"),
        ]);
        let book = book(&b).unwrap();
        assert_eq!(book.categories, [b"First".to_vec(), b"Second".to_vec()]);
        let rows: Vec<_> = book.entries.iter().map(|e| (e.id, e.category)).collect();
        assert_eq!(rows, [(7, 0), (3, 0), (9, 1)]);
        assert!(super::book(&table(&[(0, 3, "in-text name"), (7, 1, "one")])).is_err());
    }

    #[test]
    fn reads_ids_articles_and_names() {
        let b = table(&[
            (0, 3, "in-text name"),
            (237, 1, "Royal Knights' Davoi report"),
        ]);
        let items = decode(&b).unwrap();
        assert_eq!(
            items,
            [KeyItem {
                id: 237,
                article: 1,
                name: b"Royal Knights' Davoi report".to_vec()
            }]
        );
        assert_eq!(items[0].article_word(), Some("the"));
        assert!(decode(&table(&[(0, 3, "in-text name")])).is_err());
        assert!(decode(&b[..b.len() - 1]).is_err());
    }
}
