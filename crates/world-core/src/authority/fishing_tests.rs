//! re878: fishing on a real authority state: gear, areas, the cast, the
//! check, the fight's end, bait and rod loss, skill-ups and rank tests,
//! supplies.
use super::*;
use crate::crafting::Craft;
use crate::fishing::{self as fish, Catch, FightEnd, Outcome};

const WILLOW: u16 = 17391;
const LITTLE_WORM: u16 = 17396;
const FLY_LURE: u16 = 17405;

fn area(zone: u16, at: glam::Vec3) -> Authority {
    const H: f32 = 40.;
    let (x, y, z) = (at.x, at.y, at.z);
    let collision = CollisionWorld::new([
        [[x - H, y, z - H], [x + H, y, z + H], [x + H, y, z - H]],
        [[x - H, y, z - H], [x - H, y, z + H], [x + H, y, z + H]],
    ]);
    let scene = crate::warp_network::scene(zone).unwrap_or(1);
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
    let mut h = Authority::new_area(collision, glam::Vec2::ZERO, scene, definition).unwrap();
    let s = h.state.as_mut();
    s.wallet = s.wallet.prepare();
    assert!(s.wallet.credit(50_000));
    h
}

/// West Ronfaure (Knightwell, the whole zone) with a Willow Fishing Rod
/// and twelve Little Worms in the satchel.
fn ronfaure() -> Authority {
    let mut h = area(100, glam::Vec3::ZERO);
    let s = h.state.as_mut();
    assert!(s.crafts.satchel.add(WILLOW, 1));
    assert!(s.crafts.satchel.add(LITTLE_WORM, 12));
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

fn last(h: &Authority) -> String {
    h.state.battle.entries().back().unwrap().kind.line()
}

fn wait(h: &mut Authority) {
    let ready = h.state.fishing_session.ready_at;
    while h.state.clock.ticks() < ready {
        h.state.as_mut().clock.tick();
    }
}

/// Cast and check until something bites.
fn hook(h: &mut Authority) -> fish::Hook {
    for _ in 0..400 {
        assert!(send(h, FishIntent::Cast { water: 1 }), "{}", last(h));
        wait(h);
        assert!(send(h, FishIntent::Check));
        if let Some(hook) = h.state.fishing_session.hook {
            assert_eq!(h.state.fishing_session.phase, FishPhase::Hooked);
            // re916: these tests want fish and items; a monster is let go.
            if hook.catch.monster().is_some() {
                assert!(send(h, FishIntent::End(FightEnd::GaveUp)));
                if h.state.fishing.bait == 0 {
                    assert!(h.state.as_mut().crafts.satchel.add(LITTLE_WORM, 12));
                    h.state.as_mut().fishing.bait = LITTLE_WORM;
                }
                continue;
            }
            return hook;
        }
        assert_eq!(last(h), "You didn't catch anything.");
    }
    panic!("nothing bit in 400 casts");
}

#[test]
fn a_cast_needs_a_rod_bait_and_a_fishing_area() {
    let mut h = ronfaure();
    assert!(!send(&mut h, FishIntent::Cast { water: 1 }));
    assert_eq!(last(&h), "You can't fish without a rod in your hands.");
    // Gear must be held; an unknown rod is refused.
    assert!(!send(
        &mut h,
        FishIntent::Gear {
            rod: 17384,
            bait: 0
        }
    ));
    assert!(send(
        &mut h,
        FishIntent::Gear {
            rod: WILLOW,
            bait: 0
        }
    ));
    assert!(!send(&mut h, FishIntent::Cast { water: 1 }));
    assert_eq!(last(&h), "You can't fish without bait on the hook.");
    assert!(send(
        &mut h,
        FishIntent::Gear {
            rod: WILLOW,
            bait: LITTLE_WORM
        }
    ));
    assert_eq!(
        last(&h),
        "Fishing gear: range Willow Fishing Rod, ammo Little Worm."
    );
    // No water within reach of a whole-zone area.
    assert!(!send(&mut h, FishIntent::Cast { water: 2 }));
    assert_eq!(last(&h), "You can't fish here.");
    // A zone without a catch list.
    let mut town = area(230, glam::Vec3::ZERO);
    let s = town.state.as_mut();
    assert!(s.crafts.satchel.add(WILLOW, 1) && s.crafts.satchel.add(LITTLE_WORM, 1));
    s.fishing.rod = WILLOW;
    s.fishing.bait = LITTLE_WORM;
    assert!(!send(&mut town, FishIntent::Cast { water: 1 }));
    assert_eq!(last(&town), "You can't fish here.");
    // A cast; a second while the line is out is refused; Stop reels in.
    assert!(send(&mut h, FishIntent::Cast { water: 0 }));
    assert_eq!(h.state.fishing_session.phase, FishPhase::Waiting);
    assert!(!send(&mut h, FishIntent::Cast { water: 1 }));
    assert_eq!(last(&h), "You can't fish at the moment.");
    assert!(send(&mut h, FishIntent::Stop));
    assert_eq!(last(&h), "You give up.");
    // Checking too early catches nothing.
    assert!(send(&mut h, FishIntent::Cast { water: 1 }));
    assert!(send(&mut h, FishIntent::Check));
    assert_eq!(last(&h), "You didn't catch anything.");
    assert!(!h.state.fishing_session.active());
    assert_eq!(h.state.crafts.satchel.count(LITTLE_WORM), 12);
}

/// re920: a fall or a fight ends the line; a fallen angler never gets a
/// catch line, and no bait is spent.
#[test]
fn a_fall_or_a_fight_reels_the_line_in() {
    let mut h = ronfaure();
    let s = h.state.as_mut();
    s.fishing.rod = WILLOW;
    s.fishing.bait = LITTLE_WORM;
    // Knocked out while the line is out: reeled in silently on the next
    // frame; the check after it does nothing.
    assert!(send(&mut h, FishIntent::Cast { water: 1 }));
    let lines = h.state.battle.entries().len();
    h.state.as_mut().health.hp = 0;
    h.advance(1. / 60.).unwrap();
    assert!(!h.state.fishing_session.active());
    wait(&mut h);
    assert!(!send(&mut h, FishIntent::Check));
    assert_eq!(h.state.battle.entries().len(), lines);
    // Knocked out, no cast.
    assert!(!send(&mut h, FishIntent::Cast { water: 1 }));
    assert_eq!(last(&h), "You can't fish at the moment.");
    // Even before a frame runs, an intent after the fall finds no line.
    let hp = h.state.health.hp.max(100);
    h.state.as_mut().health.hp = hp;
    assert!(send(&mut h, FishIntent::Cast { water: 1 }));
    h.state.as_mut().health.hp = 0;
    let lines = h.state.battle.entries().len();
    assert!(!send(&mut h, FishIntent::Check));
    assert_eq!(h.state.battle.entries().len(), lines);
    h.state.as_mut().health.hp = hp;
    // A fight while a fish is on the line: the catch is lost, the bait kept.
    let _ = hook(&mut h);
    let worms = h.state.crafts.satchel.count(LITTLE_WORM);
    h.state.as_mut().auto_attack = Some(crate::practice::Opponent::Area(1));
    h.advance(1. / 60.).unwrap();
    assert!(!h.state.fishing_session.active());
    assert_eq!(last(&h), "You lost your catch.");
    assert!(!send(&mut h, FishIntent::End(FightEnd::Landed)));
    assert_eq!(h.state.crafts.satchel.count(LITTLE_WORM), worms);
    // And no cast while a fight goes on.
    h.state.as_mut().auto_attack = Some(crate::practice::Opponent::Area(1));
    assert!(!send(&mut h, FishIntent::Cast { water: 1 }));
    assert_eq!(last(&h), "You can't fish at the moment.");
}

#[test]
fn a_landed_fish_goes_to_its_store_spends_bait_and_may_raise_fishing() {
    let mut h = ronfaure();
    h.state.as_mut().fishing.rod = WILLOW;
    h.state.as_mut().fishing.bait = LITTLE_WORM;
    let mut caught = 0;
    let mut items = 0;
    for _ in 0..60 {
        if h.state.fishing.bait == 0 {
            assert!(h.state.as_mut().crafts.satchel.add(LITTLE_WORM, 12));
            h.state.as_mut().fishing.bait = LITTLE_WORM;
        }
        let mut hook = hook(&mut h);
        // The outcome rolled at the bite decides; make this one land.
        hook.outcome = Outcome::Lands;
        h.state.as_mut().fishing_session.hook = Some(hook);
        let worms = h.state.fish_held(LITTLE_WORM);
        let id = hook.catch.id();
        let before = h.state.fish_held(id);
        assert!(send(&mut h, FishIntent::End(FightEnd::Landed)));
        assert!(!h.state.fishing_session.active());
        assert_eq!(h.state.fish_held(id), before + 1, "{id}");
        let lines: Vec<String> = h
            .state
            .battle
            .entries()
            .iter()
            .rev()
            .take(4)
            .map(|e| e.kind.line())
            .collect();
        assert!(
            lines.iter().any(|l| l.starts_with("You caught ")),
            "{lines:?}"
        );
        match hook.catch {
            Catch::Fish { .. } => {
                caught += 1;
                assert_eq!(h.state.fish_held(LITTLE_WORM), worms - 1);
            }
            Catch::Item { .. } => {
                items += 1;
                assert_eq!(h.state.fish_held(LITTLE_WORM), worms);
            }
            Catch::Monster { .. } => unreachable!("the helper lets monsters go"),
        }
    }
    assert!(caught > 0);
    let _ = items;
    assert_eq!(h.state.fishing.caught, 60);
    // Fishing rose (Willow fish are above level 0) and stays within the
    // Amateur cap (10.0).
    let skill = h.state.crafts.skill(Craft::Fishing);
    assert!(skill > 0 && skill <= 100, "{skill}");
    assert!(h
        .state
        .battle
        .entries()
        .iter()
        .any(|e| e.kind.line().starts_with("Your fishing skill rises 0.")));
}

#[test]
fn losses_spend_bait_lures_stay_and_rods_break() {
    let mut h = ronfaure();
    let s = h.state.as_mut();
    assert!(s.crafts.satchel.add(FLY_LURE, 1));
    s.fishing.rod = WILLOW;
    s.fishing.bait = LITTLE_WORM;
    // Giving up a hooked fish spends the bait.
    let hook = hook(&mut h);
    assert!(send(&mut h, FishIntent::End(FightEnd::GaveUp)));
    assert_eq!(last(&h), "You give up and reel in your line.");
    assert_eq!(h.state.fish_held(LITTLE_WORM), 11);
    // Time up: "You lost your catch."
    h.state.as_mut().fishing_session = FishSession {
        phase: FishPhase::Hooked,
        hook: Some(hook),
        ..Default::default()
    };
    assert!(send(&mut h, FishIntent::End(FightEnd::TimeUp)));
    assert_eq!(last(&h), "You lost your catch.");
    assert_eq!(h.state.fish_held(LITTLE_WORM), 10);
    // A lure stays on a loss, goes when the line snaps.
    h.state.as_mut().fishing.bait = FLY_LURE;
    let hooked = |outcome| FishSession {
        phase: FishPhase::Hooked,
        hook: Some(fish::Hook { outcome, ..hook }),
        ..Default::default()
    };
    h.state.as_mut().fishing_session = hooked(Outcome::Lost(fish::Lost::LowSkill));
    assert!(send(&mut h, FishIntent::End(FightEnd::Landed)));
    assert_eq!(last(&h), "You lost your catch due to your lack of skill.");
    assert_eq!(h.state.fish_held(FLY_LURE), 1);
    h.state.as_mut().fishing_session = hooked(Outcome::LineSnaps);
    assert!(send(&mut h, FishIntent::End(FightEnd::Landed)));
    assert_eq!(last(&h), "Your line breaks.");
    assert_eq!(h.state.fish_held(FLY_LURE), 0);
    assert_eq!(h.state.fishing.bait, 0);
    // A rod break leaves the broken rod and no rod equipped.
    h.state.as_mut().fishing.bait = LITTLE_WORM;
    h.state.as_mut().fishing_session = hooked(Outcome::RodBreaks);
    assert!(send(&mut h, FishIntent::End(FightEnd::Landed)));
    assert_eq!(last(&h), "Your rod breaks.");
    let broken = fish::rod(WILLOW).unwrap().broken;
    assert_eq!(h.state.fish_held(WILLOW), 0);
    assert_eq!(h.state.fish_held(broken), 1);
    assert_eq!(h.state.fishing.rod, 0);
    assert_eq!(h.state.fish_held(LITTLE_WORM), 9);
    // An End with no hook is refused.
    assert!(!send(&mut h, FishIntent::End(FightEnd::Landed)));
}

#[test]
fn fishing_rank_tests_take_fish_and_caps_hold() {
    let mut h = ronfaure();
    let s = h.state.as_mut();
    s.crafts = crate::crafting::Record::default().with(Craft::Fishing, 100, 0);
    assert!(s.crafts.satchel.add(WILLOW, 1) && s.crafts.satchel.add(LITTLE_WORM, 12));
    s.fishing.rod = WILLOW;
    s.fishing.bait = LITTLE_WORM;
    // Capped: a landed fish raises nothing.
    let mut hook = hook(&mut h);
    hook.outcome = Outcome::Lands;
    hook.level = 20;
    hook.catch = Catch::Fish { id: 4401, count: 1 };
    h.state.as_mut().fishing_session.hook = Some(hook);
    assert!(send(&mut h, FishIntent::End(FightEnd::Landed)));
    assert_eq!(h.state.crafts.skill(Craft::Fishing), 100);
    let lines: Vec<String> = h
        .state
        .battle
        .entries()
        .iter()
        .map(|e| e.kind.line())
        .collect();
    assert!(lines.contains(&"You caught a Moat Carp!".to_string()));
    // The log says once what raises the cap and who takes it.
    assert!(lines
        .iter()
        .any(|l| l.contains("Take a Moat Carp") && l.contains("Thubu Parohren")));
    // The Recruit test takes the Moat Carp just caught.
    assert_eq!(h.state.crafts.test_ready(Craft::Fishing), Some(4401));
    let bytes = Request {
        sequence: h.next_sequence(),
        command: Command::Craft(CraftIntent::RankTest(Craft::Fishing)),
    }
    .encode()
    .unwrap();
    assert!(h.receive(&bytes).unwrap());
    assert_eq!(h.state.crafts.rank(Craft::Fishing), 1);
    assert_eq!(h.state.crafts.satchel.count(4401), 0);
}

#[test]
fn supplies_sell_where_the_shops_are_and_creel_items_sell() {
    // Southern San d'Oria: Lusiane sells Willow rods and Little Worms.
    let mut h = area(230, glam::Vec3::ZERO);
    let price = fish::shops(230)
        .into_iter()
        .find(|r| r.item == LITTLE_WORM)
        .unwrap()
        .price;
    let gil = h.state.wallet.gil();
    assert!(send(
        &mut h,
        FishIntent::Buy {
            item: LITTLE_WORM,
            count: 12
        }
    ));
    assert_eq!(h.state.fish_held(LITTLE_WORM), 12);
    assert_eq!(h.state.wallet.gil(), gil - 12 * price);
    assert!(send(
        &mut h,
        FishIntent::Buy {
            item: WILLOW,
            count: 1
        }
    ));
    // Not sold here.
    assert!(!send(
        &mut h,
        FishIntent::Buy {
            item: 17384,
            count: 1
        }
    ));
    // West Ronfaure has no shop.
    let mut field = ronfaure();
    assert_eq!(
        field.state.fishing_buy_blocker(LITTLE_WORM, 1),
        Some("Not sold here")
    );
    // A creel item sells for BaseSell.
    assert!(field.state.as_mut().fishing.creel.add(90, 2));
    let gil = field.state.wallet.gil();
    assert!(send(&mut field, FishIntent::Sell { item: 90, count: 2 }));
    assert_eq!(
        field.state.wallet.gil(),
        gil + 2 * fish::item(90).unwrap().sell
    );
    // Crafting items sell from the crafting satchel, not here.
    assert!(!send(
        &mut field,
        FishIntent::Sell {
            item: LITTLE_WORM,
            count: 1
        }
    ));
}

#[test]
fn fishing_rides_the_checkpoint() {
    let mut h = ronfaure();
    let s = h.state.as_mut();
    s.fishing.rod = WILLOW;
    s.fishing.bait = LITTLE_WORM;
    assert!(s.fishing.creel.add(90, 1));
    let checkpoint = h.checkpoint();
    assert_eq!(checkpoint.fishing, h.state.fishing);
    let mut other = ronfaure();
    other.restore(checkpoint).unwrap();
    assert_eq!(other.state.fishing.rod, WILLOW);
    assert_eq!(other.state.fishing.creel.count(90), 1);
    assert!(!other.state.fishing_session.active());
}
