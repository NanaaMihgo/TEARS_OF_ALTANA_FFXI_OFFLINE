//! Actual Requiem requests on analytical defined encounter fixtures. Prior
//! levels/cap history and scroll supply are explicit inputs, not earned Bard
//! admission/acquisition, native appearance or package acceptance.
use super::*;
use crate::{
    bard_catalog::SongId,
    bard_knowledge::Skill,
    bard_music::{Aim, Origin, Source},
    pets::Target,
};
const ENEMY: u32 = 0x0107c006;
fn fixture(available: bool) -> Authority {
    bard_actions::tests::hostile_fixture(75, true, true, available)
}
fn song(id: u16) -> SongId {
    SongId::new(id).unwrap()
}
fn send(h: &mut Authority, command: Command) -> bool {
    h.request(Request {
        sequence: h.next_sequence(),
        command,
    })
    .unwrap()
}
fn step(h: &mut Authority, ticks: u16) {
    for _ in 0..ticks {
        h.advance(1. / 60.).unwrap();
    }
}
fn learn(h: &mut Authority, id: u16) {
    let item = crate::bard_items::scroll(song(id)).unwrap();
    assert!(h.state.inventory.add(item, 1));
    assert!(send(h, Command::LearnBardSong(song(id))));
    assert_eq!(h.state.inventory.count(item), 0);
}
fn cast(h: &mut Authority, id: u16) -> crate::bard_runtime::Pending {
    let target = BardTarget::Hostile(Target::Enemy(ENEMY));
    assert_eq!(h.state.bard_song_blocker(song(id), target), None);
    assert!(send(
        h,
        Command::CastBardSong {
            song: song(id),
            target
        }
    ));
    h.state.bard_runtime.pending(Source::Player).unwrap()
}
fn key(p: crate::bard_runtime::Pending) -> crate::bard_music::Key {
    let Aim::Hostile(k) = p.aim else {
        panic!("not actual hostile aim");
    };
    k
}
fn resolutions(h: &Authority) -> usize {
    h.state
        .battle
        .entries()
        .iter()
        .filter(|e| matches!(e.kind, crate::battle::Kind::BardSongResolved { .. }))
        .count()
}
#[test]
fn bard_hostile_all_six_actual_requiems_pay_release_and_pulse_without_tp_or_free_admission_damage()
{
    for id in 368..=373 {
        let mut h = fixture(true);
        learn(&mut h, id);
        let mp = h.state.magic.mana;
        let tp = h.state.tactical.amount();
        let skills = h.state.bard_knowledge;
        let p = cast(&mut h, id);
        let initial = h.state.practice.unwrap().enemy_hp;
        assert!(h.state.auto_attack.is_none());
        assert_eq!(
            h.state.bard_runtime.song_recast(Source::Player, song(id)),
            p.quote.recast
        );
        assert_eq!(h.state.magic.mana, mp);
        assert_eq!(h.state.tactical.amount(), tp);
        assert_eq!(h.state.bard_effects.counters().1, 0);
        assert_eq!(h.state.bard_knowledge, skills);
        step(&mut h, p.remaining);
        assert_eq!(h.state.practice.unwrap().enemy_hp, initial);
        assert_eq!(h.state.bard_effects.counters().1, 1);
        assert_eq!(resolutions(&h), 1);
        let feedback = h
            .state
            .battle
            .entries()
            .iter()
            .find(|e| matches!(e.kind, crate::battle::Kind::BardSongResolved { .. }))
            .unwrap()
            .kind
            .line();
        assert!(feedback.contains(crate::bard_catalog::definition(song(id)).name));
        assert!(feedback.contains("applied"));
        assert!(!feedback.contains("divisor"));
        assert_eq!(
            h.state.bard_effects.harmful_songs().collect::<Vec<_>>(),
            vec![(key(p), song(id))]
        );
        assert_eq!(
            h.state.bard_knowledge.raw(Skill::Singing),
            skills.raw(Skill::Singing) + 1
        );
        let trained = h.state.bard_knowledge;
        step(&mut h, 179);
        assert_eq!(h.state.practice.unwrap().enemy_hp, initial);
        let before_tp = h.state.tactical.amount();
        step(&mut h, 1);
        assert_eq!(h.state.practice.unwrap().enemy_hp, initial - p.quote.power);
        // Ordinary incoming enemy swings have their own TP policy; the DOT
        // pulse itself adds none. Check the actual same-frame event contacts.
        let incoming = h.state.battle.entries().iter().any(|e| {
            e.tick == h.state.clock.ticks()
                && matches!(
                    e.kind,
                    crate::battle::Kind::Hit {
                        outgoing: false,
                        amount: 1..,
                        ..
                    }
                )
        });
        if !incoming {
            assert_eq!(h.state.tactical.amount(), before_tp);
        }
        assert_eq!(h.state.bard_knowledge, trained);
        assert_eq!(h.state.bard_effects.counters().1, 1);
        assert_eq!(resolutions(&h), 1);
        h.preflight_restore(h.checkpoint()).unwrap();
    }
}

