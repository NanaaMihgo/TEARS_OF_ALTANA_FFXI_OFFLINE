//! Actual combat consumers of Samurai's earned toolkit and saved RNG stream.
use super::samurai_weapon_skill_tests::{fixture, ready, send, step, train};
use super::*;
use crate::{
    battle::{Kind, Source},
    inventory::Item,
    melee_skills::Skill,
    practice::Opponent,
    samurai::Ability,
    samurai_rewards::Merit,
    weapon_skills::Id,
};
const TARGET: u32 = physical_authority_tests::ENEMY;
fn allocate(h: &mut Authority, row: Merit, ranks: u8) {
    assert_eq!(
        h.state
            .merits
            .earn(u32::from(ranks) * crate::merits::POINTS_PER_EXCESS),
        u32::from(ranks)
    );
    for _ in 0..ranks {
        assert!(h
            .state
            .samurai_rewards
            .spend(h.state.career, &mut h.state.merits, row)
            .unwrap());
    }
}
fn select(h: &mut Authority, target: u32) {
    if h.state.selected_target != Some(target) {
        assert!(send(h, Command::SelectTarget(Some(target))));
    }
}
fn wake(h: &mut Authority, target: u32) {
    // Remove the fixture's artificial Sleep before observing genuine incoming
    // combat. No HP, defense, hit, job, TP or cooldown is fabricated.
    h.state.battle_group.controls.hurt(target, true, true);
    h.state.battle = Default::default();
}
fn eye(h: &Authority) -> Option<(Opponent, bool, bool)> {
    h.state.battle.entries().iter().find_map(|e| match e.kind {
        Kind::ThirdEye {
            opponent,
            counter,
            retained,
        } => Some((opponent, counter, retained)),
        _ => None,
    })
}
fn first_incoming(h: &mut Authority) -> u16 {
    h.state.battle = Default::default();
    for _ in 0..900 {
        step(h, 1);
        if let Some(amount) = h.state.battle.entries().iter().find_map(|e| match e.kind {
            Kind::Hit {
                outgoing: false,
                amount,
                source: Source::Strike,
                ..
            } => Some(amount),
            _ => None,
        }) {
            return amount;
        }
    }
    panic!("real engaged enemy did not produce its first melee impact");
}
fn strike(h: &mut Authority) -> (bool, Option<u16>) {
    h.state.battle = Default::default();
    assert!(send(h, Command::Attack));
    for _ in 0..90 {
        step(h, 1);
        let ordinary = h.state.battle.entries().iter().find_map(|e| match e.kind {
            Kind::Hit {
                outgoing: true,
                source: Source::Strike,
                amount,
                ..
            } => Some(amount),
            _ => None,
        });
        if ordinary.is_some() && h.state.practice.is_some_and(|r| r.player_swing.is_none()) {
            let follow = h.state.battle.entries().iter().find_map(|e| match e.kind {
                Kind::Zanshin { amount, .. } => Some(amount),
                _ => None,
            });
            return (ordinary == Some(0), follow);
        }
    }
    panic!("ordinary paid swing did not reach its actual impact");
}
fn ws_damage(h: &mut Authority, id: Id) -> u16 {
    h.state.battle = Default::default();
    select(h, TARGET);
    assert!(send(h, Command::UseWeaponSkill(id)));
    h.state
        .battle
        .entries()
        .iter()
        .filter_map(|e| match e.kind {
            Kind::Hit {
                outgoing: true,
                source: Source::WeaponSkill(s),
                amount,
                ..
            } if s == id => Some(amount),
            _ => None,
        })
        .sum()
}
#[test]
fn samurai_third_eye_anticipates_actual_primary_melee_once_and_continues_exactly() {
    let mut h = fixture();
    ready(&mut h);
    wake(&mut h, TARGET);
    assert!(send(&mut h, Command::UseSamuraiAbility(Ability::ThirdEye)));
    let hp = h.state.health.hp;
    let paid = h.checkpoint();
    let mut resumed = fixture();
    resumed.restore(paid.clone()).unwrap();
    for _ in 0..900 {
        step(&mut h, 1);
        step(&mut resumed, 1);
        assert_eq!(h.state.health, resumed.state.health);
        assert_eq!(h.state.samurai, resumed.state.samurai);
        if let Some((opponent, counter, retained)) = eye(&h) {
            assert_eq!(opponent, Opponent::Area(TARGET));
            assert!(
                !counter && !retained,
                "unassisted Third Eye is consumed once"
            );
            assert_eq!(
                h.state.health.hp, hp,
                "a resolved incoming melee hit was anticipated"
            );
            assert!(!h.state.samurai.active(Ability::ThirdEye));
            assert!(h.state.samurai.recast(Ability::ThirdEye) > 0);
            return;
        }
    }
    panic!("actual primary melee never exercised Third Eye");
}
#[test]
fn samurai_seigan_can_retain_third_eye_and_resolve_an_actual_separate_counter_hit() {
    let mut h = fixture();
    ready(&mut h);
    wake(&mut h, TARGET);
    assert!(send(&mut h, Command::UseSamuraiAbility(Ability::Seigan)));
    assert!(send(&mut h, Command::UseSamuraiAbility(Ability::ThirdEye)));
    let mut base = h.checkpoint();
    for _ in 0..512 {
        h.restore(base.clone()).unwrap();
        h.state.battle = Default::default();
        let hp = h.state.health.hp;
        let enemy_hp = h.state.practice.unwrap().enemy_hp;
        for _ in 0..900 {
            step(&mut h, 1);
            if eye(&h).is_some() {
                break;
            }
        }
        if let Some((_, true, true)) = eye(&h) {
            if h.state.practice.unwrap().enemy_hp < enemy_hp {
                assert_eq!(h.state.health.hp, hp);
                assert!(h.state.samurai.active(Ability::ThirdEye));
                assert!(h.state.samurai.active(Ability::Seigan));
                assert!(
                    h.state.battle.entries().iter().any(|e| matches!(e.kind,
                    Kind::Hit{outgoing:true,source:Source::Strike,amount,..} if amount>0)),
                    "counter uses actual physical hit/defense resolution"
                );
                return;
            }
        }
        base.tactical.skills.roll(100);
    }
    panic!("saved real incoming/counter stream never produced retention and a landed counter");
}
#[test]
fn samurai_zanshin_is_a_single_actual_miss_followup_and_ikishoten_adds_only_real_hit_tp() {
    let mut h = fixture();
    ready(&mut h);
    let mut base = h.checkpoint();
    base.tactical.clear();
    for _ in 0..1024 {
        h.restore(base.clone()).unwrap();
        select(&mut h, TARGET);
        let (miss, follow) = strike(&mut h);
        if miss && follow.is_some_and(|n| n > 0) {
            let raw_tp = h.state.tactical.amount();
            let damage = follow.unwrap();
            let count = h
                .state
                .battle
                .entries()
                .iter()
                .filter(|e| matches!(e.kind, Kind::Zanshin { .. }))
                .count();
            assert_eq!(count, 1, "followups cannot recursively proc Zanshin");
            let delay = h.state.strike_delay();
            let normal = crate::melee_skills::tp_for_delay(delay);
            assert_eq!(
                raw_tp,
                normal + normal * 25 / 100,
                "miss grants no TP; only the real followup pays Store TP"
            );
            let mut earned = fixture();
            earned.restore(base.clone()).unwrap();
            select(&mut earned, TARGET);
            allocate(&mut earned, Merit::Ikishoten, 5);
            assert_eq!(strike(&mut earned), (true, Some(damage)));
            assert_eq!(earned.state.tactical.amount(), raw_tp + 150 * 125 / 100);
            let mut w = fixture();
            ready(&mut w);
            train(&mut w, 175);
            allocate(&mut w, Merit::Ikishoten, 5);
            w.state.tactical.weapon_skill_return(2400);
            ws_damage(&mut w, Id::GreatKatanaVeteran);
            assert!(
                !w.state
                    .battle
                    .entries()
                    .iter()
                    .any(|e| matches!(e.kind, Kind::Zanshin { .. })),
                "WS never recurse into the normal miss trait"
            );
            return;
        }
        base.tactical.skills.roll(100);
    }
    panic!("saved ordinary stream never exhibited an initial miss and real Zanshin hit");
}
#[test]
fn samurai_overwhelm_changes_actual_frontal_melee_ws_damage_and_leaves_behind_damage_alone() {
    let mut h = fixture();
    ready(&mut h);
    train(&mut h, 175);
    let mut base = h.checkpoint();
    base.tactical.clear();
    base.tactical.weapon_skill_return(2400);
    let target = h.state.area_motion.pose(TARGET).unwrap().position;
    for _ in 0..1024 {
        let mut front = base.clone();
        front.position = target + Vec3::Z * 1.5;
        h.restore(front.clone()).unwrap();
        select(&mut h, TARGET);
        assert!(h.state.samurai_frontal(TARGET));
        let ordinary = ws_damage(&mut h, Id::GreatKatanaVeteran);
        if ordinary > 0 {
            let mut enhanced = fixture();
            enhanced.restore(front.clone()).unwrap();
            allocate(&mut enhanced, Merit::Overwhelm, 5);
            let boosted = ws_damage(&mut enhanced, Id::GreatKatanaVeteran);
            let mut behind = base.clone();
            behind.position = target - Vec3::Z * 1.5;
            let mut rear = fixture();
            rear.restore(behind.clone()).unwrap();
            select(&mut rear, TARGET);
            assert!(!rear.state.samurai_frontal(TARGET));
            let plain_rear = ws_damage(&mut rear, Id::GreatKatanaVeteran);
            let mut allocated_rear = fixture();
            allocated_rear.restore(behind.clone()).unwrap();
            allocate(&mut allocated_rear, Merit::Overwhelm, 5);
            let earned_rear = ws_damage(&mut allocated_rear, Id::GreatKatanaVeteran);
            assert_eq!(
                boosted,
                u32::from(ordinary).saturating_mul(119).div_euclid(100) as u16
            );
            assert_eq!(earned_rear, plain_rear);
            assert!(!enhanced
                .state
                .battle
                .entries()
                .iter()
                .any(|e| matches!(e.kind, Kind::Zanshin { .. })));
            return;
        }
        base.tactical.skills.roll(100);
    }
    panic!("real frontal WS stream never landed");
}
#[test]
fn samurai_blade_bash_pays_before_real_damage_and_plague_drains_only_recorded_enemy_tp() {
    let mut h = fixture();
    ready(&mut h);
    allocate(&mut h, Merit::BladeBash, 5);
    let mut before_strike = h.checkpoint();
    for _ in 0..1024 {
        h.restore(before_strike.clone()).unwrap();
        select(&mut h, TARGET);
        strike(&mut h);
        if h.state.samurai.enemy_tp(42, TARGET) > 0 {
            break;
        }
        before_strike.tactical.skills.roll(100);
    }
    assert!(
        h.state.samurai.enemy_tp(42, TARGET) > 0,
        "an actual landed hit credited this exact enemy"
    );
    ready(&mut h);
    let mut base = h.checkpoint();
    for _ in 0..1024 {
        h.restore(base.clone()).unwrap();
        select(&mut h, TARGET);
        h.state.battle = Default::default();
        assert!(send(&mut h, Command::UseSamuraiAbility(Ability::BladeBash)));
        let landed = h
            .state
            .battle
            .entries()
            .iter()
            .any(|e| matches!(e.kind,Kind::SamuraiBash{amount,plague:true,..} if amount>0));
        assert!(
            h.state.samurai.recast(Ability::BladeBash) > 0,
            "accepted misses still pay recast"
        );
        if landed {
            assert!(h.state.samurai.bash_stunned(TARGET));
            assert!(h.state.samurai.plagued(TARGET));
            let paid = h.checkpoint();
            let mut resumed = fixture();
            resumed.restore(paid.clone()).unwrap();
            h.state.battle = Default::default();
            resumed.state.battle = Default::default();
            for _ in 0..179 {
                step(&mut h, 1);
                step(&mut resumed, 1);
            }
            assert_eq!(h.state.samurai, resumed.state.samurai);
            assert!(
                !h.state
                    .battle
                    .entries()
                    .iter()
                    .any(|e| matches!(e.kind, Kind::SamuraiPlague { .. })),
                "no early pulse before180ticks"
            );
            // Observe the actual ledger immediately before the pulse frame;
            // incoming hits during the prior179ticks have legitimately added TP.
            let pre_tp = h.state.samurai.enemy_tp(42, TARGET);
            let pre_mp = h.state.battle_magic.mp(TARGET).unwrap_or(0);
            h.state.battle = Default::default();
            resumed.state.battle = Default::default();
            step(&mut h, 1);
            step(&mut resumed, 1);
            assert_eq!(h.state.samurai, resumed.state.samurai);
            let events = h.state.battle.entries();
            let pulse = events
                .iter()
                .position(|e| matches!(e.kind,Kind::SamuraiPlague{target,..} if target==TARGET))
                .expect("first paid180tick plague pulse");
            let drained = match events[pulse].kind {
                Kind::SamuraiPlague { mp, tp, .. } => (mp, tp),
                _ => unreachable!(),
            };
            let incoming_before=events.iter().take(pulse).filter(|e|matches!(e.kind,Kind::Hit{outgoing:false,source:Source::Strike,amount,..} if amount>0)).count() as u16;
            let incoming_after=events.iter().skip(pulse+1).filter(|e|matches!(e.kind,Kind::Hit{outgoing:false,source:Source::Strike,amount,..} if amount>0)).count() as u16;
            let pulse_tp = (pre_tp + incoming_before * 100).min(3000);
            assert_eq!(drained.1, pulse_tp.min(100));
            assert!(drained.0 <= pre_mp.min(5));
            assert_eq!(
                h.state.samurai.enemy_tp(42, TARGET),
                (pulse_tp - drained.1 + incoming_after * 100).min(3000),
                "only genuine incoming hits replenish the exact enemy ledger"
            );
            return;
        }
        base.tactical.skills.roll(100);
    }
    panic!("actual native great katana Bash stream never landed with earned rank5 Plague");
}
fn demon_fixture() -> Authority {
    use crate::area::{Actor, Binding, Definition, Role};
    let source = fixture();
    let mut cp = source.checkpoint();
    let actor = 0x010a1014;
    let area = std::sync::Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene: 42,
                area_ordinal: 161,
                entity_slot: 6881,
                entity_source: 91,
                area_source: 92,
            },
            vec![Actor {
                id: actor,
                source_row: 1,
                name: "Demon Knight".into(),
                role: Role::Hostile,
                home: Vec3::new(1.7, 0., 0.),
                radius: 0.3,
                height: 1.8,
            }],
            Vec3::ZERO,
        )
        .unwrap(),
    );
    crate::enemies::builtin()
        .unwrap()
        .validate_area(&area)
        .unwrap();
    let floor = CollisionWorld::new([
        [[-40., 0., -40.], [40., 0., 40.], [40., 0., -40.]],
        [[-40., 0., -40.], [-40., 0., 40.], [40., 0., 40.]],
    ]);
    let mut h = super::samurai_weapon_skill_tests::configured(floor, area.clone());
    cp.area_identity = area.identity();
    cp.area_combat = crate::area_combat::Population::new(&area);
    cp.practice = None;
    cp.battle_group = Default::default();
    cp.battle_magic = Default::default();
    cp.enmity = Default::default();
    {
        let cp = cp.data_mut();
        cp.area_motion = crate::area_motion::Motion::from_population(&area, &cp.area_combat, None);
    }
    cp.position = Vec3::new(0., 0., -1.5);
    {
        let cp = cp.data_mut();
        cp.party_battle = cp.party_battle.without_poses();
    }
    h.restore(cp.clone()).unwrap();
    select(&mut h, actor);
    assert!(send(&mut h, Command::Engage));
    let active = h.checkpoint();
    h.restore(active.clone()).unwrap();
    assert!(crate::samurai::is_demon(
        h.state.practice.unwrap().enemy_reference()
    ));
    h
}
#[test]
fn samurai_circle_uses_actual_demon_family_incoming_and_blind_resistance_changes_real_duration() {
    let mut demon = demon_fixture();
    let mut base = demon.checkpoint();
    let mut found = false;
    for _ in 0..256 {
        demon.restore(base.clone()).unwrap();
        let plain = first_incoming(&mut demon);
        let mut warded = demon_fixture();
        warded.restore(base.clone()).unwrap();
        assert!(send(
            &mut warded,
            Command::UseSamuraiAbility(Ability::WardingCircle)
        ));
        let ward = first_incoming(&mut warded);
        if plain > 0 && ward == 0 {
            found = true;
            break;
        }
        base.tactical.skills.roll(100);
    }
    assert!(
        found,
        "Circle's extra demon intimidation must reach actual incoming melee"
    );
    let mut other = fixture();
    ready(&mut other);
    wake(&mut other, TARGET);
    assert!(!crate::samurai::is_demon(
        other.state.practice.unwrap().enemy_reference()
    ));
    let saved = other.checkpoint();
    let plain = first_incoming(&mut other);
    let mut circle = fixture();
    circle.restore(saved.clone()).unwrap();
    assert!(send(
        &mut circle,
        Command::UseSamuraiAbility(Ability::WardingCircle)
    ));
    assert_eq!(
        first_incoming(&mut circle),
        plain,
        "a registered non-demon cannot receive demon-only effects"
    );
    let mut blind = fixture();
    assert!(blind
        .state
        .apply_affliction(0, crate::friendly_afflictions::Effect::Blind, 600));
    assert_eq!(
        blind
            .state
            .afflictions
            .remaining(0, crate::friendly_afflictions::Effect::Blind),
        600,
        "Resist Blind is a chance to take none of it, not a shorter time"
    );
    assert_eq!(
        blind.state.trait_value(crate::trait_book::id::RESIST_BLIND),
        crate::trait_book::at(
            crate::jobs::Job::Samurai,
            75,
            crate::trait_book::id::RESIST_BLIND
        )
    );
}

