//! Actual master payments and their captured tempo clocks. These analytical
//! fixtures qualify prior finished Bard history; they do not prove Bard job
//! admission, original song acquisition or a new earned content package.
use super::*;
use crate::{
    bard_catalog::SongId,
    bard_effects::BuffTarget,
    bard_music::{self, Aim, Source},
    bard_tempo::Channel,
    dark_magic::Spell as DarkSpell,
    inventory::Item,
    jobs::{Career, Job},
    party::Member,
    pets::Recipient,
    summoner::{Ability as SummonerAbility, Summon},
    summoner_pacts::Id as Pact,
};

const DARK_TARGET: u32 = 0x01093199;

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

/// An independent, naturally eligible prior BRD29 paid cast supplies one
/// finished March. Current DRK/PLD/SMN careers and all their earned history stay
/// intact. Pure quote/runtime/effect events are explicit analytical prior
/// history, not an assertion that ordinary Bard acquisition/admission is ready.
pub(super) fn prior_march(h: &mut Authority) {
    assert!(h.state.bard_available && h.state.bard_tempo_available);
    let mut cp = h.checkpoint();
    if !cp.career.party().is_recruited(Member::SanDoriaHealer) {
        cp.career.recruit_companion(Member::SanDoriaHealer).unwrap();
    }
    if !cp.party_battle.used() {
        {
            let cp = cp.data_mut();
            cp.party_battle = crate::party_battle::State::adopt(cp.career).unwrap();
        }
    }
    cp.party_battle.adopt_shared_spells().unwrap();
    cp.party_battle.adopt_tiered_magic().unwrap();
    if !cp.tactical.enabled() {
        {
            let cp = cp.data_mut();
            cp.tactical = crate::tactical::Tactical::start(cp.career).unwrap();
        }
    }
    {
        let cp = cp.data_mut();
        cp.tactical.adopt_melee(cp.career, [0; 4]).unwrap();
    }
    {
        let cp = cp.data_mut();
        cp.afflictions.adopt(cp.career, true).unwrap();
    }
    {
        let cp = cp.data_mut();
        cp.party_battle
            .attributes
            .adopt(cp.career, cp.inventory, true)
            .unwrap();
    }
    {
        let cp = cp.data_mut();
        cp.party_battle
            .physical
            .adopt(
                cp.career,
                cp.party_battle.attributes,
                cp.tactical.skills,
                true,
            )
            .unwrap();
    }
    crate::melee_skills::project_studies(&mut cp);

    let mut prior =
        Career::start_campaign_encounters(Job::Bard, crate::campaign::Campaign::SanDoria).unwrap();
    prior
        .award(
            crate::campaign::progression()
                .unwrap()
                .threshold(29)
                .unwrap(),
            crate::job_content::rules_for(prior).unwrap(),
        )
        .unwrap();
    let song = SongId::new(419).unwrap();
    assert_eq!(crate::bard_knowledge::effective_level(prior), 29);
    assert!(cp.bard_knowledge.adopt());
    assert!(cp.bard_knowledge.learn(song).unwrap());
    assert!(cp.bard_runtime.adopt());
    assert!(cp.bard_effects.adopt());
    assert!(cp.bard_tempo.adopt());
    let quote = bard_music::quote(
        song,
        bard_music::Capture {
            main_bard: true,
            level: 29,
            singing: 0,
            instrument_skill: 0,
            instrument: None,
            charisma: 60,
            ranks: [0; 9],
            magic_haste: 0,
            soul_voice: false,
            nightingale: false,
            troubadour: false,
            pianissimo: false,
        },
    )
    .unwrap();
    let scene = h.state.area.as_ref().unwrap().binding().scene;
    {
        let cp = cp.data_mut();
        assert!(cp
            .bard_runtime
            .begin(Source::Player, (scene, cp.area_identity), quote, Aim::Party)
            .unwrap());
    }
    for _ in 0..quote.casting {
        cp.bard_runtime.tick();
    }
    let finished = cp.bard_runtime.take_ready(Source::Player).unwrap().unwrap();
    assert!(cp
        .bard_effects
        .apply_beneficial(
            BuffTarget::Friendly(Recipient::Player),
            finished.origin,
            finished.quote,
        )
        .unwrap());
    cp.bard_runtime.ko_or_job_change();
    h.restore(cp.clone()).unwrap();
    assert!(h.state.bard_modifiers(Recipient::Player).haste > 0);
}
fn lose_march(h: &mut Authority) {
    h.state.bard_effects.clear_friendly(Recipient::Player);
    assert_eq!(h.state.bard_modifiers(Recipient::Player).haste, 0);
}