#[test]
fn bard_hostile_pending_and_relative_pulse_cold_restore_are_exact_and_old_catalog_refuses_active_work(
) {
    let mut h = fixture(true);
    learn(&mut h, 373);
    let p = cast(&mut h, 373);
    step(&mut h, 31);
    let cp = h.checkpoint();
    // A save does not hold that the target had not noticed the cast yet.
    h.state.aggro.rouse(ENEMY);
    let mut cold = fixture(true);
    cold.restore(cp.clone()).unwrap();
    let mut old = fixture(false);
    let untouched = old.checkpoint();
    assert!(old.restore(cp.clone()).unwrap_err().contains("Bard"));
    assert_eq!(old.checkpoint(), untouched);
    for _ in 0..p.remaining - 31 + 137 {
        step(&mut h, 1);
        step(&mut cold, 1);
        assert_eq!(h.checkpoint(), cold.checkpoint());
    }
    let active = h.checkpoint();
    assert!(old.preflight_restore(active.clone()).is_err());
    let mut phase = fixture(true);
    phase.restore(active.clone()).unwrap();
    let initial = h.state.practice.unwrap().enemy_hp;
    step(&mut h, 42);
    step(&mut phase, 42);
    assert_eq!(h.state.practice.unwrap().enemy_hp, initial);
    step(&mut h, 1);
    step(&mut phase, 1);
    assert_eq!(h.checkpoint(), phase.checkpoint());
    assert_eq!(h.state.practice.unwrap().enemy_hp, initial - p.quote.power);
    let paused = h.checkpoint();
    assert!(send(&mut h, Command::TogglePause));
    step(&mut h, 300);
    assert_eq!(h.checkpoint(), paused);
    assert!(send(&mut h, Command::TogglePause));
    assert_eq!(h.state.bard_effects.counters().1, 1);
}

#[test]
fn bard_hostile_weaker_release_and_full_resist_claim_once_without_training_or_later_replay() {
    let mut h = fixture(true);
    learn(&mut h, 373);
    learn(&mut h, 368);
    let high = cast(&mut h, 373);
    step(&mut h, high.remaining);
    let trained = h.state.bard_knowledge;
    let low = cast(&mut h, 368);
    step(&mut h, low.remaining);
    assert_eq!(h.state.bard_knowledge, trained);
    assert_eq!(h.state.bard_effects.counters().1, 2);
    assert_eq!(
        h.state.bard_effects.harmful_songs().collect::<Vec<_>>(),
        vec![(key(high), song(373))]
    );
    assert!(!h
        .state
        .bard_effects
        .hostile_release_fresh(key(low), low.origin)
        .unwrap());
    assert!(!h
        .state
        .bard_effects
        .apply_hostile(key(low), low.origin, low.quote, 1)
        .unwrap());
    assert_eq!(resolutions(&h), 2);

    let mut miss = fixture(true);
    learn(&mut miss, 368);
    // Qualified analytical prior draws choose a full-resist boundary. The
    // actual request/release must consume exactly ONE further saved draw.
    loop {
        let mut probe = miss.state.bard_effects;
        if probe.sample_percentile().unwrap() == 99 {
            break;
        }
        miss.state.bard_effects.sample_percentile().unwrap();
    }
    let draws = miss.state.bard_effects.counters().1;
    let before = miss.state.bard_knowledge;
    let p = cast(&mut miss, 368);
    step(&mut miss, p.remaining);
    assert_eq!(miss.state.bard_effects.counters().1, draws + 1);
    assert!(miss.state.bard_effects.harmful_songs().next().is_none());
    assert_eq!(miss.state.bard_knowledge, before);
    assert!(!miss
        .state
        .bard_effects
        .hostile_release_fresh(key(p), p.origin)
        .unwrap());
    assert!(
        miss.state
            .bard_runtime
            .song_recast(Source::Player, song(368))
            > 0
    );
    let cp = miss.checkpoint();
    let mut old = fixture(false);
    old.restore(cp.clone()).unwrap();
    assert_eq!(
        old.checkpoint(),
        cp,
        "inert marks and paid recasts remain old-catalog history"
    );
}

