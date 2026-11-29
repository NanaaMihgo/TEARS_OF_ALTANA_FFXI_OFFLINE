//! Actual Charm with an ordinary live peer. Prior Bard/BST75 training, caps,
//! shared policies and the flat native-ID adapter are analytical prerequisites;
//! learning/casting Requiem, multiple entry, paid Charm/retry and lease transfer
//! below are actual commands. No job, source quest or package admission claimed.
use super::*;
use crate::{
    bard_catalog::SongId,
    bard_music::{Aim, Key, Source},
    beastmaster::Ability,
    jobs::{ChangeContext, Job},
    pets::Target,
};
pub(super) const SOURCE: u32 = 0x01064006;
pub(super) const PEER: u32 = 0x01064007;
pub(super) fn send(h: &mut Authority, command: Command) -> bool {
    h.request(Request {
        sequence: h.next_sequence(),
        command,
    })
    .unwrap()
}
pub(super) fn step(h: &mut Authority, ticks: u32) {
    for _ in 0..ticks {
        h.advance(1. / 60.).unwrap();
    }
}
fn engage(h: &mut Authority, id: u32) {
    assert!(send(h, Command::SelectTarget(Some(id))));
    assert!(send(h, Command::Engage));
    send(h, Command::SetAutoAttack(false));
    step(h, 1);
}
pub(super) fn fixture(primary_source: bool) -> (Authority, Key) {
    let mut h = ambient_tests::configured(75, true);
    let song = SongId::new(368).unwrap();
    let scroll = crate::bard_items::scroll(song).unwrap();
    assert!(h.state.inventory.add(scroll, 1));
    assert!(send(&mut h, Command::LearnBardSong(song)));
    assert_eq!(h.state.inventory.count(scroll), 0);
    assert!(send(
        &mut h,
        Command::CastBardSong {
            song,
            target: BardTarget::Hostile(Target::Enemy(SOURCE))
        }
    ));
    let pending = h.state.bard_runtime.pending(Source::Player).unwrap();
    let Aim::Hostile(key) = pending.aim else {
        panic!("actual source lifetime missing")
    };
    step(&mut h, u32::from(pending.quote.casting));
    assert!(h
        .state
        .bard_effects
        .harmful_songs()
        .any(|pair| pair == (key, song)));
    engage(&mut h, PEER);
    if primary_source {
        engage(&mut h, SOURCE);
    }
    // Qualified prior BST training through the typed career API; do not patch
    // knowledge, caps, RNG, admissions, successful Charm or native HP/outcomes.
    let mut cp = h.checkpoint();
    let context = ChangeContext {
        alive: true,
        at_job_change_location: true,
        ..Default::default()
    };
    let rules = crate::job_content::rules_for(cp.career).unwrap();
    assert!(cp
        .career
        .change_main(Job::Beastmaster, context, rules)
        .unwrap());
    let xp = crate::campaign::progression()
        .unwrap()
        .threshold(75)
        .unwrap()
        .saturating_sub(cp.career.xp_of(Job::Beastmaster));
    cp.career.award(xp, rules).unwrap();
    {
        let cp = cp.data_mut();
        cp.inventory.reconcile_loadout(cp.career);
    }
    {
        let cp = cp.data_mut();
        cp.party_battle.reconcile_level(cp.career);
    }
    {
        let cp = cp.data_mut();
        cp.tactical
            .abilities
            .reconcile(cp.career, true, cp.party_battle);
    }
    cp.bard_runtime.ko_or_job_change();
    let caps = checkpoint_resource_caps(&cp);
    {
        let cp = cp.data_mut();
        cp.health.hp = cp.health.hp.min(caps.hp);
    }
    cp.magic.clamp_to_cap(caps.mp);
    {
        let cp = cp.data_mut();
        if let Some(round) = cp.practice.as_mut() {
            round.sync_character(cp.career, cp.health.hp).unwrap();
        }
    }
    {
        let cp = cp.data_mut();
        cp.ambient
            .synchronize(cp.practice, cp.career, cp.health.hp)
            .unwrap();
    }
    crate::melee_skills::project_studies(&mut cp);
    h.restore(cp.clone()).unwrap();
    assert_eq!(h.state.combat_rounds().into_iter().flatten().count(), 2);
    h.preflight_restore(h.checkpoint()).unwrap();
    (h, key)
}
fn charm(primary_source: bool) {
    let (mut h, key) = fixture(primary_source);
    let mut success = false;
    for _ in 0..8 {
        assert!(send(&mut h, Command::SelectTarget(Some(SOURCE))));
        assert_eq!(h.state.beastmaster_ability_blocker(Ability::Charm), None);
        let peer = h.state.round_for_actor(PEER).unwrap();
        let original = h.state.practice.unwrap();
        let source = h.state.round_for_actor(SOURCE).unwrap();
        let motion = h.state.area_motion.encode();
        let counters = h.state.bard_effects.counters();
        let resources = (
            h.state.career,
            h.state.wallet,
            h.state.inventory,
            h.state.health.hp,
            h.state.magic.mana,
            h.state.tactical.amount(),
            h.state.bard_tempo,
        );
        assert!(send(&mut h, Command::UseBeastmasterAbility(Ability::Charm)));
        assert!(h.state.beastmaster.recast(Ability::Charm) > 0);
        if !h.state.pets.player().alive() {
            // Real failed attempts keep their payment. Wait on ordinary native
            // frames before retrying; no saved RNG or outcome is rewritten.
            let remaining = h.state.beastmaster.recast(Ability::Charm);
            step(&mut h, remaining);
            assert_eq!(h.state.beastmaster.recast(Ability::Charm), 0);
            continue;
        }
        success = true;
        let pet = h.state.pets.player();
        assert_eq!(pet.source_actor(), Some(SOURCE));
        assert_eq!(pet.hp(), source.enemy_hp);
        assert_eq!(pet.scene(), key.scene);
        assert_eq!(pet.population(), key.population);
        assert!(h.state.round_for_actor(SOURCE).is_none());
        assert!(h.state.ambient.enemy(SOURCE).is_none());
        assert!(h.state.ambient.used());
        assert!(!h.state.ambient.has_rounds());
        let mut expected = peer;
        if primary_source {
            expected.carry_player_from(original);
        }
        assert_eq!(h.state.practice, Some(expected));
        assert_eq!(h.state.combat_rounds().into_iter().flatten().count(), 1);
        assert_eq!(
            h.state.area_motion.encode(),
            motion,
            "Charm must preserve actual saved pose and phase bytes"
        );
        assert!(!h.state.npc_visible(SOURCE));
        assert!(h.state.encounter_target_blocker(SOURCE).is_some());
        assert!(h.state.bard_effects.keys().all(|current| current != key));
        assert_eq!(h.state.bard_effects.counters(), counters);
        assert_eq!(
            (
                h.state.career,
                h.state.wallet,
                h.state.inventory,
                h.state.health.hp,
                h.state.magic.mana,
                h.state.tactical.amount(),
                h.state.bard_tempo
            ),
            resources,
            "lease admission grants no reward or resource and retains the one character clock owner"
        );
        // Essential boundary: validate and cold restore immediately, without a
        // frame that could hide an incomplete ownership/lifetime transfer.
        let checkpoint = Box::new(h.checkpoint());
        h.preflight_restore((*checkpoint).clone()).unwrap();
        let mut cold = ambient_tests::configured(75, true);
        cold.restore((*checkpoint).clone()).unwrap();
        assert_eq!(cold.checkpoint(), *checkpoint);
        let lifetime = pet.lifetime();
        let paid = h.state.beastmaster.recast(Ability::Charm);
        step(&mut h, 1);
        step(&mut cold, 1);
        assert_eq!(h.checkpoint(), cold.checkpoint());
        assert_eq!(h.state.pets.player().lifetime(), lifetime - 1);
        assert_eq!(h.state.beastmaster.recast(Ability::Charm), paid - 1);
        assert!(h.state.round_for_actor(SOURCE).is_none());
        h.preflight_restore(h.checkpoint()).unwrap();
        break;
    }
    assert!(
        success,
        "bounded genuine paid Charm retries must reach an eligible rabbit"
    );
}
#[test]
fn ambient_actual_primary_charm_promotes_live_peer_and_cold_restores_before_next_frame() {
    charm(true);
}
#[test]
fn ambient_actual_parked_charm_exclusively_leases_source_and_cold_restores_before_next_frame() {
    charm(false);
}
