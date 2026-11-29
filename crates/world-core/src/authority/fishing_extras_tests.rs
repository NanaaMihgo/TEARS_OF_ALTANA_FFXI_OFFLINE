//! re916: monsters on the line, the attire and the daily limit on a real
//! authority state.
use super::*;
use crate::fishing::{self as fish, Catch, FightEnd, Outcome, Slot};

const WILLOW: u16 = 17391;
const LITTLE_WORM: u16 = 17396;
const LAND_CRAB: u32 = 17_186_819;
const TUNICA: u16 = 13808;

/// West Ronfaure on a flat 80 m floor, a Willow rod and Little Worms held
/// and equipped.
fn ronfaure() -> Authority {
    const H: f32 = 40.;
    let collision = CollisionWorld::new([
        [[-H, 0., -H], [H, 0., H], [H, 0., -H]],
        [[-H, 0., -H], [-H, 0., H], [H, 0., H]],
    ]);
    let scene = crate::warp_network::scene(100).unwrap_or(1);
    let definition = std::sync::Arc::new(
        crate::area::Definition::new_with_spawn(
            crate::area::Binding {
                scene,
                area_ordinal: 100,
                entity_slot: 6820,
                entity_source: 91,
                area_source: 97,
            },
            vec![],
            Vec3::ZERO,
        )
        .unwrap(),
    );
    let mut h = Authority::new_area(collision, Vec2::ZERO, scene, definition).unwrap();
    let s = h.state.as_mut();
    assert!(s.crafts.satchel.add(WILLOW, 1));
    assert!(s.crafts.satchel.add(LITTLE_WORM, 12));
    s.fishing.rod = WILLOW;
    s.fishing.bait = LITTLE_WORM;
    h
}

fn send(h: &mut Authority, intent: FishIntent) -> bool {
    let bytes = Request {
        sequence: h.next_sequence(),
        command: Command::Fish(intent),
    }
    .encode()
    .unwrap();
    assert_eq!(
        Request::decode(&bytes).unwrap().command,
        Command::Fish(intent)
    );
    h.receive(&bytes).unwrap()
}

fn lines(h: &Authority, n: usize) -> Vec<String> {
    h.state
        .battle
        .entries()
        .iter()
        .rev()
        .take(n)
        .map(|e| e.kind.line())
        .collect()
}

fn hook_on(h: &mut Authority, catch: Catch, outcome: Outcome) {
    let s = h.state.as_mut();
    s.fishing_session = FishSession {
        phase: FishPhase::Hooked,
        hook: Some(fish::Hook {
            catch,
            level: 30,
            size: 1,
            legendary: false,
            stamina: 100,
            regen: 128,
            movement: 10,
            attack: 100,
            heal: 10,
            delay: 10,
            time_limit: 60,
            sense: fish::Sense::Good,
            special: 10,
            outcome,
            length: 0,
            weight: 0,
        }),
        zone: 100,
        area: 1,
        ..Default::default()
    };
}

#[test]
fn a_landed_monster_comes_up_before_the_angler_and_engages() {
    let mut h = ronfaure();
    h.state.as_mut().player.heading = 0.;
    // Bait 12; the crab is not up and may bite.
    assert!(h
        .state
        .fishing_mobs_ready(100)
        .iter()
        .any(|m| m.id == LAND_CRAB));
    hook_on(&mut h, Catch::Monster { id: LAND_CRAB }, Outcome::Lands);
    assert!(send(&mut h, FishIntent::End(FightEnd::Landed)));
    assert!(lines(&h, 3).iter().any(|l| l == "You caught a monster!"));
    // It joins the live population about two metres ahead (+z) and fights.
    let area = h.state.area.clone().unwrap();
    let crab = area.actor(LAND_CRAB).expect("the crab comes up");
    assert!(
        (crab.home - Vec3::new(0., 0., 2.)).length() < 1.,
        "{:?}",
        crab.home
    );
    assert!(h.state.quest_spawn_present(LAND_CRAB));
    assert!(h
        .state
        .practice
        .is_some_and(|r| r.active() && r.opponent == crate::practice::Opponent::Area(LAND_CRAB)));
    // Bait went; no fish, skill or catch was counted.
    assert_eq!(h.state.fish_held(LITTLE_WORM), 11);
    assert_eq!(h.state.fishing.caught, 0);
    // No cast while it fights.
    assert!(!send(&mut h, FishIntent::Cast { water: 1 }));
    assert_eq!(lines(&h, 1), ["You can't fish at the moment."]);
    // While it is up it cannot bite again.
    assert!(h
        .state
        .fishing_mobs_ready(100)
        .iter()
        .all(|m| m.id != LAND_CRAB));
    // Its defeat counts it gone; the dismissal takes it out.
    assert!(super::crystal_war_actions::defeat(
        h.state.as_mut(),
        LAND_CRAB
    ));
    assert!(h.state.fished.is_empty());
    h.state.as_mut().practice = None;
    h.dismiss_quest_spawns().unwrap();
    assert!(h.state.area.as_ref().unwrap().actor(LAND_CRAB).is_none());
    assert!(h
        .state
        .fishing_mobs_ready(100)
        .iter()
        .any(|m| m.id == LAND_CRAB));
}