#[test]
fn bard_hostile_pending_movement_interrupt_keeps_paid_clock_and_invalid_lives_never_roll() {
    for invalid in [false, true] {
        let mut h = fixture(true);
        learn(&mut h, 368);
        let p = cast(&mut h, 368);
        if invalid {
            // Explicit actual-life retirement: the native Round is no longer
            // active. No successor or arbitrary actor is allowed to inherit it.
            h.state.practice = None;
        } else {
            assert!(send(
                &mut h,
                Command::Input {
                    movement: Vec2::X,
                    yaw: 0.
                }
            ));
        }
        step(&mut h, 1);
        assert!(h.state.bard_runtime.pending(Source::Player).is_none());
        assert_eq!(
            h.state.bard_runtime.song_recast(Source::Player, song(368)),
            0
        );
        assert_eq!(h.state.bard_effects.counters().1, 0);
        assert!(h.state.bard_effects.harmful_songs().next().is_none());
        if invalid {
            assert!(!h.state.bard_effects.keys().any(|k| k == key(p)));
        }
    }
}

#[test]
fn bard_hostile_actual_dot_fatal_awards_once_retires_life_and_refuses_foreign_or_ended_restore() {
    let mut h = fixture(true);
    learn(&mut h, 373);
    let p = cast(&mut h, 373);
    step(&mut h, p.remaining);
    let active = h.checkpoint();
    let mut dead = active.clone();
    dead.practice.as_mut().unwrap().enemy_hp = 0;
    assert!(h.preflight_restore(dead.clone()).is_err());
    let mut wrong = active.clone();
    let key = key(p);
    wrong.bard_effects.retire(key);
    let k = wrong
        .bard_effects
        .ensure_key(Target::Enemy(ENEMY), (key.scene, key.population))
        .unwrap();
    let enemy = Origin {
        source: Source::Enemy(k),
        serial: p.origin.serial + 1,
    };
    assert!(wrong
        .bard_effects
        .apply_hostile(k, enemy, p.quote, 1)
        .unwrap());
    assert!(h
        .preflight_restore(wrong.clone())
        .unwrap_err()
        .contains("Bard"));
    // Analytical HP deficit makes the next ACTUAL relative pulse fatal. No
    // direct damage, forced outcome, forged reward or victory callback is used.
    h.state.practice.as_mut().unwrap().enemy_hp = 1;
    let wins = h.state.progression.wins;
    step(&mut h, 180);
    assert_eq!(
        h.state.practice.unwrap().outcome,
        crate::practice::Outcome::Won
    );
    assert_eq!(h.state.progression.wins, wins + 1);
    assert!(!h.state.bard_effects.keys().any(|k| k == key));
    let paid = h.checkpoint();
    let mut cold = fixture(true);
    cold.restore(paid.clone()).unwrap();
    step(&mut cold, 240);
    assert_eq!(cold.state.progression.wins, wins + 1);
    assert_eq!(cold.state.bard_effects.counters().1, 1);
}

#[test]
fn bard_hostile_other_families_and_wrong_sides_remain_gated_without_changes() {
    let mut h = fixture(true);
    for id in [376, 463, 421, 422, 454, 455, 462] {
        let before = h.checkpoint();
        assert!(h
            .state
            .bard_song_blocker(song(id), BardTarget::Hostile(Target::Enemy(ENEMY)))
            .is_some());
        assert!(!send(
            &mut h,
            Command::CastBardSong {
                song: song(id),
                target: BardTarget::Hostile(Target::Enemy(ENEMY))
            }
        ));
        assert_eq!(h.checkpoint(), before);
    }
    learn(&mut h, 368);
    let before = h.checkpoint();
    assert!(!send(
        &mut h,
        Command::CastBardSong {
            song: song(368),
            target: BardTarget::Party
        }
    ));
    assert_eq!(h.checkpoint(), before);
}

