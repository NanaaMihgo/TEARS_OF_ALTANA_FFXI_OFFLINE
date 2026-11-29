//! re878: the fishing tables, formulas, fight and record.
use super::*;

fn sky(hour: u8, moon: u8, direction: u8) -> Sky {
    Sky {
        hour,
        month: 6,
        moon,
        direction,
    }
}

fn ronfaure() -> &'static ZoneInfo {
    zone(100).expect("West Ronfaure fishes")
}

#[test]
fn tables_hold_lsb_fish_rods_bait_areas_and_shops() {
    assert_eq!(all_fish().count(), 137);
    assert_eq!(rods().count(), 20);
    assert_eq!(baits().count(), 39);
    // The Carbon Fishing Rod is the engine catalog's (the bag).
    let carbon = rod(17384).unwrap();
    assert_eq!(carbon.info.name, "Carbon Fishing Rod");
    assert_eq!(carbon.info.store, Store::Bag);
    assert_eq!((carbon.max_rank, carbon.time, carbon.broken), (13, 43, 490));
    // A Moat Carp is a crafting item (Cooking takes it; the Fishing
    // Recruit test item).
    let carp = fish(4401).unwrap();
    assert_eq!(carp.info.store, Store::Craft);
    assert_eq!(
        crate::crafting::test_item(crate::crafting::Craft::Fishing, 1),
        Some(4401)
    );
    assert!(crate::crafting::satchel_item(4401));
    // Every fish's item has a store; creel items are no crafting items.
    for f in all_fish() {
        match f.info.store {
            Store::Craft => assert!(crate::crafting::satchel_item(f.id), "{}", f.info.name),
            Store::Bag => assert!(crate::inventory::Item::decode(u32::from(f.id)).is_ok()),
            Store::Creel => {
                assert!(crate::crafting::item(f.id).is_none());
                assert!(crate::inventory::Item::decode(u32::from(f.id)).is_err());
            }
        }
    }
    // re920: no synthesis, desynthesis or key-item recipe takes or makes a
    // creel fish (re919 left those recipes out: crafting holds no creel).
    let creel: std::collections::HashSet<u16> = all_fish()
        .filter(|f| f.info.store == Store::Creel)
        .map(|f| f.id)
        .collect();
    for r in crate::crafting::recipes()
        .iter()
        .chain(crate::crafting::desynth_recipes())
        .chain(crate::crafting::key_recipes())
    {
        let items = r.ingredients.iter().chain(r.results.iter().map(|(i, _)| i));
        for id in items.filter(|i| **i != 0) {
            assert!(!creel.contains(id), "{}: {id}", r.name);
        }
    }
    // Each fishing rank test fish up to Veteran is a fish the engine
    // knows (the Expert test's Tiger Shark has no fishing_fish row).
    for rank in 1..=9 {
        let id = crate::crafting::test_item(crate::crafting::Craft::Fishing, rank).unwrap();
        assert!(
            fish(id).is_some() || item(id).is_some(),
            "test {rank}: {id}"
        );
    }
    // Shops: Port Windurst's fishing guild, Selbina's, Mhaura's shop and
    // Southern San d'Oria's Lusiane.
    for z in [240u16, 248, 249, 230, 234, 50] {
        assert!(!shops(z).is_empty(), "zone {z}");
    }
    let willow = shops(240)
        .into_iter()
        .find(|s| s.item == 17391)
        .expect("Babubu sells Willow Fishing Rods");
    assert!(willow.guild && willow.hours.is_some());
    assert!(shops(100).is_empty());
}

