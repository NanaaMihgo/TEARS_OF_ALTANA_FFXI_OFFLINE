//! Garrison, the Strange Apparatus, the charts, unappraised items, the
//! books' rations and the guilds' furniture in play.
use super::tests::{at_person, host, pick, row, send};
use super::*;
use crate::side_systems::{
    appraisal as ap, charts as ch, garrison as gn, strange_apparatus as sa, valor,
};

fn later(h: &mut Authority, ticks: u64) {
    let at = h.state.clock.ticks() + ticks;
    h.state.clock = crate::clock::WorldClock::decode(at).unwrap();
}

/// A character of rank 2 or more.
fn ranked(h: &mut Authority) {
    let mut b = [0; 32];
    b[..8].copy_from_slice(b"FFXIMISS");
    b[8..12].copy_from_slice(&11u32.to_le_bytes());
    b[12..16].copy_from_slice(&0xfffu32.to_le_bytes());
    b[18..20].copy_from_slice(&12u16.to_le_bytes());
    b[23] = 1;
    b[26] = 1;
    b[27..29].copy_from_slice(&1663u16.to_le_bytes());
    b[29] = 7;
    b[30] = 3;
    h.state.nation_mission = crate::nation_mission::Progress::decode(&b).unwrap();
}

/// The San d'Orian overseer of `zone`.
fn overseer(zone: u16) -> &'static wn::Site {
    wn::sites()
        .iter()
        .find(|s| s.at.zone == zone && matches!(s.role, wn::Role::Overseer(_, n) if n as u8 == 0))
        .unwrap()
}

fn storm(zone: u16) -> (Authority, &'static gn::Site) {
    let site = gn::site(zone).unwrap();
    // Before him, the other nations' to either side.
    let at = overseer(zone).at;
    let before = Vec3::new(at.heading.sin(), 0., at.heading.cos());
    let mut h = host(zone, at.position + before - Vec3::Z * 1.5);
    let _ = send(&mut h, Command::Interact);
    let id = overseer(zone).id;
    assert_eq!(h.state.conversation.npc_id(), Some(id));
    assert!(row(&h, "Garrison").blocker.is_some(), "rank 1");
    ranked(&mut h);
    assert!(row(&h, "Garrison").blocker.is_some(), "without the item");
    assert!(h.state.fish_give(site.item, 1));
    assert!(pick(&mut h, "Garrison: hand over"));
    assert_eq!(h.state.fish_held(site.item), 0);
    assert_eq!(super::level_cap(&h.state), site.cap);
    h.state.conversation.close();
    (h, site)
}

#[test]
fn an_outpost_is_held_through_four_waves_for_gil_and_a_reward() {
    let (mut h, site) = storm(100);
    let gil = h.state.wallet.gil();
    for wave in 0..gn::WAVES {
        h.settle_garrison();
        assert!(h.state.side_run.garrison.unwrap().joined, "wave {wave}");
        let first = site.mobs[0].id;
        assert!(h.state.quest_spawn_present(first));
        assert!(!garrison_actions::up(&h.state, first), "15 seconds yet");
        later(&mut h, gn::GROUP * 6);
        for m in &site.mobs {
            if garrison_actions::up(&h.state, m.id) {
                garrison_actions::defeated(&mut h.state, m.id);
            }
        }
    }
    assert!(h.state.side_run.garrison.is_none(), "held");
    assert_eq!(h.state.wallet.gil(), gil + u32::from(site.cap) * 100);
    assert_eq!(super::level_cap(&h.state), 0);
    h.settle_garrison();
    assert!(!h.state.quest_spawn_present(site.mobs[0].id), "they leave");
    // Not again before the week is over, however it is saved.
    let kept = crate::side_systems::Record::decode(&h.state.side.encode()).unwrap();
    assert_eq!(kept, h.state.side);
    assert!(h.state.fish_give(site.item, 1));
    assert!(send(&mut h, Command::Interact));
    assert!(row(&h, "Garrison: hand over").blocker.is_some());
    later(&mut h, 8 * 1440 * crate::clock::TICKS_PER_MINUTE);
    assert!(row(&h, "Garrison: hand over").blocker.is_none());
}