#[test]
fn bard_hostile_exhausted_draw_keeps_ready_paid_cast_and_malformed_life_refuses_atomically() {
    let mut exhausted = fixture(true);
    learn(&mut exhausted, 368);
    let mut bytes = exhausted.state.bard_effects.encode().unwrap();
    bytes[32..40].copy_from_slice(&u64::MAX.to_le_bytes());
    exhausted.state.bard_effects = crate::bard_effects::Field::decode(&bytes).unwrap();
    let before = exhausted.checkpoint();
    assert!(!send(
        &mut exhausted,
        Command::CastBardSong {
            song: song(368),
            target: BardTarget::Hostile(Target::Enemy(ENEMY))
        }
    ));
    assert_eq!(
        exhausted.checkpoint(),
        before,
        "exhaustion before admission must grant and spend nothing"
    );
    let mut h = fixture(true);
    learn(&mut h, 368);
    let p = cast(&mut h, 368);
    step(&mut h, p.remaining - 1);
    // Explicit canonical counter-exhaustion fault input, not an ordinary save
    // migration or a way to manufacture a random gameplay outcome.
    let mut bytes = h.state.bard_effects.encode().unwrap();
    bytes[32..40].copy_from_slice(&u64::MAX.to_le_bytes());
    h.state.bard_effects = crate::bard_effects::Field::decode(&bytes).unwrap();
    let book = h.state.bard_knowledge;
    assert!(h
        .advance(1. / 60.)
        .unwrap_err()
        .contains("counter exhausted"));
    let pending = h.state.bard_runtime.pending(Source::Player).unwrap();
    assert_eq!(pending.remaining, 0);
    assert_eq!(pending.origin, p.origin);
    assert!(h.state.bard_runtime.song_recast(Source::Player, song(368)) > 0);
    assert_eq!(h.state.bard_knowledge, book);
    assert_eq!(h.state.bard_effects.encode().unwrap(), bytes);
    assert_eq!(resolutions(&h), 0);
    h.preflight_restore(h.checkpoint()).unwrap();

    let mut missing = h.checkpoint();
    missing.bard_effects.retire(key(p));
    let before = h.checkpoint();
    assert!(h.restore(missing.clone()).is_err());
    assert_eq!(h.checkpoint(), before);
}

#[test]
fn bard_hostile_inert_legacy_capacity_is_previewed_readonly_and_retired_at_actual_admission() {
    let mut h = fixture(true);
    learn(&mut h, 368);
    let area = h.state.area.as_ref().unwrap();
    let world = (area.binding().scene, area.identity());
    for id in 1..=11 {
        h.state
            .bard_effects
            .ensure_key(Target::Enemy(0x02000000 + id), world)
            .unwrap();
    }
    let before = h.checkpoint();
    assert_eq!(h.state.bard_effects.keys().count(), 11);
    h.preflight_restore(before.clone()).unwrap();
    assert_eq!(
        h.state
            .bard_song_blocker(song(368), BardTarget::Hostile(Target::Enemy(ENEMY))),
        None
    );
    assert_eq!(
        h.checkpoint(),
        before,
        "blocker previews must not erase history or advance allocators"
    );
    let p = cast(&mut h, 368);
    assert_eq!(
        h.state.bard_effects.keys().collect::<Vec<_>>(),
        vec![key(p)]
    );
    assert_eq!(key(p).epoch, 12);
    assert_eq!(h.state.bard_effects.counters().1, 0);
    assert_eq!(h.state.bard_knowledge, before.bard_knowledge);
    step(&mut h, p.remaining);
    assert_eq!(h.state.bard_effects.counters().1, 1);
    h.preflight_restore(h.checkpoint()).unwrap();
}

