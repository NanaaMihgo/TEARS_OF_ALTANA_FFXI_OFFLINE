//! Actual native song releases with qualified prior Bard levels/scroll supply
//! on the defined analytical field. No job, quest, owned-art or package claim.
use super::*;
use crate::{
    bard_catalog::{self as catalog, Element, SongId},
    bard_music::{Aim, Source},
    pets::Target,
};
const ENEMY: u32 = 0x0107c006;
fn fixture(available: bool) -> Authority {
    bard_actions::tests::enfeebling_fixture(75, true, true, available)
}
fn send(h: &mut Authority, command: Command) -> bool {
    h.request(Request {
        sequence: h.next_sequence(),
        command,
    })
    .unwrap()
}
fn step(h: &mut Authority, n: u32) {
    for _ in 0..n {
        h.advance(1. / 60.).unwrap();
    }
}
fn learn(h: &mut Authority, id: u16) {
    let song = SongId::new(id).unwrap();
    let item = crate::bard_items::scroll(song).unwrap();
    assert!(h.state.inventory.add(item, 1));
    assert!(send(h, Command::LearnBardSong(song)));
    assert_eq!(h.state.inventory.count(item), 0);
}
fn cast(h: &mut Authority, id: u16) -> crate::bard_runtime::Pending {
    assert!(send(
        h,
        Command::CastBardSong {
            song: SongId::new(id).unwrap(),
            target: BardTarget::Hostile(Target::Enemy(ENEMY))
        }
    ));
    h.state.bard_runtime.pending(Source::Player).unwrap()
}

#[test]
fn bard_enfeebling_actual_eight_native_threnodies_use_payload_element_and_no_damage() {
    for id in 454..=461 {
        let mut h = fixture(true);
        learn(&mut h, id);
        let p = cast(&mut h, id);
        let mut v1 = fixture(false);
        assert!(v1.preflight_restore(h.checkpoint()).is_err());
        let hp = h.state.practice.unwrap().enemy_hp;
        step(&mut h, u32::from(p.remaining));
        assert_eq!(h.state.practice.unwrap().enemy_hp, hp);
        assert_eq!(h.state.bard_effects.counters().1, 1);
        assert!(h.state.bard_runtime.pending(Source::Player).is_none());
        let d = catalog::definition(p.quote.song);
        let affected = d.affected_element.unwrap();
        assert_ne!(affected, d.cast_element);
        for element in Element::ALL {
            assert_eq!(
                bard_enfeebling_actions::element_bonus(&h.state, Target::Enemy(ENEMY), element),
                if element == affected {
                    p.quote.power as i16
                } else {
                    0
                }
            );
        }
        assert_eq!(
            bard_enfeebling_actions::element_bonus(&h.state, Target::Enemy(ENEMY + 1), affected),
            0
        );
        assert!(v1.restore(h.checkpoint()).is_err());
        h.preflight_restore(h.checkpoint()).unwrap();
    }
}

#[test]
fn bard_enfeebling_actual_alternate_threnody_replaces_and_expiry_restores_inert_compatibility() {
    let mut h = fixture(true);
    learn(&mut h, 454);
    learn(&mut h, 455);
    let first = cast(&mut h, 454);
    step(&mut h, u32::from(first.remaining));
    assert!(
        bard_enfeebling_actions::element_bonus(&h.state, Target::Enemy(ENEMY), Element::Fire) > 0
    );
    let second = cast(&mut h, 455);
    step(&mut h, u32::from(second.remaining));
    assert_eq!(
        bard_enfeebling_actions::element_bonus(&h.state, Target::Enemy(ENEMY), Element::Fire),
        0
    );
    assert!(
        bard_enfeebling_actions::element_bonus(&h.state, Target::Enemy(ENEMY), Element::Ice) > 0
    );
    let cp = h.checkpoint();
    let mut cold = fixture(true);
    cold.restore(cp.clone()).unwrap();
    step(&mut cold, second.quote.duration);
    assert!(cold.state.bard_effects.harmful_songs().next().is_none());
    assert_eq!(
        bard_enfeebling_actions::element_bonus(&cold.state, Target::Enemy(ENEMY), Element::Ice),
        0
    );
    assert_eq!(cold.state.bard_knowledge, cp.bard_knowledge);
    let finished = cold.checkpoint();
    let mut v1 = fixture(false);
    v1.restore(finished.clone()).unwrap();
    assert_eq!(v1.checkpoint(), finished);
}

#[test]
fn bard_enfeebling_actual_native_finale_without_buff_consumes_release_without_training_or_replay() {
    let mut h = fixture(true);
    learn(&mut h, 462);
    let book = h.state.bard_knowledge;
    let p = cast(&mut h, 462);
    let Aim::Hostile(key) = p.aim else {
        unreachable!()
    };
    let before = h.state.practice.unwrap();
    step(&mut h, u32::from(p.remaining));
    assert_eq!(h.state.practice.unwrap().enemy_hp, before.enemy_hp);
    assert_eq!(h.state.bard_knowledge, book);
    assert_eq!(h.state.bard_effects.counters().1, 1);
    assert!(h.state.bard_effects.harmful_songs().next().is_none());
    assert!(!h
        .state
        .bard_effects
        .hostile_release_fresh(key, p.origin)
        .unwrap());
    assert!(
        h.state
            .bard_runtime
            .song_recast(Source::Player, p.quote.song)
            > 0
    );
    assert!(h.state.battle.entries().iter().any(|e| matches!(e.kind,
        crate::battle::Kind::BardSongResolved {song,applied:false,..} if song==p.quote.song)));
    let finished = h.checkpoint();
    let mut v1 = fixture(false);
    v1.restore(finished.clone()).unwrap();
    assert_eq!(v1.checkpoint(), finished);
}

#[test]
fn bard_enfeebling_old_policy_keeps_new_families_and_unsupported_sleep_elegy_gated_atomically() {
    let mut v1 = fixture(false);
    learn(&mut v1, 454);
    learn(&mut v1, 462);
    for id in [454, 462] {
        let cp = v1.checkpoint();
        assert!(!send(
            &mut v1,
            Command::CastBardSong {
                song: SongId::new(id).unwrap(),
                target: BardTarget::Hostile(Target::Enemy(ENEMY))
            }
        ));
        assert_eq!(v1.checkpoint(), cp);
    }
    let mut h = fixture(true);
    for id in [376, 463, 421, 422, 438, 464, 465, 466, 468, 469] {
        let cp = h.checkpoint();
        assert!(!send(
            &mut h,
            Command::CastBardSong {
                song: SongId::new(id).unwrap(),
                target: BardTarget::Hostile(Target::Enemy(ENEMY))
            }
        ));
        assert_eq!(h.checkpoint(), cp);
    }
    assert!(crate::job_access::enabled(crate::jobs::Job::Bard));
}
