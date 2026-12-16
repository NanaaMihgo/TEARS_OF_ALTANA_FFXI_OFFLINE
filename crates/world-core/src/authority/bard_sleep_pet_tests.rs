//! Actual paid Foe releases on exact hostile PET generations. Called-pet
//! resources and analytical poses are qualified prerequisites, not Bard/job
//! acquisition, native art or package acceptance. Damage/Cure leaf probes are
//! explicitly producer-isolated and do not claim a second player job admission.
use super::*;
use crate::{
    bard_catalog::SongId,
    bard_music::{Aim, Key, Source},
    pets::{Admission, Benefit, Owner, Recipient, Status, Target},
    puppetmaster_damage::{DamageFlavor, IncomingV2, PacketRole},
    puppetmaster_effects::{AttackKind, DamageKind, Incoming},
    spellbook::Spell,
};

const OWNER: u32 = 0x01064006;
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
fn spawn(h: &mut Authority, injured: bool) -> Recipient {
    let level = crate::melee_skills::foe_level(h.state.practice.unwrap());
    let (scene, population) = pet_actions::scene(&h.state);
    let mut prior = Admission::called(Owner::Hostile(OWNER), 2, level, scene, population).unwrap();
    prior.tp = 321;
    if injured {
        prior.hp -= 5;
    }
    assert!(h.state.pets.hostile_mut().admit(prior).unwrap());
    let point = h.state.player.position + Vec3::X * 1.2;
    assert!(h
        .state
        .pets
        .hostile_mut()
        .place(scene, population, point, 0.));
    h.state
        .pets
        .hostile_mut()
        .enmity_recipient(Recipient::Player, 1, 3)
        .unwrap();
    h.state.pets.hostile().recipient().unwrap()
}
fn sleeping(injured: bool) -> (Authority, Recipient, Key) {
    let mut h = bard_sleep_tests::fixture(true);
    let song = SongId::new(crate::bard_sleep::FOE).unwrap();
    let item = crate::bard_items::scroll(song).unwrap();
    assert!(h.state.inventory.add(item, 1));
    assert!(send(&mut h, Command::LearnBardSong(song)));
    assert!(send(&mut h, Command::SelectTarget(Some(OWNER))));
    assert!(send(&mut h, Command::Engage));
    engage_actions::act(&mut h);
    assert!(send(&mut h, Command::SetAutoAttack(false)));
    step(&mut h, 1);
    let recipient = spawn(&mut h, injured);
    let target = BardTarget::Hostile(Target::Friendly(recipient));
    assert_eq!(h.state.bard_song_blocker(song, target), None);
    assert!(send(&mut h, Command::CastBardSong { song, target }));
    let paid = h.state.bard_runtime.pending(Source::Player).unwrap();
    let Aim::Hostile(key) = paid.aim else {
        panic!("actual hostile PET aim");
    };
    assert_eq!(key.target, Target::Friendly(recipient));
    // This prior native status expires at the real PET free-action boundary
    // immediately before Foe releases. Ordinary AI then admits real melee at
    // valid contact range; Foe must cancel it without refunding its recovery.
    assert!(h
        .state
        .pets
        .hostile_mut()
        .apply_status(Status::Stun, paid.remaining, 1));
    let hp = h.state.pets.hostile().hp();
    let tp = h.state.pets.hostile().tp();
    let owner_hp = h.state.practice.unwrap().enemy_hp;
    step(&mut h, paid.remaining);
    assert!(h.state.bard_effects.sleep(key) > 0);
    assert_eq!(h.state.pets.hostile().remaining(Status::Sleep), 0);
    assert_eq!(h.state.pets.hostile().remaining(Status::Stun), 0);
    assert!(h.state.pets.hostile().pending().is_none());
    assert!(
        h.state.pets.hostile().recovery() > 0,
        "actual admitted melee recovery remains paid"
    );
    assert_eq!(h.state.pets.hostile().hp(), hp);
    assert_eq!(h.state.pets.hostile().tp(), tp);
    assert_eq!(h.state.practice.unwrap().enemy_hp, owner_hp);
    assert!(h.state.bard_runtime.pending(Source::Player).is_none());
    assert_eq!(
        h.state.bard_runtime.song_recast(Source::Player, song),
        paid.quote.recast - paid.remaining
    );
    (h, recipient, key)
}
fn contact(h: &mut Authority, amount: u16) -> u16 {
    let pet = h.state.pets.hostile();
    let event = h.state.clock.ticks().saturating_add(1);
    pet_actions::apply_pet_damage_v2(
        &mut h.state,
        pet,
        IncomingV2 {
            base: Incoming {
                source: Some(Target::Friendly(Recipient::Player)),
                action: Spell::Stone as u16,
                attack: AttackKind::Spell,
                event,
                kind: DamageKind::Magical,
                amount,
                area: false,
                retaliation: false,
            },
            flavor: DamageFlavor::Magical(Some(crate::skillchains::Element::Earth)),
            role: PacketRole::Primary,
        },
    )
    .unwrap()
}

