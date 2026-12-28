//! The owned key items (`asset_cache::ui_key_items`, a private
//! `key_items.ui` cache) from `FFXI_UI_KEY_ITEMS`, else beside
//! `FFXI_UI_ITEMS`: their categories, names and descriptions. A build made
//! before that cache existed has none; the Key Items window then lists the
//! engine's own names in one category.
use asset_cache::ui_key_items::{Entry, KeyItems};
use std::{collections::HashMap, sync::OnceLock};

struct Table {
    book: KeyItems,
    by_name: HashMap<String, usize>,
}
static TABLE: OnceLock<Option<Table>> = OnceLock::new();

fn path() -> Option<std::path::PathBuf> {
    if let Some(p) = std::env::var_os("FFXI_UI_KEY_ITEMS").filter(|p| !p.is_empty()) {
        return Some(p.into());
    }
    let items = std::env::var_os("FFXI_UI_ITEMS").filter(|p| !p.is_empty())?;
    let sibling = std::path::Path::new(&items).with_file_name("key_items.ui");
    sibling.is_file().then_some(sibling)
}

fn table() -> Option<&'static Table> {
    TABLE
        .get_or_init(|| {
            let path = path()?;
            match asset_cache::ui_key_items::read(&path) {
                Ok(book) => {
                    log::info!("owned key items loaded: {}", book.entries.len());
                    let mut by_name = HashMap::new();
                    for (i, e) in book.entries.iter().enumerate() {
                        by_name.entry(crate::macros::name_key(&e.name)).or_insert(i);
                    }
                    Some(Table { book, by_name })
                }
                Err(e) => {
                    log::error!("key items: {e}; keeping the engine's names");
                    None
                }
            }
        })
        .as_ref()
}

/// The categories' names, in the client's order.
pub fn categories() -> &'static [String] {
    table().map_or(&[], |t| &t.book.categories)
}

/// The client's own key item `id`, or (without a known id) the one whose
/// name is `name`; with its place in the client's order.
pub fn find(id: Option<u16>, name: &str) -> Option<(usize, &'static Entry)> {
    let t = table()?;
    let at = match id {
        Some(id) => t.book.entries.iter().position(|e| e.id == id)?,
        None => *t.by_name.get(&crate::macros::name_key(name))?,
    };
    Some((at, &t.book.entries[at]))
}
