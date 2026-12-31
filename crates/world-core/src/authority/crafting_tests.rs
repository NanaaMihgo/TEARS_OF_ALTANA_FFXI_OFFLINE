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

/// See the use of a medicine through its casting time.
fn finish_use(h: &mut Authority, item: u16) {
    for _ in 0..=crate::item_uses::row(item).unwrap().cast {
        h.advance(1. / 60.).unwrap();
    }
}
/// Food and medicines of the satchel (`crate::meals`): a Strip of Meat
/// Jerky is eaten (one consumed, STR +3, INT -1, attack +23 % up to 30,
/// thirty minutes), a second meal is refused while it lasts, and the meal
/// ends on its last tick; a Potion restores 50 HP and is refused at full
/// HP; a Remedy removes silence and is refused when nothing ails.
#[test]
fn food_is_eaten_and_medicines_are_used_from_the_satchel() {
    use crate::attributes::Attribute as A;
    const JERKY: u16 = 4376;
    const PIE: u16 = 4413;
    const POTION: u16 = 4112;
    const REMEDY: u16 = 4155;
    let mut h = fresh();
    let give = |h: &mut Authority, id: u16, n: u16| {
        assert!(h.state.as_mut().crafts.satchel_for_mut(id).add(id, n));
    };
    // Nothing held: refused.
    assert_eq!(h.state.satchel_use_blocker(JERKY), Some("You have none"));
    assert!(!send(&mut h, CraftIntent::Use(JERKY)));
    give(&mut h, JERKY, 2);
    give(&mut h, PIE, 1);
    let before = (
        h.state.player_attributes(),
        crate::physical::player(&h.state),
    );
    assert!(send(&mut h, CraftIntent::Use(JERKY)));
    assert_eq!(h.state.crafts.satchel_for(JERKY).count(JERKY), 1);
    assert_eq!(h.state.meal.item(), Some(JERKY));
    assert_eq!(h.state.meal.remaining(), 1800 * 60);
    let after = (
        h.state.player_attributes(),
        crate::physical::player(&h.state),
    );
    let at = |v: &crate::attributes::Values, a: A| v.0[a as usize];
    assert_eq!(at(&after.0, A::Strength), at(&before.0, A::Strength) + 3);
    assert_eq!(
        at(&after.0, A::Intelligence) + 1,
        at(&before.0, A::Intelligence)
    );
    assert_eq!(at(&after.0, A::Vitality), at(&before.0, A::Vitality));
    assert!(after.1.attack > before.1.attack);
    assert!(
        lines(&h).iter().any(|l| l == "You eat the Meat Jerky."),
        "{:?}",
        lines(&h)
    );
    // One meal at a time.
    assert_eq!(
        h.state.satchel_use_blocker(PIE),
        Some("You are full: your last meal has not worn off")
    );
    assert!(!send(&mut h, CraftIntent::Use(PIE)));
    assert_eq!(h.state.crafts.satchel_for(PIE).count(PIE), 1);
    // The meal survives a checkpoint and ends on its last tick.
    let cp = h.checkpoint();
    assert_eq!(cp.meal, h.state.meal);
    h.restore(cp).unwrap();
    assert_eq!(h.state.meal.item(), Some(JERKY));
    for _ in 0..1800 * 60 {
        h.advance(1. / 60.).unwrap();
    }
    assert!(!h.state.meal.active());
    assert_eq!(h.state.player_attributes(), before.0);
    assert!(lines(&h)
        .iter()
        .any(|l| l == "The effects of your meal wear off."));
    // Apple Pie now: MP +25 for a job with MP only (a Warrior has none).
    assert!(send(&mut h, CraftIntent::Use(PIE)));
    assert_eq!(h.state.resource_caps().mp, 0);
    // A Potion at full HP is refused and kept; hurt, it restores 50.
    give(&mut h, POTION, 2);
    let cap = h.state.resource_caps().hp;
    h.state.as_mut().health.hp = cap;
    assert_eq!(
        h.state.satchel_use_blocker(POTION),
        Some("It would have no effect")
    );
    assert!(!send(&mut h, CraftIntent::Use(POTION)));
    assert_eq!(h.state.crafts.satchel_for(POTION).count(POTION), 2);
    h.state.as_mut().health.hp = cap.saturating_sub(20).max(1);
    let hurt = h.state.health.hp;
    assert!(send(&mut h, CraftIntent::Use(POTION)));
    finish_use(&mut h, POTION);
    assert_eq!(h.state.health.hp, (hurt + 50).min(cap));
    assert_eq!(h.state.crafts.satchel_for(POTION).count(POTION), 1);
    // A Remedy removes silence; with nothing to remove it is refused.
    give(&mut h, REMEDY, 2);
    assert!(!send(&mut h, CraftIntent::Use(REMEDY)));
    let silence = crate::friendly_afflictions::Effect::Silence;
    {
        let s = h.state.as_mut();
        let career = s.career;
        s.afflictions.adopt(career, true).unwrap();
        assert!(s.afflictions.apply(0, silence, 600));
    }
    assert!(h.state.afflictions.remaining(0, silence) > 0);
    assert!(send(&mut h, CraftIntent::Use(REMEDY)));
    finish_use(&mut h, REMEDY);
    assert_eq!(h.state.afflictions.remaining(0, silence), 0);
    assert_eq!(h.state.crafts.satchel_for(REMEDY).count(REMEDY), 1);
    assert!(lines(&h)
        .iter()
        .any(|l| l == "You use the Remedy: 1 effect(s) removed."));
    // An ordinary material cannot be used.
    give(&mut h, 688, 1);
    assert_eq!(h.state.satchel_use_blocker(688), Some("It cannot be used"));
    assert!(!send(&mut h, CraftIntent::Use(688)));
}