#[test]
fn bard_hostile_actual_native_pulse_wakes_sleep_and_samples_bind_break_only_once() {
    use crate::spellbook::Spell;
    let mut h = bard_actions::tests::hostile_fixture(75, true, true, true);
    assert_eq!(
        h.state.party_battle.order(),
        crate::party_battle::Order::Hold
    );
    // Qualified prior adoption of the existing shared enmity policy. The
    // following ordinary song must claim and damage its actual native ledger.
    let career = h.state.career;
    let physical = h.state.party_battle.physical;
    let abilities = h.state.tactical.abilities;
    assert!(h
        .state
        .party_abilities
        .adopt(career, physical, abilities, true)
        .unwrap());
    learn(&mut h, 373);
    let p = cast(&mut h, 373);
    assert_eq!(h.state.enmity.entry(ENEMY, 0), Some((1, 0)));
    step(&mut h, p.remaining + 179);
    // Explicit retained ordinary-control prerequisites. Actual positive HP
    // damage on the next frame must wake Sleep and make one Bind attempt.
    assert!(h
        .state
        .battle_group
        .controls
        .apply(ENEMY, Spell::SleepII, 1));
    assert!(h.state.battle_group.controls.apply(ENEMY, Spell::Bind, 1));
    let mut expected = h.state.tactical.skills;
    let breaks = expected.roll(50);
    let hp = h.state.practice.unwrap().enemy_hp;
    let (ce, ve) = h.state.enmity.entry(ENEMY, 0).unwrap();
    step(&mut h, 1);
    assert_eq!(h.state.practice.unwrap().enemy_hp, hp - p.quote.power);
    assert!(!h
        .state
        .mixed
        .control
        .asleep(&h.state.battle_group.controls, ENEMY));
    assert_eq!(
        h.state
            .mixed
            .control
            .bound(&h.state.battle_group.controls, ENEMY),
        !breaks
    );
    assert_eq!(
        h.state.enmity.entry(ENEMY, 0),
        Some((
            ce + p.quote.power * 2,
            ve.saturating_sub(1) + p.quote.power * 6
        ))
    );
    assert_eq!(
        h.state.tactical.skills, expected,
        "one DOT HP debit must not reroll Bind"
    );
    h.preflight_restore(h.checkpoint()).unwrap();
}

#[test]
fn bard_hostile_actual_defeat_prepared_recovery_and_retry_preserve_costs_and_mint_a_new_life() {
    let mut h = bard_actions::tests::hostile_fixture(35, true, true, true);
    if h.state
        .career
        .party()
        .is_active(crate::party::Member::SanDoriaHealer)
    {
        assert!(send(
            &mut h,
            Command::DismissCompanion(crate::party::Member::SanDoriaHealer)
        ));
    }
    learn(&mut h, 368);
    let first = cast(&mut h, 368);
    step(&mut h, first.remaining);
    let learned = h.state.bard_knowledge;
    // Explicit prior wound; the ordinary enemy swing and KO execute in the
    // authority. Campaign Respawn is a Host intent, followed below by the real
    // candidate builder and checked restore on this analytical same-area host.
    // This does not prove durable home travel or its native route.
    h.state.health.hp = 1;
    let career = h.state.career;
    h.state
        .practice
        .as_mut()
        .unwrap()
        .sync_character(career, 1)
        .unwrap();
    for _ in 0..900 {
        if h.state.health.hp == 0 {
            break;
        }
        step(&mut h, 1);
    }
    assert_eq!(
        h.state.health.hp,
        0,
        "round={:?}; pose={:?}; reach={}; events={:?}",
        h.state.practice,
        h.state.area_motion.pose(ENEMY),
        combat_reachable(&h.state),
        h.state.battle.entries()
    );
    assert!(h.state.bard_effects.harmful_songs().next().is_none());
    assert!(!h.state.bard_effects.keys().any(|k| k == key(first)));
    assert_eq!(h.state.bard_knowledge, learned);
    let paid = h.state.bard_runtime.song_recast(Source::Player, song(368));
    assert!(paid > 0);
    h.preflight_restore(h.checkpoint()).unwrap();
    assert!(send(&mut h, Command::Respawn));
    assert_eq!(
        h.state.health.hp, 0,
        "campaign Respawn waits for checked Host arrival"
    );
    let candidate = h.recovered_checkpoint().unwrap();
    h.preflight_restore(candidate.clone()).unwrap();
    h.restore(candidate.clone()).unwrap();
    assert!(h.state.health.hp > 0);
    assert_eq!(
        h.state.bard_runtime.song_recast(Source::Player, song(368)),
        paid
    );
    assert_eq!(h.state.bard_knowledge, learned);
    let recovered = h.checkpoint();
    assert!(!send(
        &mut h,
        Command::CastBardSong {
            song: song(368),
            target: BardTarget::Hostile(Target::Enemy(ENEMY))
        }
    ));
    assert_eq!(h.checkpoint(), recovered);
    let mut cold = bard_actions::tests::hostile_fixture(35, true, true, true);
    cold.restore(recovered.clone()).unwrap();
    // The recovery builder selects its checked source spawn. Walk the actual
    // motor back across this analytical floor while the paid recast matures;
    // never assume recovery left the player beside the enemy.
    for _ in 0..6000 {
        let delta = -cold.state.player.position.xz();
        let ready = cold
            .state
            .bard_runtime
            .song_recast(Source::Player, song(368))
            == 0;
        if delta.length() < 0.2 && ready {
            break;
        }
        let movement = if delta.length() < 0.2 {
            Vec2::ZERO
        } else {
            Vec2::new(delta.x, -delta.y).normalize()
        };
        assert!(send(&mut cold, Command::Input { movement, yaw: 0. }));
        step(&mut cold, 1);
    }
    assert!(send(
        &mut cold,
        Command::Input {
            movement: Vec2::ZERO,
            yaw: 0.
        }
    ));
    assert!(cold.state.player.position.xz().length() < 0.2);
    assert_eq!(
        cold.state
            .bard_runtime
            .song_recast(Source::Player, song(368)),
        0
    );
    let retry = cast(&mut cold, 368);
    assert!(key(retry).epoch > key(first).epoch);
    assert_ne!(retry.origin, first.origin);
    assert_eq!(
        cold.state.bard_effects.counters().1,
        1,
        "retry admission never rolls"
    );
    step(&mut cold, retry.remaining);
    assert_eq!(cold.state.bard_effects.counters().1, 2);
    assert!(cold
        .state
        .bard_effects
        .harmful_songs()
        .any(|(k, _)| k == key(retry)));
    cold.preflight_restore(cold.checkpoint()).unwrap();
}