#[test]
fn zone_pools_follow_the_areas_and_catch_lists() {
    // Whole-zone areas take any position; West Ronfaure fishes group 17.
    let a = area_at(100, [0., 0., 0.]).expect("Knightwell");
    assert!(a.whole_zone());
    assert_eq!(a.name, "Knightwell");
    assert!(!catches(100, a.id).is_empty());
    assert!(area_at(9999, [0., 0., 0.]).is_none());
    // A zone without a catch list (Southern San d'Oria) has no area.
    assert!(area_at(230, [0., 0., 0.]).is_none());
    // Carpenters' Landing: South Landing is a cylinder about its centre.
    let south = [172.25, -2., -475.286];
    let in_south = area_at(2, south).unwrap();
    assert_eq!(in_south.name, "South Landing");
    assert!(area_at(2, [172.25, -2. + 40., -475.286]).is_none_or(|a| a.id != 1));
    assert!(area_at(2, [2000., -2., 2000.]).is_none());
    // Bibiki Bay's South Beach is a polygon.
    let poly = areas(4).iter().find(|a| a.id == 1).unwrap();
    assert!(matches!(poly.bound, Bound::Polygon { .. }));
    assert!(poly.holds([-350., 0., -920.]));
    assert!(!poly.holds([-350., 0., -700.]));
    assert!(!poly.holds([-350., 30., -920.]));
    // Engine heights are -y.
    assert_eq!(server_frame(glam::Vec3::new(1., 2., 3.)), [1., -2., 3.]);
}

#[test]
fn moon_phase_and_hook_wait_follow_the_calendar() {
    // The 84-day cycle from the engine's epoch.
    let day = crate::clock::TICKS_PER_MINUTE * 1440;
    let at = |d: u64| Sky::from_clock(crate::clock::WorldClock::decode(d * day).unwrap());
    let mut seen = std::collections::BTreeSet::new();
    for d in 0..84 {
        seen.insert(at(d).phase());
        assert_eq!(
            (at(d).moon, at(d).direction),
            (at(d + 84).moon, at(d + 84).direction)
        );
    }
    assert_eq!(seen.len(), 8, "every phase over a cycle");
    // Day 16: (16 + 26) % 84 = 42 -> new moon (phase 0 %).
    assert_eq!((at(16).moon, at(16).phase()), (0, 0));
    // Day 58: 0 -> full.
    assert_eq!((at(58).moon, at(58).phase()), (100, 4));
    assert_eq!(hook_wait(sky(12, 100, 1)), 9);
    assert_eq!(hook_wait(sky(5, 100, 1)), 8);
    assert_eq!(hook_wait(sky(12, 50, 2)), 13);
    assert_eq!(hook_wait(sky(17, 50, 2)), 12);
}

#[test]
fn hook_chance_takes_bait_power_level_rod_size_and_rarity() {
    let willow = rod(17391).unwrap();
    let little = bait(17396).unwrap();
    let lugworm = bait(17395).unwrap();
    let carp = fish(4401).unwrap();
    let s = sky(12, 50, 2);
    // Little Worm has power 2 on Moat Carp, Lugworm none.
    assert_eq!(affinity(17396, 4401), 2);
    assert_eq!(affinity(17395, 4401), 0);
    let with = hook_chance(1, carp, little, willow, s);
    let without = hook_chance(1, carp, lugworm, willow, s);
    assert!(with > without, "{with} {without}");
    // A higher level fish under the angler loses chance, never under 20.
    for f in all_fish() {
        for r in rods() {
            for b in [little, lugworm] {
                for skill in [0u8, 30, 60, 110] {
                    let c = hook_chance(skill, f, b, r, s);
                    assert!((20..=120).contains(&c));
                }
            }
        }
    }
    // Moon / hour / month modifiers stay within 0.25 .. 1.25.
    for f in all_fish() {
        for h in 0..24 {
            for m in [0u8, 30, 100] {
                let s = sky(h, m, 1);
                for v in [
                    hour_modifier(f, s),
                    moon_modifier(f, s),
                    month_modifier(f, s),
                ] {
                    assert!((0.25..=1.25).contains(&v), "{v}");
                }
            }
        }
    }
}

#[test]
fn fight_numbers_follow_lsb_formulas() {
    let willow = rod(17391).unwrap();
    let carbon = rod(17384).unwrap();
    // CalculateAttack: difficulty x attack% x 20; heal from it.
    assert_eq!(attack(false, 10, willow), 300);
    assert_eq!(attack(false, 10, carbon), 200);
    assert_eq!(heal(false, 10, willow), 70);
    // Stamina: 95-104 x ((skill + 36) / 2).
    let mut rng = Rng(7);
    for _ in 0..200 {
        let s = stamina(10, 1, &mut rng);
        assert!((95 * 23..=104 * 23).contains(&s), "{s}");
    }
    // Regen: a fish well under the angler drains, well over restores.
    assert!(regen(60, willow, false, 0, 10, false) < 128);
    assert!(regen(10, willow, false, 0, 60, false) > 128);
    assert_eq!(regen(10, willow, false, 0, 10, false), 128);
    // Time limit: the rod's, -10 for a size it is penalised on.
    assert_eq!(time_limit(false, 0, 0, willow), 30);
    let hume = rod(17014).unwrap();
    assert_eq!(time_limit(false, 0, 1, hume), 20);
    assert_eq!(arrow_delay(13, 0, willow, 1), 15);
    assert_eq!(movement(2, 0, willow, 1), 3);
}

