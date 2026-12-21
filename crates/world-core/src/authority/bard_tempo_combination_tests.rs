//! Actual payment combinations on existing analytical encounter fixtures.
//! The reused prior March is a qualified finished BRD29 cast, not ordinary
//! Bard admission/acquisition. Existing Samurai/support and Journey fixtures
//! retain their own historical qualifications; these tests add no gate proof.
use super::*;
use crate::{
    bard_tempo::{Channel, Receipt},
    jobs::Job,
    pets::Recipient,
    samurai::Ability as SamuraiAbility,
    special_abilities::Ability as SpecialAbility,
    spellbook::{Scroll, Spell},
};

const TARGET: u32 = 0x01093199;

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
fn red_mage() -> Authority {
    let mut h = crate::special_abilities::tests::fixture(Job::RedMage);
    bard_tempo_master_tests::prior_march(&mut h);
    for scroll in [Scroll::Cure, Scroll::CureII, Scroll::Stone] {
        if !h.state.real_magic.knows(h.state.career, scroll.spell()) {
            // Explicit prerequisite supply; learning still consumes the actual
            // scroll through the ordinary command, not a serialized career edit.
            assert!(h.state.inventory.add(scroll.item(), 1));
            assert!(send(&mut h, Command::LearnRealScroll(scroll)));
        }
    }
    h
}
fn assert_real_observation(h: &Authority, spell: Spell, paid: Receipt) {
    let channel = Channel::PlayerSpell(spell);
    let row = h.state.bard_tempo.receipt(channel).unwrap();
    assert_eq!(row.base_paid, paid.base_paid);
    assert_eq!(row.capture(), paid.capture());
    assert_eq!(row.subject, spell as u16);
    assert_eq!(
        row.observed_remaining,
        u32::from(h.state.real_magic.remaining(spell))
    );
    assert_eq!(
        h.state.bard_tempo.effective_remaining(channel),
        Some(
            row.observed_remaining
                .saturating_sub(row.base_paid - row.capture().spell_paid(row.base_paid).unwrap())
        )
    );
}
fn spell_completions(h: &Authority, spell: Spell) -> usize {
    h.state
        .battle
        .entries()
        .iter()
        .filter(|entry| match entry.kind {
            crate::battle::Kind::FriendlyMagic {
                spell: actual,
                member: None,
                raised: false,
                ..
            } => actual == spell,
            // This fixture's real level66 target may fully resist a RDM35
            // Stone. Its paid release still resolves exactly once; partial
            // resist messages accompany Hit and must not be double counted.
            crate::battle::Kind::MagicResisted {
                spell: actual,
                divisor: 0,
                ..
            } => actual == spell,
            crate::battle::Kind::Healed {
                source: crate::battle::Source::Real(actual),
                ..
            }
            | crate::battle::Kind::Hit {
                outgoing: true,
                source: crate::battle::Source::Real(actual),
                ..
            } => actual == spell,
            _ => false,
        })
        .count()
}
/// Read the frozen Magic record's existing idle phase; never patch it. The
/// ordinary producer grants one MP per 120 idle frames, independently of tempo.
fn idle_phase(h: &Authority) -> u16 {
    u16::from_le_bytes(h.state.magic.encode()[6..8].try_into().unwrap())
}
fn idle_mana(paid: u16, phase: u16, frames: u16, cap: u16) -> u16 {
    paid.saturating_add((phase + frames) / 120).min(cap)
}