/// Long recast clocks below deliberately use the actual producer
/// plus authority normalization, isolating recast maturity from encounter AI,
/// movement, resource pulses and global world time. Admission/interruption and
/// ordinary short cast windows still run through the full authority.
#[test]
fn bard_tempo_actual_dark11_pay_interrupt_and_mature_after_buff_loss() {
    for spell in DarkSpell::EVERY {
        let mut h = dark_knight_combat_tests::fixture();
        prior_march(&mut h);
        assert!(h.state.inventory.add(spell.scroll_item(), 1));
        assert!(send(&mut h, Command::LearnDarkScroll(spell)));
        if spell.hostile() {
            assert!(send(&mut h, Command::SelectTarget(Some(DARK_TARGET))));
        }
        let mana = h.state.magic.mana;
        assert_eq!(h.state.dark_magic_cast_blocker(spell), None);
        assert!(send(&mut h, Command::CastDark(spell)));
        let paid_mp = h.state.magic.mana;
        assert_eq!(paid_mp, mana - spell.definition().mp);
        let channel = Channel::Dark(spell);
        let receipt = h.state.bard_tempo.receipt(channel).unwrap();
        let base = spell.definition().recast_ticks;
        assert_eq!(receipt.base_paid, u32::from(base));
        assert_eq!(receipt.subject, spell.definition().spell_id);
        assert_eq!(h.state.dark_magic.recast(spell), base);
        let pending = h.state.dark_magic;
        assert!(!h.state.dark_magic.tempo_clear_recast(spell, base).unwrap());
        assert_eq!(h.state.dark_magic, pending);
        step(&mut h, 1);
        assert_eq!(h.state.dark_magic.recast(spell), base - 1);
        assert_eq!(
            h.state.dark_magic.cast().unwrap().remaining,
            spell.definition().cast_ticks - 1
        );
        h.preflight_restore(h.checkpoint()).unwrap();
        // Interrupted: its MP back, ready again, its tempo receipt gone.
        let mut stopped = dark_knight_combat_tests::fixture();
        stopped.restore(h.checkpoint()).unwrap();
        assert!(send(
            &mut stopped,
            Command::Input {
                movement: Vec2::X,
                yaw: 0.
            }
        ));
        step(&mut stopped, 1);
        assert!(stopped.state.dark_magic.cast().is_none());
        assert_eq!(stopped.state.magic.mana, mana);
        assert_eq!(stopped.state.dark_magic.recast(spell), 0);
        assert_eq!(stopped.state.bard_tempo.receipt(channel), None);
        stopped.preflight_restore(stopped.checkpoint()).unwrap();
        // Finished: the paid clock matures.
        while h.state.dark_magic.cast().is_some() {
            step(&mut h, 1);
        }
        let mana = h.state.magic.mana;
        lose_march(&mut h);
        assert_eq!(
            h.state.bard_tempo.receipt(channel).unwrap().capture(),
            receipt.capture()
        );
        let left = h.state.bard_tempo.effective_remaining(channel).unwrap();
        assert!(left > 1);
        for _ in 0..left - 1 {
            h.state.dark_magic.tick(h.state.career, true, false);
            bard_tempo_actions::normalize(&mut h.state).unwrap();
        }
        // Drain II's extra HP ends with its own clock, as a full step settles.
        h.state.health.hp = h.state.health.hp.min(h.state.resource_caps().hp);
        if let Some(round) = &mut h.state.practice {
            round.player_hp = h.state.health.hp;
        }
        assert_eq!(h.state.bard_tempo.effective_remaining(channel), Some(1));
        let raw = h.state.dark_magic.recast(spell);
        let before = h.state.dark_magic;
        assert!(!h
            .state
            .dark_magic
            .tempo_clear_recast(spell, raw + 1)
            .unwrap());
        assert_eq!(h.state.dark_magic, before);
        h.state.dark_magic.tick(h.state.career, true, false);
        bard_tempo_actions::normalize(&mut h.state).unwrap();
        assert_eq!(h.state.dark_magic.recast(spell), 0);
        assert_eq!(h.state.bard_tempo.receipt(channel), None);
        assert_eq!(h.state.magic.mana, mana);
        h.preflight_restore(h.checkpoint()).unwrap();
    }
}

