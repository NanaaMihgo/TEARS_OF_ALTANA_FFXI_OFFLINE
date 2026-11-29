//! re775: the private Mog House list (`FFXI_MOG_HOUSES`,
//! `asset_cache::mog_house`): the owned entrances the host receives as
//! trusted session configuration and the room bundles the viewer draws.
//! Unset: no entrance is configured and the Mog House is not entered.
use std::path::Path;

/// The process's list (read once). A list that fails to read is reported
/// and treated as absent.
pub fn environment() -> Option<&'static asset_cache::mog_house::List> {
    static LIST: std::sync::OnceLock<Option<asset_cache::mog_house::List>> =
        std::sync::OnceLock::new();
    LIST.get_or_init(|| {
        let path = std::env::var_os("FFXI_MOG_HOUSES")?;
        match asset_cache::mog_house::read(Path::new(&path)) {
            Ok(list) => Some(list),
            Err(error) => {
                log::warn!("FFXI_MOG_HOUSES: {error}");
                None
            }
        }
    })
    .as_ref()
}

/// Hand the owned entrances to an authority (session configuration).
pub fn configure(authority: world_core::authority::Authority) -> world_core::authority::Authority {
    type Shared = Option<std::sync::Arc<world_core::mog_house::Catalog>>;
    static CATALOG: std::sync::OnceLock<Shared> = std::sync::OnceLock::new();
    match CATALOG
        .get_or_init(|| environment().map(|l| std::sync::Arc::new(l.catalog.clone())))
        .clone()
    {
        Some(catalog) => authority.with_mog_houses(catalog),
        None => authority,
    }
}
