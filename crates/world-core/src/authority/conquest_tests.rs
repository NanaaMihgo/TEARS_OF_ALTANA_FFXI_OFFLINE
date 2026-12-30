//! Conquest in the authority (`crate::conquest`): Signet from a gate guard's
//! owned event (another answer withdraws it) and its time running out;
//! conquest points earned only under Signet in a conquest region, at the
//! controlling nation's rate; a guard's stock bought for points (refused
//! without enough points or rank); an outpost warp paid in points with the
//! arrival; the record through a checkpoint.
use super::*;
use crate::conquest as cq;
use crate::warp_network as wn;

fn area(zone: u16, at: glam::Vec3) -> Authority {
    const H: f32 = 40.;
    let (x, y, z) = (at.x, at.y, at.z);
    let collision = CollisionWorld::new([
        [[x - H, y, z - H], [x + H, y, z + H], [x + H, y, z - H]],
        [[x - H, y, z - H], [x - H, y, z + H], [x + H, y, z + H]],
    ]);
    let scene = wn::scene(zone).unwrap();
    let definition = std::sync::Arc::new(
        crate::area::Definition::new_with_spawn(
            crate::area::Binding {
                scene,
                area_ordinal: zone,
                entity_slot: if zone >= 256 {
                    86235 + u32::from(zone)
                } else {
                    6720 + u32::from(zone)
                },
                entity_source: 91,
                area_source: 97,
            },
            vec![],
            at,
        )
        .unwrap(),
    );
    let mut h = Authority::new_area(collision, glam::Vec2::new(x, z), scene, definition).unwrap();
    h.state.as_mut().career = crate::jobs::Career::start_campaign_encounters(
        crate::jobs::Job::Warrior,
        crate::campaign::Campaign::SanDoria,
    )
    .unwrap();
    h
}

fn resident(name: &str) -> &'static crate::lsb_npcs::Row {
    crate::lsb_npcs::rows()
        .iter()
        .find(|r| r.name == name)
        .unwrap_or_else(|| panic!("{name}"))
}

fn events(h: &Authority) -> Vec<cq::Event> {
    h.state
        .battle
        .entries()
        .iter()
        .filter_map(|e| match e.kind {
            crate::battle::Kind::Conquest(c) => Some(c),
            _ => None,
        })
        .collect()
}

/// Southern San d'Oria at Arpevion, T.K.
fn at_arpevion() -> (Authority, u32) {
    let g = resident("Arpevion, T.K.");
    (area(230, g.position), g.id)
}

#[test]
fn a_gate_guard_plays_its_signet_event_and_another_answer_withdraws_it() {
    let (mut h, arpevion) = at_arpevion();
    let site = wn::site_for(230, arpevion).unwrap();
    assert_eq!(site.role, wn::Role::Guard(0));
    assert_eq!(
        crate::session_actors::presentation_kind(h.state.area.as_deref(), arpevion),
        Some(crate::session_actors::SessionKind::Figure)
    );
    let state = h.state.as_mut();
    assert!(field_drop_actions::talk(state, arpevion));
    // The owned event plays on the resident channel and waits for its
    // answer; Signet is bestowed at once (five hours at rank 1).
    let cue = state.resident_talk.unwrap();
    assert_eq!(
        cue.show,
        crate::lsb_talk::Show::Event {
            event: 32763,
            params: cq::event_params(0, 0, 1, 0)
        }
    );
    assert_eq!(state.conquest.signet_left(), 5 * 3600 * 60);
    let pending = state.event_answer.clone().unwrap();
    assert_eq!((pending.zone, pending.event), (230, 32763));
    // "Nothing.": Signet withdrawn.
    assert!(event_answer_actions::answer(state, 230, 32763, true, 0, 60));
    assert!(!state.conquest.signet());
    // "Set my home point here.": not modelled, Signet withdrawn.
    assert!(field_drop_actions::talk(state, arpevion));
    assert!(event_answer_actions::answer(
        state,
        230,
        32763,
        true,
        field_drop_actions::HOME_POINT_OPTION,
        60
    ));
    assert!(!state.conquest.signet());
    // "Would you cast Signet on me?": kept; so is an event that cannot play.
    assert!(field_drop_actions::talk(state, arpevion));
    assert!(event_answer_actions::answer(
        state,
        230,
        32763,
        true,
        field_drop_actions::SIGNET_OPTION,
        60
    ));
    assert!(state.conquest.signet());
    state.conquest = Default::default();
    assert!(field_drop_actions::talk(state, arpevion));
    assert!(event_answer_actions::answer(state, 230, 32763, false, 0, 0));
    assert!(state.conquest.signet());
    assert!(events(&h).contains(&cq::Event::Declined));
    assert!(events(&h).contains(&cq::Event::HomePoint));
    // Another nation's guard bestows nothing and says so in its own event.
    let yevgeny = resident("Yevgeny, I.M.").id;
    let mut other = area(231, resident("Yevgeny, I.M.").position);
    assert!(field_drop_actions::talk(other.state.as_mut(), yevgeny));
    assert!(!other.state.conquest.signet() && other.state.event_answer.is_none());
}

