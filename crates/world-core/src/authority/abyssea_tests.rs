//! re803: Abyssea in the authority: cruor from a won fight (engine-authored,
//! doubled under visitant status), a conflux warp that spends its cruor with
//! the departure, the stored visitant time a maw departure keeps, "The Truth
//! Beckons" entered and completed, and Abyssea's level gate on every
//! teleport.
use super::*;
use crate::abyssea as ab;
use crate::warp_network as wn;

pub(super) fn area(zone: u16, at: glam::Vec3) -> Authority {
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
                entity_slot: 6720 + u32::from(zone),
                entity_source: 91,
                area_source: 97,
            },
            vec![],
            at,
        )
        .unwrap(),
    );
    Authority::new_area(collision, glam::Vec2::ZERO, scene, definition).unwrap()
}

pub(super) fn la_theine() -> Authority {
    let arrival = ab::maws()
        .iter()
        .find(|m| m.zone == 102)
        .unwrap()
        .destination
        .position;
    area(132, arrival.with_y(0.))
}

#[test]
fn a_won_fight_in_abyssea_pays_cruor_doubled_under_visitant_status() {
    let mut h = la_theine();
    abyssea_actions::kill(h.state.as_mut(), 80);
    assert_eq!(h.state.abyssea.cruor(), 80);
    assert!(h.state.battle.entries().iter().any(|e| matches!(
        e.kind,
        crate::battle::Kind::Abyssea(ab::Event::Cruor {
            gained: 80,
            total: 80
        })
    )));
    h.state.as_mut().abyssea_visit = Some(ab::Visit {
        visitant: true,
        ..ab::Visit::arrive(132)
    });
    abyssea_actions::kill(h.state.as_mut(), 80);
    assert_eq!(h.state.abyssea.cruor(), 240);
    // Outside Abyssea nothing is paid.
    let mut out = area(102, glam::Vec3::ZERO);
    abyssea_actions::kill(out.state.as_mut(), 80);
    assert_eq!(out.state.abyssea.cruor(), 0);
    // The line is the owned message with the gain and the total.
    crate::owned_text::numbered();
    assert_eq!(
        ab::Event::Cruor {
            gained: 80,
            total: 240
        }
        .line(),
        "[15:6986 80,240]"
    );
}

#[test]
fn a_conflux_warp_spends_its_cruor_with_the_departure() {
    let mut h = la_theine();
    {
        let s = h.state.as_mut();
        s.abyssea.add_cruor(500);
        assert!(s.abyssea.activate(132, 1) && s.abyssea.activate(132, 2));
    }
    let one = ab::confluxes()
        .iter()
        .position(|c| c.zone == 132 && c.n == 1)
        .unwrap();
    let two = ab::confluxes()
        .iter()
        .position(|c| c.zone == 132 && c.n == 2)
        .unwrap();
    let site = wn::site_for(132, ab::confluxes()[one].id).unwrap();
    let key = ab::conflux_key(two).unwrap();
    // The menu asks a campaign character first (the host test takes the
    // rows); the warp's cruor is the destination's cost.
    assert_eq!(
        h.state
            .abyssea_blocker(site, wn::Choice::Go(key))
            .as_deref(),
        Some("Teleports require a campaign character")
    );
    assert!(!h.state.abyssea.activated(132, 3));
    h.state.as_mut().warp_request = Some(wn::Request {
        key,
        scene: wn::scene(132).unwrap(),
        site: site.id,
        home: h.state.player.position,
        fee: 0,
    });
    let request = h.state.warp_request.unwrap();
    assert_eq!(abyssea_actions::passage_cruor(request.key), 100);
    let next = h.paid_warp_network_checkpoint(request).unwrap();
    assert_eq!(next.abyssea.cruor(), 400);
    // Not enough cruor: the departure is refused, nothing spent.
    let mut poor = la_theine();
    poor.state.as_mut().abyssea.add_cruor(60);
    poor.state.as_mut().warp_request = Some(request);
    assert!(poor.paid_warp_network_checkpoint(request).is_err());
    assert_eq!(poor.state.abyssea.cruor(), 60);
}

#[test]
fn leaving_through_the_maw_stores_the_visitant_time_left() {
    let mut h = la_theine();
    h.state.as_mut().abyssea_visit = Some(ab::Visit {
        visitant: true,
        ticks: 600 * ab::TICKS_PER_SECOND,
        ..ab::Visit::arrive(132)
    });
    let exit = ab::maws().iter().position(|m| m.zone == 132).unwrap();
    let key = ab::maw_key(exit).unwrap();
    let request = wn::Request {
        key,
        scene: wn::scene(132).unwrap(),
        site: ab::maws()[exit].id,
        home: h.state.player.position,
        fee: 0,
    };
    h.state.as_mut().warp_request = Some(request);
    let next = h.paid_warp_network_checkpoint(request).unwrap();
    assert_eq!(next.abyssea.stored(), 600);
    // A teleport into Abyssea asks main level 30.
    assert_eq!(
        crate::zone_access::entry_blocker(132, &h.state),
        Some(crate::zone_access::ABYSSEA_LEVEL)
    );
    assert_eq!(crate::zone_access::entry_blocker(102, &h.state), None);
}