#[test]
fn bard_tempo_actual_chainspell_cure_and_stone_keep_paid_proof_and_shared_aftercast() {
    for spell in [Spell::Cure, Spell::Stone] {
        for interrupted in [false, true] {
            let mut h = red_mage();
            assert!(hurt_player(&mut h.state, 100) > 0);
            assert!(send(&mut h, Command::CastReal(Spell::CureII)));
            let prior_paid = h
                .state
                .bard_tempo
                .receipt(Channel::PlayerSpell(Spell::CureII))
                .unwrap();
            let ordinary_cast = h.state.real_magic.definition(Spell::CureII).casting_ticks;
            step(&mut h, ordinary_cast + 1);
            assert!(h.state.real_magic.cast().is_none());
            let prior_raw = h.state.real_magic.remaining(Spell::CureII);
            assert!(prior_raw > 1);
            assert_real_observation(&h, Spell::CureII, prior_paid);
            assert!(hurt_player(&mut h.state, 20) > 0);
            assert!(send(
                &mut h,
                Command::UseSpecial(SpecialAbility::Chainspell)
            ));
            assert_eq!(h.state.real_magic.remaining(Spell::CureII), prior_raw);
            let ability_recast = h.state.special.actor(0).recast();
            if spell == Spell::Stone {
                assert!(send(&mut h, Command::SelectTarget(Some(TARGET))));
            }
            let definition = *h.state.real_magic.definition(spell);
            let mana = h.state.magic.mana;
            h.state.battle = Default::default();
            assert!(send(&mut h, Command::CastReal(spell)));
            let paid_mp = mana - definition.mp;
            assert_eq!(h.state.magic.mana, paid_mp);
            // An interrupted cast returns its MP.
            let after_mp = if interrupted { mana } else { paid_mp };
            let cast = h.state.real_magic.cast().unwrap();
            assert_eq!(cast.elapsed, definition.casting_ticks - 1);
            assert_eq!(
                h.state.real_magic.remaining(spell),
                definition.recast_ticks.saturating_sub(cast.elapsed)
            );
            let paid = h
                .state
                .bard_tempo
                .receipt(Channel::PlayerSpell(spell))
                .unwrap();
            assert_eq!(paid.base_paid, u32::from(definition.recast_ticks));
            assert!(paid.march > 0);
            assert_real_observation(&h, spell, paid);
            h.preflight_restore(h.checkpoint()).unwrap();
            let mut continued = red_mage();
            continued.restore(h.checkpoint()).unwrap();
            assert_eq!(continued.checkpoint(), h.checkpoint());
            // Removing the current buff cannot rewrite either captured payment.
            continued
                .state
                .bard_effects
                .clear_friendly(Recipient::Player);
            if interrupted {
                assert!(send(
                    &mut continued,
                    Command::Input {
                        movement: Vec2::X,
                        yaw: 0.,
                    }
                ));
                assert!(send(
                    &mut continued,
                    Command::Input {
                        movement: Vec2::ZERO,
                        yaw: 0.,
                    }
                ));
            } else {
                step(&mut continued, 1);
            }
            assert!(continued.state.real_magic.cast().is_none());
            assert_eq!(continued.state.real_magic.remaining(spell), 0);
            assert_eq!(
                continued
                    .state
                    .bard_tempo
                    .receipt(Channel::PlayerSpell(spell)),
                None
            );
            assert_eq!(continued.state.magic.mana, after_mp);
            assert_eq!(
                spell_completions(&continued, spell),
                usize::from(!interrupted)
            );
            let elapsed = u16::from(!interrupted);
            assert_eq!(
                continued.state.real_magic.remaining(Spell::CureII),
                prior_raw - elapsed
            );
            assert_real_observation(&continued, Spell::CureII, prior_paid);
            assert_eq!(
                continued.state.special.actor(0).recast(),
                ability_recast - u32::from(elapsed)
            );
            assert_eq!(
                continued.state.real_spell_blocker(Spell::Cure),
                Some("Recovering after spellcasting")
            );
            assert!(!send(&mut continued, Command::CastReal(Spell::Cure)));
            assert_eq!(continued.state.magic.mana, after_mp);
            let aftercast = continued.state.special.actor(0).aftercast();
            let phase = idle_phase(&continued);
            assert!(aftercast > 1);
            step(&mut continued, aftercast - 1);
            assert_eq!(continued.state.special.actor(0).aftercast(), 1);
            assert!(!send(&mut continued, Command::CastReal(Spell::Cure)));
            step(&mut continued, 1);
            assert_eq!(continued.state.special.actor(0).aftercast(), 0);
            assert_eq!(
                spell_completions(&continued, spell),
                usize::from(!interrupted)
            );
            // The self-cast fixture is idle after its rapid cast; Stone keeps
            // its actual hostile round active. Neither SP recovery nor tempo
            // suppresses the unrelated 120-frame idle MP producer.
            let idle_frames = if spell == Spell::Cure {
                assert!(continued.state.practice.is_none());
                aftercast
            } else {
                assert!(continued.state.practice.is_some_and(|round| round.active()));
                0
            };
            let before_second = idle_mana(
                after_mp,
                phase,
                idle_frames,
                continued.state.resource_caps().mp,
            );
            assert_eq!(continued.state.magic.mana, before_second);
            assert!(hurt_player(&mut continued.state, 10) > 0);
            assert!(send(&mut continued, Command::CastReal(Spell::Cure)));
            assert_eq!(
                continued.state.magic.mana,
                before_second - continued.state.real_magic.definition(Spell::Cure).mp
            );
            continued.preflight_restore(continued.checkpoint()).unwrap();
            assert!(crate::job_access::enabled(Job::Bard));
        }
    }
}

