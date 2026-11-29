//! re916: monsters on the line, the attire and the daily limit.
use super::super::*;
use super::*;

fn sky(hour: u8, moon: u8, direction: u8) -> Sky {
    Sky {
        hour,
        month: 6,
        moon,
        direction,
    }
}

fn cast<'a>(mobs: &'a [&'static FishMob], s: Sky) -> Cast<'a> {
    Cast {
        skill: 5,
        rod: rod(17391).unwrap(),
        bait: bait(17396).unwrap(),
        zone: zone(100).unwrap(),
        area: 1,
        sky: s,
        attire: Attire::default(),
        mobs,
    }
}

/// The monsters on the line are LandSandBoat's fishing_mob rows.
#[test]
fn fishing_monsters_are_lsb_rows_and_called_monsters() {
    assert_eq!(all_mobs().count(), 257);
    assert_eq!(zone_mobs(100).count(), 5);
    let land = mob(17_186_819).unwrap();
    assert_eq!(
        (
            land.name.as_str(),
            land.levels,
            land.model,
            land.level,
            land.nm
        ),
        ("Land Crab", (5, 6), 356, 30, false)
    );
    // Every one is a called monster of its zone, never a field spawn.
    let enemies = crate::enemies::builtin().unwrap();
    for m in all_mobs() {
        assert!(zone(m.zone).is_some(), "{}", m.id);
        let s = crate::quest_spawns::spawn(m.id).unwrap();
        assert_eq!(s.caller, crate::quest_spawns::Caller::Fished);
        assert_eq!((s.zone, s.troop), (m.zone, !m.nm));
        assert!(crate::field_spawns::spawn(m.id).is_none());
        assert!(enemies.actor(m.id).is_ok(), "{}", m.id);
    }
    // A notorious monster takes only its bait.
    let nm = all_mobs().find(|m| m.nm && m.bait != 0).unwrap();
    assert!(nm.takes(nm.area.max(1), nm.bait));
    assert!(!nm.takes(nm.area.max(1), 1));
}

#[test]
fn monsters_bite_outside_cities_when_offered() {
    let mobs: Vec<&'static FishMob> = zone_mobs(100).collect();
    let mut rng = Rng(77);
    let (mut monsters, mut other) = (0, 0);
    for k in 0..3000 {
        let s = sky((k % 24) as u8, (k % 101) as u8, 1 + (k % 2) as u8);
        match check(cast(&mobs, s), &mut rng) {
            Some(h) if h.catch.monster().is_some() => {
                let m = mob(h.catch.monster().unwrap()).unwrap();
                assert_eq!(m.zone, 100);
                assert_eq!((h.size, h.level, h.catch.hooked_kind(1)), (1, m.level, 3));
                assert!(h.stamina > 0 && h.time_limit > 0 && h.delay <= 15);
                monsters += 1;
            }
            Some(_) => other += 1,
            None => {}
        }
    }
    assert!(monsters > 150 && other > 300, "{monsters} {other}");
    // Without monsters offered none bites.
    let mut rng = Rng(77);
    for _ in 0..500 {
        if let Some(h) = check(cast(&[], sky(12, 50, 2)), &mut rng) {
            assert!(h.catch.monster().is_none());
        }
    }
}

#[test]
fn attire_adds_fishing_level_gold_arrows_and_a_shorter_wait() {
    let mut a = Attire::default();
    assert_eq!((a.fish_bonus(), a.lucky_bonus()), (0, 0.));
    a.set(Slot::Body, 13808);
    a.set(Slot::Hands, 14071);
    a.set(Slot::Legs, 14292);
    a.set(Slot::Feet, 14172);
    assert!(a.validate().is_ok());
    assert_eq!(a.fish_bonus(), 4);
    assert_eq!(a.lucky_bonus(), 3.);
    // A piece in the wrong slot, or one ring twice, is refused.
    let mut bad = a;
    bad.set(Slot::Head, 13808);
    assert!(bad.validate().is_err());
    let mut rings = Attire::default();
    rings.set(Slot::Ring1, PELICAN_RING);
    rings.set(Slot::Ring2, PELICAN_RING);
    assert!(rings.validate().is_err());
    rings.set(Slot::Ring2, PENGUIN_RING);
    assert!(rings.validate().is_ok() && rings.pelican() && rings.penguin());
    let mut rope = Attire::default();
    rope.set(Slot::Waist, 11768);
    let s = sky(12, 50, 2);
    assert_eq!(hook_wait_in(s, rope), hook_wait(s) - 1);
    assert_eq!(gear(13808).unwrap().info.name, "Fisherman's Tunica");
    assert!(gear(13808).unwrap().craft && !gear(15554).unwrap().craft);
    assert_eq!(item_name(15554), "Pelican Ring");
    // The set raises the gold-arrow chance on the same roll.
    let (r, b) = (rod(17391).unwrap(), bait(17396).unwrap());
    let plain = lucky_timing_in(5, 5, 0, r, b, false, s, Attire::default(), &mut Rng(4));
    let dressed = lucky_timing_in(5, 5, 0, r, b, false, s, a, &mut Rng(4));
    assert!(dressed >= plain + 3, "{plain} {dressed}");
}

#[test]
fn the_daily_limit_counts_catches_and_fatigue_per_jst_day() {
    assert_eq!(jst_day(0), 0);
    assert_eq!(jst_day(15 * 3600 - 1), 0);
    assert_eq!(jst_day(15 * 3600), 1);
    let mut a = Angling::default();
    assert!(a.may_bite(10));
    for _ in 0..199 {
        a.charge(10, 1, 25, 17391);
    }
    assert!(a.may_bite(10));
    a.charge(10, 1, 25, 17391);
    assert!(!a.may_bite(10));
    assert_eq!(a.today(10), (200, 5000));
    // A new day starts afresh; the Ebisu takes 15 % off.
    assert!(a.may_bite(11));
    a.charge(11, 0, 1000, 17011);
    assert_eq!(a.today(11), (0, 850));
    assert_eq!(rod_fatigue(17386, 1000), 950);
    let mut f = Angling::default();
    for _ in 0..20 {
        f.charge(12, 0, 1000, 17391);
    }
    assert!(!f.may_bite(12));
    // The record round-trips and refuses damage.
    a.attire.set(Slot::Body, 13808);
    let b = a.encode();
    assert_eq!(b.len(), ANGLING_SIZE);
    assert_eq!(Angling::decode(&b).unwrap(), a);
    let mut bad = b.clone();
    bad[0] = 2;
    assert!(Angling::decode(&bad).is_err());
    let mut bad = b.clone();
    bad[5] = 0xff;
    assert!(Angling::decode(&bad).is_err());
    assert!(Angling::decode(&b[1..]).is_err());
}

#[test]
fn catch_fatigue_follows_size_level_and_legend() {
    let mut h = Hook {
        catch: Catch::Fish { id: 4401, count: 1 },
        level: 10,
        size: 0,
        legendary: false,
        stamina: 1,
        regen: 128,
        movement: 1,
        attack: 1,
        heal: 1,
        delay: 1,
        time_limit: 1,
        sense: Sense::Good,
        special: 5,
        outcome: Outcome::Lands,
        length: 0,
        weight: 0,
    };
    assert_eq!(catch_fatigue(10, &h), 25);
    h.size = 1;
    assert_eq!(catch_fatigue(10, &h), 50);
    h.level = 27;
    assert_eq!(catch_fatigue(10, &h), 200);
    h.level = 50;
    assert_eq!(failed_fatigue(10, &h), 1000);
    h.legendary = true;
    assert_eq!(catch_fatigue(10, &h), 140);
    h.catch = Catch::Fish { id: 5127, count: 1 };
    assert_eq!(catch_fatigue(10, &h), 780);
}
