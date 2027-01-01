//! re717: ordinary field monsters' TP moves. Analytical flat terrain; the
//! actor is West Ronfaure's catalog-bound Wild Rabbit identity.
use super::*;
use crate::area::{Actor, Binding, Definition, Role};

const RABBIT: u32 = 0x01064006;

fn send(h: &mut Authority, command: Command) -> bool {
    let bytes = Request {
        sequence: h.next_sequence(),
        command,
    }
    .encode()
    .unwrap();
    h.receive(&bytes).unwrap()
}

fn field(name: &str) -> Authority {
    field_with(RABBIT, name)
}

/// The same field with the monster under entity id `id`.
fn field_with(id: u32, name: &str) -> Authority {
    let area = std::sync::Arc::new(
        Definition::new(
            Binding {
                scene: 71,
                area_ordinal: 100,
                entity_slot: 6820,
                entity_source: 91,
                area_source: 92,
            },
            vec![Actor {
                id,
                source_row: 1,
                name: name.into(),
                home: Vec3::new(4., 0., 0.),
                radius: 0.3,
                height: 1.8,
                role: Role::Hostile,
            }],
        )
        .unwrap(),
    );
    let mut h = Authority::new_area(
        CollisionWorld::new([
            [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
            [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
        ]),
        Vec2::ZERO,
        71,
        area,
    )
    .unwrap();
    let mut cp = h.checkpoint();
    cp.position = h.state.npcs[0].position + Vec3::Z * 1.2;
    cp.career = crate::jobs::Career::start_timed(crate::jobs::Job::Warrior).unwrap();
    cp.magic.mana = crate::resources::caps(cp.career).mp;
    h.restore(cp).unwrap();
    assert!(send(&mut h, Command::SelectTarget(Some(id))));
    assert!(send(&mut h, Command::Engage));
    h
}

fn moves(h: &Authority) -> Vec<(crate::monster_skills::Skill, u16)> {
    h.state
        .battle
        .entries()
        .iter()
        .filter_map(|e| match e.kind {
            crate::battle::Kind::Hit {
                outgoing: false,
                source: crate::battle::Source::MonsterSkill(skill),
                amount,
                ..
            } => Some((skill, amount)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_rabbit_at_its_threshold_uses_a_family_move_in_place_of_its_swing() {
    // The move may miss, by the tick it lands on: one that landed is watched.
    let (h, used) = (0..8)
        .find_map(|wait| {
            let mut h = field("Wild Rabbit");
            // The player's own blows would fell it while it readies.
            assert!(send(&mut h, Command::Disengage));
            h.state.health.hp = 999.min(h.state.resource_caps().hp);
            for _ in 0..wait * 7 {
                h.advance(1. / 60.).unwrap();
            }
            h.state
                .monster_tp
                .credit(RABBIT, crate::monster_skills::THRESHOLD);
            (0..900)
                .find_map(|_| {
                    h.advance(1. / 60.).unwrap();
                    Some(moves(&h)).filter(|m| !m.is_empty())
                })
                .map(|used| (h, used))
        })
        .expect("one TP move that lands");
    let [(skill, _)] = used.as_slice() else {
        panic!("one TP move expected: {used:?}");
    };
    assert_eq!(skill.definition().family, "rabbit");
    assert_eq!(h.state.monster_tp.amount(RABBIT), 0);
    assert_eq!(h.state.monster_tp.uses(RABBIT), 1);
    // The move took the place of the swing that had just begun.
    let round = h.state.practice.unwrap();
    assert!(round.enemy_swing.is_none() || round.enemy_swing.unwrap() < 2);
    // The log names the move.
    let line = h
        .state
        .battle
        .entries()
        .iter()
        .rev()
        .find(|e| {
            matches!(
                e.kind,
                crate::battle::Kind::Hit {
                    source: crate::battle::Source::MonsterSkill(_),
                    ..
                }
            )
        })
        .unwrap()
        .kind
        .line();
    assert!(line.contains(skill.name()), "{line}");
}

#[test]
fn monster_tp_accrues_from_the_existing_enemy_tp_rule_and_is_never_saved() {
    let mut h = field("Wild Rabbit");
    // The existing enemy-TP amounts, from the host's own results: a landed
    // swing 100, a hit taken 60, a dodged swing and a miss nothing; each
    // result is credited once.
    let rabbit = crate::practice::Opponent::Area(RABBIT);
    let hit = |outgoing, amount| crate::battle::Kind::Hit {
        opponent: rabbit,
        outgoing,
        amount,
        source: crate::battle::Source::Strike,
        braced: false,
    };
    let tick = h.state.clock.ticks();
    for kind in [hit(false, 5), hit(true, 7), hit(false, 0), hit(true, 0)] {
        h.state.battle.push(tick, kind);
    }
    super::monster_skill_actions::credit_results(&mut h.state);
    super::monster_skill_actions::credit_results(&mut h.state);
    assert_eq!(h.state.monster_tp.amount(RABBIT), 160);
    // A checkpoint carries no monster TP: a fresh host restored from it
    // starts at zero and the checkpoints are equal.
    let cp = h.checkpoint();
    let mut fresh = field("Wild Rabbit");
    fresh.restore(cp.clone()).unwrap();
    assert_eq!(fresh.state.monster_tp.amount(RABBIT), 0);
    assert_eq!(fresh.checkpoint(), cp);
    // A monster whose engagement ended forgets its TP.
    assert!(send(&mut h, Command::Respawn));
    assert!(h.state.practice.is_none());
    h.advance(1. / 60.).unwrap();
    assert_eq!(h.state.monster_tp.amount(RABBIT), 0);
}

#[test]
fn species_outside_the_table_never_use_moves() {
    let mut h = field("Fixture actor");
    h.state.health.hp = 999.min(h.state.resource_caps().hp);
    h.state
        .monster_tp
        .credit(RABBIT, crate::monster_skills::THRESHOLD);
    for _ in 0..900 {
        h.advance(1. / 60.).unwrap();
    }
    assert!(moves(&h).is_empty());
}

fn skill(family: &str, name: &str) -> crate::monster_skills::Skill {
    crate::monster_skills::table()
        .skills(family)
        .into_iter()
        .find(|s| s.name() == name)
        .unwrap()
}

/// re765: resolve `name` until its effect lands (a physical move can miss).
fn land(h: &mut Authority, family: &str, name: &str, landed: impl Fn(&State) -> bool) {
    let s = skill(family, name);
    for _ in 0..64 {
        h.state.health.hp = h.state.resource_caps().hp;
        let round = h.state.practice.unwrap();
        super::monster_skill_actions::resolve(&mut h.state, round, s).unwrap();
        if landed(&h.state) {
            return;
        }
    }
    panic!("{name} never landed");
}

/// re765: the beastmen's stuns hold the player's actions, Slam Dunk's Bind
/// holds the player in place, Battle Dance's DEX Down lowers DEX, each for
/// its LandSandBoat duration on the host clock (session-only state).
#[test]
fn beastman_moves_stun_bind_and_lower_dex() {
    let mut h = field("Orcish Fodder");
    assert!(!h.state.player_action_blocked());
    land(&mut h, "orc", "Aerial Wheel", |s| s.player_action_blocked());
    let start = h.state.clock.ticks();
    assert!(h.state.circuits_stunned(crate::pets::Recipient::Player));
    // Five seconds on the host clock, then the player acts again.
    while h.state.clock.ticks() <= start + 5 * 60 {
        h.state.health.hp = h.state.resource_caps().hp;
        h.advance(1. / 60.).unwrap();
    }
    assert!(!h.state.player_action_blocked());
    land(&mut h, "orc", "Slam Dunk", |s| s.monster_bound(0));
    let at = h.state.player.position;
    assert!(send(
        &mut h,
        Command::Input {
            movement: Vec2::Y,
            yaw: 0.,
        }
    ));
    for _ in 0..30 {
        h.state.health.hp = h.state.resource_caps().hp;
        h.advance(1. / 60.).unwrap();
    }
    assert!(h.state.player.position.distance(at) < 1e-4);
    let dex = |s: &State| {
        s.player_attributes()
            .get(crate::attributes::Attribute::Dexterity)
    };
    let before = dex(&h.state);
    land(&mut h, "orc", "Battle Dance", |s| {
        s.monster_statuses.dex_down(0, s.clock.ticks()) > 0
    });
    assert!(before > 1);
    assert_eq!(dex(&h.state), before.saturating_sub(10).max(1));
}

/// re765: Arm Block (Defense Boost) and Howl (Warcry) raise the orc's own
/// physical defense and attack by 25 %, until its fight ends.
#[test]
fn beastman_buffs_raise_their_own_defense_and_attack() {
    let mut h = field("Orcish Fodder");
    let round = h.state.practice.unwrap();
    let plain = crate::physical::enemy(&h.state, round);
    super::monster_skill_actions::resolve(&mut h.state, round, skill("orc", "Arm Block")).unwrap();
    let guarded = crate::physical::enemy(&h.state, round);
    assert_eq!(
        u32::from(guarded.defense),
        u32::from(plain.defense) * 125 / 100
    );
    assert_eq!(guarded.attack, plain.attack);
    super::monster_skill_actions::resolve(&mut h.state, round, skill("orc", "Howl")).unwrap();
    let roused = crate::physical::enemy(&h.state, round);
    assert_eq!(
        u32::from(roused.attack),
        u32::from(plain.attack) * 125 / 100
    );
    assert!(send(&mut h, Command::Respawn));
    h.advance(1. / 60.).unwrap();
    assert_eq!(
        h.state
            .monster_statuses
            .defense_percent(RABBIT, h.state.clock.ticks()),
        0
    );
}

use crate::monster_skills::{Effect as Fx, Holder, Status};

/// re768: the move statuses the feed announced (holder, status, gained).
fn announced(h: &Authority) -> Vec<(Holder, Status, bool)> {
    h.state
        .battle
        .entries()
        .iter()
        .filter_map(|e| match e.kind {
            crate::battle::Kind::MonsterStatus {
                holder,
                status,
                gained,
            } => Some((holder, status, gained)),
            _ => None,
        })
        .collect()
}

/// re768: Dream Flower's Sleep holds the player's actions and is announced
/// right after the move's own entry; damage taken after it wakes the player
/// (announced as the Sleep's end), damage taken before it does not. Scream's
/// MND Down and Wild Oats' VIT Down take their points off, and a status's
/// end on the host clock is announced once.
#[test]
fn mandragora_moves_sleep_and_lower_mind_and_vitality() {
    let mut h = field("Mandragora");
    let hit = |amount| crate::battle::Kind::Hit {
        opponent: crate::practice::Opponent::Area(RABBIT),
        outgoing: false,
        amount,
        source: crate::battle::Source::Strike,
        braced: false,
    };
    // Damage pushed before the Sleep lands does not wake the player.
    h.state.battle.push(h.state.clock.ticks(), hit(4));
    land(&mut h, "mandragora", "Dream Flower", |s| s.player_asleep());
    assert!(h.state.player_action_blocked());
    let entries = h.state.battle.entries();
    let last = entries.len() - 1;
    assert!(matches!(
        entries[last - 1].kind,
        crate::battle::Kind::Hit {
            source: crate::battle::Source::MonsterSkill(_),
            amount: 0,
            ..
        }
    ));
    assert_eq!(
        announced(&h).last(),
        Some(&(Holder::Friendly(0), Status::Sleep, true))
    );
    super::monster_skill_actions::tick_statuses(&mut h.state);
    assert!(h.state.player_asleep());
    h.state.battle.push(h.state.clock.ticks(), hit(5));
    super::monster_skill_actions::tick_statuses(&mut h.state);
    assert!(!h.state.player_asleep());
    assert_eq!(
        announced(&h).last(),
        Some(&(Holder::Friendly(0), Status::Sleep, false))
    );
    let attribute = |s: &State, a| s.player_attributes().get(a);
    use crate::attributes::Attribute::{Mind, Vitality};
    let (mind, vitality) = (attribute(&h.state, Mind), attribute(&h.state, Vitality));
    let now = |s: &State| s.clock.ticks();
    land(&mut h, "mandragora", "Scream", |s| {
        s.monster_statuses.down(0, Status::MndDown, now(s)) > 0
    });
    land(&mut h, "mandragora", "Wild Oats", |s| {
        s.monster_statuses.down(0, Status::VitDown, now(s)) > 0
    });
    assert_eq!(attribute(&h.state, Mind), mind.saturating_sub(10).max(1));
    assert_eq!(
        attribute(&h.state, Vitality),
        vitality.saturating_sub(10).max(1)
    );
    // A short Stun ends on the host clock; its end is announced once.
    let at = now(&h.state);
    h.state
        .monster_statuses
        .afflict(0, Fx::Status(Status::Stun), at, 2, 0);
    for _ in 0..4 {
        h.state.health.hp = h.state.resource_caps().hp;
        h.advance(1. / 60.).unwrap();
    }
    let ends = announced(&h)
        .iter()
        .filter(|a| **a == (Holder::Friendly(0), Status::Stun, false))
        .count();
    assert_eq!(ends, 1);
}

/// re768: Shakeshroom's Disease (session-only without the trait pack) halves
/// the player's healing; Infrasonics' Evasion Down and an Attack Down lower
/// the player's physical evasion and attack.
#[test]
fn disease_and_combat_downs_reach_the_player() {
    let mut h = field("Poison Funguar");
    assert!(!h.state.party_battle.traits.enabled());
    land(&mut h, "funguar", "Shakeshroom", |s| {
        s.monster_statuses.has(0, Status::Disease, s.clock.ticks())
    });
    assert!(announced(&h).contains(&(Holder::Friendly(0), Status::Disease, true)));
    let cap = h.state.resource_caps().hp;
    h.state.health.hp = cap / 2;
    let before = h.state.health.hp;
    h.state.player_heal(40);
    assert_eq!(h.state.health.hp - before, 20);

    let mut h = field("Hill Lizard");
    let plain = crate::physical::player(&h.state);
    land(&mut h, "lizard", "Infrasonics", |s| {
        s.monster_statuses
            .down(0, Status::EvasionDown, s.clock.ticks())
            > 0
    });
    let at = h.state.clock.ticks();
    h.state
        .monster_statuses
        .afflict(0, Fx::Status(Status::AttackDown), at, 600, 25);
    let low = crate::physical::player(&h.state);
    assert_eq!(low.evasion, plain.evasion.saturating_sub(40));
    assert_eq!(u32::from(low.attack), u32::from(plain.attack) * 75 / 100);
}

/// re768: Feather Barrier and Secretion (Evasion Boost) raise the monster's
/// own evasion, Scissor Guard its defense by 100 %; each buff is announced on
/// the monster.
#[test]
fn bird_lizard_and_crab_buffs_raise_their_own_evasion_and_defense() {
    for (species, family, name) in [
        ("Zu", "bird", "Feather Barrier"),
        ("Hill Lizard", "lizard", "Secretion"),
    ] {
        let mut h = field(species);
        let round = h.state.practice.unwrap();
        let plain = crate::physical::enemy(&h.state, round);
        super::monster_skill_actions::resolve(&mut h.state, round, skill(family, name)).unwrap();
        let boosted = crate::physical::enemy(&h.state, round);
        assert_eq!(boosted.evasion, plain.evasion + 25, "{name}");
        assert_eq!(
            announced(&h),
            [(Holder::Monster(RABBIT), Status::EvasionBoost, true)]
        );
    }
    let mut h = field("River Crab");
    let round = h.state.practice.unwrap();
    let plain = crate::physical::enemy(&h.state, round);
    super::monster_skill_actions::resolve(&mut h.state, round, skill("crab", "Scissor Guard"))
        .unwrap();
    let guarded = crate::physical::enemy(&h.state, round);
    assert_eq!(u32::from(guarded.defense), u32::from(plain.defense) * 2);
}

/// re768: the self-destructing Bomb Toss deals the goblin's remaining HP / 3
/// as fire damage (level-corrected) and the goblin dies: its round ends won.
#[test]
fn the_self_destructing_bomb_toss_kills_the_goblin() {
    let mut h = field("Goblin Thug");
    let suicide = crate::monster_skills::table()
        .skills("goblin")
        .into_iter()
        .find(|s| s.definition().kind == crate::monster_skills::Kind::SelfDestruct)
        .unwrap();
    assert_eq!(suicide.name(), "Bomb Toss");
    let round = h.state.practice.unwrap();
    assert!(round.enemy_hp > 0);
    h.state.health.hp = h.state.resource_caps().hp;
    let before = h.state.health.hp;
    super::monster_skill_actions::resolve(&mut h.state, round, suicide).unwrap();
    assert!(h.state.health.hp < before);
    assert_eq!(h.state.practice.unwrap().enemy_hp, 0);
    for _ in 0..3 {
        h.advance(1. / 60.).unwrap();
    }
    assert!(h.state.practice.is_none_or(|r| !r.active()));
    assert!(h
        .state
        .battle
        .entries()
        .iter()
        .any(|e| matches!(e.kind, crate::battle::Kind::Won { .. })));
}

/// The Self-Destruct of `name`'s family, if it has one of LandSandBoat's.
fn explosion(name: &str) -> Option<crate::monster_skills::Skill> {
    let t = crate::monster_skills::table();
    let family = t
        .family_of(name)
        .filter(|f| crate::monster_skills::derived::is(f))?;
    t.skills(family)
        .into_iter()
        .find(|s| s.definition().kind == crate::monster_skills::Kind::SelfDestruct)
}
/// A field bomb that is always up.
fn bomb() -> &'static crate::field_spawns::Spawn {
    crate::field_spawns::table()
        .unwrap()
        .iter()
        .find(|s| {
            s.window.is_none()
                && s.condition == crate::field_spawns::Condition::Always
                && explosion(&s.name).is_some()
        })
        .expect("a field bomb")
}
/// What the bomb's explosion with `hp` left takes from the player.
fn blown(h: &Authority, hp: u16, away: f32) -> (Authority, u16) {
    let mut h = h.clone();
    let mut round = h.state.practice.unwrap();
    round.enemy_hp = hp;
    h.state.practice = Some(round);
    let at = h.state.area_actor_position(bomb().id);
    h.state.player.position = at + Vec3::Z * away;
    h.state.health.hp = h.state.resource_caps().hp;
    let before = h.state.health.hp;
    let skill = explosion(&bomb().name).unwrap();
    super::monster_skill_actions::resolve(&mut h.state, round, skill).unwrap();
    let lost = before - h.state.health.hp;
    (h, lost)
}

/// The user's report: a bomb that explodes deals a third of the HP it has left
/// as fire damage to whoever is within ten yalms, and dies.
#[test]
fn a_bombs_self_destruct_kills_it_and_burns_everyone_within_ten_yalms() {
    use crate::battle::Kind;
    let mut h = field_with(bomb().id, &bomb().name);
    assert_eq!(explosion(&bomb().name).unwrap().name(), "Self-Destruct");
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..40 {
        h.advance(1. / 60.).unwrap();
        // Resisted in full, half, quarter or eighth.
        let (after, lost) = blown(&h, 60, 9.9);
        assert!([20, 10, 5, 2].contains(&lost), "{lost}");
        assert_eq!(after.state.practice.unwrap().enemy_hp, 0);
        seen.insert(lost);
        // By the HP it has left, not by its full HP.
        assert!(blown(&h, 30, 1.).1 <= 10);
        // Out of its reach nothing happens to the player; the bomb dies.
        let (far, lost) = blown(&h, 60, 10.5);
        assert_eq!((lost, far.state.practice.unwrap().enemy_hp), (0, 0));
    }
    assert!(seen.len() > 1, "never resisted: {seen:?}");
    // Barfire and Shell lower it.
    while blown(&h, 60, 1.).1 != 20 {
        h.advance(1. / 60.).unwrap();
    }
    let mut warded = h.clone();
    let effects = &mut warded.state.real_magic.additional.effects;
    assert!(effects.apply(0, crate::spellbook::Spell::Barfire, 1));
    assert_eq!(blown(&warded, 60, 1.).1, 15);
    let mut warded = h.clone();
    let shell = crate::spellbook::Spell::Shell;
    assert!(warded.state.real_magic.effects.apply(0, shell));
    assert!(blown(&warded, 60, 1.).1 < 20);
    // A companion in reach burns too; the fight ends as won, with the
    // experience and the drops any defeat gives.
    let (mut after, _) = blown(&h, 60, 1.);
    after.advance(1. / 60.).unwrap();
    assert!(after.state.practice.is_none_or(|r| !r.active()));
    let won = |e: &crate::battle::Entry| matches!(e.kind, Kind::Won { .. });
    assert!(after.state.battle.entries().iter().any(won));
}

/// The same for a bomb beside the one fought.
#[test]
fn a_bomb_beside_the_focus_dies_of_its_own_explosion_too() {
    use crate::battle::Kind;
    const ORC: u32 = 0x0106_4084;
    const BOMB: u32 = 0x0106_40f5;
    let mut h = super::aggro_tests::field(
        20,
        &[
            (ORC, "Orcish Fodder", Vec3::new(0., 0., -3.)),
            (BOMB, "Bomb", Vec3::new(3., 0., -3.)),
        ],
        crate::session_rules::Rules::DEFAULT,
    );
    // West Ronfaure's Bombs are up by night.
    while crate::field_spawns::dormant(BOMB, h.state.clock) {
        h.state.clock.tick();
    }
    for id in [ORC, BOMB] {
        assert!(super::aggro_actions::admit(&mut h.state, id, 0));
    }
    let round = h.state.round_for_actor(BOMB).unwrap();
    let hp = h.state.health.hp;
    let skill = explosion("Bomb").unwrap();
    super::monster_skill_actions::resolve(&mut h.state, round, skill).unwrap();
    assert!(h.state.health.hp < hp);
    for _ in 0..3 {
        h.advance(1. / 60.).unwrap();
    }
    let active = |id| h.state.round_for_actor(id).is_some_and(|r| r.active());
    assert!(!active(BOMB) && active(ORC));
    assert!(!h.state.area_combat.available(BOMB), "it still stands");
    let won = |e: &crate::battle::Entry| matches!(e.kind, Kind::Won { .. });
    assert!(h.state.battle.entries().iter().any(won), "no reward");
}

/// re768: Defense Boost and Warcry scale the older melee path's flat
/// strikes (careers without the physical pack).
#[test]
fn monster_buffs_scale_the_older_melee_path() {
    let mut s = crate::monster_skills::Statuses::default();
    assert_eq!(s.legacy_melee(RABBIT, 0, true, 40), 40);
    s.buff(RABBIT, Fx::Status(Status::DefenseBoost), 0, 600, 25);
    s.buff(RABBIT, Fx::Status(Status::Warcry), 0, 600, 25);
    assert_eq!(s.legacy_melee(RABBIT, 1, true, 40), 32);
    assert_eq!(s.legacy_melee(RABBIT, 1, false, 40), 50);
    assert_eq!(s.legacy_melee(RABBIT, 1, true, 1), 1);
    assert_eq!(s.legacy_melee(RABBIT, 1, false, 0), 0);
    assert_eq!(s.legacy_melee(RABBIT, 600, false, 40), 40);
}

/// re778: Baleful Gaze petrifies only a player who faces the lizard (within
/// 45 degrees); facing away avoids it. Petrification holds every action as
/// a stun does, for LandSandBoat's 60 s on the host clock, and is announced
/// on landing and on wearing off.
#[test]
fn baleful_gaze_petrifies_only_a_player_facing_the_lizard() {
    let mut h = field("Hill Lizard");
    let gaze = skill("lizard", "Baleful Gaze");
    assert!(gaze.definition().gaze);
    let lizard = h.state.area_actor_position(RABBIT);
    let away = h.state.player.position - lizard;
    let toward = (-away.x).atan2(-away.z);
    // Facing away (the lizard behind the player).
    h.state.player.heading = away.x.atan2(away.z);
    let round = h.state.practice.unwrap();
    super::monster_skill_actions::resolve(&mut h.state, round, gaze).unwrap();
    let now = h.state.clock.ticks();
    assert!(!h.state.monster_statuses.petrified(0, now));
    assert!(!h.state.player_action_blocked());
    // Turned 30 degrees off the lizard still meets it, 60 does not.
    h.state.player.heading = toward + 30f32.to_radians();
    assert!(super::monster_skill_actions::meets_gaze(
        &h.state, RABBIT, 0
    ));
    h.state.player.heading = toward + 60f32.to_radians();
    assert!(!super::monster_skill_actions::meets_gaze(
        &h.state, RABBIT, 0
    ));
    h.state.player.heading = toward;
    let round = h.state.practice.unwrap();
    super::monster_skill_actions::resolve(&mut h.state, round, gaze).unwrap();
    let start = h.state.clock.ticks();
    assert!(h.state.monster_statuses.petrified(0, start));
    assert!(h.state.player_action_blocked());
    assert_eq!(
        h.state
            .monster_statuses
            .remaining(0, Status::Petrification, start),
        60 * 60
    );
    assert!(announced(&h).contains(&(Holder::Friendly(0), Status::Petrification, true)));
    while h.state.clock.ticks() <= start + 60 * 60 {
        h.state.health.hp = h.state.resource_caps().hp;
        h.state.monster_tp.retain(|_| false);
        h.advance(1. / 60.).unwrap();
    }
    assert!(!h.state.player_action_blocked());
    assert!(announced(&h).contains(&(Holder::Friendly(0), Status::Petrification, false)));
}

/// re778: Plaguebreath deals a sixteenth of the lizard's remaining HP (at
/// most 500) and poisons for a tenth of its level (at least 1) per tick;
/// the funguar's Silence Gas a quarter of its HP and Silence for 15 s, Dark
/// Spore Blind for 90 s. Every breath always lands.
#[test]
fn breaths_take_the_users_hp_and_give_their_afflictions() {
    use crate::friendly_afflictions::Effect as A;
    for (species, family, name, affliction, ticks) in [
        ("Hill Lizard", "lizard", "Plaguebreath", A::Poison, 45 * 60),
        (
            "Poison Funguar",
            "funguar",
            "Silence Gas",
            A::Silence,
            15 * 60,
        ),
        ("Poison Funguar", "funguar", "Dark Spore", A::Blind, 90 * 60),
    ] {
        let mut h = field(species);
        // The afflictions are the campaign pack's (adopted on the live
        // state only: no checkpoint is taken here).
        let campaign = crate::jobs::Career::start_campaign(
            crate::jobs::Job::Warrior,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        h.state.afflictions.adopt(campaign, true).unwrap();
        h.state.health.hp = h.state.resource_caps().hp;
        let m = skill(family, name);
        let round = h.state.practice.unwrap();
        let before = h.state.health.hp;
        super::monster_skill_actions::resolve(&mut h.state, round, m).unwrap();
        let dealt = moves(&h).last().unwrap().1;
        let base = (u32::from(round.enemy_hp) * u32::from(m.definition().percent) / 10_000)
            .clamp(1, u32::from(m.definition().cap));
        assert!(
            dealt > 0 && u32::from(dealt) <= base,
            "{name}: {dealt} of {base}"
        );
        assert_eq!(h.state.health.hp, before - dealt, "{name}");
        assert_eq!(
            u32::from(h.state.afflictions.remaining(0, affliction)),
            ticks,
            "{name}"
        );
    }
    // A tenth of the lizard's level, at least 1.
    let def = skill("lizard", "Plaguebreath").definition();
    assert_eq!(def.potency_rule.of(def.potency, 9), 1);
    assert_eq!(def.potency_rule.of(def.potency, 25), 2);
}

/// re778: Bubble Curtain's Shell halves the magic damage the crab takes,
/// Metallic Body's Stoneskin absorbs 25 points of any damage and then wears
/// off; what they take is restored to the crab and announced.
#[test]
fn crab_shell_and_stoneskin_take_their_share_of_the_damage() {
    let mut h = field("River Crab");
    let round = h.state.practice.unwrap();
    super::monster_skill_actions::resolve(&mut h.state, round, skill("crab", "Bubble Curtain"))
        .unwrap();
    super::monster_skill_actions::resolve(&mut h.state, round, skill("crab", "Metallic Body"))
        .unwrap();
    let now = h.state.clock.ticks();
    assert_eq!(h.state.monster_statuses.shell_percent(RABBIT, now), 50);
    assert_eq!(h.state.monster_statuses.stoneskin(RABBIT, now), 25);
    assert!(announced(&h).contains(&(Holder::Monster(RABBIT), Status::Shell, true)));
    let hit = |h: &mut Authority, amount: u16, source| {
        let mut r = h.state.practice.unwrap();
        r.enemy_hp -= amount;
        h.state.practice = Some(r);
        h.state.battle.push(
            h.state.clock.ticks(),
            crate::battle::Kind::Hit {
                opponent: crate::practice::Opponent::Area(RABBIT),
                outgoing: true,
                amount,
                source,
                braced: false,
            },
        );
        let before = h.state.practice.unwrap().enemy_hp;
        super::monster_skill_actions::tick_statuses(&mut h.state);
        h.state.practice.unwrap().enemy_hp - before
    };
    assert!(h.state.practice.unwrap().enemy_hp > 30);
    // A 20-point spell: Shell takes 10, Stoneskin the other 10.
    let fire = crate::battle::Source::Real(crate::spellbook::Spell::Fire);
    assert_eq!(hit(&mut h, 20, fire), 20);
    assert_eq!(h.state.monster_statuses.stoneskin(RABBIT, now), 15);
    // A 25-point strike: Stoneskin takes its last 15 and wears off.
    assert_eq!(hit(&mut h, 25, crate::battle::Source::Strike), 15);
    assert_eq!(h.state.monster_statuses.stoneskin(RABBIT, now), 0);
    assert!(announced(&h).contains(&(Holder::Monster(RABBIT), Status::Stoneskin, false)));
    // Shell still halves magic; a strike passes whole.
    assert_eq!(hit(&mut h, 10, fire), 5);
    assert_eq!(hit(&mut h, 10, crate::battle::Source::Strike), 0);
    let wards: Vec<_> = h
        .state
        .battle
        .entries()
        .iter()
        .filter_map(|e| match e.kind {
            crate::battle::Kind::MonsterWard { status, amount, .. } => Some((status, amount)),
            _ => None,
        })
        .collect();
    assert_eq!(
        wards,
        [
            (Status::Shell, 10),
            (Status::Stoneskin, 10),
            (Status::Stoneskin, 15),
            (Status::Shell, 5)
        ]
    );
}

/// re778: a companion's statuses as the party list shows them (owned
/// status ids, the HUD's order): a monster move's Stun and MND Down, Baleful
/// Gaze's petrification and Sleep, each gone when it ends.
#[test]
fn companion_statuses_are_listed_by_owned_id() {
    let mut h = field("Hill Lizard");
    assert!(h.state.friendly_status_ids(1).is_empty());
    let now = h.state.clock.ticks();
    for (status, potency) in [
        (Status::MndDown, 10),
        (Status::Stun, 0),
        (Status::Petrification, 0),
        (Status::Sleep, 0),
    ] {
        h.state
            .monster_statuses
            .afflict(1, Fx::Status(status), now, 120, potency);
    }
    assert_eq!(h.state.friendly_status_ids(1), [2, 7, 10, 141]);
    assert!(h.state.friendly_status_ids(2).is_empty());
    assert!(h.state.circuits_stunned(crate::pets::Recipient::Companion(
        crate::party::Member::decode(1).unwrap()
    )));
    h.state.monster_statuses.expire(now + 120);
    assert!(h.state.friendly_status_ids(1).is_empty());
}

/// A species the authored table does not hold uses a move of the family
/// LandSandBoat's skill list gives it (`monster_skills::derived`): a
/// Forest Tiger at its threshold spends its TP on one of list 242's moves.
#[test]
fn a_species_outside_the_authored_table_uses_a_derived_move() {
    let family = crate::monster_skills::table()
        .family_of("Forest Tiger")
        .unwrap();
    assert_eq!(family, "lsb:242");
    // Jugner Forest's own Forest Tiger (a field spawn's entity id).
    const TIGER: u32 = 0x0106_8041;
    assert!(crate::field_spawns::spawn(TIGER).is_some());
    // The same species as a mission's authored opponent keeps its
    // authored behaviour: no derived family.
    let authored = field("Forest Tiger");
    assert!(super::monster_skill_actions::derived_family(&authored.state, RABBIT).is_none());
    for seed in 0..6u64 {
        let mut h = field_with(TIGER, "Forest Tiger");
        h.state.health.hp = 999.min(h.state.resource_caps().hp);
        for _ in 0..seed {
            h.advance(1. / 60.).unwrap();
        }
        h.state
            .monster_tp
            .credit(TIGER, crate::monster_skills::THRESHOLD);
        let mut used = false;
        for _ in 0..1800 {
            h.advance(1. / 60.).unwrap();
            if h.state.monster_tp.uses(TIGER) == 1 {
                used = true;
                break;
            }
        }
        assert!(used, "the tiger never used its TP (seed {seed})");
        assert!(h.state.monster_tp.amount(TIGER) < crate::monster_skills::THRESHOLD);
        // A damaging move's result names a move of the tiger's family.
        for (skill, _) in moves(&h) {
            assert_eq!(skill.definition().family, family);
            assert_eq!(
                skill.definition().basis,
                crate::monster_skills::derived::BASIS
            );
        }
    }
}

/// An ordinary monster an area plan holds itself is one of the zone's field
/// monsters of its name: it uses their TP moves and counts for the zone's
/// training regime. Entity 0x01064006 is no field spawn's.
#[test]
fn a_plans_own_monster_is_one_of_its_zones_kind() {
    use crate::regimes as rg;
    assert!(crate::field_spawns::spawn(RABBIT).is_none());
    let mut h = field("Scarab Beetle");
    assert!(super::monster_skill_actions::derived_family(&h.state, RABBIT).is_some());
    h.state.health.hp = h.state.resource_caps().hp;
    h.state
        .monster_tp
        .credit(RABBIT, crate::monster_skills::THRESHOLD);
    assert!((0..1800).any(|_| {
        h.advance(1. / 60.).unwrap();
        h.state.monster_tp.uses(RABBIT) == 1
    }));
    // Page 3 of West Ronfaure's book: five Scarab Beetles and a Funguar.
    h.state.regime = Some(rg::Active::new(rg::page(100, 3).unwrap()));
    super::regime_actions::defeat(&mut h.state, true, RABBIT);
    assert_eq!(h.state.regime.unwrap().killed, [1, 0, 0, 0]);
}