#[test]
fn a_monster_that_gets_away_spends_bait_like_a_fish() {
    let mut h = ronfaure();
    hook_on(&mut h, Catch::Monster { id: LAND_CRAB }, Outcome::LineSnaps);
    assert!(send(&mut h, FishIntent::End(FightEnd::Landed)));
    assert_eq!(lines(&h, 1), ["Your line breaks."]);
    assert!(h.state.area.as_ref().unwrap().actor(LAND_CRAB).is_none());
    assert!(h.state.fished.is_empty());
}

#[test]
fn attire_is_worn_from_the_satchel_and_raises_the_fishing_level() {
    let mut h = ronfaure();
    let level = h.state.fishing_level();
    // Not held: refused.
    assert!(!send(
        &mut h,
        FishIntent::Wear {
            slot: Slot::Body as u8,
            item: TUNICA
        }
    ));
    assert!(h.state.as_mut().crafts.satchel.add(TUNICA, 1));
    // The wrong slot is refused.
    assert!(!send(
        &mut h,
        FishIntent::Wear {
            slot: Slot::Feet as u8,
            item: TUNICA
        }
    ));
    assert!(send(
        &mut h,
        FishIntent::Wear {
            slot: Slot::Body as u8,
            item: TUNICA
        }
    ));
    assert_eq!(lines(&h, 1), ["Fishing attire: Fisherman's Tunica on."]);
    assert_eq!(h.state.fishing_level(), level + 1);
    assert_eq!(h.state.angling.attire.get(Slot::Body), TUNICA);
    // Sold or spent, it no longer counts.
    assert!(h.state.as_mut().crafts.satchel.remove(TUNICA, 1));
    assert_eq!(h.state.fishing_level(), level);
    assert!(h.state.as_mut().crafts.satchel.add(TUNICA, 1));
    assert!(send(
        &mut h,
        FishIntent::Wear {
            slot: Slot::Body as u8,
            item: 0
        }
    ));
    assert_eq!(lines(&h, 1), ["Fishing attire: Fisherman's Tunica off."]);
    assert!(h.state.angling.is_default());
    assert!(FishIntent::decode(&[9, 9, 0, 0, 0, 0, 0, 0]).is_err());
}

#[test]
fn the_retail_daily_limit_counts_catches_and_stops_bites() {
    let mut h = ronfaure();
    // Off by default: nothing is counted.
    hook_on(&mut h, Catch::Fish { id: 4401, count: 1 }, Outcome::Lands);
    assert!(send(&mut h, FishIntent::End(FightEnd::Landed)));
    assert_eq!(h.state.fishing_today(), (0, 0));
    assert!(h.state.angling.is_default());
    let rules = h
        .state
        .session_rules
        .with_fishing_limit(fish::FatigueLimit::Retail);
    h.state.as_mut().session_rules = rules;
    hook_on(&mut h, Catch::Fish { id: 4401, count: 1 }, Outcome::Lands);
    assert!(send(&mut h, FishIntent::End(FightEnd::Landed)));
    let (n, f) = h.state.fishing_today();
    assert_eq!(n, 1);
    assert!(f >= 25);
    // A loss adds fatigue only.
    hook_on(
        &mut h,
        Catch::Fish { id: 4401, count: 1 },
        Outcome::Lost(fish::Lost::Plain),
    );
    assert!(send(&mut h, FishIntent::End(FightEnd::Landed)));
    assert_eq!(h.state.fishing_today().0, 1);
    assert!(h.state.fishing_today().1 > f);
    // Past 200 catches nothing bites.
    let day = h.state.angling.day;
    let s = h.state.as_mut();
    s.angling.catches = fish::extras::DAILY_CATCHES;
    s.angling.day = day;
    for _ in 0..20 {
        assert!(send(&mut h, FishIntent::Cast { water: 1 }));
        let ready = h.state.fishing_session.ready_at;
        while h.state.clock.ticks() < ready {
            h.state.as_mut().clock.tick();
        }
        assert!(send(&mut h, FishIntent::Check));
        assert!(h.state.fishing_session.hook.is_none());
        assert_eq!(lines(&h, 1), ["You didn't catch anything."]);
    }
}