/// The guard's event sells its rows (LandSandBoat's options from 32768):
/// Crying Wind to a citizen of Bastok, Emitt of Upper Jeuno to anyone;
/// Signet stays as it was, and a purchase without the points or the rank is
/// refused.
#[test]
fn a_guards_event_sells_for_conquest_points() {
    for (zone, name, nation, campaign) in [
        (
            234,
            "Crying Wind, I.M.",
            1,
            crate::campaign::Campaign::Bastok,
        ),
        (244, "Emitt", 2, crate::campaign::Campaign::Windurst),
    ] {
        let guard = resident(name);
        let mut h = area(zone, guard.position);
        let state = h.state.as_mut();
        state.career =
            crate::jobs::Career::start_campaign_encounters(crate::jobs::Job::Warrior, campaign)
                .unwrap();
        let row = cq::stock().iter().find(|o| o.item == 4181).unwrap();
        let high = cq::stock()
            .iter()
            .find(|o| o.nation == Some(nation) && o.rank == Some(10))
            .unwrap();
        state.conquest.credit(nation, 60_000);
        let mut buy = |option: u16| {
            assert!(field_drop_actions::talk(state, guard.id), "{name}");
            let event = state.event_answer.as_ref().unwrap().event;
            assert!(event_answer_actions::answer(
                state,
                zone,
                event,
                true,
                i32::from(option),
                60
            ));
            assert!(!state.conquest.signet());
        };
        buy(row.option);
        buy(high.option);
        buy(32940);
        assert_eq!(h.state.fish_held(4181), 1);
        assert_eq!(h.state.fish_held(high.item), 0);
        assert_eq!(h.state.conquest.points(nation), 60_000 - row.cp);
        let events = events(&h);
        for e in [
            cq::Event::Bought {
                item: 4181,
                cp: row.cp,
            },
            cq::Event::Refused(cq::text::LOW_RANK),
            cq::Event::Refused(cq::text::NOT_CARRIED),
        ] {
            assert!(events.contains(&e), "{name} {e:?}");
        }
    }
}

