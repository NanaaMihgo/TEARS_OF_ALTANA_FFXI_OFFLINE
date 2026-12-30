//! Analytical authority fixtures. Actual owned terrain and disk Continue are
//! separate acceptance gates; these tests exercise the shared runtime rules.
use super::*;
use crate::{
    battle_group::room,
    jobs::{Career, Job},
    other_nations::Nation,
    practice::Outcome,
};

fn send(host: &mut Authority, command: Command) -> bool {
    host.receive(
        &Request {
            sequence: host.next_sequence(),
            command,
        }
        .encode()
        .unwrap(),
    )
    .unwrap()
}

fn host() -> Authority {
    let area = std::sync::Arc::new(room::fixture_area());
    let mut host = Authority::new_area(
        room::fixture_world(),
        area.spawn().unwrap().xz(),
        area.binding().scene,
        area,
    )
    .unwrap();
    host.state.career =
        Career::start_campaign_encounters(Job::Warrior, crate::campaign::Campaign::SanDoria)
            .unwrap();
    host.state.health.hp = crate::resources::caps(host.state.career).hp;
    host.state.magic.clamp_to_cap(0);
    host.state
        .inventory
        .add(crate::inventory::Item::OnionSword, 1);
    host.state
        .inventory
        .equip(Some(crate::inventory::Item::OnionSword), host.state.career);
    host.state.other_nations.adopt(Nation::Windurst).unwrap();
    for _ in 0..400 {
        if nation_event_actions::battlefield(&host.state) == Some((17, 0x01092241)) {
            return host;
        }
        assert!(host
            .state
            .other_nations
            .perform_step(Nation::Windurst)
            .is_some());
    }
    panic!("fixture could not reach Saintly Invitation admission");
}

fn assert_saved_eq(left: &Checkpoint, right: &Checkpoint) {
    if left == right {
        return;
    }
    let mut fields = Vec::new();
    macro_rules! changed {
        ($($field:ident),* $(,)?) => { $(if left.$field != right.$field { fields.push(stringify!($field)); })* };
    }
    changed!(
        area_identity,
        area_motion,
        area_combat,
        position,
        heading,
        walked,
        motion,
        clock,
        practice,
        battle_group,
        other_nations,
        health,
        magic,
        tactical,
        career,
        party_battle,
        enmity,
        progression,
        real_magic,
        poison,
        inventory
    );
    let round = |cp: &Checkpoint| {
        cp.practice.map(|r| {
            (
                r.opponent.npc_id(),
                r.outcome,
                r.player_hp,
                r.enemy_hp,
                r.player_swing,
                r.enemy_swing,
                r.cooldown,
                r.cycle_ticks,
            )
        })
    };
    panic!(
        "saved checkpoints differ; named fields={fields:?}, ticks={:?}/{:?}, heading={}/{}, round={:?}/{:?}; unlisted fields may also differ",
        left.clock.ticks(),
        right.clock.ticks(),
        left.heading,
        right.heading,
        round(left),
        round(right)
    );
}