#[test]
fn an_outpost_is_lost_when_the_time_is_up() {
    let (mut h, _) = storm(109);
    later(&mut h, gn::LIMIT);
    garrison_actions::tick(&mut h.state);
    assert!(h.state.side_run.garrison.is_none());
    assert_eq!(h.state.side.garrison.owed, 0);
}

#[test]
fn every_garrison_has_an_overseer_of_each_nation() {
    for s in &gn::table().sites {
        for nation in 0..3 {
            assert!(
                wn::sites().iter().any(|o| o.at.zone == s.zone
                    && matches!(o.role, wn::Role::Overseer(_, n) if n as u8 == nation)),
                "{} {nation}",
                s.zone
            );
        }
    }
}

#[test]
fn a_strange_apparatus_learns_and_gives_for_a_chip() {
    let site = &sa::table().sites[0];
    let at = Vec3::new(site.at[0], -site.at[1], site.at[2]);
    let mut h = host(site.zone, at);
    assert!(send(&mut h, Command::Interact));
    assert_eq!(h.state.conversation.npc_id(), Some(site.id));
    assert!(row(&h, "Insert").blocker.is_some());
    assert!(pick(&mut h, "password"));
    assert!(h
        .state
        .side
        .apparatus
        .knows(0, crate::side_systems::day(h.state.clock.ticks())));
    assert!(h.state.fish_give(sa::CORE, 1) && h.state.fish_give(site.chip, 1));
    assert!(pick(&mut h, "Insert"));
    assert_eq!(
        h.state.fish_held(sa::CORE) + h.state.fish_held(site.chip),
        0
    );
    let kept = crate::side_systems::Record::decode(&h.state.side.encode()).unwrap();
    assert_eq!(kept, h.state.side);
}

#[test]
fn a_pirates_chart_calls_three_and_leaves_a_box() {
    let (zone, id, at) = ch::SPOTS[1];
    let mut h = host(zone, Vec3::new(at[0], -at[1], at[2]));
    assert!(send(&mut h, Command::Interact));
    assert_eq!(h.state.conversation.npc_id(), Some(id));
    assert!(row(&h, "back to the sea").blocker.is_some());
    assert!(h.state.fish_give(ch::PIRATE, 1));
    assert!(pick(&mut h, "back to the sea"));
    assert_eq!(h.state.fish_held(ch::PIRATE), 0);
    h.state.conversation.close();
    later(&mut h, ch::CHILL);
    chart_actions::tick(&mut h.state);
    h.settle_charts();
    for m in &ch::table().mobs {
        assert!(h.state.quest_spawn_present(m.id), "{:#x}", m.id);
        assert!(chart_actions::up(&h.state, m.id));
    }
    assert_eq!(super::level_cap(&h.state), ch::LEVEL_CAP);
    for m in &ch::table().mobs {
        chart_actions::defeated(&mut h.state, m.id);
    }
    h.settle_charts();
    assert!(!h.state.quest_spawn_present(ch::table().mobs[0].id));
    assert!(send(&mut h, Command::Interact));
    assert!(pick(&mut h, "Barnacled Box"));
    assert!(h.state.side_run.chart.is_none());
}

#[test]
fn a_brigands_chart_is_fished_until_it_is_empty() {
    let (zone, _, at) = ch::SPOTS[0];
    let mut h = host(zone, Vec3::new(at[0], -at[1], at[2]));
    assert!(h.state.fish_give(ch::BRIGAND, 1));
    assert!(send(&mut h, Command::Interact));
    assert!(pick(&mut h, "back to the sea"));
    assert!(row(&h, "Fish in").blocker.is_some(), "no rod");
    for _ in 0..200 {
        if h.state.side_run.chart.is_none() {
            break;
        }
        chart_actions::take(&mut h.state, ch::SPOTS[0].1, chart_actions::Act::Cast);
        later(&mut h, ch::CAST);
    }
    assert!(h.state.side_run.chart.is_none());
    assert!(h.state.fish_held(ch::BRIGAND) == 0);
}