#[test]
fn bard_enemy_requiem_on_player_pulses_actual_damage_through_the_shared_path() {
    use crate::bard_music::{Aim, Capture, Source};
    let mut h = fixture(true);
    let area = h.state.area.as_ref().unwrap();
    let world = (area.binding().scene, area.identity());
    // A genuine enemy cast through the runtime's real enemy channel.
    let enemy = bard_fx!(h.state)
        .ensure_key(Target::Enemy(ENEMY), world)
        .unwrap();
    assert!(h.state.bard_runtime.bind_enemy(enemy).unwrap());
    let player = bard_fx!(h.state)
        .ensure_key(Target::Friendly(crate::pets::Recipient::Player), world)
        .unwrap();
    let capture = Capture {
        main_bard: true,
        level: 75,
        singing: 270,
        instrument_skill: 0,
        instrument: None,
        charisma: 60,
        ranks: [0; 9],
        magic_haste: 0,
        soul_voice: false,
        nightingale: false,
        troubadour: false,
        pianissimo: false,
    };
    let quote = crate::bard_music::quote(song(368), capture).unwrap();
    assert!(h
        .state
        .bard_runtime
        .begin(Source::Enemy(enemy), world, quote, Aim::Hostile(player))
        .unwrap());
    for _ in 0..quote.casting {
        h.state.bard_runtime.tick();
    }
    let p = h
        .state
        .bard_runtime
        .take_ready(Source::Enemy(enemy))
        .unwrap()
        .expect("released enemy cast");
    assert!(bard_fx!(h.state)
        .apply_hostile(player, p.origin, p.quote, 1)
        .unwrap());
    // Actual frames: the Requiem pulses on the player through hurt_player.
    let seq = h.state.battle.entries().back().map_or(0, |e| e.sequence);
    let hp = h.state.health.hp;
    step(&mut h, 400);
    let pulses: Vec<_> = h
        .state
        .battle
        .entries()
        .iter()
        .filter(|e| e.sequence > seq)
        .filter_map(|e| match e.kind {
            crate::battle::Kind::BardSongDamage {
                target: Target::Friendly(crate::pets::Recipient::Player),
                amount,
            } => Some(amount),
            _ => None,
        })
        .collect();
    assert!(!pulses.is_empty(), "enemy Requiem pulses on the player");
    assert!(pulses.iter().all(|n| *n > 0));
    assert!(h.state.health.hp < hp);
}