fn place_room_actor(host: &mut Authority, id: u32, position: Vec3) {
    let mut motion = host.state.area_motion.encode();
    // The encoder emits complete 32-byte rows. as_chunks_mut requires Rust1.88,
    // so retain the project's Rust1.87 MSRV with an explicit complete-row check.
    let rows = &mut motion[16..];
    assert_eq!(rows.len() % 32, 0);
    for row in rows.chunks_mut(32) {
        if u32::from_le_bytes(row[..4].try_into().unwrap()) == id {
            for (offset, value) in [(8, position.x), (12, position.y), (16, position.z)] {
                row[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
            }
        }
    }
    host.state.area_motion = crate::area_motion::Motion::decode(&motion).unwrap();
    host.state
        .npcs
        .iter_mut()
        .find(|npc| npc.id == id)
        .unwrap()
        .position = position;
}

fn admitted() -> Authority {
    let mut host = host();
    assert!(send(&mut host, Command::Interact));
    assert_eq!(host.state.battlefield_entry_blocker(), None);
    assert!(send(&mut host, Command::EnterBattlefield));
    arena_actions::begin(&mut host.state).unwrap();
    host
}

#[test]
fn saintly_authority_promotion_engagement_stop_and_cold_checkpoint_restore() {
    let mut h = admitted();
    h.state.player.position = Vec3::new(-141., -56., -204.);
    for _ in 0..2 {
        let round = h.state.practice.as_mut().unwrap();
        round.enemy_hp = 0;
        round.finish(Outcome::Won);
        award_victory(&mut h.state).unwrap();
        h.advance(1. / 60.).unwrap();
    }
    assert_eq!(h.state.practice.unwrap().opponent.npc_id(), 0x01092009);
    h.advance(1. / 60.).unwrap();
    assert!(h.state.battle_group.active());
    assert!(h.state.practice.unwrap().active());
    assert!(send(&mut h, Command::SelectTarget(Some(0x01092009))));
    assert_eq!(h.state.encounter_target_blocker(0x01092009), None);
    assert_eq!(h.state.engage_blocker(), Some("Attack target beyond 10m"));
    // Pursuit brings the real body into attack range; shared room membership
    // does not relax the separate ten-metre engagement distance.
    place_room_actor(&mut h, 0x01092009, Vec3::new(-141., -56., -206.));
    assert_eq!(h.state.engage_blocker(), None);
    assert!(send(&mut h, Command::Engage));
    let checkpoint = h.checkpoint();
    let mut fresh = host();
    fresh.restore(checkpoint.clone()).unwrap();
    assert_saved_eq(&fresh.checkpoint(), &checkpoint);
    // Continue clears transient target/auto-attack intent by design. Reissue
    // the ordinary controls before comparing simulation with the live host.
    assert_eq!(fresh.state.auto_attack, None);
    assert!(send(&mut fresh, Command::SelectTarget(Some(0x01092009))));
    assert!(send(&mut fresh, Command::Engage));
    assert_saved_eq(&fresh.checkpoint(), &checkpoint);
    // A fresh graph and host with identical intent produce the same next tick.
    h.advance(1. / 60.).unwrap();
    fresh.advance(1. / 60.).unwrap();
    assert_saved_eq(&fresh.checkpoint(), &h.checkpoint());

    // Place the actual Juu body at a legal room point outside its own home16
    // disk, using the trusted fixture codec. It must remain restorable after
    // failure retires the formation reference.
    place_room_actor(&mut fresh, 0x01092009, Vec3::new(-141., -56., -204.));
    fresh.state.player.position = fresh.state.spawn;
    let hp = fresh.state.health.hp;
    let wins = fresh.state.progression.wins;
    fresh.advance(1. / 60.).unwrap();
    assert!(!fresh.state.battle_group.active());
    assert_eq!(fresh.state.practice.unwrap().outcome, Outcome::Stopped);
    assert_eq!(fresh.state.health.hp, hp);
    assert_eq!(fresh.state.progression.wins, wins);
    let terminal = fresh.checkpoint();
    let mut resumed = host();
    resumed.restore(terminal.clone()).unwrap();
    assert_saved_eq(&resumed.checkpoint(), &terminal);
    let before = resumed.checkpoint();
    let mut forged = terminal;
    forged.position = Vec3::new(-141., -50., -204.);
    // Ground validation independently refuses an overlapping higher floor.
    assert!(resumed.restore(forged).is_err());
    assert_saved_eq(&resumed.checkpoint(), &before);
}

#[test]
fn saintly_disconnected_room_rejects_admission_before_mutating_character_or_actors() {
    let mut h = host();
    h.state.collision = std::sync::Arc::new(CollisionWorld::new([
        [
            [-200., -56., -260.],
            [200., -56., 220.],
            [200., -56., -260.],
        ],
        [
            [-200., -56., -260.],
            [-200., -56., 220.],
            [200., -56., 220.],
        ],
        [
            [-140., -56., -260.],
            [-140., -50., -260.],
            [-140., -50., -180.],
        ],
        [
            [-140., -56., -260.],
            [-140., -50., -180.],
            [-140., -56., -180.],
        ],
    ]));
    assert!(send(&mut h, Command::Interact));
    // Cheap UI eligibility remains available; the explicit admission command
    // owns the expensive connected-floor proof.
    assert_eq!(h.state.battlefield_entry_blocker(), None);
    let before = h.checkpoint();
    assert!(!send(&mut h, Command::EnterBattlefield));
    assert_saved_eq(&h.checkpoint(), &before);
    assert!(h.state.battle.entries().iter().any(|e| matches!(e.kind,
        crate::battle::Kind::PassageBlocked(message) if message.contains("disconnected"))));
}
