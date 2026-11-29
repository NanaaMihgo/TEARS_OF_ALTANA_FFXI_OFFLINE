//! Actual paid Requiem and PET lifetime consumers on an analytical field.
//! Typed prior Bard/cap history and called-pet admission are prerequisites,
//! not original acquisition, ordinary Bard admission or a packaged encounter.
use super::*;
use crate::{
    bard_catalog::SongId,
    bard_music::{Aim, Source},
    bard_runtime::Pending,
    battle::{Kind, Source as BattleSource},
    jobs::Job,
    pets::{Admission, Benefit, Owner, Recipient, Status, Target},
    spellbook::Spell,
};

const OWNER: u32 = 0x0107c006;
const REQUIEM: u16 = 373;

fn song() -> SongId {
    SongId::new(REQUIEM).unwrap()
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
fn spawn(h: &mut Authority, hp: Option<u16>) -> Recipient {
    let level = crate::melee_skills::foe_level(h.state.practice.unwrap());
    let (scene, population) = pet_actions::scene(&h.state);
    let mut admission =
        Admission::called(Owner::Hostile(OWNER), 2, level, scene, population).unwrap();
    // Explicit prior resources: a living called rabbit, with a nonzero TP
    // balance so periodic damage cannot hide an accidental TP grant or debit.
    admission.tp = 321;
    if let Some(hp) = hp {
        admission.hp = hp;
    }
    assert!(h.state.pets.hostile_mut().admit(admission).unwrap());
    assert!(h
        .state
        .pets
        .hostile_mut()
        .place(scene, population, Vec3::X * 1.2, 0.));
    // Retained prior Stun isolates pet melee while all ordinary native frames
    // still execute. Stay alone is insufficient: hostile AI selects Attack.
    assert!(h
        .state
        .pets
        .hostile_mut()
        .apply_status(Status::Stun, 10000, 1));
    let generation = h.state.pets.hostile().generation();
    h.state.selected_hostile_pet = Some((OWNER, generation));
    h.state.selected_target = None;
    Recipient::HostilePet {
        owner: OWNER,
        generation,
    }
}
fn fixture(hp: Option<u16>) -> (Authority, Recipient) {
    let mut h = bard_actions::tests::hostile_fixture(75, true, true, true);
    let item = crate::bard_items::scroll(song()).unwrap();
    assert!(h.state.inventory.add(item, 1));
    assert!(send(&mut h, Command::LearnBardSong(song())));
    assert_eq!(h.state.inventory.count(item), 0);
    assert!(send(&mut h, Command::SelectTarget(Some(OWNER))));
    assert!(send(&mut h, Command::Engage));
    assert!(send(&mut h, Command::SetAutoAttack(false)));
    // The real encounter adapter and a native frame settle population/motion
    // before the separately typed analytical hostile pet prerequisite.
    step(&mut h, 1);
    let recipient = spawn(&mut h, hp);
    (h, recipient)
}
fn begin(h: &mut Authority, recipient: Recipient) -> Pending {
    let target = bard_actions::BardTarget::Hostile(Target::Friendly(recipient));
    assert_eq!(h.state.bard_song_blocker(song(), target), None);
    assert!(send(
        h,
        Command::CastBardSong {
            song: song(),
            target
        }
    ));
    let pending = h.state.bard_runtime.pending(Source::Player).unwrap();
    assert_eq!(pending.quote.song, song());
    assert!(matches!(pending.aim, Aim::Hostile(key) if key.target == Target::Friendly(recipient)));
    assert_eq!(
        h.state.bard_runtime.song_recast(Source::Player, song()),
        pending.quote.recast
    );
    pending
}
fn finish(h: &mut Authority, recipient: Recipient) -> Pending {
    let pending = begin(h, recipient);
    let hp = h.state.pets.hostile().hp();
    let owner_hp = h.state.practice.unwrap().enemy_hp;
    let draws = h.state.bard_effects.counters().1;
    step(h, pending.remaining);
    assert!(h.state.bard_runtime.pending(Source::Player).is_none());
    assert_eq!(h.state.bard_effects.counters().1, draws + 1);
    assert_eq!(h.state.pets.hostile().hp(), hp);
    assert_eq!(h.state.practice.unwrap().enemy_hp, owner_hp);
    assert!(h
        .state
        .battle
        .entries()
        .iter()
        .any(|entry| matches!(entry.kind,
        Kind::BardSongResolved { song: actual, target, divisor: Some(1), applied: true }
            if actual == song() && target == Target::Friendly(recipient))));
    assert!(!h
        .state
        .battle
        .entries()
        .iter()
        .any(|entry| matches!(entry.kind, Kind::BardSongDamage { .. })));
    pending
}
fn pulse_amount(h: &Authority, recipient: Recipient) -> Vec<u16> {
    h.state
        .battle
        .entries()
        .iter()
        .filter_map(|entry| match entry.kind {
            Kind::BardSongDamage { target, amount } if target == Target::Friendly(recipient) => {
                Some(amount)
            }
            _ => None,
        })
        .collect()
}

#[test]
fn bard_hostile_requiem_pet_pulse_retains_phase_and_generation_through_continue() {
    let (mut h, recipient) = fixture(None);
    let pending = finish(&mut h, recipient);
    let Aim::Hostile(key) = pending.aim else {
        unreachable!()
    };
    let hp = h.state.pets.hostile().hp();
    let pet_tp = h.state.pets.hostile().tp();
    let owner_hp = h.state.practice.unwrap().enemy_hp;
    step(&mut h, 73);
    h.preflight_restore(h.checkpoint()).unwrap();
    let (mut continued, _) = fixture(None);
    continued.restore(h.checkpoint()).unwrap();
    assert_eq!(continued.state.pets.hostile().recipient(), Some(recipient));
    assert!(continued
        .state
        .bard_effects
        .keys()
        .any(|actual| actual == key));
    for _ in 0..106 {
        step(&mut h, 1);
        step(&mut continued, 1);
        assert_eq!(continued.state.pets.hostile(), h.state.pets.hostile());
        assert_eq!(
            continued.state.bard_effects.encode().unwrap(),
            h.state.bard_effects.encode().unwrap()
        );
    }
    assert_eq!(continued.state.pets.hostile().hp(), hp);
    for host in [&mut h, &mut continued] {
        host.state.battle = Default::default();
        let tp = host.state.tactical.amount();
        step(host, 1);
        // This exact relative pulse frame has no native strike contribution.
        // Earlier native enemy frames were not frozen or replaced.
        assert!(!host.state.battle.entries().iter().any(|entry| matches!(
            entry.kind,
            Kind::Hit {
                source: BattleSource::Strike,
                ..
            }
        )));
        assert_eq!(host.state.tactical.amount(), tp);
        assert_eq!(host.state.pets.hostile().tp(), pet_tp);
        assert_eq!(host.state.pets.hostile().hp(), hp - pending.quote.power);
        assert_eq!(host.state.practice.unwrap().enemy_hp, owner_hp);
        assert_eq!(pulse_amount(host, recipient), vec![pending.quote.power]);
        assert_eq!(host.state.bard_effects.counters().1, 1);
        host.preflight_restore(host.checkpoint()).unwrap();
    }
    assert_eq!(continued.state.pets.hostile(), h.state.pets.hostile());
    assert_eq!(
        continued.state.bard_effects.encode().unwrap(),
        h.state.bard_effects.encode().unwrap()
    );
    assert!(crate::job_access::enabled(Job::Bard));
}

#[test]
fn bard_hostile_requiem_absorbed_pet_pulse_preserves_sleep_positive_damage_wakes() {
    let (mut h, recipient) = fixture(None);
    let pending = finish(&mut h, recipient);
    assert!(h
        .state
        .pets
        .hostile_mut()
        .apply_status(Status::Sleep, 1000, 1));
    assert!(h.state.pets.hostile_mut().apply_benefit(Benefit {
        spell: Some(Spell::Stoneskin),
        remaining: 18000,
        pool: pending.quote.power,
    }));
    let hp = h.state.pets.hostile().hp();
    let tp = h.state.pets.hostile().tp();
    let owner_hp = h.state.practice.unwrap().enemy_hp;
    h.state.battle = Default::default();
    step(&mut h, 179);
    assert_eq!(h.state.pets.hostile().hp(), hp);
    assert_eq!(
        h.state.pets.hostile().benefit(Spell::Stoneskin).pool,
        pending.quote.power
    );
    step(&mut h, 1);
    assert_eq!(pulse_amount(&h, recipient), vec![0]);
    assert_eq!(h.state.pets.hostile().hp(), hp);
    assert!(h.state.pets.hostile().remaining(Status::Sleep) > 0);
    assert_eq!(
        h.state.pets.hostile().benefit(Spell::Stoneskin),
        Benefit::default()
    );
    assert_eq!(h.state.pets.hostile().tp(), tp);
    h.preflight_restore(h.checkpoint()).unwrap();
    h.state.battle = Default::default();
    step(&mut h, 179);
    assert!(h.state.pets.hostile().remaining(Status::Sleep) > 0);
    assert_eq!(h.state.pets.hostile().hp(), hp);
    step(&mut h, 1);
    assert_eq!(pulse_amount(&h, recipient), vec![pending.quote.power]);
    assert_eq!(h.state.pets.hostile().hp(), hp - pending.quote.power);
    assert_eq!(h.state.pets.hostile().remaining(Status::Sleep), 0);
    assert_eq!(h.state.pets.hostile().tp(), tp);
    assert_eq!(h.state.practice.unwrap().enemy_hp, owner_hp);
    h.preflight_restore(h.checkpoint()).unwrap();
}

#[test]
fn bard_hostile_requiem_pet_death_has_no_owner_reward_or_successor_damage() {
    let (mut h, recipient) = fixture(Some(1));
    let pending = finish(&mut h, recipient);
    let Aim::Hostile(key) = pending.aim else {
        unreachable!()
    };
    let owner_hp = h.state.practice.unwrap().enemy_hp;
    let career = h.state.career;
    let wallet = h.state.wallet;
    let inventory = h.state.inventory;
    let wins = h.state.progression.wins;
    h.state.battle = Default::default();
    step(&mut h, 180);
    assert_eq!(pulse_amount(&h, recipient), vec![1]);
    assert!(!h.state.pets.hostile().present());
    assert!(h.state.practice.unwrap().active());
    assert_eq!(h.state.practice.unwrap().enemy_hp, owner_hp);
    assert_eq!(h.state.career, career);
    assert_eq!(h.state.wallet, wallet);
    assert_eq!(h.state.inventory, inventory);
    assert_eq!(h.state.progression.wins, wins);
    assert!(!h.state.bard_effects.keys().any(|actual| actual == key));
    h.preflight_restore(h.checkpoint()).unwrap();
    let successor = spawn(&mut h, None);
    assert_ne!(successor, recipient);
    let hp = h.state.pets.hostile().hp();
    let owner_hp = h.state.practice.unwrap().enemy_hp;
    let draws = h.state.bard_effects.counters().1;
    // Focused stale-lifetime fault injection only: re-present an already paid
    // pulse carrying its original authenticated key/origin. No new cast or
    // direct effect application supplies the successor with a Requiem.
    bard_hostile_actions::pulse(&mut h.state, key, pending.quote.power, pending.origin, true)
        .unwrap();
    assert_eq!(h.state.pets.hostile().hp(), hp);
    assert_eq!(h.state.practice.unwrap().enemy_hp, owner_hp);
    assert_eq!(h.state.bard_effects.counters().1, draws);
    step(&mut h, 180);
    assert_eq!(h.state.pets.hostile().recipient(), Some(successor));
    assert_eq!(h.state.pets.hostile().hp(), hp);
    assert_eq!(h.state.career, career);
    assert_eq!(h.state.wallet, wallet);
    assert_eq!(h.state.progression.wins, wins);
    h.preflight_restore(h.checkpoint()).unwrap();
}

#[test]
fn bard_hostile_requiem_pending_generation_loss_retains_cost_and_never_rolls() {
    let (mut h, recipient) = fixture(None);
    let pending = begin(&mut h, recipient);
    let Aim::Hostile(key) = pending.aim else {
        unreachable!()
    };
    step(&mut h, 1);
    let paid = h.state.bard_runtime.song_recast(Source::Player, song());
    let owner_hp = h.state.practice.unwrap().enemy_hp;
    h.state.pets.hostile_mut().retire();
    let successor = spawn(&mut h, None);
    assert_ne!(successor, recipient);
    let hp = h.state.pets.hostile().hp();
    let checkpoint = h.checkpoint();
    assert!(h.preflight_restore(checkpoint.clone()).is_err());
    assert_eq!(h.checkpoint(), checkpoint);
    step(&mut h, 1);
    assert!(h.state.bard_runtime.pending(Source::Player).is_none());
    assert_eq!(
        h.state.bard_runtime.song_recast(Source::Player, song()),
        paid - 1
    );
    assert_eq!(h.state.bard_effects.counters().1, 0);
    assert!(!h.state.bard_effects.keys().any(|actual| actual == key));
    assert_eq!(h.state.pets.hostile().recipient(), Some(successor));
    assert_eq!(h.state.pets.hostile().hp(), hp);
    assert_eq!(h.state.practice.unwrap().enemy_hp, owner_hp);
    step(&mut h, pending.remaining);
    assert_eq!(h.state.bard_effects.counters().1, 0);
    assert_eq!(h.state.pets.hostile().hp(), hp);
    assert_eq!(h.state.practice.unwrap().enemy_hp, owner_hp);
    assert!(!h.state.battle.entries().iter().any(|entry| matches!(
        entry.kind,
        Kind::BardSongResolved { .. } | Kind::BardSongDamage { .. }
    )));
    h.preflight_restore(h.checkpoint()).unwrap();
}