#[test]
fn bard_tempo_actual_hasso_and_seigan_follow_the_paid_spell_clock_across_continue() {
    for ability in [SamuraiAbility::Hasso, SamuraiAbility::Seigan] {
        let mut ordinary = samurai_secondary_tests::caster_fixture();
        let mut h = samurai_secondary_tests::caster_fixture();
        bard_tempo_master_tests::prior_march(&mut ordinary);
        bard_tempo_master_tests::prior_march(&mut h);
        assert!(send(&mut h, Command::UseSamuraiAbility(ability)));
        let stance_duration = h.state.samurai.remaining(ability);
        for actor in [&mut ordinary, &mut h] {
            assert_eq!(hurt_player(&mut actor.state, 100), 100);
            let before_payment = actor.state.magic.mana;
            assert!(send(actor, Command::CastReal(Spell::Cure)));
            assert_eq!(
                actor.state.magic.mana,
                before_payment - actor.state.real_magic.definition(Spell::Cure).mp
            );
        }
        let paid = h
            .state
            .bard_tempo
            .receipt(Channel::PlayerSpell(Spell::Cure))
            .unwrap();
        let paid_mp = h.state.magic.mana;
        let start = h.state.clock.ticks();
        step(&mut ordinary, 30);
        step(&mut h, 30);
        assert_eq!(ordinary.state.real_magic.cast().unwrap().elapsed, 30);
        assert_eq!(h.state.real_magic.cast().unwrap().elapsed, 20);
        assert_eq!(h.state.clock.ticks(), start + 30);
        assert_eq!(h.state.samurai.remaining(ability), stance_duration - 30);
        assert_eq!(
            h.state.real_magic.remaining(Spell::Cure),
            h.state.real_magic.definition(Spell::Cure).recast_ticks - 20
        );
        assert_real_observation(&h, Spell::Cure, paid);
        h.preflight_restore(h.checkpoint()).unwrap();
        let mut continued = samurai_secondary_tests::caster_fixture();
        continued.restore(h.checkpoint()).unwrap();
        for _ in 0..30 {
            step(&mut h, 1);
            step(&mut continued, 1);
            assert_eq!(continued.checkpoint(), h.checkpoint());
            assert_real_observation(&continued, Spell::Cure, paid);
        }
        assert!(send(
            &mut continued,
            Command::Input {
                movement: Vec2::X,
                yaw: 0.,
            }
        ));
        assert!(send(
            &mut continued,
            Command::Input {
                movement: Vec2::ZERO,
                yaw: 0.,
            }
        ));
        assert!(continued.state.real_magic.cast().is_none());
        continued
            .state
            .bard_effects
            .clear_friendly(Recipient::Player);
        // Interrupted: its MP returned.
        let paid_mp = paid_mp + h.state.real_magic.definition(Spell::Cure).mp;
        assert_eq!(continued.state.magic.mana, paid_mp);
        // Every pending-cast world frame reset the independent idle phase.
        assert_eq!(idle_phase(&continued), 0);
        assert_eq!(continued.state.real_magic.effects.power(0, 3), 0);
        assert_eq!(
            crate::equipment_mods::resource_pulse(continued.state.inventory, 180).1,
            0
        );
        let mut idle_frames = 0;
        let mut saw_clock_hold = false;
        for _ in 0..600 {
            if continued
                .state
                .bard_tempo
                .receipt(Channel::PlayerSpell(Spell::Cure))
                .is_none()
            {
                break;
            }
            let before = continued.state.real_magic.remaining(Spell::Cure);
            let world = continued.state.clock.ticks();
            step(&mut continued, 1);
            idle_frames += 1;
            assert_eq!(continued.state.clock.ticks(), world + 1);
            assert_eq!(
                continued.state.magic.mana,
                idle_mana(paid_mp, 0, idle_frames, continued.state.resource_caps().mp)
            );
            if continued
                .state
                .bard_tempo
                .receipt(Channel::PlayerSpell(Spell::Cure))
                .is_some()
            {
                assert_real_observation(&continued, Spell::Cure, paid);
                saw_clock_hold |= continued.state.real_magic.remaining(Spell::Cure) == before;
            }
        }
        assert!(
            saw_clock_hold,
            "stance must retain its actual two-in-three spell clock"
        );
        assert_eq!(continued.state.real_magic.remaining(Spell::Cure), 0);
        assert_eq!(
            continued
                .state
                .bard_tempo
                .receipt(Channel::PlayerSpell(Spell::Cure)),
            None
        );
        assert_eq!(
            continued.state.magic.mana,
            idle_mana(paid_mp, 0, idle_frames, continued.state.resource_caps().mp)
        );
        continued.preflight_restore(continued.checkpoint()).unwrap();
    }
}