#[test]
fn signet_runs_out_in_play_and_rides_a_checkpoint() {
    let mut h = Authority::new(
        CollisionWorld::new([
            [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
            [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
        ]),
        glam::Vec2::ZERO,
    )
    .unwrap();
    h.state.as_mut().conquest.bestow(3);
    h.state.as_mut().conquest.credit(0, 1234);
    let cp = h.checkpoint();
    assert_eq!(cp.conquest, h.state.conquest);
    h.restore(cp).unwrap();
    assert_eq!(h.state.conquest.signet_left(), 3);
    assert_eq!(h.state.conquest.points(0), 1234);
    for _ in 0..3 {
        h.advance(1. / 60.).unwrap();
    }
    assert!(!h.state.conquest.signet());
    assert_eq!(h.state.conquest.points(0), 1234);
    assert!(events(&h).contains(&cq::Event::SignetOff));
    assert_eq!(cq::Event::SignetOff.line(), "Your Signet wears off.");
}

#[test]
fn defeats_earn_points_only_under_signet_in_a_conquest_region() {
    let hare = crate::field_spawns::zone_spawns(100)
        .find(|s| s.name == "Forest Hare")
        .unwrap();
    // West Ronfaure (San d'Oria's): no Signet, nothing.
    let mut h = area(100, hare.home);
    field_drop_actions::defeat(h.state.as_mut(), 200, hare.id);
    assert_eq!(h.state.conquest.points(0), 0);
    // Under Signet: 10 % of the experience in the nation's own region.
    h.state.as_mut().conquest.bestow(u64::MAX);
    field_drop_actions::defeat(h.state.as_mut(), 200, hare.id);
    assert_eq!(h.state.conquest.points(0), 20);
    assert!(events(&h).contains(&cq::Event::Earned {
        points: 20,
        total: 20
    }));
    // No experience: nothing.
    field_drop_actions::defeat(h.state.as_mut(), 0, hare.id);
    assert_eq!(h.state.conquest.points(0), 20);
    // The Settings experience rate scales the share.
    h.set_session_rules(crate::session_rules::Rules::new(
        200, 100, 100, 100, 100, 100, 100,
    ));
    field_drop_actions::defeat(h.state.as_mut(), 200, hare.id);
    assert_eq!(h.state.conquest.points(0), 60);
    // North Gustaberg (Bastok's): 15 %.
    let mut g = area(106, glam::Vec3::ZERO);
    g.state.as_mut().conquest.bestow(u64::MAX);
    field_drop_actions::defeat(g.state.as_mut(), 200, 0);
    assert_eq!(g.state.conquest.points(0), 30);
    assert_eq!(g.state.conquest.points(1), 0);
    // Wajaom Woodlands (Aht Urhgan): no conquest region, nothing.
    let mut w = area(51, glam::Vec3::ZERO);
    w.state.as_mut().conquest.bestow(u64::MAX);
    field_drop_actions::defeat(w.state.as_mut(), 200, 0);
    assert_eq!(w.state.conquest.points(0), 0);
}

#[test]
fn a_guard_sells_its_stock_for_points_and_refuses_without_them() {
    let (mut h, arpevion) = at_arpevion();
    let site = wn::site_for(230, arpevion).unwrap();
    // The common Scroll of Instant Warp (10 points, the bag) and Cipher:
    // Rahal (1,000, the bag); after the common rows, San d'Oria's Royal Archer's Longbow (1,000, rank 1, the bag: kept
    // gear).
    let row = |item: u16| cq::offers(0).iter().position(|o| o.item == item).unwrap() as u8;
    let (warp_code, cipher_code) = (row(4181), row(10139));
    let warp = cq::offer(0, warp_code).unwrap();
    assert_eq!((warp.item, warp.cp), (4181, 10));
    let cipher = cq::offer(0, cipher_code).unwrap();
    assert_eq!((cipher.item, cipher.cp, cipher.nation), (10139, 1000, None));
    let bow_code = cq::offers(0)
        .iter()
        .position(|o| o.nation.is_some())
        .unwrap() as u8;
    let bow = cq::offer(0, bow_code).unwrap();
    assert_eq!((bow.item, bow.cp, bow.rank), (17167, 1000, Some(1)));
    let menu = h.state.guard_menu(site).unwrap();
    assert_eq!(menu.entries.len(), cq::offers(0).len());
    assert_eq!(menu.entries[0].choice, wn::Choice::Conquest(0));
    assert_eq!(
        menu.entries[usize::from(warp_code)].blocker.as_deref(),
        Some("Requires 10 conquest points")
    );
    assert!(menu
        .entries
        .iter()
        .zip(cq::offers(0))
        .all(|(e, o)| e.label.contains("(crafting satchel)") == !o.bag()));
    // Not enough points: refused, nothing spent or given.
    let state = h.state.as_mut();
    state.conquest.credit(0, 9);
    assert!(!conquest_actions::choose(state, site, wn::Choice::Conquest(warp_code)).unwrap());
    assert_eq!(state.conquest.points(0), 9);
    assert_eq!(
        state.inventory.count(crate::inventory::Item::InstantWarp),
        0
    );
    // Enough: bought.
    state.conquest.credit(0, 1001);
    assert!(conquest_actions::choose(state, site, wn::Choice::Conquest(warp_code)).unwrap());
    assert_eq!(state.conquest.points(0), 1000);
    assert_eq!(
        state.inventory.count(crate::inventory::Item::InstantWarp),
        1
    );
    // Gear needs the equipment rules first, as a shop's does.
    assert_eq!(
        state
            .conquest_blocker(site, wn::Choice::Conquest(bow_code))
            .as_deref(),
        Some("Upgrade campaign equipment rules first")
    );
    assert!(!conquest_actions::choose(state, site, wn::Choice::Conquest(bow_code)).unwrap());
    let (career, journey) = (state.career, state.journey);
    state.inventory.enable_loadout(career, journey).unwrap();
    assert!(conquest_actions::choose(state, site, wn::Choice::Conquest(bow_code)).unwrap());
    assert_eq!(state.conquest.points(0), 0);
    let longbow = crate::inventory::Item::RoyalArchersLongbow;
    assert_eq!(state.inventory.count(longbow), 1);
    assert_eq!(state.crafts.satchel_for(17167).count(17167), 0);
    // A row above the character's rank is refused.
    let ranked = cq::offers(0)
        .iter()
        .position(|o| o.rank == Some(3))
        .unwrap() as u8;
    state.conquest.credit(0, 100_000);
    assert_eq!(
        state
            .conquest_blocker(site, wn::Choice::Conquest(ranked))
            .as_deref(),
        Some("Requires rank 3")
    );
    assert!(!conquest_actions::choose(state, site, wn::Choice::Conquest(ranked)).unwrap());
    assert_eq!(state.conquest.points(0), 100_000);
    // The cipher: once into the bag; a second does not fit and costs
    // nothing.
    assert!(conquest_actions::choose(state, site, wn::Choice::Conquest(cipher_code)).unwrap());
    assert_eq!(state.conquest.points(0), 99_000);
    assert_eq!(
        state.inventory.count(crate::inventory::Item::CipherRahal),
        1
    );
    assert!(conquest_actions::choose(state, site, wn::Choice::Conquest(cipher_code)).unwrap());
    assert_eq!(state.conquest.points(0), 99_000);
    assert_eq!(
        state.inventory.count(crate::inventory::Item::CipherRahal),
        1
    );
    assert!(events(&h).contains(&cq::Event::Bought { item: 4181, cp: 10 }));
    // Another nation's guard sells nothing to a San d'Orian.
    let yevgeny = resident("Yevgeny, I.M.");
    let other = area(231, yevgeny.position);
    let site = wn::site_for(231, yevgeny.id).unwrap();
    assert_eq!(other.state.guard_menu(site), None);
    assert!(other
        .state
        .conquest_blocker(site, wn::Choice::Conquest(warp_code))
        .is_some());
}

#[test]
fn an_outpost_warp_paid_in_points_spends_them_with_the_arrival() {
    let teleporter = wn::sites()
        .iter()
        .find(|s| s.name == "Jeanvirgaud")
        .unwrap();
    let mut h = area(231, teleporter.at.position);
    let ronfaure = wn::Key {
        network: wn::Network::Outpost,
        index: 0,
    };
    let choice = wn::Choice::Conquest(cq::WARP);
    {
        let s = h.state.as_mut();
        let rules = crate::job_content::rules_for(s.career).unwrap();
        s.career
            .award(
                crate::campaign::progression()
                    .unwrap()
                    .threshold(10)
                    .unwrap(),
                rules,
            )
            .unwrap();
        assert!(s.warp_level() >= 10);
    }
    // Unregistered: no row.
    let rows = h.state.conquest_entries(teleporter).unwrap();
    assert!(rows.is_empty());
    h.state.as_mut().warp_book.register(ronfaure);
    let rows = h.state.conquest_entries(teleporter).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].choice, choice);
    // West Ronfaure's outpost: 100 gil, so 10 points.
    assert!(
        rows[0].label.ends_with("| 10 conquest points"),
        "{}",
        rows[0].label
    );
    assert_eq!(
        rows[0].blocker.as_deref(),
        Some("Requires 10 conquest points")
    );
    let s = h.state.as_mut();
    assert!(!conquest_actions::choose(s, teleporter, choice).unwrap());
    assert_eq!(s.warp_request, None);
    s.conquest.credit(0, 25);
    assert!(conquest_actions::choose(s, teleporter, choice).unwrap());
    let request = s.warp_request.unwrap();
    assert_eq!((request.key, request.fee), (ronfaure, 0));
    let gil = h.state.wallet.gil();
    let next = h.paid_warp_network_checkpoint(request).unwrap();
    assert_eq!(next.conquest.points(0), 15);
    assert_eq!(next.wallet.gil(), gil);
    // Points spent elsewhere meanwhile: the departure is refused.
    h.state.as_mut().conquest.debit(0, 20);
    assert!(h.paid_warp_network_checkpoint(request).is_err());
    // A gil warp to the outpost still costs gil, not points.
    assert_eq!(wn::fee(teleporter, ronfaure, false), Some(100));
}