#[test]
fn the_truth_beckons_advances_in_abyssea_and_completes_at_joachim() {
    let mut h = la_theine();
    {
        let s = h.state.as_mut();
        assert!(s.abyssea.journey_arrived() && s.abyssea.journey_done());
    }
    assert_eq!(h.state.abyssea.truth(), ab::TRUTH_ACCEPTED);
    abyssea_actions::tick(h.state.as_mut());
    assert_eq!(h.state.abyssea.truth(), ab::TRUTH_ENTERED);
    assert!(h
        .state
        .abyssea_visit
        .is_some_and(|v| v.zone == 132 && !v.visitant));
    // Joachim completes it (event 327).
    let joachim = crate::lsb_npcs::row(ab::JOACHIM).unwrap().position;
    let mut jeuno = area(ab::PORT_JEUNO, joachim + glam::Vec3::new(3., 0., 0.));
    jeuno.state.as_mut().abyssea = h.state.abyssea;
    assert!(abyssea_actions::examine(jeuno.state.as_mut(), ab::JOACHIM));
    assert_eq!(jeuno.state.abyssea.truth(), ab::TRUTH_DONE);
    let (zone, event, _, params) = jeuno.state.maw_event.unwrap();
    assert_eq!((zone, event), (ab::PORT_JEUNO, ab::TRUTH_EVENT));
    assert_eq!(params.unwrap()[2], i32::from(ab::STONE_CAP));
}

/// Every Vana'diel day a Traverser Stone waits with Joachim; his menu's
/// answer takes as many as can be held, and a save keeps the count.
#[test]
fn joachim_hands_over_the_stones_that_gathered() {
    const DAY: u64 = crate::clock::TICKS_PER_MINUTE * 1440;
    let joachim = crate::lsb_npcs::row(ab::JOACHIM).unwrap().position;
    let mut h = area(ab::PORT_JEUNO, joachim + glam::Vec3::new(3., 0., 0.));
    let s = h.state.as_mut();
    assert!(s.abyssea.journey_arrived() && s.abyssea.journey_done());
    let day = (s.clock.ticks() / DAY) as u16;
    s.abyssea.stones_from(day);
    assert!(s.abyssea.truth_entered() && s.abyssea.truth_done());
    assert!(s.abyssea.spend_stones(1));
    let mut ask = |days: u16, ready: i32, option: i32, held: u8| {
        s.abyssea.stones_from(day.saturating_sub(days));
        assert!(abyssea_actions::examine(s, ab::JOACHIM));
        let (zone, event, _, params) = s.maw_event.unwrap();
        assert_eq!((zone, event), (ab::PORT_JEUNO, ab::STONES_EVENT));
        assert_eq!(params.unwrap()[1], ready);
        super::event_answer_actions::answer(s, zone, event, true, option, 0);
        assert_eq!(s.abyssea.stones(), held);
        let kept = ab::Record::decode(&s.abyssea.encode()).unwrap();
        assert_eq!(kept, s.abyssea);
        kept
    };
    ask(0, 0, 0, 0);
    if day >= 1 {
        ask(1, 1, 0, 0);
        ask(1, 1, ab::STONES_TAKEN, 1);
    }
    // Five days later: room for what can be held, the rest waits.
    let mut r = h.state.abyssea;
    r.stones_from(0);
    let before = r.stones();
    assert_eq!(r.stones_ready(5), 5);
    assert_eq!(r.take_stones(5), ab::STONE_CAP - before);
    assert_eq!(r.stones(), ab::STONE_CAP);
    assert_eq!(r.stones_ready(5), 5 - u16::from(ab::STONE_CAP - before));
    assert_eq!(r.take_stones(5), 0);
}

// re810: atma and lights.
use crate::abyssea_atma as atma;

