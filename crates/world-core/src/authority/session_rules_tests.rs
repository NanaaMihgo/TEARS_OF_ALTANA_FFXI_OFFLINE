//! re754: the session gameplay rates through the authority. Every rate
//! scales an outcome the host computes; the default rule set leaves every
//! outcome, checkpoint and position exactly as an authority without it.
use super::*;
use crate::session_rules::Rules;

fn send(h: &mut Authority, command: Command) -> bool {
    let bytes = Request {
        sequence: h.next_sequence(),
        command,
    }
    .encode()
    .unwrap();
    h.receive(&bytes).unwrap()
}

fn flat() -> CollisionWorld {
    CollisionWorld::new([
        [[-200., 0., -200.], [200., 0., 200.], [200., 0., -200.]],
        [[-200., 0., -200.], [-200., 0., 200.], [200., 0., 200.]],
    ])
}

fn walker(rules: Option<Rules>) -> Authority {
    let host = Authority::new(flat(), Vec2::ZERO).unwrap();
    match rules {
        Some(r) => host.with_session_rules(r),
        None => host,
    }
}

/// Distance walked over one second of `input`, and the end position.
fn walk(mut host: Authority, input: Vec2) -> (f32, Vec3) {
    // Land first (a fresh authority may spawn above the floor).
    for _ in 0..120 {
        host.advance(1. / 60.).unwrap();
    }
    let start = host.state.player.position;
    // An intent lasts a short while; resend it every tick like the viewer.
    for _ in 0..60 {
        assert!(send(
            &mut host,
            Command::Input {
                movement: input,
                yaw: 0.
            }
        ));
        host.advance(1. / 60.).unwrap();
    }
    let end = host.state.player.position;
    (end.xz().distance(start.xz()), end)
}

fn rate(f: impl FnOnce(&mut [u16; 7])) -> Rules {
    let mut v = [100; 7];
    f(&mut v);
    Rules::new(v[0], v[1], v[2], v[3], v[4], v[5], v[6])
}

#[test]
fn default_rules_walk_bit_for_bit_like_no_rules() {
    for input in [
        Vec2::Y,
        Vec2::new(1., 1.),
        Vec2::Y * crate::collision::WALK_INPUT,
    ] {
        let (a, pa) = walk(walker(None), input);
        let (b, pb) = walk(walker(Some(Rules::DEFAULT)), input);
        assert_eq!(a.to_bits(), b.to_bits(), "{input}");
        assert_eq!(pa, pb);
    }
    let mut plain = walker(None);
    let mut ruled = walker(Some(Rules::DEFAULT));
    for host in [&mut plain, &mut ruled] {
        for _ in 0..90 {
            send(
                host,
                Command::Input {
                    movement: Vec2::Y,
                    yaw: 0.3,
                },
            );
            host.advance(1. / 60.).unwrap();
        }
    }
    assert_eq!(plain.checkpoint(), ruled.checkpoint());
}

#[test]
fn movement_rate_scales_walk_and_run_together_on_the_host() {
    // Backward, away from the training actors in front of the spawn.
    let back = Vec2::NEG_Y;
    let (run, _) = walk(walker(None), back);
    let (walked, _) = walk(walker(None), back * crate::collision::WALK_INPUT);
    assert!((run - crate::collision::RUN_SPEED).abs() < 0.1, "{run}");
    assert!((walked / run - 1. / 3.).abs() < 0.01, "{walked} {run}");
    for percent in [50u16, 150, 200] {
        let rules = rate(|v| v[4] = percent);
        let factor = f32::from(percent) / 100.;
        let (fast_run, _) = walk(walker(Some(rules)), back);
        let (fast_walk, _) = walk(walker(Some(rules)), back * crate::collision::WALK_INPUT);
        assert!(
            (fast_run - run * factor).abs() < 0.01,
            "{percent}: {fast_run}"
        );
        assert!(
            (fast_walk - walked * factor).abs() < 0.01,
            "{percent}: {fast_walk}"
        );
        // The walk/run split from the stick steps is kept.
        assert!((fast_walk / fast_run - 1. / 3.).abs() < 0.01);
    }
    // The speed comes from the host's rules, never from the intent: an
    // intent component above 1 is still refused at 2x.
    let mut fast = walker(Some(rate(|v| v[4] = 200)));
    let bytes = Request {
        sequence: fast.next_sequence(),
        command: Command::Input {
            movement: Vec2::new(0., 1.5),
            yaw: 0.,
        },
    }
    .encode();
    assert!(bytes.is_err() || fast.receive(&bytes.unwrap()).is_err());
}

