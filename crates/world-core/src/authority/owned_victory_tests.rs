//! Actual paid secondary Requiem victory and retained player work. Prior typed
//! wound/control history isolates reward ownership from unrelated incoming hits;
//! it does not claim earned Bard routes, mixed admission or new save formats.
use super::*;
use crate::{
    bard_catalog::SongId,
    bard_music::Source,
    pets::Target,
    practice::{Opponent, Outcome, Round},
    spellbook::Spell,
};
const FIRST: u32 = 0x01064006;
const SECOND: u32 = 0x01064007;
const UNOWNED: u32 = 0x01064015;
fn send(h: &mut Authority, command: Command) -> bool {
    h.request(Request {
        sequence: h.next_sequence(),
        command,
    })
    .unwrap()
}
fn ticks(h: &mut Authority, n: u32) {
    for _ in 0..n {
        h.advance(1. / 60.).unwrap();
    }
}
fn learn(h: &mut Authority, id: u16) {
    let song = SongId::new(id).unwrap();
    assert!(h
        .state
        .inventory
        .add(crate::bard_items::scroll(song).unwrap(), 1));
    assert!(send(h, Command::LearnBardSong(song)));
}
fn engage(h: &mut Authority, id: u32) {
    assert!(send(h, Command::SelectTarget(Some(id))));
    assert!(send(h, Command::Engage));
    send(h, Command::SetAutoAttack(false));
    assert_eq!(h.state.practice.unwrap().opponent, Opponent::Area(id));
}
#[test]
fn owned_victory_actual_secondary_song_kill_keeps_paid_player_cast_and_cold_continue() {
    let mut h = ambient_tests::configured(75, true);
    learn(&mut h, 373);
    learn(&mut h, 378);
    assert!(send(
        &mut h,
        Command::CastBardSong {
            song: SongId::new(373).unwrap(),
            target: BardTarget::Hostile(Target::Enemy(FIRST)),
        }
    ));
    let requiem = h.state.bard_runtime.pending(Source::Player).unwrap();
    ticks(&mut h, u32::from(requiem.remaining));
    engage(&mut h, SECOND);
    // Typed prior wound and Sleep history: the actual paid Requiem pulse below
    // must perform the kill, while the other enemy cannot interrupt Paeon.
    let mut prior = h.checkpoint();
    let mut wounded = prior.ambient.enemy(FIRST).unwrap();
    wounded.enemy_hp = 1;
    prior.ambient.update_enemy(wounded).unwrap();
    assert!(prior.battle_group.controls.apply_duration(
        SECOND,
        Spell::Sleep,
        crate::control_magic::duration(Spell::Sleep)
    ));
    h.restore(prior).unwrap();
    assert!(send(
        &mut h,
        Command::CastBardSong {
            song: SongId::new(378).unwrap(),
            target: BardTarget::Party,
        }
    ));
    let paid = h.state.bard_runtime.pending(Source::Player).unwrap();
    assert!(paid.remaining > 180);
    let focus = h.state.practice.unwrap();
    let wins = h.state.progression.wins;
    ticks(&mut h, 180);
    assert_eq!(h.state.progression.wins, wins + 1);
    assert!(h.state.round_for_actor(FIRST).is_none());
    assert!(!h.state.area_combat.available(FIRST));
    let retained = h.state.bard_runtime.pending(Source::Player).unwrap();
    assert_eq!(retained.origin, paid.origin);
    assert_eq!(retained.quote, paid.quote);
    assert_eq!(retained.remaining, paid.remaining - 180);
    assert_eq!(
        h.state
            .bard_runtime
            .song_recast(Source::Player, paid.quote.song),
        paid.quote.recast - 180
    );
    assert_eq!(h.state.practice.unwrap().opponent, focus.opponent);
    assert_eq!(h.state.practice.unwrap().enemy_hp, focus.enemy_hp);
    assert!(h.state.practice.unwrap().active());
    let saved = h.checkpoint();
    let mut cold = ambient_tests::configured(75, true);
    cold.restore(saved.clone()).unwrap();
    assert_eq!(cold.checkpoint(), saved);
    ticks(&mut h, u32::from(retained.remaining));
    ticks(&mut cold, u32::from(retained.remaining));
    assert_eq!(cold.checkpoint(), h.checkpoint());
    assert_eq!(cold.state.progression.wins, wins + 1);
    assert!(cold.state.bard_runtime.pending(Source::Player).is_none());
    assert!(saved.bard_runtime.pending(Source::Player).is_some());
}

#[test]
fn owned_victory_unowned_or_live_secondary_cannot_manufacture_rewards_or_change_focus() {
    let mut h = ambient_tests::configured(75, true);
    engage(&mut h, FIRST);
    engage(&mut h, SECOND);
    let before = h.checkpoint();
    let mut foreign = Round::for_opponent(Opponent::Area(UNOWNED), before.health.hp);
    foreign.finish(Outcome::Won);
    assert!(award_control_secondary(&mut h.state, foreign).is_err());
    assert_eq!(h.checkpoint(), before);
    let live = h.state.ambient.enemy(FIRST).unwrap();
    award_control_secondary(&mut h.state, live).unwrap();
    assert_eq!(h.checkpoint(), before);
}