#[test]
fn drahbah_names_an_unappraised_item() {
    let (zone, id) = ap::APPRAISER;
    let mut h = at_person(zone, id);
    let _ = send(&mut h, Command::Interact);
    assert!(h.state.warp_menu().is_none(), "nothing to show");
    h.state.conversation.close();
    assert!(h.state.fish_give(2286, 1));
    appraisal_actions::found(&mut h.state, 2286, 31);
    assert!(send(&mut h, Command::Interact));
    assert!(row(&h, "Appraise").blocker.is_some(), "without gil");
    assert!(h.state.wallet.credit(ap::GIL));
    assert!(pick(&mut h, "Appraise"));
    assert_eq!((h.state.fish_held(2286), h.state.wallet.gil()), (0, 0));
    assert_eq!(h.state.side.origins, ap::Origins::default());
    let results: Vec<u16> = (0..5000)
        .filter_map(|d| ap::result(2286, Some(31), d))
        .collect();
    assert!(results.iter().any(|i| h.state.fish_held(*i) == 1));
}

#[test]
fn a_notorious_monster_of_nyzul_isle_leaves_something_unappraised() {
    let mut h = host(100, Vec3::ZERO);
    let id = crate::nyzul::tables()
        .mobs
        .iter()
        .find(|m| matches!(m.kind, crate::nyzul::Kind::Nm { .. }))
        .unwrap()
        .id;
    appraisal_actions::nyzul(&mut h.state, id);
    let item = ap::kinds().iter().find(|i| h.state.fish_held(**i) == 1);
    let origin = h.state.side.origins.take(*item.expect("an item"));
    assert!(origin.is_some_and(|o| o > 100));
}

#[test]
fn a_books_ration_is_a_meal_and_a_second_one_is_refused() {
    let mut h = host(100, Vec3::ZERO);
    let ration = |h: &mut Authority, name: &str| {
        let i = valor::SUPPORT.iter().position(|s| s.name == name).unwrap();
        let book = crate::regimes::books()
            .iter()
            .find(|b| b.zone == 100)
            .unwrap();
        valor_actions::take(&mut h.state, book.id, valor_actions::Act::Support(i as u8)).unwrap()
    };
    h.state.side.tabs.held = 500;
    let strength = h.state.player_attributes().0[0];
    assert!(ration(&mut h, "Dried Meat"));
    assert_eq!(h.state.side.tabs.held, 450);
    assert_eq!(h.state.player_attributes().0[0], strength + 4);
    let meal = h.state.meal;
    assert_eq!(crate::meals::Meal::decode(&meal.encode()).unwrap(), meal);
    assert!(ration(&mut h, "Hard Cookie"));
    assert_eq!(h.state.side.tabs.held, 450, "full");
    assert!(ration(&mut h, "Cipher: Sakura"));
    assert_eq!((h.state.side.tabs.held, h.state.fish_held(10123)), (150, 1));
}

#[test]
fn a_record_of_the_version_before_these_still_reads() {
    let mut now = crate::side_systems::Record::default();
    now.tabs.held = 12;
    let before = now.encode();
    now.garrison.next = 9;
    now.apparatus.learn(2, 5);
    now.origins.found(2286, 1);
    now.domain = 400;
    let after = now.encode();
    assert!(after.len() > before.len());
    let old = crate::side_systems::Record::decode(&before).unwrap();
    assert_eq!((old.tabs.held, old.garrison.next), (12, 0));
    assert_eq!(crate::side_systems::Record::decode(&after).unwrap(), now);
}

#[test]
fn eschas_monsters_pay_for_alphollons_abjurations() {
    use crate::side_systems::domain as dm;
    let mut e = host(crate::landscapes::ESCHA_ZITAH, Vec3::ZERO);
    domain_actions::defeated(&mut e.state);
    assert_eq!(e.state.side.domain, dm::EACH);
    let mut h = at_person(at::ALPHOLLON.0, at::ALPHOLLON.1);
    domain_actions::defeated(&mut h.state);
    assert_eq!(h.state.side.domain, 0);
    h.state.side.domain = dm::COST;
    assert!(send(&mut h, Command::Interact));
    let name = crate::side_systems::item_name(8762);
    assert!(pick(&mut h, &name));
    assert_eq!((h.state.fish_held(8762), h.state.side.domain), (1, 0));
}