#[test]
fn bard_tempo_interrupted_real_spell_matures_during_an_actual_accepted_emote() {
    let mut h = red_mage();
    assert!(hurt_player(&mut h.state, 100) > 0);
    let before_payment = h.state.magic.mana;
    assert!(send(&mut h, Command::CastReal(Spell::Cure)));
    let paid = h
        .state
        .bard_tempo
        .receipt(Channel::PlayerSpell(Spell::Cure))
        .unwrap();
    let paid_mp = h.state.magic.mana;
    assert_eq!(
        paid_mp,
        before_payment - h.state.real_magic.definition(Spell::Cure).mp
    );
    assert!(send(
        &mut h,
        Command::Input {
            movement: Vec2::X,
            yaw: 0.,
        }
    ));
    assert!(send(
        &mut h,
        Command::Input {
            movement: Vec2::ZERO,
            yaw: 0.,
        }
    ));
    assert!(h.state.real_magic.cast().is_none());
    let phase = idle_phase(&h);
    h.state.bard_effects.clear_friendly(Recipient::Player);
    let channel = Channel::PlayerSpell(Spell::Cure);
    let duration = crate::emote::Kind::Wave.ticks();
    let initial = h.state.bard_tempo.effective_remaining(channel).unwrap();
    // Approach maturity on ordinary full-authority frames, then use the
    // accepted emote's distinct branch for the final nonpending observation.
    let before_emote = initial.saturating_sub(u32::from(duration / 2));
    step(&mut h, u16::try_from(before_emote).unwrap());
    assert_real_observation(&h, Spell::Cure, paid);
    let left = h.state.bard_tempo.effective_remaining(channel).unwrap();
    assert!(left > 1 && left < u32::from(duration));
    assert!(send(&mut h, Command::Emote(crate::emote::Kind::Wave)));
    assert!(h.state.emote.is_some());
    let mut continued = red_mage();
    continued.restore(h.checkpoint()).unwrap();
    // Emotes are cosmetic session state and deliberately clear on Continue.
    // Restart the actual command so maturity below runs in the emote branch.
    assert!(continued.state.emote.is_none());
    assert!(send(
        &mut continued,
        Command::Emote(crate::emote::Kind::Wave)
    ));
    let clock = continued.state.clock.ticks();
    step(&mut continued, u16::try_from(left - 1).unwrap());
    assert_eq!(
        continued.state.bard_tempo.effective_remaining(channel),
        Some(1)
    );
    assert_real_observation(&continued, Spell::Cure, paid);
    step(&mut continued, 1);
    assert_eq!(continued.state.clock.ticks(), clock + u64::from(left));
    assert!(continued.state.emote.is_some());
    assert_eq!(continued.state.real_magic.remaining(Spell::Cure), 0);
    assert_eq!(continued.state.bard_tempo.receipt(channel), None);
    let idle_frames = u16::try_from(before_emote + left).unwrap();
    assert_eq!(
        continued.state.magic.mana,
        idle_mana(
            before_payment,
            phase,
            idle_frames,
            continued.state.resource_caps().mp
        )
    );
    continued.preflight_restore(continued.checkpoint()).unwrap();
    step(&mut continued, duration);
    assert!(continued.state.emote.is_none());
    assert_eq!(continued.state.bard_tempo.receipt(channel), None);
    assert_eq!(
        continued.state.magic.mana,
        idle_mana(
            before_payment,
            phase,
            idle_frames + duration,
            continued.state.resource_caps().mp
        )
    );
}