#[test]
fn a_conquest_row_crosses_the_intent_protocol() {
    for code in [0, cq::WARP - 1, cq::WARP, cq::WARP + cq::LAST_CONTROLLED] {
        let r = Request {
            sequence: 7,
            command: Command::Warp(wn::Choice::Conquest(code)),
        };
        assert_eq!(Request::decode(&r.encode().unwrap()).unwrap(), r);
    }
    let mut bytes = Request {
        sequence: 7,
        command: Command::Warp(wn::Choice::Conquest(0)),
    }
    .encode()
    .unwrap();
    bytes[21] = cq::WARP + cq::LAST_CONTROLLED + 1;
    assert!(Request::decode(&bytes).is_err());
}

/// The conquest gear is worn: a Warrior of 10 buys the Royal Footman's
/// Bandana from Arpevion for its points and wears it, its DEF +5
/// counting (LandSandBoat's number); and a piece an older build put into
/// the crafting satchel stays there, untouched.
#[test]
fn conquest_gear_goes_into_the_bag_and_is_worn() {
    use crate::inventory::Item;
    let (mut h, arpevion) = at_arpevion();
    let site = wn::site_for(230, arpevion).unwrap();
    let code = cq::offers(0)
        .iter()
        .position(|o| o.item == Item::RoyalFootmansBandana as u16)
        .unwrap() as u8;
    {
        let state = h.state.as_mut();
        // An older build's satchel copy.
        assert!(state.crafts.satchel_for_mut(12510).add(12510, 1));
        let rules = crate::job_content::rules_for(state.career).unwrap();
        while crate::melee_skills::career_level(state.career) < 10 {
            state.career.award(1000, rules).unwrap();
        }
        state.conquest.credit(0, 1000);
    }
    let state = h.state.as_mut();
    // The equipment rules (the fixture's campaign has not adopted them).
    let (career, journey) = (state.career, state.journey);
    state.inventory.enable_loadout(career, journey).unwrap();
    assert!(conquest_actions::choose(state, site, wn::Choice::Conquest(code)).unwrap());
    assert_eq!(state.conquest.points(0), 0);
    assert_eq!(state.inventory.count(Item::RoyalFootmansBandana), 1);
    assert_eq!(state.crafts.satchel_for(12510).count(12510), 1);
    let defense = h.state.inventory.loadout.defense();
    assert_eq!(
        h.state
            .slot_equipment_blocker(crate::loadout::Slot::Head, Some(Item::RoyalFootmansBandana)),
        None
    );
    assert!(super::ambient_pet_tests::send(
        &mut h,
        Command::EquipSlot {
            slot: crate::loadout::Slot::Head,
            item: Some(Item::RoyalFootmansBandana)
        }
    ));
    assert_eq!(
        h.state.inventory.equipped(crate::loadout::Slot::Head),
        Some(Item::RoyalFootmansBandana)
    );
    assert_eq!(h.state.inventory.loadout.defense(), defense + 5);
}

