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

/// A fresh authority of `zone` on its owned collision, the player at `feet`.
fn standing(
    zone: u16,
    file: &str,
    package: &std::path::Path,
    feet: glam::Vec3,
) -> Result<world_core::authority::Authority, String> {
    let bundle = asset_cache::bundle::ExplorationBundle::read(&package.join(file)).unwrap();
    let (collision, _) = viewer::scene_authority::world(&bundle.terrain).unwrap();
    let scene = world_core::landscapes::VERIFIED
        .iter()
        .find(|l| l.area == zone)
        .unwrap()
        .scene;
    let area = world_core::area::Definition::new_with_spawn(
        world_core::area::Binding {
            scene,
            area_ordinal: zone,
            entity_slot: 6720 + u32::from(zone),
            entity_source: 91,
            area_source: 92,
        },
        vec![],
        feet,
    )
    .unwrap();
    world_core::authority::Authority::new_area(
        collision,
        glam::Vec2::new(feet.x, feet.z),
        scene,
        std::sync::Arc::new(area),
    )
}

fn send(
    host: &mut world_core::authority::Authority,
    command: world_core::authority::Command,
) -> bool {
    host.request(world_core::authority::Request {
        sequence: host.next_sequence(),
        command,
    })
    .unwrap()
}

/// The towns' auctioneers and Nomad Moogles stand on the owned collision,
/// and Norg's Oaken Door is selected and used from the floor before it.
#[test]
fn auctioneers_moogles_and_norgs_door_answer_on_the_owned_collision() {
    use world_core::authority::Command;
    let Some(package) = std::env::var_os("FFXI_AUCTION_PACKAGE") else {
        eprintln!("FFXI_AUCTION_PACKAGE unset: owned check skipped");
        return;
    };
    let package = std::path::PathBuf::from(package);
    let mut missing = Vec::new();
    for (zone, file) in [
        (26, "safehold.bin"),
        (48, "alzahbi.bin"),
        (53, "nashmau.bin"),
        (244, "upper-jeuno-play.bin"),
        (246, "port-jeuno-play.bin"),
        (247, "rabao.bin"),
        (248, "selbina-corrected.bin"),
        (249, "mhaura-raw.bin"),
        (250, "kazham.bin"),
        (252, "norg.bin"),
    ] {
        let bundle = asset_cache::bundle::ExplorationBundle::read(&package.join(file)).unwrap();
        let (collision, _) = viewer::scene_authority::world(&bundle.terrain).unwrap();
        for r in world_core::lsb_npcs::rows()
            .iter()
            .filter(|r| r.zone == zone)
        {
            if (world_core::lsb_shops::is_auctioneer(r.id)
                || world_core::lsb_npcs::is_nomad_moogle(r.id))
                && world_core::lsb_npcs::stand(&collision, r.id).is_none()
            {
                missing.push((zone, r.name));
            }
        }
    }
    assert!(missing.is_empty(), "{missing:?}");

    let doors =
        asset_cache::field_doors::FieldDoors::read(&package.join("events/field.doors")).unwrap();
    let catalog = std::sync::Arc::new(viewer::field_doors::catalog(&doors));
    let door = world_core::rov::OAKEN_DOOR;
    for x in [100.5, 103.5] {
        let mut host = standing(252, "norg.bin", &package, glam::Vec3::new(x, 7.086, -12.))
            .unwrap()
            .with_field_doors(catalog.clone());
        assert!(host.state().npcs.iter().any(|n| n.id == door));
        assert!(send(&mut host, Command::SelectTarget(Some(door))), "{x}");
        assert!(send(&mut host, Command::Interact), "{x}");
        assert_eq!(host.state().conversation.npc_id(), Some(door), "{x}");
    }
}