#[test]
fn bard_tempo_actual_reprisal_completion_and_interruption_preserve_payment() {
    for interrupted in [false, true] {
        let mut h = paladin_actions::tests::reprisal_fixture();
        prior_march(&mut h);
        assert!(h.state.inventory.add(Item::ReprisalScroll, 1));
        assert!(send(&mut h, Command::LearnPaladinReprisal));
        let mana = h.state.magic.mana;
        assert!(send(&mut h, Command::CastPaladinReprisal));
        let paid_mp = mana - crate::paladin::REPRISAL_MP;
        assert_eq!(h.state.magic.mana, paid_mp);
        let receipt = h.state.bard_tempo.receipt(Channel::Reprisal).unwrap();
        assert_eq!(receipt.base_paid, crate::paladin::REPRISAL_RECAST);
        let pending = h.state.paladin;
        assert!(!h
            .state
            .paladin
            .tempo_clear_reprisal(crate::paladin::REPRISAL_RECAST)
            .unwrap());
        assert_eq!(h.state.paladin, pending);
        step(&mut h, 1);
        assert_eq!(
            h.state.paladin.reprisal_recast(),
            crate::paladin::REPRISAL_RECAST - 1
        );
        h.preflight_restore(h.checkpoint()).unwrap();
        if interrupted {
            assert!(send(
                &mut h,
                Command::Input {
                    movement: Vec2::X,
                    yaw: 0.
                }
            ));
            step(&mut h, 1);
            assert_eq!(h.state.paladin.reprisal_cast_ticks(), 0);
            assert_eq!(h.state.paladin.reprisal_remaining(), 0);
        } else {
            step(&mut h, crate::paladin::REPRISAL_CAST - 1);
            assert_eq!(h.state.paladin.reprisal_cast_ticks(), 0);
            assert_eq!(
                h.state.paladin.reprisal_remaining(),
                crate::paladin::REPRISAL_DURATION
            );
            let raw = h.state.paladin.reprisal_recast();
            let with_buff = h.state.paladin;
            assert!(!h.state.paladin.tempo_clear_reprisal(raw).unwrap());
            assert_eq!(h.state.paladin, with_buff);
        }
        if interrupted {
            assert_eq!(h.state.paladin.reprisal_recast(), 0);
            assert_eq!(h.state.bard_tempo.receipt(Channel::Reprisal), None);
            assert_eq!(h.state.magic.mana, mana);
            h.preflight_restore(h.checkpoint()).unwrap();
            continue;
        }
        lose_march(&mut h);
        let left = h
            .state
            .bard_tempo
            .effective_remaining(Channel::Reprisal)
            .unwrap();
        for _ in 0..left - 1 {
            h.state.paladin.tick(h.state.career, true);
            bard_tempo_actions::normalize(&mut h.state).unwrap();
        }
        assert_eq!(
            h.state.bard_tempo.effective_remaining(Channel::Reprisal),
            Some(1)
        );
        let raw = h.state.paladin.reprisal_recast();
        assert_eq!(h.state.paladin.reprisal_remaining(), 0);
        assert!(!h.state.paladin.tempo_clear_reprisal(raw + 1).unwrap());
        h.state.paladin.tick(h.state.career, true);
        bard_tempo_actions::normalize(&mut h.state).unwrap();
        assert_eq!(h.state.paladin.reprisal_recast(), 0);
        assert_eq!(h.state.bard_tempo.receipt(Channel::Reprisal), None);
        assert_eq!(h.state.magic.mana, paid_mp);
        h.preflight_restore(h.checkpoint()).unwrap();
    }
}

