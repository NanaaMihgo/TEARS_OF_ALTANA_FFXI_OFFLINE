//! Bounded attachment-consumer laboratories. Earned components/attachments,
//! trained skill, initial resources, live maneuvers and initial saved RNG are
//! explicit fixture inputs. Every observed contact below uses the real paid
//! PET channel, actual targeting and normal damage/mitigation delivery. These
//! cases do not claim original acquisition, native coefficient fidelity or a
//! gameplay playthrough. Canonical disk phase/Continue proof belongs to host.
use super::puppetmaster_actions as old;
use super::puppetmaster_auxiliary_acceptance_tests as aux;
use super::puppetmaster_damage_integration_tests::native_fixture;
use super::puppetmaster_toolkit_actions as toolkit;
use super::*;
use crate::{
    inventory::Item,
    loadout::Slot,
    pets::{Recipient, Target},
    puppetmaster::{self as pup, Ability, Action, Frame, Head, Maneuver},
    puppetmaster_toolkit::NativeSpell,
    spellbook::Spell,
};

fn send(h: &mut Authority, command: Command) -> bool {
    let request = Request {
        sequence: h.next_sequence(),
        command,
    };
    let bytes = request.encode().unwrap();
    assert_eq!(Request::decode(&bytes).unwrap(), request);
    h.receive(&bytes).unwrap()
}
fn elapse(h: &mut Authority, ticks: u16) {
    // Paid clocks only: autonomous AI cannot choose an unrelated action during
    // a paired counterfactual. No pending result or actor HP is assigned here.
    for _ in 0..ticks {
        h.state.clock.tick();
        h.state.pets.player_mut().tick();
        h.state.pets.hostile_mut().tick();
        old::tick(&mut h.state).unwrap();
        puppetmaster_feedback_actions::tick(&mut h.state).unwrap();
        puppetmaster_circuits_actions::tick(&mut h.state).unwrap();
        puppetmaster_damage_actions::tick(&mut h.state).unwrap();
        toolkit::tick(&mut h.state).unwrap();
    }
}
fn finish(h: &mut Authority, hostile: bool) -> crate::pets::Pending {
    let remaining = old::pet(&h.state, hostile).pending().unwrap().remaining;
    elapse(h, remaining);
    let source = old::pet(&h.state, hostile);
    let paid = old::pet_mut(&mut h.state, hostile)
        .take_ready_action()
        .unwrap();
    assert_eq!(paid.remaining, 0);
    assert!(old::impact(&mut h.state, hostile, source, paid).unwrap());
    paid
}
fn hp(h: &Authority, target: Target) -> u16 {
    match target {
        Target::Friendly(r) if h.state.pets.player().admits(r) => h.state.pets.player().hp(),
        Target::Friendly(r) if h.state.pets.hostile().admits(r) => h.state.pets.hostile().hp(),
        Target::Enemy(id) => h.state.round_for_actor(id).unwrap().enemy_hp,
        _ => panic!("fixture target changed"),
    }
}
fn seed(h: &mut Authority, value: u64) {
    // A declared initial saved-stream condition, never a replacement hit roll.
    let mut bytes = h.state.tactical.skills.encode();
    bytes[16..24].copy_from_slice(&value.to_le_bytes());
    h.state.tactical.skills = crate::melee_skills::State::decode(&bytes, h.state.career).unwrap();
}
fn stacks(h: &mut Authority, element: usize, count: u8) {
    // Live maneuver eligibility is an analytical initial condition. Actual
    // shared-recast maneuver commands are independently exercised below.
    h.state.puppetmaster.player.maneuvers = [Maneuver::default(); 3];
    for slot in h
        .state
        .puppetmaster
        .player
        .maneuvers
        .iter_mut()
        .take(usize::from(count))
    {
        *slot = Maneuver {
            element: element as u8,
            remaining: pup::MANEUVER_DURATION,
        };
    }
}
fn trained_skill(h: &mut Authority, index: usize, value: u16) {
    // A declared initial learned-skill input in the frozen PUP1 codec. All
    // actual actor generations, pending actions, recasts and resources remain
    // untouched. This permits uncapped accuracy/resistance counterfactuals.
    assert!(index < 3);
    let mut bytes = h.state.puppetmaster.encode();
    let offset = 39 + index * 2;
    bytes[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
    h.state.puppetmaster = pup::State::decode(&bytes).unwrap();
    assert_eq!(h.state.puppetmaster.skills()[index], value);
}
fn fighter(h: &Authority) -> crate::physical::Fighter {
    pet_actions::fighter_with_effects(&h.state, h.state.pets.player()).unwrap()
}
fn physical(h: &mut Authority, hostile: bool, action: Action, target: Target) -> u16 {
    let before = hp(h, target);
    let mp = old::pet(&h.state, hostile).mp();
    let tp = old::pet(&h.state, hostile).tp();
    old::begin(&mut h.state, hostile, action, target).unwrap();
    let pending = old::pet(&h.state, hostile)
        .pending()
        .expect("actual paid physical channel");
    assert_eq!(pending.action, action as u16);
    assert_eq!((pending.paid_mp, pending.paid_tp), (0, 0));
    assert_eq!(
        (
            old::pet(&h.state, hostile).mp(),
            old::pet(&h.state, hostile).tp()
        ),
        (mp, tp)
    );
    finish(h, hostile);
    before.saturating_sub(hp(h, target))
}
fn paired_contact(ids: &[u16], element: usize, incoming: bool, critical: bool) {
    let mut with_ids = ids.to_vec();
    with_ids.push(2353);
    let (mut plain, plain_target) = native_fixture(Frame::Valoredge, 44, &[2353]);
    let (mut enhanced, enhanced_target) = native_fixture(Frame::Valoredge, 44, &with_ids);
    stacks(&mut plain, element, 3);
    stacks(&mut enhanced, element, 3);
    if ids == [2254, 2257] {
        // The default trained150 plus Thunder3 already reaches the95% hit
        // ceiling. Legitimately undertrained melee100 exposes Stabilizer's
        // actual accuracy consumer without assigning a hit or miss.
        trained_skill(&mut plain, 0, 100);
        trained_skill(&mut enhanced, 0, 100);
        let defender =
            pet_actions::fighter_with_effects(&plain.state, plain.state.pets.hostile()).unwrap();
        let hit_rate = |h: &Authority| {
            let source = fighter(h);
            crate::melee_skills::hit_rate(
                source.accuracy,
                defender.evasion,
                source.level,
                defender.level,
            )
        };
        assert!(plain.state.tactical.skills.enabled());
        assert!(hit_rate(&plain) > 20 && hit_rate(&plain) < hit_rate(&enhanced));
    }
    let mut found = false;
    for value in 1..=512 {
        let mut a = aux::fork(&plain);
        let mut b = aux::fork(&enhanced);
        seed(&mut a, value);
        seed(&mut b, value);
        let ta = if incoming {
            Target::Friendly(a.state.pets.player().recipient().unwrap())
        } else {
            plain_target
        };
        let tb = if incoming {
            Target::Friendly(b.state.pets.player().recipient().unwrap())
        } else {
            enhanced_target
        };
        let da = physical(&mut a, incoming, Action::Melee, ta);
        let db = physical(&mut b, incoming, Action::Melee, tb);
        if if incoming {
            da > db && da > 0
        } else {
            db > da && db > 0
        } {
            found = true;
            if critical {
                // Dynamo changes only the real critical chance; no attack,
                // accuracy, weapon damage or target defense changed.
                assert_eq!(fighter(&plain).attack, fighter(&enhanced).attack);
                assert_eq!(fighter(&plain).accuracy, fighter(&enhanced).accuracy);
                assert_eq!(fighter(&plain).damage, fighter(&enhanced).damage);
            }
            break;
        }
    }
    assert!(found, "actual paired consumer did not distinguish {ids:?}");
}

#[test]
fn puppetmaster_attachment_passive_tiers_maneuvers_optic_and_actual_contacts() {
    for (ids, element, coefficient, column) in [
        ([2239, 2241], 0, 5, 0),
        ([2246, 2249], 2, 4, 1),
        ([2254, 2257], 4, 4, 2),
        ([2251, 2253], 3, 6, 3),
    ] {
        for optic in [false, true] {
            for count in [0, 1, 3] {
                for selected in [&ids[..1], &ids[1..], &ids[..]] {
                    let baseline_ids: &[u16] = if optic { &[2353] } else { &[] };
                    let (mut base, _) = native_fixture(Frame::Valoredge, 44, baseline_ids);
                    let mut active = selected.to_vec();
                    if optic {
                        active.push(2353);
                    }
                    let (mut enhanced, _) = native_fixture(Frame::Valoredge, 44, &active);
                    stacks(&mut base, element, count);
                    stacks(&mut enhanced, element, count);
                    let a = fighter(&base);
                    let b = fighter(&enhanced);
                    let value = |f: crate::physical::Fighter| {
                        [f.attack, f.evasion, f.accuracy, f.defense][column]
                    };
                    let capacity: u16 = selected
                        .iter()
                        .map(|id| u16::from(pup::attachment(*id).unwrap().capacity))
                        .sum();
                    assert_eq!(
                        value(b) - value(a),
                        coefficient * capacity * (1 + u16::from(count)) * if optic { 2 } else { 1 },
                        "{selected:?}, stacks{count}, Optic{optic}"
                    );
                }
            }
        }
        paired_contact(&ids, element, matches!(column, 1 | 3), false);
    }
}

#[test]
fn puppetmaster_attachment_dynamo_actual_critical_delivery() {
    let (mut base, _) = native_fixture(Frame::Valoredge, 44, &[2353]);
    let (mut boosted, _) = native_fixture(Frame::Valoredge, 44, &[2351, 2353]);
    for count in [0, 1, 3] {
        stacks(&mut base, 4, count);
        stacks(&mut boosted, 4, count);
        assert_eq!(
            fighter(&boosted).critical_bonus - fighter(&base).critical_bonus,
            4 * (1 + count)
        );
    }
    paired_contact(&[2351], 4, false, true);
}

#[test]
fn puppetmaster_attachment_turbo_actual_paid_melee_cadence() {
    for (ids, count, percent) in [
        (&[][..], 0, 100),
        (&[2349][..], 0, 95),
        (&[2349][..], 3, 80),
        (&[2349, 2353][..], 3, 70),
    ] {
        let (mut h, target) = native_fixture(Frame::Valoredge, 44, ids);
        stacks(&mut h, 2, count);
        let p = h.state.pets.player();
        let base = p.melee_cycle(p.profile().unwrap().cycle);
        old::begin(&mut h.state, false, Action::Melee, target).unwrap();
        assert!(h.state.pets.player().pending().is_some());
        let expected = old::percent(base, percent).max(15);
        assert_eq!(
            h.state.pets.player().recovery(),
            expected.max(Action::Melee.windup())
        );
        let paid = finish(&mut h, false);
        assert_eq!(
            h.state.pets.player().recovery(),
            expected.max(paid.windup) - paid.windup
        );
        assert!(h.state.pets.player().pending().is_none());
    }
}

#[test]
fn puppetmaster_attachment_scope_conversion_drum_fixed_penalty_and_paid_ranged_clock() {
    for optic in [false, true] {
        for count in [0, 3] {
            let base_ids: &[u16] = if optic { &[2353] } else { &[] };
            let (mut plain, _) = native_fixture(Frame::Sharpshot, 44, base_ids);
            stacks(&mut plain, 2, count);
            let p = plain.state.pets.player();
            let f = pet_actions::fighter_without_smoke_accuracy(&plain.state, p).unwrap();
            let c = plain.state.puppetmaster;
            let expected = f
                .accuracy
                .saturating_sub(crate::physical::skill_accuracy(c.skill(
                    0,
                    p.level(),
                    old::merits(&plain.state),
                )))
                .saturating_add(crate::physical::skill_accuracy(c.skill(
                    1,
                    p.level(),
                    old::merits(&plain.state),
                )));
            assert_ne!(
                c.skills()[0],
                c.skills()[1],
                "unequal learned skills expose conversion order"
            );
            assert_eq!(
                puppetmaster_feedback_actions::source_fighter(&plain.state, false, true)
                    .unwrap()
                    .accuracy,
                expected
            );
            for drum in [false, true] {
                let mut ids = vec![2247];
                if optic {
                    ids.push(2353);
                }
                if drum {
                    ids.push(2324);
                }
                let (mut h, target) = native_fixture(Frame::Sharpshot, 44, &ids);
                stacks(&mut h, 2, count);
                let actual =
                    puppetmaster_feedback_actions::source_fighter(&h.state, false, true).unwrap();
                assert_eq!(
                    actual.accuracy,
                    expected + 10 * (1 + u16::from(count)) * if optic { 2 } else { 1 }
                        - if drum { 10 } else { 0 }
                );
                old::begin(&mut h.state, false, Action::Ranged, target).unwrap();
                assert_eq!(
                    h.state.pets.player().pending().unwrap().action,
                    Action::Ranged as u16
                );
                assert_eq!(
                    h.state.puppetmaster.player.ranged_clock,
                    if drum { 600 } else { 1200 }
                );
                let paid = finish(&mut h, false);
                assert_eq!(paid.windup, 60);
                assert_eq!(
                    h.state.puppetmaster.player.ranged_clock,
                    if drum { 540 } else { 1140 }
                );
                assert!(h.state.pets.player().pending().is_none());
            }
        }
    }
    // A real scheduler boundary outside melee reach: no alternate melee action
    // can disguise early ranged reuse. The existing decision clock is honored.
    for (ids, cadence) in [(&[][..], 1200), (&[2324][..], 600)] {
        let (mut h, target) = native_fixture(Frame::Sharpshot, 44, ids);
        // The native fixture paid Deploy before arrival. Arrival clears the
        // PET order/target but deliberately retains that real command recast.
        // Elapse it before a new actual Deploy to the selected native PET.
        let deploy_recast = h.state.puppetmaster.recast(Ability::Deploy);
        assert!(deploy_recast > 0);
        assert_eq!(
            h.state.puppetmaster_ability_blocker(Ability::Deploy),
            Some("Automaton command recovering")
        );
        elapse(&mut h, u16::try_from(deploy_recast).unwrap());
        assert_eq!(dragoon_actions::selected_target(&h.state), Some(target));
        assert_eq!(h.state.puppetmaster_ability_blocker(Ability::Deploy), None);
        assert!(send(
            &mut h,
            Command::UsePuppetmasterAbility(Ability::Deploy)
        ));
        assert_eq!(h.state.pets.player().target(), Some(target));
        let (scene, pop) = pet_actions::scene(&h.state);
        assert!(h
            .state
            .pets
            .player_mut()
            .place(scene, pop, Vec3::X * -10., 0.));
        old::begin(&mut h.state, false, Action::Ranged, target).unwrap();
        finish(&mut h, false);
        let recovery = h.state.pets.player().recovery();
        elapse(&mut h, recovery);
        assert!(h.state.puppetmaster.player.ranged_clock > 0);
        old::begin_ready_action(&mut h.state, false).unwrap();
        assert!(h.state.pets.player().pending().is_none());
        let remaining = h.state.puppetmaster.player.ranged_clock;
        elapse(&mut h, remaining.max(120));
        old::begin_ready_action(&mut h.state, false).unwrap();
        assert_eq!(
            h.state.pets.player().pending().unwrap().action,
            Action::Ranged as u16
        );
        assert_eq!(h.state.puppetmaster.player.ranged_clock, cadence);
    }
    let (mut base, target) = native_fixture(Frame::Sharpshot, 44, &[2353]);
    let (mut scope, scoped_target) = native_fixture(Frame::Sharpshot, 44, &[2247, 2353]);
    stacks(&mut base, 2, 3);
    stacks(&mut scope, 2, 3);
    let mut found = false;
    for value in 1..=256 {
        let mut a = aux::fork(&base);
        let mut b = aux::fork(&scope);
        seed(&mut a, value);
        seed(&mut b, value);
        let plain = physical(&mut a, false, Action::Ranged, target);
        let scoped = physical(&mut b, false, Action::Ranged, scoped_target);
        if plain == 0 && scoped > 0 {
            found = true;
            break;
        }
    }
    assert!(
        found,
        "actual Scope accuracy converts a miss into delivered ranged HP damage"
    );
}

#[test]
fn puppetmaster_attachment_recovery_pulses_all_tiers_optic_caps_and_no_bank() {
    for (ids, element, base_gain, hp_pulse) in [
        (&[2262][..], 6, 1, true),
        (&[2265][..], 6, 2, true),
        (&[2262, 2265][..], 6, 3, true),
        (&[2266][..], 7, 1, false),
        (&[2269][..], 7, 2, false),
        (&[2266, 2269][..], 7, 3, false),
    ] {
        for optic in [false, true] {
            for count in [0, 1, 3] {
                let mut active = ids.to_vec();
                if optic {
                    active.push(2353);
                }
                let (mut h, _) = native_fixture(Frame::Stormwaker, 44, &active);
                stacks(&mut h, element, count);
                let caps = old::effective_caps(&h.state, h.state.pets.player());
                assert_eq!(
                    (h.state.pets.player().hp(), h.state.pets.player().mp()),
                    (caps.hp, caps.mp)
                );
                assert_eq!(h.state.puppetmaster.player.pulse, 0);
                // A full-resource pulse must not bank a later instant refill.
                elapse(&mut h, 180);
                assert_eq!(
                    (h.state.pets.player().hp(), h.state.pets.player().mp()),
                    (caps.hp, caps.mp)
                );
                assert!(h.state.pets.player_mut().pay_hp_cost(50));
                assert!(h.state.pets.player_mut().spend_mp(50));
                let before = (h.state.pets.player().hp(), h.state.pets.player().mp());
                elapse(&mut h, 179);
                assert_eq!(
                    (h.state.pets.player().hp(), h.state.pets.player().mp()),
                    before
                );
                elapse(&mut h, 1);
                let gain = base_gain * (1 + u16::from(count)) * if optic { 2 } else { 1 };
                assert_eq!(
                    (
                        h.state.pets.player().hp() - before.0,
                        h.state.pets.player().mp() - before.1
                    ),
                    if hp_pulse { (gain, 0) } else { (0, gain) }
                );
                // Near the effective cap, the next real pulse clips rather
                // than widening a cap or storing excess recovery.
                h.state.pets.player_mut().heal_capped(u16::MAX, caps.hp);
                h.state
                    .pets
                    .player_mut()
                    .restore_mp_capped(u16::MAX, caps.mp);
                assert!(h.state.pets.player_mut().pay_hp_cost(1));
                assert!(h.state.pets.player_mut().spend_mp(1));
                elapse(&mut h, 180);
                assert_eq!(
                    (h.state.pets.player().hp(), h.state.pets.player().mp()),
                    if hp_pulse {
                        (caps.hp, caps.mp - 1)
                    } else {
                        (caps.hp - 1, caps.mp)
                    }
                );
                assert_eq!(old::effective_caps(&h.state, h.state.pets.player()), caps);
            }
        }
    }
}

#[test]
fn puppetmaster_attachment_pulse_pause_expiry_codec_and_retirement() {
    let (mut h, _) = native_fixture(Frame::Stormwaker, 44, &[2262, 2265, 2266, 2269, 2353]);
    // Legal initial resources and two actual-duration maneuver slots. They
    // expire on the pulse boundary; no expired Light/Dark bonus may leak.
    h.state.puppetmaster.player.maneuvers = [
        Maneuver {
            element: 6,
            remaining: 180,
        },
        Maneuver {
            element: 7,
            remaining: 180,
        },
        Maneuver::default(),
    ];
    assert!(h.state.pets.player_mut().pay_hp_cost(50));
    assert!(h.state.pets.player_mut().spend_mp(50));
    elapse(&mut h, 179);
    let before = (h.state.pets.player().hp(), h.state.pets.player().mp());
    let phase = h.state.puppetmaster.encode();
    assert!(send(&mut h, Command::TogglePause));
    h.advance(0.1).unwrap();
    assert_eq!(h.state.puppetmaster.encode(), phase);
    assert_eq!(
        (h.state.pets.player().hp(), h.state.pets.player().mp()),
        before
    );
    assert!(send(&mut h, Command::TogglePause));
    // A pure record roundtrip preserves the owed phase without earning a
    // pulse. Full ancestor/CAS/two disk Continues are independently host-owned.
    h.state.puppetmaster = pup::State::decode(&phase).unwrap();
    assert_eq!(h.state.puppetmaster.player.pulse, 179);
    elapse(&mut h, 1);
    assert_eq!(h.state.puppetmaster.player.stacks(6), 0);
    assert_eq!(h.state.puppetmaster.player.stacks(7), 0);
    assert_eq!(
        (
            h.state.pets.player().hp() - before.0,
            h.state.pets.player().mp() - before.1
        ),
        (6, 6)
    );
    elapse(&mut h, 179);
    assert_eq!(h.state.puppetmaster.player.pulse, 179);
    let caps = old::effective_caps(&h.state, h.state.pets.player());
    h.state.pets.player_mut().heal_capped(u16::MAX, caps.hp);
    let generation = h.state.pets.player().generation();
    let position = h.state.pets.player().position();
    assert!(send(
        &mut h,
        Command::UsePuppetmasterAbility(Ability::Deactivate)
    ));
    assert!(!h.state.pets.player().present());
    assert_eq!(h.state.puppetmaster.player, pup::Actor::default());
    assert!(send(
        &mut h,
        Command::EquipPuppetmasterAttachment {
            slot: 0,
            attachment: 0
        }
    ));
    assert!(send(
        &mut h,
        Command::UsePuppetmasterAbility(Ability::Activate)
    ));
    assert_ne!(h.state.pets.player().generation(), generation);
    assert_eq!(h.state.puppetmaster.player.pulse, 0);
    assert!(h
        .state
        .puppetmaster
        .player
        .maneuvers
        .iter()
        .all(|m| m.remaining == 0));
    let (scene, population) = pet_actions::scene(&h.state);
    assert!(h
        .state
        .pets
        .player_mut()
        .place(scene, population, position, 0.));
    assert!(h.state.pets.player_mut().pay_hp_cost(10));
    assert!(h.state.pets.player_mut().spend_mp(10));
    let resources = (h.state.pets.player().hp(), h.state.pets.player().mp());
    elapse(&mut h, 1);
    assert_eq!(h.state.puppetmaster.player.pulse, 1);
    assert_eq!(
        (h.state.pets.player().hp(), h.state.pets.player().mp()),
        resources,
        "retired phase179 cannot bank a pulse for the new assembly"
    );
}

fn caster_as(head: Head, ids: &[u16]) -> (Authority, Target) {
    let mut h = toolkit::tests::setup(head, ids);
    let target = toolkit::tests::hostile_mage(&mut h);
    let Target::Friendly(Recipient::HostilePet { owner, generation }) = target else {
        panic!("native hostile mage fixture");
    };
    h.state.selected_hostile_pet = Some((owner, generation));
    h.state.selected_target = None;
    assert!(send(
        &mut h,
        Command::UsePuppetmasterAbility(Ability::Deploy)
    ));
    h.state.health.hp = h.state.resource_caps().hp;
    sync_player_hp(&mut h.state);
    (h, target)
}
fn caster(ids: &[u16]) -> (Authority, Target) {
    caster_as(Head::Spiritreaver, ids)
}
fn magic_skill(h: &mut Authority, skill: u16) {
    trained_skill(h, 2, skill);
}
fn spell(
    h: &mut Authority,
    native: NativeSpell,
    target: Target,
) -> (u16, crate::puppetmaster_toolkit::Receipt) {
    let before = hp(h, target);
    let mp = h.state.pets.player().mp();
    assert!(toolkit::begin_spell(&mut h.state, false, native, target).unwrap());
    let receipt = h.state.puppetmaster_toolkit.player.pending.unwrap();
    let paid = h.state.pets.player().pending().unwrap();
    assert_eq!(paid.action, native.action());
    assert_eq!(paid.paid_mp, receipt.paid_mp);
    assert_eq!(h.state.pets.player().mp(), mp - receipt.paid_mp);
    assert!(receipt.paid_mp > 0);
    finish(h, false);
    assert!(h.state.puppetmaster_toolkit.player.pending.is_none());
    (before.saturating_sub(hp(h, target)), receipt)
}

#[test]
fn puppetmaster_attachment_ptk_scanner_tranquilizer_actual_choice_resistance_and_no_refusal_cost() {
    let (mut rejected, target) = caster_as(Head::Stormwaker, &[2244, 2353]);
    let (mut admitted, accepted_target) = caster_as(Head::Stormwaker, &[2244, 2348, 2353]);
    // Skill125 is enough for actual learned lower nukes, but falls sufficiently
    // below the level75 mage cap for Scanner to matter. No resist is injected.
    magic_skill(&mut rejected, 125);
    magic_skill(&mut admitted, 125);
    stacks(&mut rejected, 1, 1);
    stacks(&mut admitted, 1, 1);
    assert!(toolkit::candidate(&rejected.state, false).is_none());
    let intent = toolkit::candidate(&admitted.state, false)
        .expect("Tranquilizer changes actual Scanner choice");
    assert!(intent.spell.elemental());
    assert_eq!(intent.target, accepted_target);
    let before = (
        rejected.state.pets.player(),
        rejected.state.puppetmaster_toolkit,
    );
    assert!(!toolkit::begin_spell(&mut rejected.state, false, intent.spell, target).unwrap());
    assert_eq!(
        (
            rejected.state.pets.player(),
            rejected.state.puppetmaster_toolkit
        ),
        before
    );
    let (actual, paid) = spell(&mut admitted, intent.spell, accepted_target);
    assert!(actual > 0);
    // Scanner observes live Ice. The receipt's Ice field is the IceMaker
    // consumption quote, so it stays zero when IceMaker is not equipped.
    assert_eq!(admitted.state.puppetmaster.player.stacks(1), 1);
    assert_eq!((paid.ice, paid.optic), (0, 2));

    // Without Scanner, both variants pay for the exact same spell. A bounded
    // search of actual initial impact times exposes a resistance-tier boundary
    // and demonstrates larger real HP delivery from Tranquilizer, independently
    // of Scanner's decision. No divisor, roll or final damage is assigned.
    let (mut plain, plain_target) = caster(&[2353]);
    let (mut tranquil, tranquil_target) = caster(&[2348, 2353]);
    magic_skill(&mut plain, 125);
    magic_skill(&mut tranquil, 125);
    let mut found = false;
    for offset in 0..128 {
        let mut a = aux::fork(&plain);
        let mut b = aux::fork(&tranquil);
        elapse(&mut a, offset);
        elapse(&mut b, offset);
        let (da, pa) = spell(&mut a, NativeSpell::Common(Spell::Fire), plain_target);
        let (db, pb) = spell(&mut b, NativeSpell::Common(Spell::Fire), tranquil_target);
        assert_eq!(
            (pa.paid_mp, pa.windup, pa.recovery, pa.cadence),
            (pb.paid_mp, pb.windup, pb.recovery, pb.cadence)
        );
        if db > da && db > 0 {
            found = true;
            break;
        }
    }
    assert!(found, "actual Tranquilizer resistance-tier delivery");
}

#[test]
fn puppetmaster_attachment_ptk_loudspeaker_tiers_stack_and_optic_actual_spell_damage() {
    for optic in [false, true] {
        let base_ids: &[u16] = if optic { &[2353] } else { &[] };
        let (base, target) = caster(base_ids);
        let mut baseline = aux::fork(&base);
        let (plain, receipt) = spell(&mut baseline, NativeSpell::Common(Spell::Fire), target);
        assert!(plain > 0);
        let mut results = Vec::new();
        for selected in [&[2243][..], &[2245][..], &[2243, 2245][..]] {
            let mut ids = selected.to_vec();
            if optic {
                ids.push(2353);
            }
            let (mut h, t) = caster(&ids);
            let (amount, paid) = spell(&mut h, NativeSpell::Common(Spell::Fire), t);
            assert_eq!(
                (paid.paid_mp, paid.windup, paid.recovery, paid.cadence),
                (
                    receipt.paid_mp,
                    receipt.windup,
                    receipt.recovery,
                    receipt.cadence
                )
            );
            assert!(amount > plain, "actual {selected:?} Optic{optic}");
            results.push(amount);
        }
        assert!(results[0] < results[1] && results[1] < results[2]);
    }
}

#[test]
fn puppetmaster_attachment_ptk_booster_channeler_real_paid_cadence_and_cure_gauge() {
    for (ids, cadence) in [
        (&[][..], 1200),
        (&[2242][..], 900),
        (&[2327][..], 1500),
        (&[2242, 2327][..], 1200),
    ] {
        let (mut h, target) = caster(ids);
        let (_, paid) = spell(&mut h, NativeSpell::Common(Spell::Fire), target);
        assert_eq!(paid.windup, 120);
        assert_eq!(paid.cadence, cadence);
        assert_eq!(
            h.state.puppetmaster_toolkit.player.cadence,
            cadence - paid.windup
        );
        let resources = (
            h.state.pets.player().mp(),
            h.state.puppetmaster_toolkit.player,
        );
        assert!(!toolkit::begin_spell(
            &mut h.state,
            false,
            NativeSpell::Common(Spell::Fire),
            target
        )
        .unwrap());
        assert_eq!(
            (
                h.state.pets.player().mp(),
                h.state.puppetmaster_toolkit.player
            ),
            resources
        );
        let remaining = h.state.puppetmaster_toolkit.player.cadence;
        elapse(&mut h, remaining - 1);
        assert!(toolkit::candidate(&h.state, false).is_none());
        elapse(&mut h, 1);
        assert!(toolkit::begin_spell(
            &mut h.state,
            false,
            NativeSpell::Common(Spell::Fire),
            target
        )
        .unwrap());
        assert!(h.state.pets.player().pending().is_some());
    }
    let mut plain = toolkit::tests::setup(Head::Soulsoother, &[]);
    let mut gauge = toolkit::tests::setup(Head::Soulsoother, &[2264]);
    for h in [&mut plain, &mut gauge] {
        h.state.health.hp = h.state.resource_caps().hp;
        sync_player_hp(&mut h.state);
        let cap = old::effective_caps(&h.state, h.state.pets.player()).hp;
        assert!(h.state.pets.player_mut().pay_hp_cost(cap / 5));
    }
    assert!(!toolkit::candidate(&plain.state, false)
        .is_some_and(|c| c.spell.common().is_some_and(Spell::healing)));
    let intent =
        toolkit::candidate(&gauge.state, false).expect("Damage Gauge's actual80% Cure threshold");
    assert!(intent.spell.common().is_some_and(Spell::healing));
    assert_eq!(
        intent.target,
        Target::Friendly(gauge.state.pets.player().recipient().unwrap())
    );
    let before = (
        gauge.state.pets.player().hp(),
        gauge.state.pets.player().mp(),
    );
    assert!(toolkit::begin_spell(&mut gauge.state, false, intent.spell, intent.target).unwrap());
    let paid = gauge.state.puppetmaster_toolkit.player.pending.unwrap();
    assert_eq!(gauge.state.pets.player().mp(), before.1 - paid.paid_mp);
    finish(&mut gauge, false);
    assert!(gauge.state.pets.player().hp() > before.0);
    assert!(
        gauge.state.pets.player().hp()
            <= old::effective_caps(&gauge.state, gauge.state.pets.player()).hp
    );
}

#[test]
fn puppetmaster_attachment_condenser_actual_water_exception_thresholds_and_shared_recast() {
    for pax in [false, true] {
        for gloves in [false, true] {
            // PGE's actual ancestry includes PAX. PAE-only100 is reachable;
            // the canonical expanded ancestry proves both100 and105.
            if gloves && !pax {
                continue;
            }
            for element in [0, 5] {
                let (mut h, _) = native_fixture(Frame::Harlequin, 44, &[2352]);
                if !pax {
                    h.state.puppetmaster_triggers = Default::default();
                    h.state.puppetmaster_feedback = Default::default();
                    h.state.puppetmaster_circuits = Default::default();
                    h.state.puppetmaster_damage = Default::default();
                }
                if gloves {
                    // Earned policy/owned gear are declared initial eligibility
                    // inputs; this case proves the live105 threshold consumer.
                    h.state.puppetmaster_toolkit.adopt();
                    h.state.puppetmaster_gear_effects.adopt();
                    if h.state.inventory.count(Item::PuppetryDastanas) == 0 {
                        assert!(h.state.inventory.add(Item::PuppetryDastanas, 1));
                    }
                    assert!(h.state.inventory.equip_slot(
                        Slot::Hands,
                        Some(Item::PuppetryDastanas),
                        h.state.career
                    ));
                }
                assert_eq!(
                    h.state.puppetmaster_ability_blocker(Ability::WaterManeuver),
                    None
                );
                assert!(send(
                    &mut h,
                    Command::UsePuppetmasterAbility(Ability::WaterManeuver)
                ));
                elapse(&mut h, 600);
                assert_eq!(h.state.puppetmaster.player.stacks(5), 1);
                let threshold = if gloves { 105 } else { 100 };
                // Legal initial burden immediately below a single25-gain
                // threshold crossing; no overload/consumption is preassigned.
                h.state.puppetmaster.player.burdens[element] = threshold - 24;
                let ability = if element == 0 {
                    Ability::FireManeuver
                } else {
                    Ability::WaterManeuver
                };
                assert!(send(&mut h, Command::UsePuppetmasterAbility(ability)));
                if element == 0 {
                    assert_eq!(h.state.puppetmaster.player.burdens[0], threshold);
                    assert_eq!(h.state.puppetmaster.player.overload, 0);
                    assert_eq!(h.state.puppetmaster.player.stacks(5), 0);
                    assert_eq!(h.state.puppetmaster.player.stacks(0), 1);
                } else {
                    assert_eq!(h.state.puppetmaster.player.burdens[5], threshold + 1);
                    assert_eq!(h.state.puppetmaster.player.overload, 600);
                    assert_eq!(h.state.puppetmaster.player.stacks(5), 1);
                }
                for maneuver in [
                    Ability::FireManeuver,
                    Ability::IceManeuver,
                    Ability::WindManeuver,
                    Ability::EarthManeuver,
                    Ability::ThunderManeuver,
                    Ability::WaterManeuver,
                    Ability::LightManeuver,
                    Ability::DarkManeuver,
                ] {
                    assert_eq!(h.state.puppetmaster.recast(maneuver), 600);
                }
                let frozen = h.state.puppetmaster.encode();
                h.state.puppetmaster = pup::State::decode(&frozen).unwrap();
                assert_eq!(
                    h.state.puppetmaster.encode(),
                    frozen,
                    "already-paid burden/overload is retained"
                );
                assert!(send(&mut h, Command::TogglePause));
                h.advance(0.1).unwrap();
                assert_eq!(h.state.puppetmaster.encode(), frozen);
            }
        }
    }
}

#[test]
fn puppetmaster_attachment_condenser_unadopted_compatibility_keeps_original_overload() {
    let (mut h, _) = native_fixture(Frame::Harlequin, 44, &[2352]);
    h.state.puppetmaster_effects = Default::default();
    h.state.puppetmaster_triggers = Default::default();
    h.state.puppetmaster_feedback = Default::default();
    h.state.puppetmaster_circuits = Default::default();
    h.state.puppetmaster_damage = Default::default();
    assert!(send(
        &mut h,
        Command::UsePuppetmasterAbility(Ability::WaterManeuver)
    ));
    elapse(&mut h, 600);
    h.state.puppetmaster.player.burdens[0] = 76;
    assert!(send(
        &mut h,
        Command::UsePuppetmasterAbility(Ability::FireManeuver)
    ));
    // Untouched legacy dispatch treats Condenser as its old Heatsink/sink
    // flag: gain15, with no PAE Water-consuming prevention. Preserve both
    // that below-threshold behavior and its actual overload boundary.
    assert_eq!(h.state.puppetmaster.player.burdens[0], 91);
    assert_eq!(h.state.puppetmaster.player.overload, 0);
    assert_eq!(h.state.puppetmaster.player.stacks(5), 1);
    assert_eq!(h.state.puppetmaster.player.stacks(0), 1);
    elapse(&mut h, 600);
    h.state.puppetmaster.player.burdens[0] = 86;
    assert!(send(
        &mut h,
        Command::UsePuppetmasterAbility(Ability::FireManeuver)
    ));
    assert_eq!(h.state.puppetmaster.player.burdens[0], 101);
    assert_eq!(h.state.puppetmaster.player.overload, 600);
    assert_eq!(h.state.puppetmaster.player.stacks(5), 1);
    assert_eq!(
        h.state.puppetmaster.player.stacks(0),
        1,
        "overload admits no second Fire"
    );
}
