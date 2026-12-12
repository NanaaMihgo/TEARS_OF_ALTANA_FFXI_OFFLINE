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

/// The room moogles' job-change motions (`moogle.motions` beside the list,
/// `asset_cache::mog_moogle`), read once. Absent in a build made before
/// the bake wrote them; the moogle then keeps its idle.
pub fn moogle_motions() -> Option<&'static asset_cache::mog_moogle::MoogleMotions> {
    static MOTIONS: std::sync::OnceLock<Option<asset_cache::mog_moogle::MoogleMotions>> =
        std::sync::OnceLock::new();
    MOTIONS
        .get_or_init(|| {
            let list = std::path::PathBuf::from(std::env::var_os("FFXI_MOG_HOUSES")?);
            let path = list.parent()?.join(asset_cache::mog_moogle::FILE_NAME);
            if !path.is_file() {
                return None;
            }
            match asset_cache::mog_moogle::read(&path) {
                Ok(motions) => Some(motions),
                Err(error) => {
                    log::warn!("{}: {error}", path.display());
                    None
                }
            }
        })
        .as_ref()
}

/// The sound a moogle routine starts with, decoded once (`None` for a
/// routine without one, or a build whose cache has no sounds).
pub fn moogle_sound(routine: [u8; 4]) -> Option<&'static formats::bgw::Music> {
    type Decoded = Vec<([u8; 4], formats::bgw::Music)>;
    static SOUNDS: std::sync::OnceLock<Decoded> = std::sync::OnceLock::new();
    SOUNDS
        .get_or_init(|| {
            let Some(motions) = moogle_motions() else {
                return Vec::new();
            };
            motions
                .sounds
                .iter()
                .filter_map(|s| match motions.pcm(s.routine)? {
                    Ok(pcm) => Some((s.routine, pcm)),
                    Err(error) => {
                        log::warn!(
                            "moogle sound {}: {error}",
                            String::from_utf8_lossy(&s.routine)
                        );
                        None
                    }
                })
                .collect()
        })
        .iter()
        .find(|(r, _)| *r == routine)
        .map(|(_, m)| m)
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