#[test]
fn lose_snap_and_break_chances_follow_size_rank_and_skill() {
    let willow = rod(17391).unwrap(); // small, max rank 5
    let composite = rod(17381).unwrap(); // large
                                         // A fish 20 levels over: lack of skill (0.8 per level over +7).
    assert_eq!(
        lose_chance(false, 10, 30, 0, 1, willow),
        Some((Lost::LowSkill, 10))
    );
    assert_eq!(
        lose_chance(false, 10, 60, 0, 1, willow),
        Some((Lost::LowSkill, 100))
    );
    assert_eq!(lose_chance(true, 10, 60, 0, 1, willow), None);
    // Too small for a large rod.
    assert_eq!(
        lose_chance(false, 50, 20, 0, 1, composite),
        Some((Lost::TooSmall, 36))
    );
    // Too big: large fish over the rod's rank on a small rod.
    assert!(matches!(
        lose_chance(false, 10, 10, 1, 9, willow),
        Some((Lost::TooBig, _))
    ));
    assert_eq!(lose_chance(false, 10, 10, 0, 1, willow), None);
    // Snap: ranking over the durability, 19 a step, at most 55.
    assert_eq!(snap_chance(0, false, 5, willow), 0);
    assert_eq!(snap_chance(0, false, 6, willow), 19);
    assert_eq!(snap_chance(1, false, 9, willow), 55);
    // Break: breakable rods only, 10 a step, at most 20.
    assert_eq!(break_chance(0, false, 6, willow), 10);
    assert_eq!(break_chance(1, false, 9, willow), 20);
    let ebisu = rod(17011).unwrap();
    assert_eq!(break_chance(1, true, 30, ebisu), 0);
}

fn cast<'a>(skill: u8, rod_id: u16, bait_id: u16, s: Sky) -> Cast<'a> {
    Cast {
        skill,
        rod: rod(rod_id).unwrap(),
        bait: bait(bait_id).unwrap(),
        zone: ronfaure(),
        area: 1,
        sky: s,
        attire: Attire::default(),
        mobs: &[],
    }
}

#[test]
fn checks_hook_the_area_pool_the_bait_attracts() {
    let pool: Vec<u16> = catches(100, 1).iter().map(|(f, _)| *f).collect();
    let mut rng = Rng(0x1234);
    let (mut hooked, mut items, mut nothing) = (0, 0, 0);
    for k in 0..3000 {
        let s = sky((k % 24) as u8, (k % 101) as u8, 1 + (k % 2) as u8);
        match check(cast(5, 17391, 17396, s), &mut rng) {
            Some(h) => {
                assert!(pool.contains(&h.catch.id()), "{:?}", h.catch);
                let f = fish(h.catch.id()).unwrap();
                match h.catch {
                    Catch::Fish { count, .. } => {
                        assert!(!f.item);
                        assert!(affinity(17396, f.id) > 0);
                        assert_eq!(count, 1);
                        hooked += 1;
                    }
                    Catch::Item { .. } => {
                        assert!(f.item);
                        items += 1;
                    }
                    Catch::Monster { .. } => unreachable!("no monster offered"),
                }
                assert!(h.stamina > 0 && h.time_limit > 0 && h.special >= 5);
                assert!(h.delay <= 15 && h.movement <= 15);
                if h.size == 0 {
                    assert_eq!((h.length, h.weight), (0, 0));
                }
            }
            None => nothing += 1,
        }
    }
    assert!(
        hooked > 300 && items > 50 && nothing > 300,
        "{hooked} {items} {nothing}"
    );
    // A city zone (Port Windurst) weighs more misses and items.
    let pw = zone(240).unwrap();
    assert!(pw.city);
    // With bait no fish of the pool takes, only items or nothing bite.
    let mut rng = Rng(9);
    for _ in 0..500 {
        let c = Cast {
            bait: bait(17405).unwrap(),
            ..cast(5, 17391, 17396, sky(12, 50, 2))
        };
        if let Some(h) = check(c, &mut rng) {
            assert!(matches!(h.catch, Catch::Item { .. }), "{:?}", h.catch);
        }
    }
}

