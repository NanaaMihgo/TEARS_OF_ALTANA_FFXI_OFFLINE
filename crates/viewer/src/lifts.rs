//! Zone lifts (the Metalworks elevators): `FFXI_LIFTS` names the baked lift
//! cache (`asset_cache::lifts`). The authority gets the zones' lifts as
//! session configuration (`world_core::lifts`: timing, landing gates,
//! floors, riding); the viewer moves each drawn platform in the zone mesh
//! to the height the authority gives (`crate::play_lifts`). Unset, play is
//! unchanged and the platforms stand where the zone file draws them.
use asset_cache::lifts::Lifts;
use std::sync::{Arc, OnceLock};

/// The loaded cache and the authority's catalog built from it.
pub struct Loaded {
    pub lifts: Lifts,
    pub catalog: Arc<world_core::lifts::Catalog>,
}

/// The authority's lift catalog of a decoded cache.
pub fn catalog(lifts: &Lifts) -> world_core::lifts::Catalog {
    use glam::Vec3;
    use world_core::{field_doors::Door, lifts as wl};
    wl::Catalog {
        zones: lifts
            .zones
            .iter()
            .map(|z| wl::ZoneLifts {
                zone: z.zone,
                lifts: z
                    .lifts
                    .iter()
                    .map(|l| wl::Lift {
                        tag: l.tag,
                        centre: Vec3::from(l.centre),
                        extent: Vec3::from(l.extent),
                        yaw: l.yaw,
                        stops: [l.rest, l.other],
                        ride: u64::from(l.ride),
                        gates: l
                            .gates
                            .iter()
                            .map(|g| {
                                (
                                    Door {
                                        id: 0,
                                        name: String::new(),
                                        tag: g.tag,
                                        centre: Vec3::from(g.centre),
                                        extent: Vec3::from(g.extent),
                                        yaw: g.yaw,
                                        locked: false,
                                        opens: Vec::new(),
                                    },
                                    usize::from(g.stop),
                                )
                            })
                            .collect(),
                    })
                    .collect(),
            })
            .collect(),
    }
}

/// `--check-event-inputs`: the cache's lifts, counted. The decoder checks
/// each lift's stops, ride, gates and parts. Returns the PASS line's text.
pub fn check(lifts: &Lifts) -> String {
    let count: usize = lifts.zones.iter().map(|z| z.lifts.len()).sum();
    let gates: usize = lifts
        .zones
        .iter()
        .flat_map(|z| &z.lifts)
        .map(|l| l.gates.len())
        .sum();
    format!(
        "{count} lifts in {} zones, {gates} landing gates",
        lifts.zones.len()
    )
}

/// Read a cache file and build its catalog.
pub fn read(path: &std::path::Path) -> Result<Loaded, String> {
    let lifts = Lifts::read(path)?;
    let catalog = Arc::new(catalog(&lifts));
    Ok(Loaded { lifts, catalog })
}

/// `FFXI_LIFTS`, read once per process (the cache is small). A refused
/// cache is logged and play continues without lifts.
pub fn loaded() -> Option<Arc<Loaded>> {
    static LOADED: OnceLock<Option<Arc<Loaded>>> = OnceLock::new();
    LOADED
        .get_or_init(|| {
            let path = std::env::var_os("FFXI_LIFTS")?;
            match read(std::path::Path::new(&path)) {
                Ok(l) => {
                    log::info!("lifts: {}", check(&l.lifts));
                    Some(Arc::new(l))
                }
                Err(error) => {
                    log::warn!("lifts unavailable: {error}");
                    None
                }
            }
        })
        .clone()
}

/// Give `authority` the lifts when the cache is supplied.
pub fn configure(authority: world_core::authority::Authority) -> world_core::authority::Authority {
    match loaded() {
        Some(l) => authority.with_lifts(l.catalog.clone()),
        None => authority,
    }
}