#[test]
fn a_notorious_monster_gives_its_atma_and_defeats_light_the_body() {
    let adze = crate::field_spawns::zone_spawns(45)
        .find(|s| s.name == "Adze")
        .unwrap();
    let mut h = area(45, adze.home);
    let calamity = atma::yields(45, "Adze").next().unwrap();
    abyssea_actions::defeat(h.state.as_mut(), adze.id, atma::Kill::Physical);
    assert!(h.state.abyssea.has_atma(calamity.index));
    let got = |h: &Authority| {
        h.state
            .battle
            .entries()
            .iter()
            .filter(|e| {
                matches!(
                    e.kind,
                    crate::battle::Kind::Abyssea(ab::Event::Atma(i)) if i == calamity.index
                )
            })
            .count()
    };
    assert_eq!(got(&h), 1);
    assert_eq!(
        ab::Event::Atma(calamity.index).line(),
        "Obtained key item: Atma of Calamity."
    );
    // A second defeat gives nothing new; no visit, no light.
    abyssea_actions::defeat(h.state.as_mut(), adze.id, atma::Kill::Physical);
    assert_eq!(got(&h), 1);
    assert!(h.state.abyssea_visit.is_none());
    // With a visit, weapon-skill defeats light the body ruby, up to its cap.
    h.state.as_mut().abyssea_visit = Some(ab::Visit {
        visitant: true,
        ..ab::Visit::arrive(45)
    });
    let normal = crate::field_spawns::zone_spawns(45)
        .find(|s| !s.condition.notorious() && atma::amount(45, &s.name, atma::Light::Ruby) > 0)
        .unwrap();
    for _ in 0..200 {
        abyssea_actions::defeat(h.state.as_mut(), normal.id, atma::Kill::WeaponSkill);
    }
    let lights = h.state.abyssea_visit.unwrap().lights;
    assert!(lights[5] > 0, "{lights:?}");
    assert_eq!(lights[0], 0);
    assert!(h.state.battle.entries().iter().any(|e| matches!(
        e.kind,
        crate::battle::Kind::Abyssea(ab::Event::Light {
            light: atma::Light::Ruby,
            ..
        })
    )));
    // A normal monster yields no atma.
    assert_eq!(h.state.abyssea.held_atma().count(), 1);
}

#[test]
fn the_infusionist_infuses_held_atma_into_lunar_slots_and_the_stats_follow() {
    let arrival = ab::maws()
        .iter()
        .find(|m| m.zone == 104)
        .unwrap()
        .destination
        .position;
    let mut h = area(217, arrival);
    let stout = atma::atmas()
        .iter()
        .find(|a| a.name == "Atma of the Stout Arm")
        .unwrap();
    let s = h.state.as_mut();
    s.career = crate::jobs::Career::start_campaign_encounters(
        crate::jobs::Job::Warrior,
        crate::campaign::Campaign::SanDoria,
    )
    .unwrap();
    s.abyssea.add_cruor(atma::LUNAR_PRICE + atma::ATMA_PRICE);
    assert!(s.abyssea.gain_atma(stout.index));
    s.abyssea_visit = Some(ab::Visit {
        visitant: true,
        ..ab::Visit::arrive(217)
    });
    // The Infusionist's menu lists the atma, cleared only with a Lunar
    // Abyssite.
    let infusionist = ab::services()
        .iter()
        .find(|v| v.zone == 217 && v.role == ab::Role::Infusionist)
        .unwrap();
    let site = wn::site_for(217, infusionist.id).unwrap();
    crate::owned_text::numbered();
    let menu = s.abyssea_menu(site).unwrap();
    assert!(menu.lines.iter().any(|l| l == "[217:7438]"));
    assert_eq!(
        menu.entries[0].label,
        format!("Infuse Atma of the Stout Arm | {} cruor", atma::ATMA_PRICE)
    );
    // The Prospector of a Scars area sells the first Lunar Abyssite.
    let prospector = ab::services()
        .iter()
        .find(|v| v.zone == 217 && v.role == ab::Role::Prospector)
        .unwrap();
    let menu = s
        .abyssea_menu(wn::site_for(217, prospector.id).unwrap())
        .unwrap();
    assert_eq!(menu.entries.len(), 1);
    abyssea_actions::choose_atma(s, 217, atma::BUY_LUNAR).unwrap();
    assert_eq!(
        (s.abyssea.lunar(), s.abyssea.cruor()),
        (1, atma::ATMA_PRICE)
    );
    let strength = s
        .player_attributes()
        .get(crate::attributes::Attribute::Strength);
    let attack = crate::physical::player(s).attack;
    abyssea_actions::choose_atma(s, 217, atma::ATMA_BASE + stout.index).unwrap();
    assert_eq!(s.abyssea.cruor(), 0);
    assert_eq!(s.abyssea_visit.unwrap().atma, [stout.index, 0, 0]);
    assert_eq!(
        s.player_attributes()
            .get(crate::attributes::Attribute::Strength),
        strength + 40
    );
    assert!(crate::physical::player(s).attack >= attack + 50);
    // Purged, the stats return; the atma stays held.
    abyssea_actions::choose_atma(s, 217, atma::PURGE).unwrap();
    assert_eq!(
        s.player_attributes()
            .get(crate::attributes::Attribute::Strength),
        strength
    );
    assert!(s.abyssea.has_atma(stout.index));
    // A visit of another area gives nothing here.
    s.abyssea_visit = Some(ab::Visit {
        visitant: true,
        atma: [stout.index, 0, 0],
        ..ab::Visit::arrive(218)
    });
    assert_eq!(s.atma_effects(), atma::Effects::default());
}