#[test]
fn skill_ups_need_a_higher_fish_and_stop_at_the_rank_cap() {
    let mut rng = Rng(3);
    // A fish at or under the level never raises it, nor one 51 over.
    for _ in 0..500 {
        assert_eq!(skill_up(100, 200, 10, false, 17391, 100, &mut rng), 0);
        assert_eq!(skill_up(100, 200, 61, false, 17391, 100, &mut rng), 0);
    }
    // At the cap nothing rises; near it, only to it.
    for _ in 0..500 {
        assert_eq!(skill_up(100, 100, 21, false, 17391, 100, &mut rng), 0);
        assert!(skill_up(99, 100, 21, false, 17391, 300, &mut rng) <= 1);
    }
    // The chance peaks near 11 levels over and grows with the rate.
    let rate = |gap: u8, percent: u16| {
        let mut rng = Rng(11);
        (0..4000)
            .filter(|_| skill_up(200, 1100, 20 + gap, false, 17391, percent, &mut rng) > 0)
            .count()
    };
    assert!(
        rate(11, 100) > rate(40, 100),
        "{} {}",
        rate(11, 100),
        rate(40, 100)
    );
    assert!(rate(11, 300) > rate(11, 100));
    assert_eq!(rate(11, 0), 0);
    // A rise is 0.1-0.3.
    let mut rng = Rng(5);
    for _ in 0..4000 {
        let n = skill_up(0, 1100, 30, false, 17391, 300, &mut rng);
        assert!(n <= 3);
    }
    // Fishing reaches 110.0 with the rank tests as caps.
    let mut c = crate::crafting::Record::default();
    let mut rng = Rng(21);
    for rank in 0..=crate::crafting::LAST_RANK {
        let cap = crate::crafting::rank_cap(rank);
        while c.skill(crate::crafting::Craft::Fishing) < cap {
            let skill = c.skill(crate::crafting::Craft::Fishing);
            let level = (skill / 10) as u8;
            let n = skill_up(skill, cap, level + 11, false, 17384, 100, &mut rng);
            c.raise_fishing(n);
        }
        assert_eq!(c.skill(crate::crafting::Craft::Fishing), cap);
        if rank < crate::crafting::LAST_RANK {
            assert!(c.test_ready(crate::crafting::Craft::Fishing).is_some());
            c.advance(crate::crafting::Craft::Fishing).unwrap();
        }
    }
    assert_eq!(c.skill(crate::crafting::Craft::Fishing), 1100);
    assert!(c.raise_fishing(1).is_empty());
}

fn hook(stamina: u16, regen: u8, special: u16) -> Hook {
    Hook {
        catch: Catch::Fish { id: 4401, count: 1 },
        level: 11,
        size: 0,
        legendary: false,
        stamina,
        regen,
        movement: 5,
        attack: 300,
        heal: 60,
        delay: 10,
        time_limit: 30,
        sense: Sense::Good,
        special,
        outcome: Outcome::Lands,
        length: 0,
        weight: 0,
    }
}