#[test]
fn bard_tempo_actual_summon19_admissions_capture_costs_and_interrupted_clocks() {
    for summon in Summon::ALL {
        let mut h = summoner_tests::tempo_fixture();
        prior_march(&mut h);
        // Existing acquisition tests own earning each contract. This is the
        // same explicitly qualified learned prerequisite used by summon().
        assert!(h.state.summoner_rewards.learn(summon));
        if summon.terminal() {
            assert!(send(
                &mut h,
                Command::UseSummonerAbility(SummonerAbility::AstralFlow)
            ));
        }
        let mana = h.state.magic.mana;
        assert_eq!(h.state.summoner_summon_blocker(summon), None);
        assert!(send(&mut h, Command::SummonAvatar(summon)));
        let paid_mp = h.state.magic.mana;
        assert_eq!(
            paid_mp,
            if summon.terminal() {
                0
            } else {
                mana - summon.mp()
            }
        );
        let channel = Channel::Summon(summon);
        let receipt = h.state.bard_tempo.receipt(channel).unwrap();
        assert_eq!(receipt.base_paid, summon.recast_ticks());
        assert_eq!(receipt.subject, summon as u16);
        let before = h.state.summoner;
        assert!(!h
            .state
            .summoner
            .tempo_clear_summon(summon, summon.recast_ticks())
            .unwrap());
        assert_eq!(h.state.summoner, before);
        step(&mut h, 1);
        assert_eq!(
            h.state.summoner.summon_recast(summon),
            summon.recast_ticks() - 1
        );
        h.preflight_restore(h.checkpoint()).unwrap();
        // Interrupted: ready again, its tempo receipt gone.
        let mut stopped = summoner_tests::tempo_fixture();
        stopped.restore(h.checkpoint()).unwrap();
        assert_eq!(hurt_player(&mut stopped.state, 1), 1);
        assert!(stopped.state.summoner.summon().is_none());
        step(&mut stopped, 1);
        assert_eq!(stopped.state.summoner.summon_recast(summon), 0);
        assert_eq!(stopped.state.bard_tempo.receipt(channel), None);
        // Finished: the paid clock matures.
        while h.state.summoner.summon().is_some() {
            step(&mut h, 1);
        }
        if h.state.summoner.summon_recast(summon) == 0 {
            // Its cast is as long as its recast: ready as it appears.
            assert_eq!(h.state.bard_tempo.receipt(channel), None);
            continue;
        }
        lose_march(&mut h);
        let mana = h.state.magic.mana;
        let left = h.state.bard_tempo.effective_remaining(channel).unwrap();
        for _ in 0..left - 1 {
            h.state.summoner.tick();
            bard_tempo_actions::normalize(&mut h.state).unwrap();
        }
        assert_eq!(h.state.bard_tempo.effective_remaining(channel), Some(1));
        let raw = h.state.summoner.summon_recast(summon);
        assert!(!h
            .state
            .summoner
            .tempo_clear_summon(summon, raw + 1)
            .unwrap());
        h.state.summoner.tick();
        bard_tempo_actions::normalize(&mut h.state).unwrap();
        assert_eq!(h.state.summoner.summon_recast(summon), 0);
        assert_eq!(h.state.bard_tempo.receipt(channel), None);
        assert_eq!(h.state.magic.mana, mana);
        assert!(h.state.pets.player().present() || summon.terminal());
        h.preflight_restore(h.checkpoint()).unwrap();
    }
}