#[test]
fn the_host_clamps_and_can_change_rules_in_a_session() {
    let mut host = walker(Some(Rules::new(9999, 0, 9999, 9999, 9999, 0, 0)));
    let r = host.state.session_rules;
    assert_eq!(
        (
            r.experience_percent(),
            r.drop_percent(),
            r.gil_percent(),
            r.enemy_damage_percent(),
            r.movement_percent(),
            r.respawn_percent(),
            r.skill_up_percent()
        ),
        (1000, 50, 1000, 300, 200, 25, 50)
    );
    host.set_session_rules(Rules::DEFAULT);
    assert!(host.state.session_rules.is_default());
    // Rules are never part of a checkpoint: restoring one keeps the
    // session's rules.
    host.set_session_rules(rate(|v| v[0] = 300));
    let checkpoint = host.checkpoint();
    host.restore(checkpoint).unwrap();
    assert_eq!(host.state.session_rules.experience_percent(), 300);
}

#[test]
fn enemy_damage_rate_scales_damage_the_player_side_takes() {
    let mut plain = walker(None);
    plain.state.health.hp = 100;
    assert_eq!(hurt_player(&mut plain.state, 20), 20);
    assert_eq!(plain.state.health.hp, 80);
    let mut hard = walker(Some(rate(|v| v[3] = 150)));
    hard.state.health.hp = 100;
    assert_eq!(hurt_player(&mut hard.state, 20), 30);
    assert_eq!(hard.state.health.hp, 70);
    let mut easy = walker(Some(rate(|v| v[3] = 50)));
    easy.state.health.hp = 100;
    assert_eq!(hurt_player(&mut easy.state, 20), 10);
    assert_eq!(hurt_player(&mut easy.state, 1), 1, "a hit stays a hit");
    let mut default = walker(Some(Rules::DEFAULT));
    default.state.health.hp = 100;
    assert_eq!(hurt_player(&mut default.state, 37), 37);
}

pub(super) mod camp {
    use super::*;
    use crate::area::{Actor, Binding, Definition, Role};
    use crate::campaign::Campaign;
    use crate::jobs::{Career, Job};
    use crate::nation_mission::finale::lightbringer::YUHTUNGA;