/// The singer engages the player: its round is active, as in a trial.
fn engaged(mut h: Authority) -> Authority {
    assert!(send(&mut h, Command::SelectTarget(Some(ENEMY))));
    assert!(send(&mut h, Command::Engage));
    assert!(send(&mut h, Command::SetAutoAttack(false)));
    assert!(bard_hostile_actions::native_live(&h.state, ENEMY));
    h
}
fn enemy_capture() -> crate::bard_music::Capture {
    crate::bard_music::Capture {
        main_bard: true,
        level: 75,
        singing: 270,
        instrument_skill: 0,
        instrument: None,
        charisma: 60,
        ranks: [0; 9],
        magic_haste: 0,
        soul_voice: false,
        nightingale: false,
        troubadour: false,
        pianissimo: false,
    }
}
fn enemy_source(h: &Authority) -> Source {
    Source::Enemy(
        h.state
            .bard_runtime
            .enemy_key()
            .expect("bound enemy singer"),
    )
}
fn player_resolutions(h: &Authority, id: u16) -> Vec<(Option<u8>, bool)> {
    h.state
        .battle
        .entries()
        .iter()
        .filter_map(|e| match e.kind {
            crate::battle::Kind::BardSongResolved {
                song: s,
                target: Target::Friendly(crate::pets::Recipient::Player),
                divisor,
                applied,
            } if s == song(id) => Some((divisor, applied)),
            _ => None,
        })
        .collect()
}

#[test]
fn bard_enemy_driver_begins_pays_recast_and_releases_requiem_on_the_player_with_its_own_draw() {
    let mut h = engaged(fixture(true));
    let quote = crate::bard_music::quote(song(368), enemy_capture()).unwrap();
    let draws = h.state.bard_effects.counters().1;
    assert!(bard_enemy_actions::begin(&mut h.state, ENEMY, quote).unwrap());
    let source = enemy_source(&h);
    assert_eq!(
        h.state.bard_runtime.song_recast(source, song(368)),
        quote.recast
    );
    // Busy: a second begin is refused without a second payment.
    assert!(!bard_enemy_actions::begin(&mut h.state, ENEMY, quote).unwrap());
    let seq = h.state.battle.entries().back().map_or(0, |e| e.sequence);
    step(&mut h, quote.casting);
    assert!(h.state.bard_runtime.pending(source).is_none());
    let resolved = player_resolutions(&h, 368);
    assert_eq!(resolved.len(), 1, "exactly one release");
    assert!(resolved[0].0.is_some(), "the player's own resistance draw");
    assert_eq!(h.state.bard_effects.counters().1, draws + 1);
    assert!(resolved[0].1, "authored draw lands");
    assert!(h
        .state
        .bard_effects
        .expanded(&h.state.mixed.bard)
        .harmful_songs()
        .any(
            |(k, s)| k.target == Target::Friendly(crate::pets::Recipient::Player) && s == song(368)
        ));
    let hp = h.state.health.hp;
    step(&mut h, 400);
    assert!(h.state.battle.entries().iter().any(|e| e.sequence > seq
        && matches!(
            e.kind,
            crate::battle::Kind::BardSongDamage {
                target: Target::Friendly(crate::pets::Recipient::Player),
                amount: 1..
            }
        )));
    assert!(h.state.health.hp < hp);
}

#[test]
fn bard_enemy_driver_interruption_and_ko_cancel_without_refund() {
    let quote = crate::bard_music::quote(song(368), enemy_capture()).unwrap();
    // Interruption through the shared enemy-cast cancel (Lullaby, stun, ...).
    let mut h = engaged(fixture(true));
    assert!(bard_enemy_actions::begin(&mut h.state, ENEMY, quote).unwrap());
    let source = enemy_source(&h);
    step(&mut h, 1);
    pet_actions::cancel_enemy_cast(&mut h.state, ENEMY);
    assert!(h.state.bard_runtime.pending(source).is_none());
    assert!(
        h.state.bard_runtime.song_recast(source, song(368)) > 0,
        "no refund"
    );
    step(&mut h, quote.casting);
    assert!(player_resolutions(&h, 368).is_empty());
    // KO of the singer: reconcile cancels; the paid recast stays.
    let mut h = engaged(fixture(true));
    assert!(bard_enemy_actions::begin(&mut h.state, ENEMY, quote).unwrap());
    let source = enemy_source(&h);
    h.state.practice.as_mut().unwrap().enemy_hp = 0;
    bard_enemy_actions::reconcile(&mut h.state);
    assert!(h.state.bard_runtime.pending(source).is_none());
    assert_eq!(
        h.state.bard_runtime.song_recast(source, song(368)),
        quote.recast
    );
    assert!(!bard_enemy_actions::interrupt(&mut h.state, ENEMY + 1));
}