#[test]
fn fights_land_on_matching_arrows_and_time_out_otherwise() {
    // Answering every arrow lands the fish before the time limit.
    let mut f = Fight::new(hook(2000, 128, 0), 1);
    let mut end = None;
    for _ in 0..30 * TICKS_PER_SECOND {
        let input = f.arrow.map(|(d, _)| d);
        if let Some(e) = f.tick(input) {
            end = Some(e);
            break;
        }
    }
    assert_eq!(end, Some(FightEnd::Landed));
    assert!(f.hits >= 7 && f.misses == 0, "{} {}", f.hits, f.misses);
    // Never answering times out; the stamina returns to full.
    let mut f = Fight::new(hook(2000, 128, 0), 1);
    let mut end = None;
    let mut warned = false;
    for _ in 0..31 * TICKS_PER_SECOND {
        warned |= f.take_warning();
        if let Some(e) = f.tick(None) {
            end = Some(e);
            break;
        }
    }
    assert_eq!(end, Some(FightEnd::TimeUp));
    assert!(warned && f.misses > 0);
    assert_eq!(f.stamina, f.max);
    // Wrong answers heal the fish.
    let mut f = Fight::new(hook(2000, 128, 0), 1);
    while f.arrow.is_none() {
        f.tick(None);
    }
    f.stamina = 1000.;
    let wrong = match f.arrow.unwrap().0 {
        Dir::Left => Dir::Right,
        Dir::Right => Dir::Left,
    };
    f.tick(Some(wrong));
    assert_eq!(f.stamina, 1060.);
    // Gold arrows (special 100 %) take twice the attack.
    let mut f = Fight::new(hook(2000, 128, 100), 1);
    while f.arrow.is_none() {
        f.tick(None);
    }
    assert!(f.arrow.unwrap().1);
    let d = f.arrow.unwrap().0;
    f.tick(Some(d));
    assert_eq!(f.stamina, 1400.);
    // A low regen drains the fish on its own.
    let mut f = Fight::new(hook(2000, 28, 0), 1);
    for _ in 0..TICKS_PER_SECOND {
        f.tick(None);
    }
    assert!(f.stamina < 1801. && f.stamina > 1799., "{}", f.stamina);
}

#[test]
fn records_round_trip_and_refuse_damage() {
    assert!(Record::default().is_default());
    let mut r = Record {
        rod: 17391,
        bait: 17396,
        rng: Rng(99),
        caught: 12,
        creel: Creel::default(),
    };
    assert!(r.creel.add(90, 3)); // Rusty Bucket
    assert!(!r.creel.add(4401, 1)); // a crafting item
    assert!(!r.creel.add(17384, 1)); // a catalog item
    let b = r.encode();
    assert_eq!(b.len(), FIXED_SIZE + 4);
    assert_eq!(Record::decode(&b), Ok((r, b.len())));
    let mut bad = b.clone();
    bad[0] = 2;
    assert!(Record::decode(&bad).is_err());
    let mut bad = b.clone();
    bad[1] = 1; // an unknown rod
    assert!(Record::decode(&bad).is_err());
    let mut bad = b.clone();
    bad[FIXED_SIZE] = 0x91; // 401: no creel item
    assert!(Record::decode(&bad).is_err());
    assert!(Record::decode(&b[..b.len() - 1]).is_err());
    // The creel's stack and removal.
    assert!(r.creel.remove(90, 3));
    assert!(r.creel.is_empty());
    assert!(!r.creel.remove(90, 1));
    assert!(r.creel.add(90, CREEL_STACK));
    assert!(!r.creel.add(90, 1));
}

#[test]
fn events_name_the_catch_and_point_at_the_owned_lines() {
    assert_eq!(
        Event::Caught {
            item: 4401,
            count: 1
        }
        .line(),
        "You caught a Moat Carp!"
    );
    assert_eq!(Event::Hooked(0).line(), "Something caught the hook!");
    assert_eq!(Event::Hooked(0).dialog(), Some(0x08));
    assert_eq!(Event::Caught { item: 1, count: 1 }.dialog(), Some(0x27));
    assert_eq!(Event::Lost(Lost::LowSkill).dialog(), Some(0x14));
    assert_eq!(Event::Gear { rod: 0, bait: 0 }.dialog(), None);
    assert_eq!(Event::Sense(Sense::Keen(4401)).item(), Some(4401));
}

#[test]
fn every_rod_has_its_model() {
    // re882: LandSandBoat item_equipment.MId for each rod row.
    for r in rods() {
        assert!(rod_model(r.id).is_some(), "rod {} has no model", r.id);
    }
    assert_eq!(rod_model(17384), Some(4)); // Carbon Fishing Rod
    assert_eq!(rod_model(17387), Some(6)); // Tarutaru Fishing Rod
    assert_eq!(rod_model(17013), Some(12)); // Goldfish Basket
    assert_eq!(rod_model(1), None);
    assert_eq!(rod_models(), (0..16).collect::<Vec<u16>>());
}
