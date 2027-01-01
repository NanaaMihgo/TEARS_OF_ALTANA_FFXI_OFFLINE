//! re705/re707/re710: the town shopkeepers on a real authority state (placement
//! at the authored shop spots or on the market ring, pages, session shops,
//! trades and checkpoints).
use super::*;
use crate::town_vendors as tv;

fn town(zone: u16) -> Authority {
    town_on(
        zone,
        vec![
            [[-40., 0., -40.], [40., 0., 40.], [40., 0., -40.]],
            [[-40., 0., -40.], [-40., 0., 40.], [40., 0., 40.]],
        ],
    )
}

fn town_on(zone: u16, floor: Vec<[[f32; 3]; 3]>) -> Authority {
    let scene = crate::landscapes::VERIFIED
        .iter()
        .find(|l| l.area == zone)
        .unwrap()
        .scene;
    let area = std::sync::Arc::new(
        crate::area::Definition::new_with_spawn(
            crate::area::Binding {
                scene,
                area_ordinal: zone,
                entity_slot: 6720 + u32::from(zone),
                entity_source: 91,
                area_source: 92,
            },
            vec![crate::area::Actor {
                id: 0x0100_0000 | u32::from(zone) << 12 | 0x7f0,
                source_row: 16,
                name: "Townsfolk".into(),
                home: Vec3::new(3., 0., 3.),
                radius: 0.3,
                height: 1.8,
                role: crate::area::Role::Interactable,
            }],
            Vec3::new(0., 0., 1.5),
        )
        .unwrap(),
    );
    Authority::new_area(CollisionWorld::new(floor), Vec2::new(0., 1.5), scene, area).unwrap()
}

fn send(server: &mut Authority, command: Command) -> bool {
    let bytes = Request {
        sequence: server.next_sequence(),
        command,
    }
    .encode()
    .unwrap();
    server.receive(&bytes).unwrap()
}

#[test]
fn shopkeepers_without_standing_spots_use_the_market_ring_with_pages_and_session_shops() {
    // A flat floor at y = 0 near the arrival holds none of these zones'
    // authored spots.
    for zone in [230u16, 232, 238, 235, 240] {
        let h = town(zone);
        let spawn = h.state.area.as_ref().unwrap().spawn().unwrap();
        let vendors: Vec<_> = tv::area_vendors(zone).collect();
        assert!(!vendors.is_empty());
        // re811: the zone's Auction House counters stand on this floor too
        // (under their spots); count the shopkeepers' shops.
        let shops = h
            .state
            .vendor_shops
            .iter()
            .filter(|d| !crate::lsb_shops::is_auction_counter(d.actor()))
            .count();
        assert_eq!(shops, vendors.len(), "zone {zone}");
        for v in vendors {
            let npc = h.state.npcs.iter().find(|n| n.id == v.id).unwrap();
            let d = npc.position.xz().distance(spawn.xz());
            assert!((6.9..=10.6).contains(&d), "{} at {d}", v.name);
            assert_eq!(npc.name, v.name);
            assert!(!npc.pages.is_empty(), "{}", v.name);
            let shop = h.state.shop_def(v.id).unwrap();
            // Its category's stock and the shopkeeper's own.
            let own = crate::lsb_shops::vendor_stock(v.id);
            assert!(shop
                .offers()
                .iter()
                .all(|o| v.stock.sells(o.item) || own.iter().any(|w| w.item == o.item)));
            for w in h.state.npcs.iter().filter(|n| n.id != v.id) {
                assert!(
                    w.position.distance(npc.position) >= 1.2,
                    "{} crowded",
                    v.name
                );
            }
        }
        // Not a population row, so never bound into the checkpoint.
        assert_eq!(h.checkpoint().area_shop, Default::default());
        assert!(h.state.wallet.enabled());
    }
    // No shopkeeper in a zone the table does not list.
    let walls = town(239);
    assert!(walls.state.vendor_shops.is_empty());
}

