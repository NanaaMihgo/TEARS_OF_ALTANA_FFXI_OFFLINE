//! re846: the owned title names (`asset_cache::ui_titles`, a private
//! `titles.ui` cache) from `FFXI_UI_TITLES`, else beside `FFXI_UI_ITEMS`
//! (`titles.ui` in its folder). Without one a title is named from the
//! LandSandBoat enum (`world_core::titles::fallback_name`).
use std::sync::OnceLock;

static TABLE: OnceLock<Option<asset_cache::ui_titles::Titles>> = OnceLock::new();

fn path() -> Option<std::path::PathBuf> {
    if let Some(p) = std::env::var_os("FFXI_UI_TITLES").filter(|p| !p.is_empty()) {
        return Some(p.into());
    }
    let items = std::env::var_os("FFXI_UI_ITEMS").filter(|p| !p.is_empty())?;
    let sibling = std::path::Path::new(&items).with_file_name("titles.ui");
    sibling.is_file().then_some(sibling)
}

fn table() -> Option<&'static asset_cache::ui_titles::Titles> {
    TABLE
        .get_or_init(|| {
            let path = path()?;
            match asset_cache::ui_titles::read(&path) {
                Ok(t) => {
                    log::info!("owned title names loaded: {} titles", t.names.len());
                    Some(t)
                }
                Err(e) => {
                    log::error!("title names: {e}; keeping the LandSandBoat names");
                    None
                }
            }
        })
        .as_ref()
}

/// A title's name: the owned one when the cache has it.
pub fn name(id: u16) -> String {
    table()
        .and_then(|t| t.name(id))
        .map_or_else(|| world_core::titles::fallback_name(id), str::to_owned)
}

/// re848: the event text's title-name segment (`formats::event::text`,
/// `Token::TitleName`): the owned row, else LandSandBoat's name. Installed
/// once at start-up ([`install`]).
fn event_name(id: u16) -> Option<String> {
    Some(name(id))
}

/// re848: let the event text formatter name titles.
pub fn install() {
    formats::event::text::set_title_names(event_name);
}