#[test]
fn bard_tempo_actual_linked_target_switch_carries_one_paid_ordinary_recovery() {
    let (mut h, secondary) = samurai_secondary_tests::group_fixture();
    // The existing fixture supplies the canonical admitted Journey formation
    // and prior Samurai history. Only its analytical starting position changes
    // here, placing both original actors at the ordinary 2.5m reach boundary.
    let mut cp = h.checkpoint();
    cp.position = Vec3::ZERO;
    h.restore(cp.clone()).unwrap();
    bard_tempo_master_tests::prior_march(&mut h);
    let original = h.state.practice.unwrap().opponent.npc_id();
    assert!(send(&mut h, Command::SelectTarget(Some(original))));
    assert!(send(&mut h, Command::Attack));
    let paid = h.state.bard_tempo.receipt(Channel::PlayerMelee).unwrap();
    assert!(paid.march > 0);
    assert!(!send(&mut h, Command::Emote(crate::emote::Kind::Wave)));
    assert_eq!(h.state.bard_tempo.receipt(Channel::PlayerMelee), Some(paid));
    for _ in 0..60 {
        if h.state.practice.unwrap().player_swing.is_none() {
            break;
        }
        step(&mut h, 1);
    }
    let before = h.state.practice.unwrap();
    assert!(
        before.active(),
        "the original actor must survive its ordinary swing"
    );
    assert!(before.player_swing.is_none() && before.cooldown > 0);
    let retained = h.state.bard_tempo.receipt(Channel::PlayerMelee).unwrap();
    assert_eq!(retained.base_paid, paid.base_paid);
    assert_eq!(retained.hands, paid.hands);
    assert!(send(&mut h, Command::SelectTarget(Some(secondary))));
    assert!(send(&mut h, Command::Engage));
    assert!(send(&mut h, Command::SetAutoAttack(false)));
    let switched = h.state.practice.unwrap();
    assert_eq!(switched.opponent.npc_id(), secondary);
    assert_eq!(
        (switched.cooldown, switched.cycle_ticks, switched.hands()),
        (before.cooldown, before.cycle_ticks, before.hands())
    );
    assert_eq!(
        h.state.bard_tempo.receipt(Channel::PlayerMelee),
        Some(retained)
    );
    let parked = h
        .state
        .battle_group
        .rounds(h.state.practice)
        .into_iter()
        .flatten()
        .find(|round| round.opponent.npc_id() == original)
        .unwrap();
    assert!(parked.player_swing.is_none());
    assert_eq!(parked.cooldown, 0);
    h.preflight_restore(h.checkpoint()).unwrap();
    let (mut continued, _) = samurai_secondary_tests::group_fixture();
    continued.restore(h.checkpoint()).unwrap();
    continued
        .state
        .bard_effects
        .clear_friendly(Recipient::Player);
    for _ in 0..1000 {
        if continued
            .state
            .bard_tempo
            .receipt(Channel::PlayerMelee)
            .is_none()
        {
            break;
        }
        step(&mut continued, 1);
    }
    assert!(continued.state.practice.unwrap().active());
    assert_eq!(continued.state.practice.unwrap().cooldown, 0);
    assert_eq!(
        continued.state.bard_tempo.receipt(Channel::PlayerMelee),
        None
    );
    continued.preflight_restore(continued.checkpoint()).unwrap();
}