#[test]
fn bard_sleep_pet_actual_release_cancels_melee_keeps_clocks_and_cold_then_wakes_only_actual_hp() {
    let (mut h, recipient, key) = sleeping(false);
    let cp = Box::new(h.checkpoint());
    let mut cold = bard_sleep_tests::fixture(true);
    cold.restore((*cp).clone()).unwrap();
    let mut absent = bard_sleep_tests::fixture(false);
    let before = Box::new(absent.checkpoint());
    assert!(absent.restore((*cp).clone()).is_err());
    assert_eq!(absent.checkpoint(), *before);
    let pet = h.state.pets.hostile();
    let recovery = pet.recovery();
    step(&mut h, 20);
    step(&mut cold, 20);
    assert_eq!(h.checkpoint(), cold.checkpoint());
    assert_eq!(h.state.pets.hostile().position(), pet.position());
    assert_eq!(
        h.state.pets.hostile().recovery(),
        recovery.saturating_sub(20)
    );
    assert!(h.state.pets.hostile().pending().is_none());
    assert!(bard_sleep_actions::pet_asleep(
        &h.state,
        h.state.pets.hostile()
    ));
    assert!(bard_sleep_actions::pet_blocked(
        &h.state,
        h.state.pets.hostile()
    ));
    assert!(h.state.pets.hostile_mut().apply_benefit(Benefit {
        spell: Some(Spell::Stoneskin),
        remaining: u32::from(crate::stoneskin::DURATION),
        pool: 3,
    }));
    let draws = h.state.bard_effects.counters().1;
    let hp = h.state.pets.hostile().hp();
    assert_eq!(contact(&mut h, 0), 0);
    assert_eq!(contact(&mut h, 3), 0);
    assert_eq!(h.state.pets.hostile().hp(), hp);
    assert!(h.state.bard_effects.sleep(key) > 0);
    assert_eq!(contact(&mut h, 1), 1);
    assert_eq!(h.state.pets.hostile().hp(), hp - 1);
    assert_eq!(h.state.bard_effects.sleep(key), 0);
    assert!(!bard_sleep_actions::pet_asleep(
        &h.state,
        h.state.pets.hostile()
    ));
    assert_eq!(h.state.bard_effects.counters().1, draws);
    // A retired generation cannot lend either its sleep or its pending work
    // to a newly admitted body sharing the same native owner.
    contact(&mut h, u16::MAX);
    step(&mut h, 1);
    let next = spawn(&mut h, false);
    assert_ne!(next, recipient);
    assert!(!h.state.bard_effects.keys().any(|old| old == key));
    assert!(!bard_sleep_actions::pet_asleep(
        &h.state,
        h.state.pets.hostile()
    ));
}

#[test]
fn bard_sleep_pet_typed_priority_and_direct_cure_separate_positive_resource_pulses() {
    for strong in [Spell::SleepII, Spell::Repose] {
        let (mut h, recipient, key) = sleeping(true);
        let before = Box::new(h.checkpoint());
        assert!(!pet_actions::apply_sleep(
            &mut h.state,
            recipient,
            Spell::Sleep,
            3600,
            1
        ));
        assert_eq!(h.checkpoint(), *before);
        assert!(!pet_actions::apply_sleep(
            &mut h.state,
            recipient,
            strong,
            0,
            1
        ));
        assert_eq!(h.checkpoint(), *before);
        assert!(pet_actions::apply_sleep(
            &mut h.state,
            recipient,
            strong,
            1800,
            1
        ));
        assert_eq!(h.state.bard_effects.sleep(key), 0);
        assert_eq!(h.state.pets.hostile().remaining(Status::Sleep), 1800);
        assert!(bard_sleep_actions::lullaby_blocked(
            &h.state,
            Target::Friendly(recipient)
        ));
        let cp = h.checkpoint();
        h.preflight_restore(cp.clone()).unwrap();
        h.state.pets.hostile_mut().clear_status(Status::Sleep);
        assert!(
            !bard_sleep_actions::pet_asleep(&h.state, h.state.pets.hostile()),
            "superseded Lullaby cannot resume"
        );
    }
    let (mut h, recipient, key) = sleeping(true);
    let target = Target::Friendly(recipient);
    // Generic restoration is also the actual PTK Regen resource leaf; it must
    // retain sleep even when HP really increases. Direct Cure uses the distinct
    // producer leaf which supplies the exact positive restored amount.
    assert_eq!(
        puppetmaster_actions::heal(&mut h.state, target, 1).unwrap(),
        1
    );
    assert!(h.state.bard_effects.sleep(key) > 0);
    assert_eq!(
        puppetmaster_actions::heal_direct(&mut h.state, target, 0).unwrap(),
        0
    );
    assert!(h.state.bard_effects.sleep(key) > 0);
    assert_eq!(
        puppetmaster_actions::heal_direct(&mut h.state, target, 1).unwrap(),
        1
    );
    assert_eq!(h.state.bard_effects.sleep(key), 0);
    assert!(!bard_sleep_actions::pet_asleep(
        &h.state,
        h.state.pets.hostile()
    ));
    assert!(pet_actions::apply_sleep(
        &mut h.state,
        recipient,
        Spell::Sleep,
        3600,
        0
    ));
    assert_eq!(
        puppetmaster_actions::heal_direct(&mut h.state, target, 1).unwrap(),
        1
    );
    assert_eq!(h.state.pets.hostile().remaining(Status::Sleep), 0);
}
