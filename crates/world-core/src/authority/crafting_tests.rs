//! re876: synthesis, rank tests and the crafting supplies on a real
//! authority state.
use super::*;
use crate::crafting::{self as craft, Craft};
use crate::inventory::Item;

fn fresh() -> Authority {
    let mut h = Authority::new(
        CollisionWorld::new([
            [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
            [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
        ]),
        Vec2::ZERO,
    )
    .unwrap();
    let s = h.state.as_mut();
    s.career = crate::jobs::Career::start_campaign(
        crate::jobs::Job::Warrior,
        crate::campaign::Campaign::SanDoria,
    )
    .unwrap();
    s.wallet = s.wallet.prepare();
    assert!(s.wallet.credit(50_000));
    h
}

fn send(h: &mut Authority, intent: CraftIntent) -> bool {
    let bytes = Request {
        sequence: h.next_sequence(),
        command: Command::Craft(intent),
    }
    .encode()
    .unwrap();
    assert_eq!(
        Request::decode(&bytes).unwrap().command,
        Command::Craft(intent)
    );
    h.receive(&bytes).unwrap()
}

fn lines(h: &Authority) -> Vec<String> {
    h.state
        .battle
        .entries()
        .iter()
        .map(|e| e.kind.line())
        .collect()
}

#[test]
fn arrowwood_lumber_is_bought_synthesized_and_raises_woodworking() {
    let mut h = fresh();
    assert!(h.state.as_mut().inventory.add(Item::WindCrystal, 12));
    // Arrowwood Log (688) from the supplies, into the satchel.
    let price = craft::item(688).unwrap().buy_price().unwrap();
    let gil = h.state.wallet.gil();
    assert!(send(
        &mut h,
        CraftIntent::Buy {
            item: 688,
            count: 12
        }
    ));
    assert_eq!(h.state.crafts.satchel.count(688), 12);
    assert_eq!(h.state.wallet.gil(), gil - 12 * price);
    // A crafted item is not sold.
    assert_eq!(
        send(
            &mut h,
            CraftIntent::Buy {
                item: 705,
                count: 1
            }
        ),
        craft::item(705).unwrap().guild
    );
    let recipe = craft::find(4098, &[688]).unwrap();
    assert_eq!(recipe.id, 2);
    for _ in 0..12 {
        assert!(send(
            &mut h,
            CraftIntent::Synthesize {
                recipe: 2,
                crystal: Item::WindCrystal as u16
            }
        ));
    }
    // Every synthesis spent its crystal; the logs went into lumber (or
    // were lost to a break).
    assert_eq!(h.state.inventory.count(Item::WindCrystal), 0);
    assert!(h.state.crafts.satchel.count(688) < 12);
    assert!(h.state.crafts.satchel.count(705) > 0);
    let log = lines(&h);
    assert!(
        log.iter().any(|l| l.starts_with("You synthesized")),
        "{log:?}"
    );
    assert!(
        log.iter().any(|l| l.contains("woodworking skill rises")),
        "{log:?}"
    );
    assert!(h.state.crafts.skill(Craft::Woodworking) > 0);
    assert!(h.state.crafts.skill(Craft::Woodworking) <= craft::rank_cap(0));
    // Nothing left: cancelled, nothing spent.
    let before = h.state.crafts;
    assert!(!send(
        &mut h,
        CraftIntent::Synthesize {
            recipe: 2,
            crystal: Item::WindCrystal as u16
        }
    ));
    assert_eq!(
        h.state.crafts.skill(Craft::Woodworking),
        before.skill(Craft::Woodworking)
    );
    assert!(lines(&h)
        .last()
        .unwrap()
        .contains("do not have all of the materials"));
    // The wrong crystal is no recipe.
    assert!(h.state.as_mut().inventory.add(Item::FireCrystal, 1));
    assert!(!send(
        &mut h,
        CraftIntent::Synthesize {
            recipe: 2,
            crystal: Item::FireCrystal as u16
        }
    ));
    assert!(lines(&h).last().unwrap().contains("cannot be synthesized"));
    // Lumber sells back for its BaseSell.
    let lumber = h.state.crafts.satchel.count(705);
    if lumber > 0 {
        let gil = h.state.wallet.gil();
        assert!(send(
            &mut h,
            CraftIntent::Sell {
                item: 705,
                count: 1
            }
        ));
        assert_eq!(h.state.wallet.gil(), gil + craft::item(705).unwrap().sell);
    }
}

#[test]
fn a_recipe_far_above_the_skill_is_cancelled_and_spends_nothing() {
    let mut h = fresh();
    let hard = craft::recipes()
        .iter()
        .find(|r| r.level(Craft::Smithing) >= 40 && r.involved().count() == 1)
        .unwrap();
    let crystal = hard.crystal;
    let s = h.state.as_mut();
    assert!(s.craft_held(crystal) == 0);
    if let Ok(item) = Item::decode(u32::from(crystal)) {
        assert!(s.inventory.add(item, 1));
    }
    for (id, n) in hard.materials() {
        if let Some(item) = Item::decode(u32::from(id))
            .ok()
            .filter(|_| !craft::satchel_item(id))
        {
            assert!(s.inventory.add(item, n));
        } else {
            assert!(s.crafts.satchel.add(id, n));
        }
    }
    assert!(!send(
        &mut h,
        CraftIntent::Synthesize {
            recipe: hard.id,
            crystal
        }
    ));
    assert!(lines(&h)
        .last()
        .unwrap()
        .contains("beyond your current craft skill"));
    assert_eq!(h.state.craft_held(crystal), 1);
}

#[test]
fn rank_tests_take_the_test_item_and_open_the_next_cap() {
    let mut h = fresh();
    h.state.as_mut().crafts = craft::Record::default().with(Craft::Woodworking, 79, 0);
    // Two levels under the cap is not reached yet.
    assert!(!send(&mut h, CraftIntent::RankTest(Craft::Woodworking)));
    h.state.as_mut().crafts = craft::Record::default().with(Craft::Woodworking, 85, 0);
    let test = craft::test_item(Craft::Woodworking, 1).unwrap();
    assert!(h
        .state
        .rank_test_blocker(Craft::Woodworking)
        .unwrap()
        .starts_with("Bring the test item"));
    assert!(h.state.as_mut().crafts.satchel.add(test, 1));
    assert!(send(&mut h, CraftIntent::RankTest(Craft::Woodworking)));
    assert_eq!(h.state.crafts.rank(Craft::Woodworking), 1);
    assert_eq!(h.state.craft_held(test), 0);
    assert!(lines(&h)
        .last()
        .unwrap()
        .contains("Woodworking guild rank is now Recruit"));
    // Renouncing needs Artisan and another higher craft.
    h.state.as_mut().crafts = craft::Record::default()
        .with(Craft::Smithing, 1100, 10)
        .with(Craft::Cooking, 720, 7);
    // re877: with no limit (the default) nothing is renounced.
    assert!(h.state.session_rules.craft_limit() == craft::CraftLimit::None);
    assert!(!send(&mut h, CraftIntent::Renounce(Craft::Cooking)));
    assert_eq!(h.state.crafts.skill(Craft::Cooking), 720);
    h.set_session_rules(
        crate::session_rules::Rules::DEFAULT.with_craft_limit(craft::CraftLimit::Retail),
    );
    assert!(!send(&mut h, CraftIntent::Renounce(Craft::Smithing)));
    assert!(send(&mut h, CraftIntent::Renounce(Craft::Cooking)));
    assert_eq!(h.state.crafts.skill(Craft::Cooking), 700);
}

#[test]
fn crafting_runs_inside_the_mog_house() {
    assert!(mog_house_actions::allowed_inside(Command::Craft(
        CraftIntent::RankTest(Craft::Cooking)
    )));
}

/// re919: a desynthesis takes a Lauan Shield apart with a Lightning
/// Crystal: it breaks often (the shield then may be lost), else gives Lauan
/// Lumber into the satchel; no key item, no other material.
#[test]
fn a_lauan_shield_is_desynthesized_into_lumber() {
    let mut h = fresh();
    h.state.as_mut().crafts = craft::Record::default().with(Craft::Woodworking, 300, 3);
    assert!(h.state.as_mut().inventory.add(Item::LightningCrystal, 12));
    let r = craft::find(4100, &[12289]).unwrap();
    assert!(r.desynth && r.id == 16);
    for _ in 0..12 {
        if h.state.inventory.count(Item::LauanShield) == 0 {
            assert!(h.state.as_mut().inventory.add(Item::LauanShield, 1));
        }
        send(
            &mut h,
            CraftIntent::Synthesize {
                recipe: r.id,
                crystal: Item::LightningCrystal as u16,
            },
        );
    }
    let log = lines(&h);
    let made = log
        .iter()
        .filter(|l| l.starts_with("Desynthesis: you obtain"))
        .count();
    let broke = log
        .iter()
        .filter(|l| l.starts_with("Synthesis failed"))
        .count();
    assert_eq!(made + broke, 12, "{log:?}");
    assert!(made > 0 && broke > 1, "{made} {broke}");
    assert_eq!(h.state.inventory.count(Item::LightningCrystal), 0);
    assert!(h.state.crafts.satchel.count(706) >= made as u16);
    assert!(h.state.inventory.count(Item::LauanShield) <= 1);
}

/// re919: Arrowwood Lumber from three logs and Bundling Twine needs the
/// Lumberjack key item: no recipe without it; the guild sells it at
/// Novice for its guild points in gil (ENGINE); then it synthesizes. The
/// twine (an item re876 did not keep) rides in the extras satchel.
#[test]
fn a_key_item_recipe_needs_its_guild_key_item() {
    let mut h = fresh();
    assert!(h.state.as_mut().inventory.add(Item::WindCrystal, 1));
    assert!(send(
        &mut h,
        CraftIntent::Buy {
            item: 688,
            count: 3
        }
    ));
    assert!(send(
        &mut h,
        CraftIntent::Buy {
            item: 1657,
            count: 1
        }
    ));
    assert_eq!(h.state.crafts.extra.satchel.count(1657), 1);
    assert_eq!(h.state.crafts.satchel.count(1657), 0);
    let r = craft::find(4098, &[688, 688, 688, 1657]).unwrap();
    assert_eq!((r.id, r.key_item), (3, 1986));
    let synth = CraftIntent::Synthesize {
        recipe: 3,
        crystal: Item::WindCrystal as u16,
    };
    assert!(!send(&mut h, synth));
    assert!(lines(&h).last().unwrap().contains("cannot be synthesized"));
    // Lumberjack: Novice first.
    assert!(h
        .state
        .key_item_blocker(1986)
        .unwrap()
        .contains("Woodworking rank Novice"));
    assert!(!send(&mut h, CraftIntent::KeyItem(1986)));
    h.state.as_mut().crafts = h.state.crafts.with(Craft::Woodworking, 20, 3);
    let gil = h.state.wallet.gil();
    assert!(send(&mut h, CraftIntent::KeyItem(1986)));
    assert_eq!(h.state.wallet.gil(), gil - 10_000);
    assert!(h.state.crafts.extra.has_key(1986));
    assert!(lines(&h).last().unwrap().contains("Lumberjack"));
    assert!(!send(&mut h, CraftIntent::KeyItem(1986)), "held");
    // A key item no guild sells cannot be bought.
    assert_eq!(
        h.state.key_item_blocker(2046).as_deref(),
        Some("No guild sells it")
    );
    assert!(send(&mut h, synth));
    let log = lines(&h);
    assert!(
        log.iter()
            .any(|l| l.starts_with("You synthesized") || l.starts_with("Synthesis failed")),
        "{log:?}"
    );
    assert_eq!(h.state.inventory.count(Item::WindCrystal), 0);
}

/// re919: LandSandBoat recipe ids past 65535 are their own (re876 kept 16
/// bits, so recipe 75537 was taken for recipe 10001).
#[test]
fn recipe_ids_past_65535_stay_distinct() {
    assert_eq!(craft::recipe(10001).unwrap().name, "Bronze Ingot");
    assert!(craft::recipe(75537).unwrap().desynth);
    let i = CraftIntent::Synthesize {
        recipe: 75537,
        crystal: 4100,
    };
    assert_eq!(CraftIntent::decode(&i.encode()), Ok(i));
    assert_eq!(i.encode()[5], 1);
}