/// The experience bands: one a Vana'diel week, none beside another, and a
/// trade fills the spent charges for LandSandBoat's points a charge.
#[test]
fn the_experience_bands_are_sold_once_a_week_and_recharged() {
    use crate::inventory::Item;
    let (mut h, arpevion) = at_arpevion();
    let state = h.state.as_mut();
    let (career, journey) = (state.career, state.journey);
    state.inventory.enable_loadout(career, journey).unwrap();
    state.conquest.credit(0, 20_000);
    let buy = |state: &mut State, option: u16| {
        assert!(field_drop_actions::talk(state, arpevion));
        assert!(event_answer_actions::answer(
            state,
            230,
            32763,
            true,
            i32::from(option),
            60
        ));
    };
    let last = |state: &State| match state.battle.entries().back().unwrap().kind {
        crate::battle::Kind::Conquest(e) => e,
        ref other => panic!("{other:?}"),
    };
    // Chariot Band: 500 points.
    buy(state, 32933);
    assert_eq!(
        last(state),
        cq::Event::Bought {
            item: 15761,
            cp: 500
        }
    );
    assert_eq!(state.inventory.count(Item::ChariotBand), 1);
    assert_eq!(state.conquest.points(0), 19_500);
    // None beside another, and none again this week.
    buy(state, 32935);
    assert_eq!(last(state), cq::Event::Refused(cq::text::BAND_HELD));
    assert!(state.inventory.remove(Item::ChariotBand, 1));
    buy(state, 32935);
    assert_eq!(last(state), cq::Event::Refused(cq::text::BAND_WEEK));
    assert_eq!(state.conquest.points(0), 19_500);
    // The next week: the Emperor Band. Two of its three charges are used.
    state.conquest = {
        let mut next = cq::Record::default();
        next.credit(0, 19_500);
        next
    };
    buy(state, 32935);
    assert_eq!(state.inventory.count(Item::EmperorBand), 1);
    assert_eq!(state.conquest.points(0), 17_500);
    let row = crate::item_uses::row(15763).unwrap();
    let trade = |state: &mut State| {
        let mut offer = crate::authority::TradeOffer::default();
        offer[0] = (15763, 1);
        state.trade_offer = Some(offer);
        assert!(field_drop_actions::talk(state, arpevion));
        state.trade_offer = None;
    };
    state.item_uses.spend(row);
    state.item_uses.spend(row);
    trade(state);
    assert_eq!(last(state), cq::Event::Refused(cq::text::BAND_WEEK));
    let mut next = cq::Record::default();
    next.credit(0, 1000);
    state.conquest = next;
    trade(state);
    assert_eq!(
        last(state),
        cq::Event::Recharged {
            item: 15763,
            charges: 2,
            cp: 400
        }
    );
    assert_eq!(state.item_uses.charges_left(row), 3);
    assert_eq!(state.conquest.points(0), 600);
    assert_eq!(state.inventory.count(Item::EmperorBand), 1);
    state.conquest = next;
    trade(state);
    assert_eq!(last(state), cq::Event::Refused(cq::text::BAND_FULL));
}