#[test]
fn bard_tempo_actual_summon_zero_but_unsettled_retains_receipt_and_rejects_stale_observation() {
    let mut h = summoner_tests::tempo_fixture();
    prior_march(&mut h);
    assert!(h.state.summoner_rewards.learn(Summon::Carbuncle));
    assert!(send(&mut h, Command::SummonAvatar(Summon::Carbuncle)));
    let channel = Channel::Summon(Summon::Carbuncle);
    let paid_mp = h.state.magic.mana;
    let base = h.state.summoner.summon_recast(Summon::Carbuncle);
    let mut stale = h.checkpoint();
    stale
        .bard_tempo
        .observe(channel, Summon::Carbuncle as u16, base - 1)
        .unwrap();
    let before = h.checkpoint();
    assert!(h
        .restore(stale.clone())
        .unwrap_err()
        .contains("observation"));
    assert_eq!(h.checkpoint(), before);
    // Isolate a real admitted producer's ready-but-unsettled boundary. The
    // ordinary full authority resolves this boundary within the same frame.
    let windup = h.state.summoner.summon().unwrap().remaining;
    for _ in 0..windup {
        h.state.summoner.tick();
        bard_tempo_actions::normalize(&mut h.state).unwrap();
    }
    assert_eq!(h.state.summoner.summon().unwrap().remaining, 0);
    assert_eq!(h.state.summoner.summon_recast(Summon::Carbuncle), 0);
    assert_eq!(
        h.state
            .bard_tempo
            .receipt(channel)
            .unwrap()
            .observed_remaining,
        0
    );
    assert_eq!(h.state.bard_tempo.maturity(channel, true), None);
    let before = h.state.summoner;
    assert!(!h
        .state
        .summoner
        .tempo_clear_summon(Summon::Carbuncle, 0)
        .unwrap());
    assert_eq!(h.state.summoner, before);
    h.preflight_restore(h.checkpoint()).unwrap();
    assert!(h.state.summoner.cancel_summon());
    bard_tempo_actions::normalize(&mut h.state).unwrap();
    assert_eq!(h.state.bard_tempo.receipt(channel), None);
    assert_eq!(h.state.magic.mana, paid_mp);
    assert!(!h.state.pets.player().present());
}

#[test]
fn bard_tempo_actual_march_does_not_accelerate_astral_flow_or_pact_clocks() {
    let mut h = summoner_tests::tempo_fixture();
    prior_march(&mut h);
    summoner_tests::summon(&mut h, Summon::Carbuncle);
    assert!(send(
        &mut h,
        Command::UseSummonerAbility(SummonerAbility::AstralFlow)
    ));
    let special = h.state.summoner.shared_special_recast();
    assert!(send(&mut h, Command::UseBloodPact(Pact(513))));
    assert_eq!(h.state.summoner.rage_recast(), 3600);
    assert!(send(
        &mut h,
        Command::UseSummonerAbility(SummonerAbility::Retreat)
    ));
    step(&mut h, 181);
    assert_eq!(h.state.summoner.rage_recast(), 3600 - 181);
    assert_eq!(h.state.summoner.shared_special_recast(), special - 181);
    let mp = h.state.magic.mana;
    assert!(send(&mut h, Command::UseBloodPact(Pact(514))));
    assert_eq!(h.state.magic.mana, mp - 44);
    assert_eq!(h.state.summoner.ward_recast(), 3600);
    step(&mut h, 1);
    assert_eq!(h.state.summoner.ward_recast(), 3599);
    assert_eq!(h.state.summoner.rage_recast(), 3600 - 182);
    assert_eq!(h.state.summoner.shared_special_recast(), special - 182);
    assert!(h.state.bard_modifiers(Recipient::Player).haste > 0);
    assert!(!h
        .state
        .bard_tempo
        .receipts()
        .any(|(channel, _)| matches!(channel, Channel::Summon(_))));
    h.preflight_restore(h.checkpoint()).unwrap();
}