fn prepare_bow(h: &mut Authority) {
    assert!(h.state.inventory.add(Item::Shortbow, 1));
    assert!(h.state.inventory.add(Item::StoneArrow, 3));
    assert!(h.state.inventory.equip_slot(
        crate::loadout::Slot::Range,
        Some(Item::Shortbow),
        h.state.career
    ));
    assert!(h.state.inventory.equip_slot(
        crate::loadout::Slot::Ammo,
        Some(Item::StoneArrow),
        h.state.career
    ));
    for _ in 0..4096 {
        if h.state
            .tactical
            .skills
            .effective(h.state.career, Skill::Archery)
            >= 5
        {
            return;
        }
        h.state
            .tactical
            .skills
            .train(h.state.career, Skill::Archery, 75);
    }
    panic!("native Archery never reached its first threshold");
}
fn release_bow(h: &mut Authority) -> u16 {
    select(h, TARGET);
    h.state.battle = Default::default();
    assert!(send(h, Command::UseWeaponSkill(Id::BowInitiate)));
    assert_eq!(h.state.inventory.count(Item::StoneArrow), 2);
    for _ in 0..600 {
        if !h.state.projectile.aiming() {
            return h
                .state
                .battle
                .entries()
                .iter()
                .filter_map(|e| match e.kind {
                    Kind::Hit {
                        outgoing: true,
                        source: Source::WeaponSkill(Id::BowInitiate),
                        amount,
                        ..
                    } => Some(amount),
                    _ => None,
                })
                .sum();
        }
        step(h, 1);
    }
    panic!("paid actual ranged WS did not release");
}
#[test]
fn samurai_overwhelm_does_not_change_actual_ranged_weapon_skill_damage_or_create_zanshin() {
    let mut h = fixture();
    ready(&mut h);
    prepare_bow(&mut h);
    let mut base = h.checkpoint();
    base.tactical.clear();
    base.tactical.weapon_skill_return(2400);
    let target = h.state.area_motion.pose(TARGET).unwrap().position;
    base.position = target + Vec3::Z * 1.5;
    for _ in 0..1024 {
        h.restore(base.clone()).unwrap();
        assert!(h.state.samurai_frontal(TARGET));
        let ordinary = release_bow(&mut h);
        if ordinary > 0 {
            let mut earned = fixture();
            earned.restore(base.clone()).unwrap();
            allocate(&mut earned, Merit::Overwhelm, 5);
            assert_eq!(
                release_bow(&mut earned),
                ordinary,
                "Overwhelm's frontal melee WS bonus must exclude RWS"
            );
            assert!(!earned
                .state
                .battle
                .entries()
                .iter()
                .any(|e| matches!(e.kind, Kind::Zanshin { .. })));
            return;
        }
        base.tactical.skills.roll(100);
    }
    panic!("saved actual ranged WS stream never landed");
}
