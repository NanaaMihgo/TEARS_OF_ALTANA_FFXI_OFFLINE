//! re811: every town's Auction House counters stand on the owned zone
//! collision (`world_core::lsb_shops::counter_stand`). re775 placed them
//! only where the resident rule (`lsb_npcs::stand`, standable ground within
//! 1 m of the retail spot) held, which left Southern San d'Oria, Bastok
//! Mines and Windurst Walls and Woods without one.
//!
//! Owned data: set `FFXI_AUCTION_PACKAGE` to a package directory holding
//! the towns' baked bundles (the test is skipped without it).

const TOWNS: [(u16, &str); 9] = [
    (230, "sandoria.bin"),
    (232, "port-sandoria-raw.bin"),
    (234, "bastok-mines-raw.bin"),
    (235, "bastok-markets-play.bin"),
    (239, "windurst-walls-play.bin"),
    (241, "windurst-woods-play.bin"),
    (243, "rulude-raw.bin"),
    (245, "lower-jeuno-play.bin"),
    (50, "whitegate.bin"),
];

#[test]
fn every_towns_auction_counters_stand_on_the_owned_collision() {
    let Some(package) = std::env::var_os("FFXI_AUCTION_PACKAGE") else {
        eprintln!("FFXI_AUCTION_PACKAGE unset: owned check skipped");
        return;
    };
    let package = std::path::PathBuf::from(package);
    let mut refused_before = 0;
    for (zone, file) in TOWNS {
        let bundle = asset_cache::bundle::ExplorationBundle::read(&package.join(file)).unwrap();
        let (collision, _) = viewer::scene_authority::world(&bundle.terrain).unwrap();
        let counters: Vec<_> = world_core::lsb_shops::auction_counters(zone).collect();
        assert!(!counters.is_empty(), "zone {zone}");
        for r in counters {
            let at = world_core::lsb_shops::counter_stand(&collision, r.id)
                .unwrap_or_else(|| panic!("zone {zone} counter {:x}", r.lsb_id));
            if world_core::lsb_npcs::stand(&collision, r.id).is_none() {
                refused_before += 1;
                // Within reach of where the retail spot is.
                let off = glam::Vec2::new(at.x - r.position.x, at.z - r.position.z).length();
                assert!(off <= world_core::lsb_shops::COUNTER_SEARCH + 0.01);
                assert!((at.y - r.position.y).abs() <= world_core::lsb_shops::COUNTER_RISE);
            }
        }
    }
    // Southern San d'Oria 4, Bastok Mines 5, Windurst Walls 4, Woods 4.
    assert_eq!(refused_before, 17);
}