#[test]
fn bard_enemy_driver_refuses_unconsumed_families_before_payment() {
    let mut h = engaged(fixture(true));
    let before = h.checkpoint();
    // A self buff has no native modifier consumer yet; a Lullaby on the
    // player has no player sleep consumer. Neither binds, keys nor pays.
    for id in [394, 376] {
        let quote = crate::bard_music::quote(song(id), enemy_capture()).unwrap();
        assert!(bard_enemy_actions::begin(&mut h.state, ENEMY, quote).is_err());
        assert_eq!(h.checkpoint(), before);
    }
}

#[test]
fn bard_enemy_finale_dispels_the_players_own_song() {
    let mut h = bard_actions::tests::enfeebling_fixture(75, true, true, true);
    // The player's own Minuet first.
    let item = crate::bard_items::scroll(song(394)).unwrap();
    assert!(h.state.inventory.add(item, 1));
    assert!(send(&mut h, Command::LearnBardSong(song(394))));
    let mut h = engaged(h);
    assert!(send(
        &mut h,
        Command::CastBardSong {
            song: song(394),
            target: BardTarget::Party
        }
    ));
    let p = h.state.bard_runtime.pending(Source::Player).unwrap();
    step(&mut h, p.remaining + 1);
    let mine = |h: &Authority| {
        h.state
            .bard_effects
            .beneficial_songs()
            .filter(|(t, _)| {
                *t == crate::bard_effects::BuffTarget::Friendly(crate::pets::Recipient::Player)
            })
            .count()
    };
    assert_eq!(mine(&h), 1);
    let finale = crate::bard_music::quote(song(462), enemy_capture()).unwrap();
    assert!(bard_enemy_actions::begin(&mut h.state, ENEMY, finale).unwrap());
    step(&mut h, finale.casting);
    let resolved = player_resolutions(&h, 462);
    assert_eq!(resolved.len(), 1);
    assert!(resolved[0].1, "authored draw dispels");
    assert_eq!(mine(&h), 0);
}

#[test]
fn bard_enemy_song_on_the_player_and_pending_enemy_cast_restore_cold_and_exact() {
    let mut h = engaged(fixture(true));
    let quote = crate::bard_music::quote(song(368), enemy_capture()).unwrap();
    assert!(bard_enemy_actions::begin(&mut h.state, ENEMY, quote).unwrap());
    // Pending enemy work restores exactly.
    let cp = h.checkpoint();
    h.preflight_restore(cp.clone()).unwrap();
    step(&mut h, quote.casting);
    assert_eq!(player_resolutions(&h, 368).len(), 1);
    // A landed enemy Requiem on the player restores and keeps pulsing in parity.
    let cp = h.checkpoint();
    let mut cold = fixture(true);
    cold.restore(cp.clone()).unwrap();
    assert_eq!(cold.checkpoint(), cp);
    step(&mut h, 200);
    step(&mut cold, 200);
    assert_eq!(h.checkpoint(), cold.checkpoint());
}

#[test]
fn bard_enemy_requiem_on_a_ko_player_retires_and_the_save_restores() {
    let mut h = engaged(fixture(true));
    let quote = crate::bard_music::quote(song(368), enemy_capture()).unwrap();
    assert!(bard_enemy_actions::begin(&mut h.state, ENEMY, quote).unwrap());
    step(&mut h, quote.casting);
    assert_eq!(player_resolutions(&h, 368), vec![(Some(1), true)]);
    h.state.health.hp = 0;
    step(&mut h, 1);
    assert!(!h
        .state
        .bard_effects
        .expanded(&h.state.mixed.bard)
        .harmful_songs()
        .any(|(k, _)| k.target == Target::Friendly(crate::pets::Recipient::Player)));
    h.preflight_restore(h.checkpoint()).unwrap();
}