/// Ciqala in Bastok Markets sells the low-level hand-to-hand weapons of her
/// own LandSandBoat stock.
#[test]
fn a_shopkeeper_sells_its_own_stock_beside_its_category() {
    let ciqala = tv::area_vendors(235)
        .find(|v| v.name == "Ciqala")
        .expect("Ciqala keeps a shop in Bastok Markets");
    let h = town(235);
    let shop = h.state.shop_def(ciqala.id).unwrap();
    for item in [
        crate::inventory::Item::Cesti,
        crate::inventory::Item::MetalKnuckles,
        crate::inventory::Item::BrassBaghnakhs,
    ] {
        assert!(shop.offers().iter().any(|o| o.item == item), "{item:?}");
    }
}

#[test]
fn shopkeepers_stand_at_their_retail_or_authored_spots_when_the_floor_holds_them() {
    // Southern San d'Oria: the arrival floor at y = 0 near the origin and the
    // upstairs floor (y = 0) of Helbort's Blades and Rosel's Armour (re710:
    // behind their drawn counters).
    let h = town_on(
        230,
        vec![
            [[-40., 0., -40.], [40., 0., 40.], [40., 0., -40.]],
            [[-40., 0., -40.], [-40., 0., 40.], [40., 0., 40.]],
            [[60., 0., 30.], [80., 0., 70.], [80., 0., 30.]],
            [[60., 0., 30.], [60., 0., 70.], [80., 0., 70.]],
        ],
    );
    let spawn = h.state.area.as_ref().unwrap().spawn().unwrap();
    let upstairs = |s: &tv::Spot| s.position.y == 0. && s.position.x > 60.;
    let mut retail = 0;
    for v in tv::area_vendors(230) {
        let npc = h.state.npcs.iter().find(|n| n.id == v.id).unwrap();
        // re750: a retail spot (`lsb_npcs`) that stands on this floor comes
        // first, facing its retail way.
        if let Some(r) = crate::lsb_npcs::row(v.id)
            .filter(|r| r.position.y.abs() <= 1. && r.position.x > 60. && r.position.x < 80.)
            .filter(|r| (30. ..70.).contains(&r.position.z))
        {
            assert_eq!(
                npc.position,
                Vec3::new(r.position.x, 0., r.position.z),
                "{}",
                v.name
            );
            assert_eq!(
                crate::lsb_npcs::heading_at(v.id, npc.position),
                Some(r.heading)
            );
            retail += 1;
            continue;
        }
        match v.spot.filter(upstairs) {
            // Helbort's Blades and Rosel's Armour stand behind their counters.
            Some(s) => {
                assert_eq!(npc.position, s.position, "{}", v.name);
                assert_eq!(tv::heading_at(v.id, npc.position), Some(s.heading));
                assert!(s.behind_counter, "{}", v.name);
            }
            // Taumila's upper room (y = 6) and Ostalie (y = 6) fall back.
            None => {
                let d = npc.position.xz().distance(spawn.xz());
                assert!((6.9..=10.6).contains(&d), "{} at {d}", v.name);
                assert_eq!(tv::heading_at(v.id, npc.position), None);
            }
        }
        assert!(h.state.shop_def(v.id).is_some(), "{}", v.name);
    }
    let at_counters = tv::area_vendors(230)
        .filter(|v| v.spot.is_some_and(|s| upstairs(&s)))
        .count();
    assert_eq!(at_counters, 6);
    // Helbort's and Rosel's six keepers stand at their retail spots.
    assert_eq!(retail, 6);
    // Helbort faces his customer across the counter (+x), within talk range.
    let helbort = tv::vendor_for(0x010e_6039).unwrap().spot.unwrap();
    assert!((helbort.heading.to_degrees() - 90.).abs() < 1.);
    let customer = Vec3::new(helbort.customer.x, helbort.position.y, helbort.customer.y);
    assert!(customer.distance(helbort.position) <= 2.5);
}