/// A new character of each nation is that nation's citizen for every
/// conquest rule: its own city's guard and outpost sell to it, the guard's
/// event is told its nation, and the other nations' guards turn it away.
#[test]
fn a_new_character_is_its_nations_citizen_to_every_guard() {
    use crate::campaign::Campaign;
    for (nation, campaign) in [
        (0u8, Campaign::SanDoria),
        (1, Campaign::Bastok),
        (2, Campaign::Windurst),
    ] {
        for guard in crate::field_drops::guards() {
            let mut h = area(guard.zone, resident(guard.name).position);
            let state = h.state.as_mut();
            state.career =
                crate::jobs::Career::start_campaign_encounters(crate::jobs::Job::Warrior, campaign)
                    .unwrap();
            assert_eq!(field_drop_actions::nation_rank(state), (nation, 1));
            let own = [nation, cq::EVERY_NATION].contains(&guard.nation);
            assert!(field_drop_actions::talk(state, guard.id));
            assert_eq!(state.conquest.signet(), own, "{} {nation}", guard.name);
            let crate::lsb_talk::Show::Event { params, .. } = state.resident_talk.unwrap().show
            else {
                panic!("no event");
            };
            assert_eq!(params[5], 1 + 32 * i32::from(nation));
            let site = wn::site_for(guard.zone, guard.id).unwrap();
            assert_eq!(state.guard_menu(site).is_some(), own);
        }
        // The outposts: the overseer of its nation alone.
        for site in wn::sites() {
            if let wn::Role::Overseer(_, of) = site.role {
                let mut h = area(site.at.zone, site.at.position);
                h.state.as_mut().career = crate::jobs::Career::start_campaign_encounters(
                    crate::jobs::Job::Warrior,
                    campaign,
                )
                .unwrap();
                let rows = h.state.conquest_entries(site);
                assert_eq!(rows.is_some(), of as u8 == nation, "{}", site.name);
                for row in rows.into_iter().flatten() {
                    assert!(!row.label.starts_with([' ', '.', '|']), "{}", row.label);
                    assert!(!row.label.starts_with("item "), "{}", row.label);
                }
            }
        }
    }
}