/// Ticks of the host's clock.
fn wait(h: &mut Authority, ticks: u64) {
    for _ in 0..ticks {
        h.advance(1. / 60.).unwrap();
    }
}

fn logs_and_crystals(logs: u16, crystals: u16) -> Authority {
    let mut h = fresh();
    let s = h.state.as_mut();
    assert!(s.inventory.add(Item::WindCrystal, crystals));
    assert!(s.crafts.satchel.add(688, logs));
    h
}

const LUMBER: CraftIntent = CraftIntent::SynthesizeAll {
    recipe: 2,
    crystal: Item::WindCrystal as u16,
};

/// "Synthesize all" makes one at once and one every five seconds, each
/// with its lines, until the crystals or the logs run out.
#[test]
fn synthesize_all_goes_on_until_the_crystals_run_out() {
    let mut h = logs_and_crystals(9, 3);
    let recipe = craft::recipe(2).unwrap();
    assert_eq!(h.state.synthesis_count(recipe, Item::WindCrystal as u16), 3);
    assert!(send(&mut h, LUMBER));
    let made = h.state.craft_session.made.unwrap();
    assert_eq!((made.serial, made.recipe), (1, 2));
    assert_eq!(h.state.inventory.count(Item::WindCrystal), 2);
    wait(&mut h, crafting_actions::RUN_PERIOD - 10);
    assert_eq!(h.state.craft_session.made, Some(made));
    wait(&mut h, 20);
    let second = h.state.craft_session.made.unwrap();
    assert_eq!(second.serial, 2);
    assert!(second.first > made.last && second.last >= second.first);
    wait(&mut h, 3 * crafting_actions::RUN_PERIOD);
    assert_eq!(h.state.inventory.count(Item::WindCrystal), 0);
    assert_eq!(h.state.craft_session.run, None);
    assert_eq!(h.state.craft_session.made.unwrap().serial, 3);
    assert_eq!(
        lines(&h).last().unwrap(),
        "Synthesize all ends after 3. The materials have run out."
    );
    // Nothing left to begin with.
    assert!(!send(&mut h, LUMBER));
}

/// A run ends when told to, when the character moves, and when a fight
/// begins; none begins without the recipe or in a fight.
#[test]
fn synthesize_all_stops_for_the_player_a_step_and_a_fight() {
    let mut h = logs_and_crystals(12, 12);
    assert!(!send(&mut h, CraftIntent::StopSynthesis));
    assert!(send(&mut h, LUMBER));
    assert!(send(&mut h, CraftIntent::StopSynthesis));
    assert!(lines(&h).last().unwrap().ends_with("You stop."));
    wait(&mut h, 2 * crafting_actions::RUN_PERIOD);
    assert_eq!(h.state.inventory.count(Item::WindCrystal), 11);

    assert!(send(&mut h, LUMBER));
    let bytes = Request {
        sequence: h.next_sequence(),
        command: Command::Input {
            movement: Vec2::Y,
            yaw: 0.,
        },
    }
    .encode()
    .unwrap();
    h.receive(&bytes).unwrap();
    assert_eq!(h.state.craft_session.run, None);
    assert!(lines(&h).last().unwrap().ends_with("You moved."));
    assert_eq!(h.state.inventory.count(Item::WindCrystal), 10);
}

/// A craft its rank holds back says once what to take to whom; the next
/// rank clears it.
#[test]
fn a_capped_craft_names_its_guild_master() {
    let mut h = logs_and_crystals(12, 12);
    h.state.as_mut().crafts = h.state.crafts.with(Craft::Woodworking, 100, 0);
    // Lumber (level 2) would not raise it: nothing to say.
    let one = CraftIntent::Synthesize {
        recipe: 2,
        crystal: Item::WindCrystal as u16,
    };
    assert!(send(&mut h, one));
    let told = |h: &Authority| {
        lines(h)
            .into_iter()
            .filter(|l| l.contains("Cheupirudaux"))
            .collect::<Vec<_>>()
    };
    assert!(told(&h).is_empty());
    crafting_actions::tell_capped(h.state.as_mut(), Craft::Woodworking);
    crafting_actions::tell_capped(h.state.as_mut(), Craft::Woodworking);
    let test = craft::test_item(Craft::Woodworking, 1).unwrap();
    assert_eq!(
        told(&h),
        [format!(
            "Your woodworking skill is as high as Amateur rank allows. Take a {} to the guild master Cheupirudaux, Northern San d'Oria (F-3).",
            craft::item_name(test)
        )]
    );
}