#[test]
fn a_shopkeeper_sells_after_dialogue_and_only_bag_and_wallet_change() {
    use crate::inventory::Item;
    // The area's published supplier (its population row) sells a salve and
    // a bat wing; Taumila's sundries are exactly its buyable non-equipment
    // rows, at its prices.
    let h = town(230);
    let supplier = 0x0100_0000 | 230 << 12 | 0x7f0;
    let published = std::sync::Arc::new(
        crate::area_shop::Definition::new(
            h.state.area.as_ref().unwrap(),
            supplier,
            vec![
                crate::area_shop::Offer {
                    item: Item::TrainingSalve,
                    buy: 5,
                    sell: 0,
                },
                crate::area_shop::Offer {
                    item: Item::BatWing,
                    buy: 0,
                    sell: 10,
                },
            ],
        )
        .unwrap(),
    );
    let mut h = h.with_area_shop(published).unwrap();
    let helbort = *tv::vendor_for(0x010e_6035).unwrap();
    assert_eq!(helbort.name, "Taumila");
    assert_eq!(h.state.shop_def(helbort.id).unwrap().offers().len(), 1);
    let offer = h.state.shop_def(helbort.id).unwrap().offers()[0];
    let mut cp = h.checkpoint();
    cp.position = h
        .state
        .npcs
        .iter()
        .find(|n| n.id == helbort.id)
        .unwrap()
        .position
        + Vec3::Z * 1.2;
    assert!(cp.wallet.credit(offer.buy * 2));
    h.restore(cp).unwrap();
    assert!(!send(&mut h, Command::OpenShop(helbort.id)));
    assert!(send(&mut h, Command::Interact));
    assert_eq!(h.state.conversation.npc_id(), Some(helbort.id));
    assert!(send(&mut h, Command::OpenShop(helbort.id)));
    let before = h.checkpoint();
    assert_eq!(
        h.state.shop_trade_blocker(helbort.id, offer.item, 1, false),
        None,
        "{offer:?}"
    );
    assert!(send(
        &mut h,
        Command::BuyShop {
            actor: helbort.id,
            item: offer.item,
            count: 1
        }
    ));
    let after = h.checkpoint();
    assert_eq!(after.wallet.gil(), before.wallet.gil() - offer.buy);
    assert_eq!(
        after.inventory.count(offer.item),
        before.inventory.count(offer.item) + 1
    );
    assert_eq!(after.area_shop, before.area_shop);
    // Another shopkeeper's stock is not sold here.
    assert!(!send(
        &mut h,
        Command::BuyShop {
            actor: helbort.id,
            item: Item::BatWing,
            count: 1
        }
    ));
    // The checkpoint, bound only to the published supplier, restores.
    h.restore(after.clone()).unwrap();
    assert_eq!(h.checkpoint().wallet, after.wallet);
    assert_eq!(
        h.state
            .vendor_shops
            .iter()
            .filter(|d| !crate::lsb_shops::is_auction_counter(d.actor()))
            .count(),
        tv::area_vendors(230).count()
    );
}

/// A shopkeeper pays the item's base price for what it does not stock, and
/// takes no Ex piece.
#[test]
fn a_shopkeeper_buys_what_it_does_not_stock() {
    use crate::inventory::Item;
    let mut h = town(230);
    let taumila = *tv::vendor_for(0x010e_6035).unwrap();
    let mut cp = h.checkpoint();
    let at = h.state.npcs.iter().find(|n| n.id == taumila.id).unwrap();
    cp.position = at.position + Vec3::Z * 1.2;
    h.restore(cp).unwrap();
    assert!(send(&mut h, Command::Interact));
    assert!(send(&mut h, Command::OpenShop(taumila.id)));
    let item = Item::BatWing;
    assert!(h.state.shop_def(taumila.id).unwrap().offer(item).is_none());
    let base = crate::lsb_shops::base_price(item).unwrap();
    assert_eq!(h.state.shop_buys(taumila.id, item), Some(base));
    assert!(h.state.inventory.add(item, 3));
    let (gil, held) = (h.state.wallet.gil(), h.state.inventory.count(item));
    let sell = |count| Command::SellShop {
        actor: taumila.id,
        item,
        count,
    };
    assert!(!send(&mut h, sell(held + 1)), "more than is carried");
    assert!(send(&mut h, sell(2)));
    assert_eq!(h.state.wallet.gil(), gil + 2 * base);
    assert_eq!(h.state.inventory.count(item), held - 2);
    assert_eq!(h.state.shop_buys(taumila.id, Item::WarriorTestimony), None);
}