    /// The Yuhtunga smithy camp enemy: 22 gil, ordinary job EXP.
    pub const SMITHY: u32 = 0x0107b00a;
    pub fn enemy(rules: Option<Rules>) -> Authority {
        let area = std::sync::Arc::new(
            Definition::new(
                Binding {
                    scene: YUHTUNGA,
                    area_ordinal: 123,
                    entity_slot: 6844,
                    entity_source: 1,
                    area_source: 2,
                },
                vec![Actor {
                    id: SMITHY,
                    source_row: 10,
                    name: "Yuhtunga camp enemy".into(),
                    home: Vec3::new(2., 0., 0.),
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Hostile,
                }],
            )
            .unwrap(),
        );
        let floor = CollisionWorld::new([
            [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
            [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
        ]);
        let mut host = Authority::new_area(floor, Vec2::ZERO, YUHTUNGA, area)
            .unwrap()
            .with_character_storage()
            .unwrap();
        if let Some(rules) = rules {
            host = host.with_session_rules(rules);
        }
        let mut career =
            Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria).unwrap();
        let job_rules = crate::job_content::rules_for(career).unwrap();
        while career.progress(Job::Warrior, job_rules).unwrap().level < 24 {
            career.award(5_000, job_rules).unwrap();
        }
        let mut checkpoint = host.checkpoint();
        checkpoint.career = career;
        checkpoint.position = host.state.npcs[0].position + Vec3::Z * 1.2;
        let caps = crate::resources::caps(career);
        checkpoint.health.hp = caps.hp;
        checkpoint.magic.mana = caps.mp;
        host.restore(checkpoint).unwrap();
        crate::authority::roe_tests::basics_done(&mut host);
        host
    }
    /// Win the fight; the EXP and gil it paid.
    pub fn win(host: &mut Authority) -> (u32, u32) {
        let job_rules = crate::job_content::rules_for(host.state.career).unwrap();
        let xp = |h: &Authority| {
            h.state
                .career
                .progress(Job::Warrior, job_rules)
                .unwrap()
                .total_xp
        };
        let (xp_before, gil_before) = (xp(host), host.state.wallet.gil());
        assert!(send(host, Command::SelectTarget(Some(SMITHY))));
        assert!(send(host, Command::Engage));
        host.state.practice.as_mut().unwrap().enemy_hp = 1;
        for _ in 0..1200 {
            if host.state.practice.is_some_and(|r| !r.active()) {
                break;
            }
            host.advance(1. / 60.).unwrap();
        }
        assert_eq!(
            host.state.practice.unwrap().outcome,
            crate::practice::Outcome::Won
        );
        (xp(host) - xp_before, host.state.wallet.gil() - gil_before)
    }
}

#[test]
fn experience_and_gil_rates_scale_a_won_fight() {
    let mut plain = camp::enemy(None);
    let (xp, gil) = camp::win(&mut plain);
    assert!(xp > 0);
    assert_eq!(gil, 22);
    // Default rules: the same EXP, gil and checkpoint as no rules.
    let mut ruled = camp::enemy(Some(Rules::DEFAULT));
    assert_eq!(camp::win(&mut ruled), (xp, gil));
    assert_eq!(plain.checkpoint(), ruled.checkpoint());
    // 2x EXP, 0.5x gil; 10x gil.
    let mut scaled = camp::enemy(Some(rate(|v| {
        v[0] = 200;
        v[2] = 50;
    })));
    assert_eq!(camp::win(&mut scaled), (xp * 2, 11));
    let mut rich = camp::enemy(Some(rate(|v| v[2] = 1000)));
    assert_eq!(camp::win(&mut rich).1, 220);
    // The battle log's EXP line reads what was actually awarded.
    let logged = scaled
        .state
        .battle
        .entries()
        .iter()
        .rev()
        .find_map(|e| match e.kind {
            crate::battle::Kind::Won { xp, .. } => Some(xp),
            _ => None,
        });
    assert_eq!(logged, Some(xp * 2));
}

#[test]
fn respawn_rate_shortens_the_wait_and_never_lengthens_it() {
    let respawn = |rules: Option<Rules>| {
        let mut host = camp::enemy(rules);
        camp::win(&mut host);
        let start = host.state.area_combat.remaining(camp::SMITHY).unwrap();
        // The body's fall keeps its pace at any rate: the viewer tells the
        // death's age from this clock.
        for _ in 0..400 {
            host.advance(1. / 60.).unwrap();
        }
        let fallen = host.state.area_combat.remaining(camp::SMITHY).unwrap();
        assert_eq!(fallen, start - 400);
        // Short of the last ticks, which keep their pace too.
        for _ in 0..5 {
            host.advance(1. / 60.).unwrap();
        }
        (
            start,
            fallen - host.state.area_combat.remaining(camp::SMITHY).unwrap(),
        )
    };
    let (start, plain) = respawn(None);
    assert_eq!(start, crate::area_combat::respawn_ticks(camp::SMITHY));
    assert!(start >= 600, "a long wait to measure: {start}");
    assert_eq!(plain, 5);
    assert_eq!(respawn(Some(Rules::DEFAULT)), (start, plain));
    let (fast_start, fast) = respawn(Some(rate(|v| v[5] = 50)));
    assert_eq!(
        fast_start, start,
        "the saved timer starts at the authored wait"
    );
    assert_eq!(fast, plain * 2);
    let (_, quarter) = respawn(Some(rate(|v| v[5] = 25)));
    assert_eq!(quarter, plain * 4);
}

#[test]
fn drop_rate_scales_chance_drops_only() {
    // One-in-five drops (the Carbuncle Ruby, testimonies, Kindred Seals)
    // keep today's nonce test by default.
    for roll in 0..500u64 {
        assert_eq!(Rules::DEFAULT.one_in(roll, 5), roll.is_multiple_of(5));
    }
    // The 25 % Kazham and Prelate keys: the scaled roll passes the same test.
    let double = rate(|v| v[1] = 200);
    assert_eq!((0..100u8).filter(|r| double.drop_roll(*r) < 25).count(), 50);
    // Treasure Scavenger's bonus copy chance, capped at certain.
    assert_eq!(double.drop_chance(30), 60);
    assert_eq!(rate(|v| v[1] = 1000).drop_chance(30), 100);
}

#[test]
fn enemy_health_scales_enemy_max_hp_and_never_reaches_the_save() {
    // re757: the engaged enemy adopts the session's HP percent; re809: the
    // Enemy health rate (1.5x, 0.5x), no longer the Difficulty's damage
    // value; the default changes nothing.
    let engage = |rules: Option<Rules>| {
        let mut host = camp::enemy(rules);
        assert!(send(&mut host, Command::SelectTarget(Some(camp::SMITHY))));
        assert!(send(&mut host, Command::Engage));
        host
    };
    let plain = engage(None);
    let base = plain.state.practice.unwrap();
    assert_eq!(base.enemy_hp, base.max_hp());
    assert_eq!(base.max_hp(), base.base_max_hp());
    let default = engage(Some(Rules::DEFAULT));
    assert_eq!(default.checkpoint(), plain.checkpoint());
    assert_eq!(
        crate::practice::Round::encode_saved(default.state.practice),
        crate::practice::Round::encode_saved(plain.state.practice)
    );
    // re809: Hard (1.5x enemy damage) alone leaves HP at 1x.
    let damage_only = engage(Some(rate(|v| v[3] = 150)));
    let d = damage_only.state.practice.unwrap();
    assert_eq!((d.hp_percent(), d.max_hp()), (100, base.max_hp()));
    let tough = |p: u16| Some(Rules::DEFAULT.with_hp(p, 100));
    let mut hard = engage(tough(150));
    let r = hard.state.practice.unwrap();
    assert_eq!(r.hp_percent(), 150);
    assert_eq!(r.max_hp(), base.max_hp() * 3 / 2);
    assert_eq!(
        r.enemy_hp,
        r.max_hp(),
        "a new fight starts at full scaled HP"
    );
    let easy = engage(tough(50));
    let e = easy.state.practice.unwrap();
    assert_eq!(
        (e.enemy_hp, e.max_hp()),
        (base.max_hp() / 2, base.max_hp() / 2)
    );
    // Damage dealt keeps the larger maximum.
    hard.state.practice.as_mut().unwrap().enemy_hp -= 10;
    hard.advance(1. / 60.).unwrap();
    let r = hard.state.practice.unwrap();
    assert!(r.enemy_hp < r.max_hp() && r.max_hp() == base.max_hp() * 3 / 2);
    // The saved record holds the live HP only (the scale is never saved or
    // compared); a Hard save restored at the default keeps its HP within the
    // default maximum, and restored under Hard keeps its HP and maximum.
    let saved = hard.checkpoint();
    assert_eq!(saved.practice, Some(r));
    let mut later = camp::enemy(None);
    later.restore(saved.clone()).unwrap();
    let l = later.state.practice.unwrap();
    assert_eq!((l.hp_percent(), l.max_hp()), (100, base.max_hp()));
    assert_eq!(l.enemy_hp, base.max_hp(), "clamped to the default maximum");
    let mut again = camp::enemy(tough(150));
    again.restore(saved).unwrap();
    let a = again.state.practice.unwrap();
    assert_eq!((a.enemy_hp, a.max_hp()), (r.enemy_hp, r.max_hp()));
}

#[test]
fn notorious_monsters_take_their_own_hp_rate_from_the_next_encounter() {
    // re809: a field notorious monster adopts the Notorious monster health
    // rate, an ordinary enemy the Enemy health rate. A change applies to
    // encounters that begin after it; one already begun keeps its scale.
    let career = crate::jobs::Career::start_campaign_encounters(
        crate::jobs::Job::Warrior,
        crate::campaign::Campaign::SanDoria,
    )
    .unwrap();
    let table = crate::field_spawns::table().unwrap();
    let nm = table.iter().find(|s| s.condition.notorious()).unwrap().id;
    let round = |id| {
        crate::practice::Round::for_career(crate::practice::Opponent::Area(id), 100, career)
            .unwrap()
    };
    let mut host = camp::enemy(Some(Rules::DEFAULT.with_hp(50, 300)));
    host.state.practice = Some(round(nm));
    let base = host.state.practice.unwrap().base_max_hp();
    host.advance(1. / 60.).unwrap();
    let r = host.state.practice.unwrap();
    assert!(r.notorious());
    assert_eq!((r.hp_percent(), r.max_hp()), (300, base * 3));
    assert_eq!(r.enemy_hp, r.max_hp());
    // The ordinary camp enemy beside it takes the enemy rate.
    host.state.practice = None;
    assert!(send(&mut host, Command::SelectTarget(Some(camp::SMITHY))));
    assert!(send(&mut host, Command::Engage));
    let o = host.state.practice.unwrap();
    assert!(!o.notorious());
    assert_eq!((o.hp_percent(), o.max_hp()), (50, o.base_max_hp() / 2));
    // A change keeps the begun fight's scale (and its HP within it) ...
    host.set_session_rules(Rules::DEFAULT.with_hp(200, 100));
    host.advance(1. / 60.).unwrap();
    let kept = host.state.practice.unwrap();
    assert_eq!(kept.hp_percent(), 50);
    assert!(kept.enemy_hp <= kept.max_hp());
    // ... and the next NM encounter adopts the new rate.
    host.state.practice = Some(round(nm));
    host.advance(1. / 60.).unwrap();
    let next = host.state.practice.unwrap();
    assert_eq!((next.hp_percent(), next.max_hp()), (100, base));
    // The checkpoint holds the live HP only (the encoded record has no
    // scale; re757's test covers its restore).
    let mut scaled = camp::enemy(Some(Rules::DEFAULT.with_hp(100, 300)));
    scaled.state.practice = Some(round(nm));
    scaled.advance(1. / 60.).unwrap();
    let saved = scaled.checkpoint().practice.unwrap();
    assert_eq!(saved.enemy_hp, base * 3);
    let mut unscaled = round(nm);
    unscaled.enemy_hp = base * 3;
    assert_eq!(
        crate::practice::Round::encode_saved(Some(unscaled)).len(),
        crate::practice::Round::encode_saved(Some(saved)).len()
    );
}

#[test]
fn skill_up_rate_reaches_the_skill_record_and_never_the_save() {
    // re760: the skill record adopts the session's skill-up rate (at each
    // request, on a rules change and after a restore); the default leaves
    // every skill-up and checkpoint as an authority without rules, and the
    // rate is never part of a checkpoint.
    let fight = |rules: Option<Rules>| {
        let mut host = camp::enemy(rules);
        let career = host.state.career;
        host.state.tactical.skills.adopt(career, [0; 4]).unwrap();
        assert!(send(&mut host, Command::SelectTarget(Some(camp::SMITHY))));
        assert!(send(&mut host, Command::Engage));
        let percent = host.state.tactical.skills.skill_up_percent();
        camp::win(&mut host);
        let total: u32 = crate::melee_skills::Skill::ALL
            .into_iter()
            .map(|s| u32::from(host.state.tactical.skills.raw(s)))
            .sum();
        (host, percent, total)
    };
    let (plain, p, base) = fight(None);
    assert_eq!(p, 100);
    assert!(base > 0, "the fight trains skills");
    let (default, p, same) = fight(Some(Rules::DEFAULT));
    assert_eq!((p, same), (100, base));
    assert_eq!(default.checkpoint(), plain.checkpoint());
    let (mut fast, p, more) = fight(Some(rate(|v| v[6] = 1000)));
    assert_eq!(p, 1000);
    assert!(more > base, "{more} vs {base}");
    // A rules change applies at once; a restore keeps the session's rate.
    fast.set_session_rules(rate(|v| v[6] = 250));
    assert_eq!(fast.state.tactical.skills.skill_up_percent(), 250);
    let saved = fast.checkpoint();
    fast.set_session_rules(Rules::DEFAULT);
    assert_eq!(fast.state.tactical.skills.skill_up_percent(), 100);
    assert_eq!(fast.checkpoint(), saved, "the rate is not checkpointed");
    let mut host = camp::enemy(Some(rate(|v| v[6] = 400)));
    assert_eq!(host.state.tactical.skills.skill_up_percent(), 400);
    let saved = host.checkpoint();
    host.set_session_rules(rate(|v| v[6] = 50));
    host.restore(saved.clone()).unwrap();
    assert_eq!(host.state.tactical.skills.skill_up_percent(), 50);
    assert_eq!(host.checkpoint(), saved);
}
