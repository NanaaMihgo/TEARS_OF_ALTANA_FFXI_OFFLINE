//! re775: the Mog House, the resident shops and the Auction House on a real
//! authority state.
use super::*;
use crate::mog_house as mh;

fn quad(x: f32, z: f32, y: f32, half: f32) -> [[[f32; 3]; 3]; 2] {
    [
        [
            [x - half, y, z - half],
            [x + half, y, z + half],
            [x + half, y, z - half],
        ],
        [
            [x - half, y, z - half],
            [x - half, y, z + half],
            [x + half, y, z + half],
        ],
    ]
}

pub(super) fn town(zone: u16, floors: &[(f32, f32, f32, f32)]) -> Authority {
    town_floors(zone, 40., floors)
}

/// re879: a town floored only around the entry and around `at`, at its
/// height.
fn town_over(zone: u16, at: Vec3) -> Authority {
    town_floors(zone, 4., &[(at.x, at.z, at.y, 6.)])
}

fn town_floors(zone: u16, entry: f32, floors: &[(f32, f32, f32, f32)]) -> Authority {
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
    let mut tris = Vec::new();
    for (x, z, y, half) in std::iter::once(&(0., 0., 0., entry)).chain(floors) {
        tris.extend(quad(*x, *z, *y, *half));
    }
    let mut h =
        Authority::new_area(CollisionWorld::new(tris), Vec2::new(0., 1.5), scene, area).unwrap();
    h.state.as_mut().career = crate::jobs::Career::start_campaign(
        crate::jobs::Job::Warrior,
        crate::campaign::Campaign::SanDoria,
    )
    .unwrap();
    h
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

fn entrance() -> mh::Entrance {
    mh::Entrance {
        zone: 230,
        entrance: 1,
        tag: *b"zmr0",
        centre: Vec3::new(10., 0., 1.5),
        yaw: 0.,
        scale: Vec3::new(1., 3., 2.),
        arrival: Vec3::new(6., 0., 1.5),
        arrival_heading: -std::f32::consts::FRAC_PI_2,
    }
}

#[test]
fn mog_house_commands_round_trip_on_the_wire() {
    for intent in [
        MogHouseCommand::Enter(2),
        MogHouseCommand::Leave,
        MogHouseCommand::Safe {
            item: crate::inventory::Item::Antidote,
            count: 3,
            expected: 7,
            deposit: true,
        },
        MogHouseCommand::Furnish {
            item: 21,
            at: [-150, 70, 30],
            turn: 3,
        },
        MogHouseCommand::Garden {
            piece: 2,
            care: Care::Give(575),
        },
        MogHouseCommand::Bag {
            bag: 10,
            item: crate::inventory::Item::BronzeHarness,
            count: 1,
            expected: 2,
            deposit: true,
        },
        MogHouseCommand::Wear {
            slot: crate::loadout::Slot::Body,
            item: crate::inventory::Item::BronzeHarness,
        },
    ] {
        let r = Request {
            sequence: 9,
            command: Command::MogHouse(intent),
        };
        assert_eq!(Request::decode(&r.encode().unwrap()).unwrap(), r);
    }
    let mut bad = Request {
        sequence: 1,
        command: Command::MogHouse(MogHouseCommand::Leave),
    }
    .encode()
    .unwrap();
    bad[20] = 99;
    assert!(Request::decode(&bad).is_err());
}

#[test]
fn the_mog_house_enters_at_its_entrance_holds_the_player_and_keeps_the_safe() {
    let mut h = town(230, &[]).with_mog_houses(std::sync::Arc::new(mh::Catalog {
        entrances: vec![entrance()],
    }));
    // Away from the entrance: refused.
    assert!(!send(&mut h, Command::MogHouse(MogHouseCommand::Enter(1))));
    h.relocate_within_area(Vec3::new(9., 0., 1.5), 0.).unwrap();
    assert_eq!(
        h.state.mog_house_entrance_here().map(|e| e.tag),
        Some(*b"zmr0")
    );
    assert!(send(&mut h, Command::MogHouse(MogHouseCommand::Enter(1))));
    let visit = h.state.mog_house.visit.unwrap();
    assert_eq!((visit.zone, visit.entrance, visit.model), (230, 1, 0x121));
    assert_eq!(h.state.player.position, Vec3::new(6., 0., 1.5));
    // Inside: no movement, no talk, but the job change and the Mog Safe.
    assert!(h.state.job_selection_blocker().is_none());
    assert!(h.state.storage_access_blocker().is_none());
    send(
        &mut h,
        Command::Input {
            movement: Vec2::new(0., 1.),
            yaw: 0.,
        },
    );
    for _ in 0..30 {
        h.advance(1. / 60.).unwrap();
    }
    assert_eq!(h.state.player.position, Vec3::new(6., 0., 1.5));
    assert!(!send(&mut h, Command::Interact));
    assert!(h
        .state
        .as_mut()
        .inventory
        .add(crate::inventory::Item::Antidote, 4));
    let safe = |deposit, count, expected| {
        Command::MogHouse(MogHouseCommand::Safe {
            item: crate::inventory::Item::Antidote,
            count,
            expected,
            deposit,
        })
    };
    assert!(send(&mut h, safe(true, 3, 4)));
    assert_eq!(
        h.state
            .mog_house
            .safe
            .count(crate::inventory::Item::Antidote),
        3
    );
    assert_eq!(h.state.inventory.count(crate::inventory::Item::Antidote), 1);
    // A stale count is refused.
    assert!(!send(&mut h, safe(false, 1, 2)));
    assert!(send(&mut h, safe(true, 1, 1)));
    assert_eq!(
        h.state
            .mog_house
            .safe
            .count(crate::inventory::Item::Antidote),
        4
    );
    // The checkpoint carries the safe and the visit and restores them.
    let checkpoint = h.checkpoint();
    assert_eq!(checkpoint.mog_house, h.state.mog_house);
    let mut restored = town(230, &[]);
    restored.restore(checkpoint.clone()).unwrap();
    assert_eq!(restored.state.mog_house, h.state.mog_house);
    // Leaving ends the visit where the player stands; the safe stays.
    assert!(send(&mut h, Command::MogHouse(MogHouseCommand::Leave)));
    assert!(!h.state.mog_house.inside());
    assert!(h.state.job_selection_blocker().is_some());
    assert!(!send(&mut h, safe(false, 1, 4)));
    assert_eq!(
        h.state
            .mog_house
            .safe
            .count(crate::inventory::Item::Antidote),
        4
    );
    // A visit saved in another zone is refused.
    let mut elsewhere = town(231, &[]);
    assert!(elsewhere.restore(checkpoint).is_err());
}

#[test]
fn resident_song_shops_and_the_auction_house_follow_the_session_rules() {
    let hortense = crate::lsb_npcs::rows()
        .iter()
        .find(|r| r.zone == 235 && r.name == "Hortense")
        .unwrap();
    let counter = crate::lsb_shops::auction_counters(235).next().unwrap();
    assert!(crate::area::Definition::new_with_spawn(
        crate::area::Binding {
            scene: 1,
            area_ordinal: 235,
            entity_slot: 1,
            entity_source: 1,
            area_source: 1,
        },
        Vec::new(),
        Vec3::ZERO,
    )
    .and_then(|a| {
        crate::area_shop::Definition::for_resident(
            &a,
            counter.id,
            crate::lsb_shops::auction().to_vec(),
        )
    })
    .is_ok());
    let mut h = town(
        235,
        &[
            (
                hortense.position.x,
                hortense.position.z,
                hortense.position.y,
                6.,
            ),
            (
                counter.position.x,
                counter.position.z,
                counter.position.y,
                6.,
            ),
        ],
    );
    let shop = h.state.shop_def(hortense.id).expect("Hortense's song shop");
    assert!(shop
        .offers()
        .iter()
        .any(|o| o.item == crate::inventory::Item::FoeRequiemScroll));
    assert_eq!(
        h.state.resident_shop_label(hortense.id),
        Some("Song Scrolls")
    );
    assert!(
        h.state.npcs.iter().any(|n| n.id == counter.id),
        "counter placed"
    );
    let ah = h.state.shop_def(counter.id).expect("Auction House").clone();
    // Every row the house stocks for this job and level (a late scroll it
    // pays nothing for is left off while it cannot be bought).
    let (job, level) = h.state.auction_bracket_now();
    assert_eq!(
        ah.offers().len(),
        crate::lsb_shops::auction_stock(job, level).len()
    );
    assert_eq!(
        h.state.resident_shop_label(counter.id),
        Some("Auction House")
    );
    let npc = h.state.npcs.iter().find(|n| n.id == counter.id).unwrap();
    assert!(!npc.pages.is_empty());
    // Buy from the Auction House and sell back at its set price.
    h.relocate_within_area(counter.position + Vec3::new(0., 0., 1.), 0.)
        .unwrap();
    h.state.as_mut().selected_target = Some(counter.id);
    assert!(send(&mut h, Command::Interact));
    assert_eq!(h.state.conversation.npc_id(), Some(counter.id));
    assert!(h.state.as_mut().wallet.credit(100_000));
    assert!(send(&mut h, Command::OpenShop(counter.id)));
    // The ordinary shop gates still apply: take an item this character may buy.
    let offer = *ah
        .offers()
        .iter()
        .find(|o| {
            o.sell > 0
                && h.state
                    .shop_trade_blocker(counter.id, o.item, 2, false)
                    .is_none()
        })
        .expect("a buyable Auction House item");
    let item = offer.item;
    let before = h.state.wallet.gil();
    assert!(send(
        &mut h,
        Command::BuyShop {
            actor: counter.id,
            item,
            count: 2
        }
    ));
    assert_eq!(h.state.wallet.gil(), before - 2 * offer.buy);
    assert!(send(
        &mut h,
        Command::SellShop {
            actor: counter.id,
            item,
            count: 1
        }
    ));
    assert_eq!(h.state.wallet.gil(), before - 2 * offer.buy + offer.sell);
    assert_eq!(
        offer.sell,
        crate::lsb_shops::auction_row(item).unwrap().value.sell
            * crate::lsb_shops::AUCTION_SELL_FACTOR
    );
    send(&mut h, Command::CloseShop);
    // Settings can turn both off; the shops go with them.
    h.set_session_rules(crate::session_rules::Rules::DEFAULT.with_services(false, false));
    assert!(h.state.shop_def(hortense.id).is_none());
    assert!(h.state.shop_def(counter.id).is_none());
    h.set_session_rules(crate::session_rules::Rules::DEFAULT);
    assert!(h.state.shop_def(hortense.id).is_some());
}

/// re811: the Auction House's buyable rows.
fn auction_buyable(h: &Authority, counter: u32) -> Vec<crate::area_shop::Offer> {
    h.state
        .shop_def(counter)
        .expect("Auction House")
        .offers()
        .iter()
        .copied()
        .filter(|o| o.buy > 0)
        .collect()
}

fn stock_buyable(job: crate::jobs::Job, level: u8) -> Vec<crate::area_shop::Offer> {
    crate::lsb_shops::auction_stock(Some(job), level)
        .into_iter()
        .filter(|o| o.buy > 0)
        .collect()
}

#[test]
fn southern_san_doria_auction_house_opens_and_restocks_with_level_and_job() {
    use crate::jobs::Job;
    // re811's root cause: Southern San d'Oria's four counters have no
    // standable ground within 1 m of their retail spots, so re775 left them
    // out and the town had no Auction House. Here the town's floor lies
    // 3.3 m under the spot; the counter now stands at its spot on it.
    let counter = crate::lsb_shops::auction_counters(230)
        .find(|r| r.position.y > 3.)
        .unwrap();
    let p = counter.position;
    let mut h = town(230, &[]);
    let npc = h
        .state
        .npcs
        .iter()
        .find(|n| n.id == counter.id)
        .expect("counter placed")
        .clone();
    assert!((npc.position.x - p.x).abs() < 1e-4 && (npc.position.z - p.z).abs() < 1e-4);
    assert!(npc.position.y.abs() < 1e-3);
    assert_eq!(
        h.state.resident_shop_label(counter.id),
        Some("Auction House")
    );
    h.relocate_within_area(Vec3::new(p.x, 0., p.z + 2.6), 0.)
        .unwrap();
    h.state.as_mut().selected_target = Some(counter.id);
    assert!(send(&mut h, Command::Interact));
    assert!(h.state.as_mut().wallet.credit(100_000));
    assert!(send(&mut h, Command::OpenShop(counter.id)));
    // A level-1 Warrior: level-1 Warrior gear and level-1 goods.
    let low = auction_buyable(&h, counter.id);
    assert_eq!(low, stock_buyable(Job::Warrior, 1));
    assert!(low
        .iter()
        .any(|o| o.item == crate::inventory::Item::BronzeSword));
    // Above the level: sell-only, never bought.
    let high = crate::lsb_shops::auction()
        .iter()
        .find(|o| crate::lsb_shops::auction_level(o.item, Some(Job::Warrior)) == Some(30))
        .unwrap()
        .item;
    assert!(h
        .state
        .shop_trade_blocker(counter.id, high, 1, false)
        .is_some());
    assert!(!send(
        &mut h,
        Command::BuyShop {
            actor: counter.id,
            item: high,
            count: 1
        }
    ));
    // Level 30 (as a level gained in the field): restocked by the next
    // tick, the window stays open.
    {
        let state = h.state.as_mut();
        let rules = crate::job_content::rules_for(state.career).unwrap();
        while crate::melee_skills::career_level(state.career) < 30 {
            state.career.award(1000, rules).unwrap();
        }
    }
    h.advance(1. / 60.).unwrap();
    assert_eq!(h.state.shop, Some(counter.id));
    let mid = auction_buyable(&h, counter.id);
    assert_eq!(mid, stock_buyable(Job::Warrior, 30));
    assert!(mid.len() > low.len() && mid.iter().any(|o| o.item == high));
    send(&mut h, Command::CloseShop);
    // A job change: White Mage 1 learns Cure; Warrior gear goes.
    {
        let state = h.state.as_mut();
        let rules = crate::job_content::rules_for(state.career).unwrap();
        assert!(state
            .career
            .change_main(
                Job::WhiteMage,
                crate::jobs::ChangeContext {
                    alive: true,
                    at_job_change_location: true,
                    ..Default::default()
                },
                rules,
            )
            .unwrap());
    }
    h.advance(1. / 60.).unwrap();
    let whm = auction_buyable(&h, counter.id);
    assert_eq!(whm, stock_buyable(Job::WhiteMage, 1));
    assert!(whm
        .iter()
        .any(|o| o.item == crate::inventory::Item::CureScroll));
    assert!(!mid
        .iter()
        .any(|o| o.item == crate::inventory::Item::CureScroll));
    // The Settings switch still removes and restores it, at this stock.
    h.set_session_rules(crate::session_rules::Rules::DEFAULT.with_services(true, false));
    assert!(h.state.shop_def(counter.id).is_none());
    h.set_session_rules(crate::session_rules::Rules::DEFAULT);
    assert_eq!(auction_buyable(&h, counter.id), whm);
}

/// re879: a targeted Auction House counter answers the talk even when a
/// resident stands nearer (the v126 report: in Southern San d'Oria the
/// counters' neighbours Arpetion and Simmie played their own events instead
/// of the Auction House). Every town whose counter has a talking resident
/// beside it, Southern San d'Oria's among them, each on a floor around the
/// resident at its height.
#[test]
fn a_targeted_auction_counter_opens_the_auction_house_beside_a_nearer_resident() {
    let rows = crate::lsb_npcs::rows();
    let verified = |z: u16| crate::landscapes::VERIFIED.iter().any(|l| l.area == z);
    let mut counted = std::collections::BTreeMap::<u16, u32>::new();
    for counter in rows
        .iter()
        .filter(|r| crate::lsb_shops::is_auction_counter(r.id) && verified(r.zone))
        .filter(|r| crate::lsb_npcs::served(r.content))
    {
        // The talking resident nearest the counter's spot.
        let Some(clerk) = rows
            .iter()
            .filter(|r| r.zone == counter.zone && !crate::lsb_shops::is_auction_counter(r.id))
            .filter(|r| crate::lsb_talk::talk(r.id).is_some())
            .filter(|r| r.position.distance(counter.position) < 4.)
            .min_by(|a, b| {
                a.position
                    .distance(counter.position)
                    .total_cmp(&b.position.distance(counter.position))
            })
        else {
            continue;
        };
        let mut h = town_over(counter.zone, clerk.position);
        let find = |h: &Authority, id: u32| h.state.npcs.iter().find(|n| n.id == id).cloned();
        let (Some(c), Some(r)) = (find(&h, counter.id), find(&h, clerk.id)) else {
            continue;
        };
        assert_eq!(h.state.resident_shop_label(c.id), Some("Auction House"));
        // Stand nearer the resident than the counter, within both reaches.
        let toward = (c.position - r.position).normalize_or_zero();
        let half = r.position.distance(c.position) / 2.;
        let Some(_) = [0.6f32, 0.8, 1.0, 1.2, 1.4]
            .into_iter()
            .filter(|d| *d < half)
            .find(|d| h.relocate_within_area(r.position + toward * *d, 0.).is_ok())
        else {
            continue;
        };
        let feet = h.state.player.position;
        assert!(feet.distance(r.position) < feet.distance(c.position));
        // Untargeted, the nearest answers: the resident (the report).
        assert!(send(&mut h, Command::Interact), "{:08x}", c.id);
        assert_eq!(h.state.conversation.npc_id(), Some(r.id), "{:08x}", c.id);
        send(&mut h, Command::CloseDialogue);
        assert!(!h.state.conversation.is_open());
        // Targeted, the counter answers and opens the Auction House; the
        // resident's own event or line is not cued.
        h.state.as_mut().selected_target = Some(c.id);
        let talks = h.state.resident_talk.map(|t| t.serial);
        assert!(send(&mut h, Command::Interact), "{:08x}", c.id);
        assert_eq!(h.state.conversation.npc_id(), Some(c.id), "{:08x}", c.id);
        assert_eq!(h.state.resident_talk.map(|t| t.serial), talks);
        h.state.as_mut().wallet.credit(1);
        assert!(send(&mut h, Command::OpenShop(c.id)), "{:08x}", c.id);
        assert_eq!(h.state.shop, Some(c.id));
        *counted.entry(counter.zone).or_default() += 1;
    }
    // Southern San d'Oria's west counter (Arpetion, Simmie) at least.
    assert!(counted.get(&230).is_some_and(|n| *n >= 1), "{counted:?}");
}

/// A level-99 `job` (the re801 fixture's career) with additional magic
/// adopted, moved into the town authority `h`.
fn level_99_in_town(h: &mut Authority, job: crate::jobs::Job) {
    let mut source = super::re801_tests::expansion_99(job, 99);
    super::re801_tests::with_additional(&mut source);
    let state = h.state.as_mut();
    state.career = source.state.career;
    state.absorption_available = true;
    state.additional_available = true;
    state.real_magic = source.state.real_magic;
    h.advance(1. / 60.).unwrap();
}

/// Buys one `scroll` from `actor`'s shop (talked to from beside `at`) and
/// learns it with the scroll command.
fn buy_and_learn(h: &mut Authority, actor: u32, at: Vec3, scroll: crate::spellbook::Scroll) {
    let item = scroll.item();
    h.relocate_within_area(at + Vec3::new(0., 0., 1.), 0.)
        .unwrap();
    h.state.as_mut().selected_target = Some(actor);
    assert!(send(h, Command::Interact));
    assert!(h.state.as_mut().wallet.credit(1_000_000));
    assert!(send(h, Command::OpenShop(actor)));
    let offer = h
        .state
        .shop_def(actor)
        .expect("a shop")
        .offer(item)
        .expect("the scroll is offered");
    assert!(offer.buy > 0);
    assert_eq!(h.state.shop_trade_blocker(actor, item, 1, false), None);
    let before = h.state.wallet.gil();
    assert!(send(
        h,
        Command::BuyShop {
            actor,
            item,
            count: 1
        }
    ));
    assert_eq!(h.state.wallet.gil(), before - offer.buy);
    send(h, Command::CloseShop);
    let spell = scroll.spell();
    assert!(!h.state.real_magic.knows(h.state.career, spell));
    assert!(send(h, Command::LearnRealScroll(scroll)));
    assert!(h.state.real_magic.knows(h.state.career, spell), "{spell:?}");
    assert_eq!(h.state.inventory.count(item), 0);
}

/// A level 76-99 scroll with a retail vendor the engine has is bought there
/// and learned (Stone V from Ezura-Romazura, placed in Windurst Waters [S]
/// for it); one whose retail source the engine lacks is bought at the
/// Auction House under the late-scroll rule (ENGINE POLICY) and learned
/// (Curaga V).
#[test]
fn level_99_scrolls_are_bought_from_their_vendor_or_the_auction_house_and_learned() {
    use crate::jobs::Job;
    use crate::spellbook::Scroll;
    let ezura = crate::lsb_npcs::row(crate::lsb_shops::EZURA_ROMAZURA).unwrap();
    let p = ezura.position;
    let mut h = town(94, &[(p.x, p.z, p.y, 6.)]);
    assert!(
        h.state.npcs.iter().any(|n| n.id == ezura.id),
        "Ezura-Romazura placed"
    );
    level_99_in_town(&mut h, Job::BlackMage);
    buy_and_learn(&mut h, ezura.id, p, Scroll::StoneV);

    // A town shopkeeper's LandSandBoat rows join its stock: Susu (Lower
    // Jeuno) sells Fire IV to a Red Mage of 99.
    let susu = crate::lsb_shops::shops()
        .iter()
        .find(|s| s.name == "Susu")
        .unwrap()
        .id;
    let mut h = town(245, &[]);
    let at = h
        .state
        .npcs
        .iter()
        .find(|n| n.id == susu)
        .expect("Susu placed")
        .position;
    level_99_in_town(&mut h, Job::RedMage);
    buy_and_learn(&mut h, susu, at, Scroll::FireIV);

    assert!(crate::lsb_shops::late_scroll_supply(
        crate::inventory::Item::CuragaVScroll
    ));
    let counter = crate::lsb_shops::auction_counters(235).next().unwrap();
    let c = counter.position;
    let mut h = town(235, &[(c.x, c.z, c.y, 6.)]);
    level_99_in_town(&mut h, Job::WhiteMage);
    buy_and_learn(&mut h, counter.id, c, Scroll::CuragaV);
}

/// The carried bags open in the field, and a wardrobe's piece is worn from it.
#[test]
fn a_wardrobe_dresses_the_player_anywhere() {
    use crate::{inventory::Item, loadout::Slot};
    let mut h = town(230, &[]);
    let state = h.state.as_mut();
    state
        .inventory
        .enable_loadout(state.career, Default::default())
        .unwrap();
    let item = Item::BronzeHarness;
    let had = h.state.inventory.count(item);
    assert!(h.state.as_mut().inventory.add(item, 1));
    let store = |bag, expected| {
        Command::MogHouse(MogHouseCommand::Bag {
            bag,
            item,
            count: 1,
            expected,
            deposit: true,
        })
    };
    // A stale count is refused.
    assert!(!send(&mut h, store(4, had + 2)));
    assert!(send(&mut h, store(4, had + 1)));
    assert_eq!(h.state.mog_room.bags.wardrobe_count(item), 1);
    let wear = Command::MogHouse(MogHouseCommand::Wear {
        slot: Slot::Body,
        item,
    });
    assert!(
        send(&mut h, wear),
        "{:?}",
        h.state.wardrobe_blocker(Slot::Body, item)
    );
    assert_eq!(h.state.inventory.equipped(Slot::Body), Some(item));
    assert_eq!(h.state.mog_room.bags.wardrobe_count(item), 0);
    // It takes no place, so a full inventory does not matter; and it goes
    // back to its wardrobe when it comes off.
    assert_eq!(h.state.inventory.stacked(item), had);
    for id in 1.. {
        if h.state.inventory.used() == h.state.inventory.capacity() {
            break;
        }
        if let Ok(other) = Item::decode(id) {
            if other != item {
                h.state.as_mut().inventory.add(other, 1);
            }
        }
    }
    let full = h.state.inventory.stacks;
    for on in [None, Some(item)] {
        let next = match on {
            None => Command::EquipSlot {
                slot: Slot::Body,
                item: None,
            },
            Some(_) => wear,
        };
        assert!(send(&mut h, next));
        for _ in 0..61 {
            h.advance(1. / 60.).unwrap();
        }
        assert_eq!(h.state.inventory.equipped(Slot::Body), on);
        assert_eq!(h.state.inventory.stacks, full);
        assert_eq!(
            h.state.mog_room.bags.wardrobe_count(item),
            u16::from(on.is_none())
        );
    }
}

/// The town of resident `id`, floored around it, the player beside it.
fn beside(id: u32) -> Authority {
    let r = crate::lsb_npcs::row(id).unwrap();
    let mut h = town_over(r.zone, r.position);
    let npc = h.state.npcs.iter().find(|n| n.id == id).cloned();
    let at = npc
        .unwrap_or_else(|| panic!("{id:08x} not placed"))
        .position;
    assert!(
        [Vec3::X, -Vec3::X, Vec3::Z, -Vec3::Z]
            .into_iter()
            .any(|d| h.relocate_within_area(at + d * 1.5, 0.).is_ok()),
        "{id:08x}"
    );
    h
}

/// The people who keep an Auction House (Norg's, the report) open it as the
/// counters do; Tavnazian Safehold's only once Darkness Named is done.
#[test]
fn auctioneers_open_the_auction_house() {
    for id in [
        0x010f_c02d,
        0x010f_a054,
        0x010f_7015,
        0x010f_405d,
        0x010f_604a,
    ] {
        let mut h = beside(id);
        h.state.as_mut().selected_target = Some(id);
        assert!(send(&mut h, Command::Interact), "{id:08x}");
        assert_eq!(h.state.conversation.npc_id(), Some(id));
        assert_eq!(h.state.resident_shop_label(id), Some("Auction House"));
        h.state.as_mut().wallet.credit(1);
        assert!(send(&mut h, Command::OpenShop(id)), "{id:08x}");
        assert_eq!(h.state.shop, Some(id));
    }
    let eliot = 0x0101_a056;
    let mut h = beside(eliot);
    h.refresh_auction_stock();
    assert!(h.state.shop_def(eliot).is_none());
    assert_eq!(h.state.resident_shop_label(eliot), None);
    let mut b = h.state.cop.encode().unwrap();
    b[..8].copy_from_slice(&<crate::mission_line::Promathia as crate::mission_line::Line>::MAGIC);
    let done = crate::promathia_zones::DARKNESS_NAMED + 1;
    b[8] = done;
    let cop = crate::mission_line::PromathiaProgress::decode(&b).unwrap();
    assert_eq!(cop.completed(), done);
    h.state.as_mut().cop = cop;
    h.refresh_auction_stock();
    assert!(h.state.shop_def(eliot).is_some());
    assert_eq!(h.state.resident_shop_label(eliot), Some("Auction House"));
}

/// A Nomad Moogle keeps the Mog Safe, the delivery box and job changes, for
/// whoever stands beside it; the home storage and the room stay at home.
/// Ru'Lude Gardens' does none of it.
#[test]
fn nomad_moogles_serve_beside_them() {
    use crate::inventory::Item;
    let mut h = beside(0x010f_c02f);
    assert_eq!(h.state.nomad_moogle(), Some(0x010f_c02f));
    assert_eq!(h.state.job_selection_blocker(), None);
    assert!(h.state.storage_access_blocker().is_some());
    assert!(h.state.as_mut().fish_give(Item::Antidote as u16, 2));
    let held = h.state.inventory.count(Item::Antidote);
    let put = Command::MogHouse(MogHouseCommand::Safe {
        item: Item::Antidote,
        count: 1,
        expected: held,
        deposit: true,
    });
    assert!(send(&mut h, put));
    assert_eq!(h.state.inventory.count(Item::Antidote), held - 1);
    assert_eq!(
        h.state.parcel_blocker(0, 0, 1),
        Some("There is nobody to send it to")
    );
    assert!(h.state.furnish_blocker(21, [0, 0, 0], 0).is_some());
    // Away from it: nothing.
    let away = h.state.area.as_ref().unwrap().spawn().unwrap();
    h.relocate_within_area(away, 0.).unwrap();
    assert_eq!(h.state.nomad_moogle(), None);
    assert!(h.state.job_selection_blocker().is_some());
    assert!(h
        .state
        .mog_safe_blocker(Item::Antidote, 1, held - 1, true)
        .is_some());
    assert_eq!(
        h.state.parcel_blocker(0, 0, 1),
        Some("The delivery box is in the Mog House")
    );
    assert!(!crate::lsb_npcs::is_nomad_moogle(0x010f_3075));
    // Every town that has one: three or two of them, all drawn.
    let zones = |z: u16| {
        crate::lsb_npcs::rows()
            .iter()
            .filter(|r| r.zone == z && crate::lsb_npcs::is_nomad_moogle(r.id))
            .inspect(|r| assert!(crate::lsb_npcs::drawn_model(r.id).is_some()))
            .count()
    };
    assert_eq!(
        [26, 53, 247, 248, 249, 250, 252].map(zones),
        [3, 2, 3, 2, 2, 2, 3]
    );
}