/// A Return Ring sends its wearer to the outpost of the region it stands in,
/// once that is registered, for no points; elsewhere it does nothing.
#[test]
fn a_return_ring_goes_to_the_regions_registered_outpost() {
    use crate::inventory::Item;
    let mut h = area(100, glam::Vec3::ZERO);
    let state = h.state.as_mut();
    let (career, journey) = (state.career, state.journey);
    state.inventory.enable_loadout(career, journey).unwrap();
    assert!(state.inventory.add(Item::ReturnRing, 1));
    assert!(super::ambient_pet_tests::send(
        &mut h,
        Command::EquipSlot {
            slot: crate::loadout::Slot::RingLeft,
            item: Some(Item::ReturnRing)
        }
    ));
    for _ in 0..31 * 60 {
        h.advance(1. / 60.).unwrap();
    }
    assert_eq!(
        h.state.use_blocker(15542),
        Some("No outpost of this region is registered")
    );
    let ronfaure = wn::Key {
        network: wn::Network::Outpost,
        index: 0,
    };
    h.state.as_mut().warp_book.register(ronfaure);
    assert_eq!(h.state.use_blocker(15542), None);
    assert!(super::ambient_pet_tests::send(
        &mut h,
        Command::Craft(CraftIntent::Use(15542))
    ));
    for _ in 0..9 * 60 {
        h.advance(1. / 60.).unwrap();
        if h.state.warp_request.is_some() {
            break;
        }
    }
    let request = h.state.warp_request.unwrap();
    assert_eq!((request.key, request.fee), (ronfaure, 0));
    let row = crate::item_uses::row(15542).unwrap();
    assert_eq!(h.state.item_uses.charges_left(row), 9);
    // No conquest points: the ring pays.
    assert!(h.paid_warp_network_checkpoint(request).is_ok());
}

/// Talking to an outpost's overseer plays its Signet event, as at a gate
/// guard; the engine's menu of the outpost opens again when it ends.
#[test]
fn an_overseers_signet_event_plays_and_its_menu_opens_again() {
    let site = wn::sites()
        .iter()
        .find(|s| s.at.zone == 100 && matches!(s.role, wn::Role::Overseer(_, n) if n as u8 == 0))
        .unwrap();
    let mut h = area(100, site.at.position);
    assert!(super::ambient_pet_tests::send(&mut h, Command::Interact));
    let state = h.state.as_mut();
    let cue = state.resident_talk.unwrap();
    assert_eq!((cue.zone, cue.actor), (100, site.id));
    assert_eq!(
        cue.show,
        crate::lsb_talk::Show::Event {
            event: 32763,
            params: cq::outpost_params(0, 1, 0)
        }
    );
    assert!(cq::guard_event(100, 32763) && !cq::guard_event(100, 32758));
    assert!(state.conquest.signet());
    // The event replaces the page while it plays.
    state.conversation.close();
    assert!(event_answer_actions::answer(state, 100, 32763, true, 0, 60));
    assert!(!state.conquest.signet());
    assert_eq!(state.warp_site().map(|s| s.id), Some(site.id));
    assert!(!state.conquest_entries(site).unwrap().is_empty());
}
